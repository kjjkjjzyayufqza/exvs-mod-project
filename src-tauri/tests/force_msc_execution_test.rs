//! Compare generic lowered execution with traces from original ARM execution.
//! External game-specific profiles and traces remain outside the repository.

use app_lib::format::force_msc::{
    ExecutableProgram, Host, HostReply, HostRequest, MachineState, ServiceIdentity,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn evidence_root() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if root.join("msc-motion-profile.json").is_file()
        && root.join("msc-execution-fixture.json").is_file()
    {
        return Some(root);
    }
    assert!(
        std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "Required Force execution evidence absent: {}",
        root.display()
    );
    eprintln!("Force execution evidence absent; external differential skipped");
    None
}

struct FixtureHost {
    identity: ServiceIdentity,
    case: Value,
    events: Vec<Value>,
}

fn numeric(value: &Value, key: &str, default: i64) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(default)
}

impl Host for FixtureHost {
    fn is_available(&self, identity: &ServiceIdentity, slot: u16) -> bool {
        identity == &self.identity
            && !self.case["missingSlots"]
                .as_array()
                .is_some_and(|slots| slots.iter().any(|s| s.as_u64() == Some(u64::from(slot))))
    }

    fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String> {
        assert_eq!(
            request.service, self.identity,
            "module/vector identity drift"
        );
        self.events.push(json!({
            "vectorIndex": request.vector_index,
            "arguments": request.arguments,
            "owner": request.owner,
            "callContext": request.call_context,
            "sourceAddress": request.source_address,
        }));
        let result = if request.vector_index == 2 {
            let duration = numeric(&self.case, "duration100", 20_000);
            let previous = numeric(&self.case, "previous100", 0);
            let current = numeric(&self.case, "current100", 0);
            match request.arguments.first().copied() {
                Some(1) => duration as u32,
                Some(2) => {
                    let threshold = i64::from(request.arguments[2] as i32);
                    u32::from(
                        threshold >= 0 && threshold - 1 > previous && threshold - 1 <= current,
                    )
                }
                Some(100) => u32::from(duration - 100 <= current),
                selector => return Err(format!("unmodelled fixture query {selector:?}")),
            }
        } else {
            0
        };
        Ok(HostReply {
            value: result,
            context_flags: (self.case["signalAfterCall"].as_u64()
                == Some(self.events.len() as u64))
            .then(|| numeric(&self.case, "hostFlags", 0x100) as u32),
        })
    }
}

fn apply_object(state: &mut MachineState, fields: &Value) {
    if let Some(fields) = fields.as_object() {
        for (key, value) in fields {
            state.object[key.parse::<usize>().unwrap()] = value.as_u64().unwrap() as u32;
        }
    }
}

#[test]
fn original_arm_and_verified_ir_have_identical_traces_and_state() {
    let Some(root) = evidence_root() else { return };
    let executable = ExecutableProgram::from_json(
        &fs::read(root.join("msc-motion-profile.json")).expect("external verified profile"),
    )
    .expect("bounded verified profile");
    let fixture: Value = serde_json::from_slice(
        &fs::read(root.join("msc-execution-fixture.json")).expect("external ARM differential"),
    )
    .expect("ARM differential JSON");
    let callback = fixture["callbackIndex"].as_u64().unwrap() as u32;
    let cases = fixture["cases"].as_array().expect("native execution cases");
    assert!(!cases.is_empty());
    for record in cases {
        let case = record["case"].clone();
        let expected = &record["expected"];
        let name = record["name"].as_str().unwrap();
        let mut state = MachineState::new(&executable.program().layout).unwrap();
        apply_object(&mut state, &fixture["initialObject"]);
        apply_object(&mut state, &case["object"]);
        state.context_flags = numeric(&case, "flags", 0) as u32;
        let before = state.object.clone();
        let mut host = FixtureHost {
            identity: executable.program().service.clone(),
            case,
            events: Vec::new(),
        };
        let outcome = executable
            .execute(callback, &mut state, &mut host, 1000)
            .unwrap();
        let mut outcome = serde_json::to_value(outcome).unwrap();
        outcome.as_object_mut().unwrap().remove("steps");
        assert_eq!(outcome, expected["outcome"], "{name}: source outcome");
        assert_eq!(
            host.events,
            *expected["events"].as_array().unwrap(),
            "{name}: ordered ABI trace"
        );
        let writes: serde_json::Map<_, _> = state
            .object
            .iter()
            .zip(&before)
            .enumerate()
            .filter(|(_, (after, before))| after != before)
            .map(|(index, (after, _))| (index.to_string(), json!(after)))
            .collect();
        assert_eq!(
            Value::Object(writes),
            expected["objectWrites"],
            "{name}: object mutations"
        );
        assert_eq!(
            json!(state.context_flags),
            expected["contextFlags"],
            "{name}: continuation flags"
        );
        assert_eq!(
            json!(state.error_vector),
            expected["errorVector"],
            "{name}: missing-vector identity"
        );
        assert_eq!(state.current_callback, Some(callback));
    }
    let coverage = executable.coverage();
    assert_eq!(coverage.executable_callback_indices, [callback]);
    assert_eq!(
        coverage.unsupported_callback_indices.len() + coverage.executable_callback_indices.len(),
        coverage.declared_callback_count
    );
    assert!(coverage.missing_callback_indices.is_empty());
    for index in coverage.unsupported_callback_indices {
        let mut state = MachineState::new(&executable.program().layout).unwrap();
        let mut host = FixtureHost {
            identity: executable.program().service.clone(),
            case: json!({}),
            events: Vec::new(),
        };
        assert!(executable
            .execute(index, &mut state, &mut host, 1)
            .unwrap_err()
            .contains("no verified executable lowering"));
        assert!(host.events.is_empty());
    }
}
