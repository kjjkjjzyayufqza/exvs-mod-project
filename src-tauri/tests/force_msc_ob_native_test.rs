//! Execute emitted bytecode with the original pinned OB interpreter under Unicorn.
//! Private PE/oracle files remain external. Synthetic native host replies are
//! explicit; this is neither a second VM implementation nor a game acceptance test.
use app_lib::format::force_msc::*;
use app_lib::format::force_msc_bindings::*;
use app_lib::format::force_msc_ob::*;
use app_lib::msc_toolchain;
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

fn root() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if root.join("msc-vm-x64-oracle.py").is_file()
        && PathBuf::from("E:/OBHK0.3_v27/vsac27_Release.exe").is_file()
    {
        return Some(root);
    }
    assert!(
        std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "required original OB native VM fixture missing"
    );
    eprintln!("Original OB VM oracle absent; external native execution gate skipped");
    None
}
fn scope() -> TargetExecutionScope {
    TargetExecutionScope {
        script_class: "synthetic-native-VM-test".into(),
        linework_owner: "synthetic-host-context".into(),
    }
}
fn source() -> (ExecutableProgram, BindingRegistry, ObOptions) {
    let service = ServiceIdentity {
        module_image_sha256: "a".repeat(64),
        interface_id: "synthetic.native-vm.fixture".into(),
        vector_source_address: None,
    };
    let arithmetic = [
        (BinaryOperation::Add, u32::MAX, 2),
        (BinaryOperation::Subtract, 0, 1),
        (BinaryOperation::Multiply, 0x80000000, 2),
        (BinaryOperation::SignedDivide, (-199i32) as u32, 100),
        (BinaryOperation::BitAnd, 0xf0, 0xaa),
        (BinaryOperation::BitOr, 0xf0, 0x0f),
        (BinaryOperation::BitXor, 0xaa, 0xff),
        (BinaryOperation::Equal, 7, 7),
        (BinaryOperation::NotEqual, 7, 8),
        (BinaryOperation::UnsignedLessThan, u32::MAX, 0),
        (BinaryOperation::UnsignedLessOrEqual, 0, u32::MAX),
        (BinaryOperation::SignedLessThan, u32::MAX, 0),
        (BinaryOperation::SignedLessOrEqual, 0x80000000, 0x7fffffff),
    ];
    let mut body: Vec<_> = arithmetic
        .iter()
        .enumerate()
        .map(|(i, (operation, left, right))| Instruction::Binary {
            destination: Destination::Object(20 + i),
            operation: *operation,
            left: Value::Immediate(*left),
            right: Value::Immediate(*right),
        })
        .collect();
    body.push(Instruction::Handoff {
        callback_index: 2,
        arguments: Some(vec![Value::Object(20), Value::Argument(7)]),
        clear_arguments_on_return: true,
    });
    let cb = |index, local_words, instructions| Callback {
        index,
        source_code_address: None,
        local_words,
        instructions,
    };
    let program = Program {
        service: service.clone(),
        layout: ExecutionLayout {
            object_words: 64,
            argument_words: 8,
            flags_byte_offset: 48,
            return_byte_offset: 40,
            error_vector_byte_offset: 44,
            jump_buffer_byte_offset: 56,
            owner_object_word: 2,
            call_context_object_word: 3,
        },
        continuation: ContinuationPolicy {
            entry_block_mask: 0x100,
            post_call_block_mask: 0x100,
            post_call_or_mask: 0x200,
            missing_vector_or_mask: 0x900,
            host_signal_code: 11,
            clear_arguments_after_return_mask: 1,
        },
        source_callback_count: 12,
        callbacks: vec![
            cb(1, 2, Some(body)),
            cb(
                2,
                0,
                Some(vec![Instruction::Return {
                    value: Value::Argument(0),
                }]),
            ),
            cb(
                3,
                1,
                Some(vec![
                    Instruction::Set {
                        destination: Destination::Object(10),
                        value: Value::Immediate(1),
                    },
                    Instruction::HostCall {
                        vector_index: 1,
                        arguments: vec![Value::Object(4), Value::Object(5)],
                        destination: Some(Destination::Local(0)),
                        source_address: None,
                    },
                    Instruction::Set {
                        destination: Destination::Object(6),
                        value: Value::Immediate(55),
                    },
                    Instruction::Return {
                        value: Value::Local(0),
                    },
                ]),
            ),
            cb(4, 0, Some(vec![Instruction::Signal { code: 7 }])),
            cb(5, 0, None),
            cb(6, 0, Some(vec![Instruction::Jump { target: 0 }])),
            cb(
                7,
                1,
                Some(vec![
                    Instruction::Binary {
                        destination: Destination::Local(0),
                        operation: BinaryOperation::SignedDivide,
                        left: Value::Immediate((-199i32) as u32),
                        right: Value::Argument(0),
                    },
                    Instruction::Return {
                        value: Value::Local(0),
                    },
                ]),
            ),
            cb(
                8,
                1,
                Some(vec![
                    Instruction::Binary {
                        destination: Destination::Local(0),
                        operation: BinaryOperation::SignedDivide,
                        left: Value::Immediate(0x80000000),
                        right: Value::Immediate(u32::MAX),
                    },
                    Instruction::Return {
                        value: Value::Local(0),
                    },
                ]),
            ),
            cb(
                9,
                0,
                Some(vec![Instruction::Return {
                    value: Value::Argument(0),
                }]),
            ),
            cb(
                10,
                0,
                Some(vec![
                    Instruction::Branch {
                        condition: Value::Argument(0),
                        if_zero: 1,
                        if_nonzero: 3,
                    },
                    Instruction::Return {
                        value: Value::Immediate(10),
                    },
                    Instruction::Jump { target: 1 },
                    Instruction::Return {
                        value: Value::Immediate(20),
                    },
                ]),
            ),
            cb(
                11,
                0,
                Some(vec![
                    Instruction::Set {
                        destination: Destination::ContextReturn,
                        value: Value::Immediate(31337),
                    },
                    Instruction::Return {
                        value: Value::ContextReturn,
                    },
                ]),
            ),
            cb(
                12,
                1,
                Some(vec![
                    Instruction::Set {
                        destination: Destination::Local(0),
                        value: Value::Argument(0),
                    },
                    Instruction::Binary {
                        destination: Destination::Local(0),
                        operation: BinaryOperation::Subtract,
                        left: Value::Local(0),
                        right: Value::Immediate(1),
                    },
                    Instruction::Branch {
                        condition: Value::Local(0),
                        if_zero: 3,
                        if_nonzero: 1,
                    },
                    Instruction::Return {
                        value: Value::Local(0),
                    },
                ]),
            ),
        ],
    };
    let registry=BindingRegistry::new(vec![ServiceContract { service:service.clone(),engine_image_sha256:"b".repeat(64),vector_slots:2,bindings:vec![ServiceBinding { vector_index:1,selector_prefix:vec![],min_argument_words:2,max_argument_words:2,semantic:"syntheticNativeVmHost".into(),native_entry:None,source_evidence:vec!["synthetic IR host contract only".into()],target:TargetMapping::Unresolved { reason:"synthetic host implemented by reviewed test shim; not a Force/OB gameplay binding".into() } }] }]).unwrap();
    let options=ObOptions { target_image_sha256:"cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76".into(),target_execution_scope:scope(),namespace:"native_fixture".into(),adaptations:vec![],shims:vec![MscShim { service,vector_index:1,selector_prefix:vec![],argument_words:2,target_image_sha256:"cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76".into(),target_execution_scope:scope(),evidence_level:MappingEvidence::NativeAbi,source_evidence:vec!["synthetic Rust Host implementation in this test".into()],target_evidence:vec!["original pinned OB interpreter; explicitly intercepted sys75, not a native game service".into()],state_ownership:"test counters reset by explicit shim reset".into(),model_resource_clock_contract:"no real model/resource/clock binding; synthetic exact integer source words".into(),function_symbol:"fixture_host".into(),reset_symbol:"fixture_host_reset".into(),msc_source:"int fixture_calls; int fixture_seen_owner; int fixture_seen_context;\nvoid fixture_host_reset() { fixture_calls = 0; fixture_seen_owner = 0; fixture_seen_context = 0; }\nint fixture_host(int owner, int context, int selector, int value) { fixture_calls = fixture_calls + 1; fixture_seen_owner = owner; fixture_seen_context = context; if (selector == 1) { native_fixture_flags = 0x100; } return sys_75(selector, value); }".into() }] };
    (ExecutableProgram::new(program).unwrap(), registry, options)
}

struct FixtureHost {
    available: bool,
    calls: Vec<HostRequest>,
}
impl Host for FixtureHost {
    fn is_available(&self, _: &ServiceIdentity, _: u16) -> bool {
        self.available
    }
    fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String> {
        self.calls.push(request.clone());
        Ok(HostReply {
            value: request.arguments[1].wrapping_add(1),
            context_flags: (request.arguments[0] == 1).then_some(0x100),
        })
    }
}
fn word_map(state: &MachineState, names: &BTreeMap<String, usize>, available: bool) -> Json {
    let mut values = serde_json::Map::new();
    for (i, value) in state.object.iter().enumerate() {
        values.insert(
            names[&format!("native_fixture_object_{i}")].to_string(),
            json!(value),
        );
    }
    for (i, value) in state.arguments.iter().enumerate() {
        values.insert(
            names[&format!("native_fixture_argument_{i}")].to_string(),
            json!(value),
        );
    }
    for (name, value) in [
        ("flags", state.context_flags),
        ("context_return", state.context_return),
        ("error_vector", state.error_vector),
        ("callback", state.current_callback.unwrap_or(0)),
        ("available_1", u32::from(available)),
    ] {
        values.insert(
            names[&format!("native_fixture_{name}")].to_string(),
            json!(value),
        );
    }
    Json::Object(values)
}

#[test]
fn emitted_msc_matches_ir_when_original_ob_interpreter_executes_it() {
    let Some(root) = root() else { return };
    let (executable, registry, options) = source();
    let artifact = compile(&executable, &registry, &options).unwrap();
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(index, (_, name))| (name.clone(), index))
        .collect();
    let execute_index = unit
        .functions
        .iter()
        .position(|f| f.name == artifact.source.execute_symbol)
        .unwrap();
    let parsed = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    let entry = parsed.scripts[execute_index].start;
    let cases = [
        (
            "integer-operations-and-atomic-handoff",
            1,
            100,
            true,
            0,
            vec![(7, 77)],
            vec![],
        ),
        ("branch-zero", 10, 100, true, 0, vec![(0, 0)], vec![]),
        ("branch-nonzero", 10, 100, true, 0, vec![(0, 1)], vec![]),
        (
            "native-sys-argument-order-return",
            3,
            100,
            true,
            0,
            vec![],
            vec![(4, 0), (5, 41)],
        ),
        (
            "shim-host-flag-signal",
            3,
            100,
            true,
            0,
            vec![],
            vec![(4, 1), (5, 41)],
        ),
        (
            "missing-vector-partial-write",
            3,
            100,
            false,
            0,
            vec![],
            vec![(4, 0), (5, 41)],
        ),
        (
            "source-entry-block",
            1,
            100,
            true,
            0x100,
            vec![(0, 88)],
            vec![],
        ),
        ("opaque-source-signal", 4, 100, true, 0, vec![], vec![]),
        (
            "unsupported-callback-fault",
            5,
            100,
            true,
            0,
            vec![],
            vec![],
        ),
        ("instruction-budget", 6, 5, true, 0, vec![], vec![]),
        (
            "guarded-division-zero",
            7,
            100,
            true,
            0,
            vec![(0, 0)],
            vec![],
        ),
        (
            "guarded-min-div-negative-one",
            8,
            100,
            true,
            0,
            vec![],
            vec![],
        ),
        (
            "return-before-argument-clear",
            9,
            100,
            true,
            1,
            vec![(0, 77), (7, 99)],
            vec![],
        ),
        (
            "argument-bank-preserved",
            9,
            100,
            true,
            0,
            vec![(0, 88), (7, 99)],
            vec![],
        ),
        (
            "invalid-callback-preserves-owner",
            999,
            100,
            true,
            0,
            vec![],
            vec![],
        ),
        (
            "negative-division-truncation",
            7,
            100,
            true,
            0,
            vec![(0, 100)],
            vec![],
        ),
        ("context-return-word", 11, 100, true, 0, vec![], vec![]),
        (
            "backward-branch-loop",
            12,
            100,
            true,
            0,
            vec![(0, 4)],
            vec![],
        ),
    ];
    let mut fixture_cases = vec![];
    let mut expected = vec![];
    for (name, callback, budget, available, flags, args, objects) in cases {
        let mut state = MachineState::new(&executable.program().layout).unwrap();
        state.context_flags = flags;
        state.object[2] = 101;
        state.object[3] = 202;
        for (index, value) in args {
            state.arguments[index] = value;
        }
        for (index, value) in objects {
            state.object[index] = value;
        }
        let initial = word_map(&state, &names, available);
        let mut host = FixtureHost {
            available,
            calls: vec![],
        };
        let result = executable.execute(callback, &mut state, &mut host, budget);
        let (status, fault, result_word, signal, steps) = match result {
            Ok(Outcome::Returned { value, steps }) => (1, 0, value, 0, Some(steps)),
            Ok(Outcome::BlockedAtEntry { .. }) => (2, 0, 0, 0, Some(0)),
            Ok(Outcome::SourceSignal { code, steps, .. }) => (3, 0, 0, code, Some(steps)),
            Err(error) if error.contains("budget exhausted") => (5, 5, 0, 0, Some(budget)),
            Err(error) if error.contains("division by zero") => (4, 3, 0, 0, None),
            Err(error) if error.contains("no verified") || error.contains("unknown callback") => {
                (4, 2, 0, 0, None)
            }
            other => panic!("unexpected IR reference outcome {name}: {other:?}"),
        };
        let mut globals = word_map(&state, &names, available)
            .as_object()
            .unwrap()
            .clone();
        for (suffix, value) in [
            ("fault", fault),
            ("result", result_word),
            ("signal", signal),
        ] {
            globals.insert(
                names[&format!("native_fixture_{suffix}")].to_string(),
                json!(value),
            );
        }
        if let Some(steps) = steps {
            globals.insert(names["native_fixture_steps"].to_string(), json!(steps));
        }
        globals.insert(names["fixture_calls"].to_string(), json!(host.calls.len()));
        if let Some(call) = host.calls.last() {
            globals.insert(names["fixture_seen_owner"].to_string(), json!(call.owner));
            globals.insert(
                names["fixture_seen_context"].to_string(),
                json!(call.call_context),
            );
        }
        let host_replies:Vec<_>=host.calls.iter().map(|call|json!({"syscall":0x75,"arguments":call.arguments,"value":call.arguments[1].wrapping_add(1)})).collect();
        fixture_cases.push(json!({"name":name,"entry":entry,"arguments":[callback,budget],"initialGlobals":initial,"readGlobals":globals.keys().map(|k|k.parse::<usize>().unwrap()).collect::<Vec<_>>(),"hostReplies":host_replies}));
        expected.push(
            json!({"name":name,"outcome":{"kind":"returned","value":status},"globals":globals}),
        );
    }
    let bytecode_path = root.join("msc-vm-backend-generated.msc");
    let source_path = root.join("msc-vm-backend-generated.c");
    let fixture_path = root.join("msc-vm-backend-fixture.json");
    let output_path = root.join("msc-vm-backend-result.json");
    std::fs::write(&bytecode_path, &artifact.bytecode).unwrap();
    std::fs::write(&source_path, &artifact.source.c_source).unwrap();
    let fixture = json!({"bytecodePath":bytecode_path,"outputPath":output_path,"cases":fixture_cases,"globalNames":names,"expected":expected,"proofBoundary":"Original OB interpreter executes generated MSC. Source/target host service behavior is an explicit synthetic test fixture; no gameplay/service alias proof."});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let python = std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into());
    let mut command = Command::new(python);
    command
        .arg("-B")
        .arg(root.join("msc-vm-x64-oracle.py"))
        .arg(&fixture_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("launch hidden bounded native VM oracle");
    std::fs::write(
        root.join("msc-vm-backend-oracle.log"),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "native oracle failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Json = serde_json::from_slice(&std::fs::read(&output_path).unwrap()).unwrap();
    assert_eq!(actual["sourceSha256"], options.target_image_sha256);
    for (actual, expected) in actual["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(fixture["expected"].as_array().unwrap())
    {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["result"]["outcome"], expected["outcome"],
            "{name}: native adapter return status"
        );
        assert_eq!(
            actual["result"]["globals"], expected["globals"],
            "{name}: all source state and control effects"
        );
        assert_eq!(
            actual["result"]["nativeErrorFlags"], 0,
            "{name}: native VM error"
        );
        assert_eq!(
            actual["result"]["finalStackTop"], 0,
            "{name}: native call-frame restoration"
        );
    }
    assert_eq!(
        actual["cases"].as_array().unwrap().len(),
        fixture["expected"].as_array().unwrap().len()
    );
}
