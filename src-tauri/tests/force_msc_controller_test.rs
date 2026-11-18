//! Generated controller storage executes in original OB VM bytes, not a Rust VM.
//! Private source images/oracles stay external; bootstrap/lifetime is conditional.
use app_lib::format::force_msc::*;
use app_lib::format::force_msc_bindings::*;
use app_lib::format::force_msc_controller::*;
use app_lib::format::force_msc_ob::{self, ObOptions};
use app_lib::msc_toolchain;
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

fn evidence_root() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if root.join("controller-native-ob-oracle.py").is_file()
        && root.join("msc-host-ai-clear-oracle.json").is_file()
        && PathBuf::from("E:/OBHK0.3_v27/vsac27_Release.exe").is_file()
    {
        return Some(root);
    }
    assert!(
        std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "required original controller execution fixture absent"
    );
    eprintln!("Controller native execution fixture absent; external gate skipped");
    None
}
fn config(service: ServiceIdentity) -> ControllerConfig {
    ControllerConfig {
        namespace: "controller_bank".into(),
        source_service: service,
        vector_index: 2,
        clear_selector: 3,
        source_context_count: 4,
        target_image_sha256: "cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76"
            .into(),
        target_execution_scope: TargetExecutionScope {
            script_class: "CBehaviourScript".into(),
            linework_owner: "explicitly-bootstrapped-parent-instance; synthetic-native-test".into(),
        },
        context_flags_symbol: "controller_runtime_flags".into(),
        source_evidence: vec!["msc-host-ai-clear-oracle.json:8 original Thumb cases".into()],
        target_evidence: vec![
            "render-native-14067a4a0-plain.c:same parent script, selected linework".into(),
            "controller-native-ob-result.json:persistent original VM fixture".into(),
        ],
    }
}
fn delay_config(service: ServiceIdentity) -> ControllerDelayServiceConfig {
    ControllerDelayServiceConfig {
        source_service: service,
        vector_index: 2,
        selector: 8,
        source_evidence: vec!["native-ai-backend-delay-field.json:4 original unsigned setters and4 complete consumers".into()],
        target_evidence: vec!["explicit scoped controller bank and original OB interpreter differential; no registry approval".into()],
    }
}
fn program(service: ServiceIdentity) -> ExecutableProgram {
    ExecutableProgram::new(Program {
        service,
        layout: ExecutionLayout {
            object_words: 32,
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
        source_callback_count: 1,
        callbacks: vec![Callback {
            index: 1,
            source_code_address: None,
            local_words: 1,
            instructions: Some(vec![
                Instruction::HostCall {
                    vector_index: 2,
                    arguments: vec![Value::Immediate(3)],
                    destination: Some(Destination::Local(0)),
                    source_address: None,
                },
                Instruction::Return {
                    value: Value::Local(0),
                },
            ]),
        }],
    })
    .unwrap()
}

struct Sequence {
    names: BTreeMap<String, usize>,
    functions: BTreeMap<String, u32>,
    banks: Vec<Vec<u32>>,
    actions: Vec<Json>,
    expected: Vec<Json>,
}
impl Sequence {
    fn patch(&self, values: Vec<(String, u32)>) -> BTreeMap<usize, u32> {
        values
            .into_iter()
            .map(|(n, v)| (self.names[&n], v))
            .collect()
    }
    fn call(
        &mut self,
        name: &str,
        parent: usize,
        context: usize,
        function: &str,
        arguments: Vec<u32>,
        setup: Vec<(String, u32)>,
        effects: Vec<(String, u32)>,
        returned: u32,
    ) {
        let setup = self.patch(setup);
        for (&index, &value) in &setup {
            self.banks[parent][index] = value;
        }
        for (index, value) in self.patch(effects) {
            self.banks[parent][index] = value;
        }
        let banks: Vec<_> = self
            .banks
            .iter()
            .map(|b| {
                b.iter()
                    .enumerate()
                    .map(|(i, &v)| (i.to_string(), json!(v)))
                    .collect::<serde_json::Map<_, _>>()
            })
            .collect();
        self.actions
            .push(json!({"name":name,"parent":parent,"context":context,
            "entry":self.functions[function],"arguments":arguments,"setupWrites":setup}));
        self.expected
            .push(json!({"name":name,"value":returned,"globals":banks}));
    }
}
fn clear_words(symbols: &ControllerSymbols) -> Vec<(String, u32)> {
    symbols
        .ring
        .iter()
        .chain([&symbols.count, &symbols.head])
        .map(|s| (s.clone(), 0))
        .collect()
}
fn seed_words(
    symbols: &ControllerSymbols,
    ring: Vec<u32>,
    count: u32,
    head: u32,
) -> Vec<(String, u32)> {
    symbols
        .ring
        .iter()
        .cloned()
        .zip(ring)
        .chain([(symbols.count.clone(), count), (symbols.head.clone(), head)])
        .collect()
}

fn consumer_cases() -> Vec<(String, ControllerState)> {
    let base = || {
        let mut state = ControllerState::default();
        state.delay_ring = (0..60).map(|i| 0x5a000000 | i).collect();
        state.counters = (0..32)
            .map(|i| CounterPair {
                rising_age: 100 + i,
                falling_age: 200 + i,
            })
            .collect();
        state.direction_latch = 0x14;
        state.direction_age = 777;
        state
    };
    let mut cases = vec![("empty-ring".into(), base())];
    for bit in 0..32 {
        let mut rising = base();
        rising.count = 1;
        rising.ring[0] = 1 << bit;
        cases.push((format!("rising-bit-{bit}"), rising));
        let mut falling = base();
        falling.previous_mask = 1 << bit;
        cases.push((format!("falling-bit-{bit}"), falling));
    }
    for (name, old, next, count, head, delay_head, offset) in [
        ("wrapped-full-queue", 0, 0x12345678, 180, 179, 59, 59),
        ("all-bits-rise", 0, u32::MAX, 1, 0, 0, 0),
        ("all-bits-fall", u32::MAX, 0, 0, 179, 31, 1),
        ("held-bits", 0x80008044, 0x80008044, 99, 19, 17, 3),
        ("mixed-edges", 0xaaaaaaaa, 0x55555555, 2, 31, 58, 1),
        ("mask24bit-publication", 0, 0xff804044, 1, 0, 0, 0),
        ("unsigned-count", 0, 1, u32::MAX, 0, 0, 1),
        ("unsigned-delay-sum-wrap", 0, 7, 1, 0, 58, u32::MAX),
        ("unsigned-delay-high-bit", 0, 0x8044, 1, 0, 17, 0x80000000),
        ("empty-queue-unused-head", 0x80000000, 0, 0, u32::MAX, 2, 59),
    ] {
        let mut state = base();
        state.previous_mask = old;
        state.count = count;
        state.head = head;
        if count != 0 {
            state.ring[head as usize] = next;
        }
        state.delay_head = delay_head;
        state.delay_offset = offset;
        cases.push((name.into(), state));
    }
    let mut wrap = base();
    for counter in &mut wrap.counters {
        counter.rising_age = u32::MAX;
        counter.falling_age = u32::MAX;
    }
    wrap.direction_age = u32::MAX;
    cases.push(("all-age-words-wrap".into(), wrap));
    let mut sequence = base();
    sequence.count = 3;
    sequence.head = 178;
    sequence.ring[178] = 0x44;
    sequence.ring[179] = 0x8048;
    sequence.ring[0] = 0x80;
    sequence.delay_head = 59;
    sequence.delay_offset = 2;
    for tick in 0..6 {
        cases.push((format!("sequence-tick-{tick}"), sequence.clone()));
        sequence.consume().unwrap();
    }
    cases
}

#[test]
fn controller_builder_rejects_unscoped_or_unbounded_contracts() {
    let service = ServiceIdentity {
        module_image_sha256: "a".repeat(64),
        interface_id: "synthetic.controller.validation".into(),
        vector_source_address: None,
    };
    let base = config(service);
    let artifact = build(&base).unwrap();
    assert_eq!(artifact.cleared_state_words, 182);
    assert_eq!(artifact.reset_source_state_words, 312);
    assert_eq!(artifact.symbols.ring.len(), 180);
    assert_eq!(artifact.shim.selector_prefix, [3]);
    for invalid in [0, 9] {
        let mut c = base.clone();
        c.source_context_count = invalid;
        assert!(build(&c).is_err());
    }
    let mut c = base.clone();
    c.target_execution_scope.linework_owner.clear();
    assert!(build(&c).is_err());
    c = base;
    c.namespace = "a; injected".into();
    assert!(build(&c).is_err());
}

#[test]
fn delay_setter_unsigned_boundaries_and_operation_profiles_remain_explicit() {
    for (requested, expected) in [
        (0, 0),
        (1, 1),
        (58, 58),
        (59, 59),
        (60, 59),
        (61, 59),
        (0x7FFFFFFF, 59),
        (0x80000000, 59),
        (0xFFFFFFFF, 59),
    ] {
        let mut state = ControllerState::default();
        state.delay_offset = 17;
        state.ring[7] = 0x12345678;
        state.count = 89;
        state.head = 37;
        state.direction_age = u32::MAX;
        let mut expected_state = state.clone();
        expected_state.delay_offset = expected;
        assert_eq!(state.set_delay_offset(requested), 0);
        assert_eq!(
            state, expected_state,
            "only delayOffset changes for{requested:08X}"
        );
    }
    // This operation needs no snapshot rows or consumer/storage shape check.
    let mut state = ControllerState::default();
    state.ring.clear();
    state.counters.clear();
    assert_eq!(state.set_delay_offset(u32::MAX), 0);
    assert_eq!(state.delay_offset, 59);
    let service = ServiceIdentity {
        module_image_sha256: "a".repeat(64),
        interface_id: "synthetic.delay.service".into(),
        vector_source_address: None,
    };
    let cfg = config(service.clone());
    let delay = delay_config(service);
    let old = build(&cfg).unwrap();
    let combined = build_service_composition(&cfg, &delay).unwrap();
    assert_eq!(
        (old.shim.selector_prefix, old.shim.argument_words),
        (vec![3], 1)
    );
    assert_eq!(old.enqueue_argument_words, 61);
    assert_eq!(combined.shims.len(), 2);
    assert_eq!(combined.shims[0].msc_source, combined.shims[1].msc_source);
    assert_eq!(
        (
            combined.shims[1].selector_prefix.clone(),
            combined.shims[1].argument_words
        ),
        (vec![8], 2)
    );
    let unit = msc_toolchain::compile::parse::parse_unit(&combined.shims[0].msc_source).unwrap();
    assert_eq!(
        unit.functions
            .iter()
            .find(|f| f.name == combined.symbols.set_delay_offset)
            .unwrap()
            .args
            .len(),
        3
    );
    assert_eq!(
        unit.functions
            .iter()
            .find(|f| f.name == combined.symbols.delay_service)
            .unwrap()
            .args
            .len(),
        4
    );
    for control in 0..5 {
        let mut bad = delay.clone();
        match control {
            0 => bad.selector = 3,
            1 => bad.source_service.module_image_sha256 = "bad".into(),
            2 => bad.vector_index = 4096,
            3 => bad.source_evidence.clear(),
            _ => bad.target_evidence.clear(),
        }
        assert!(build_delay_shim(&cfg, &bad).is_err(), "control{control}");
    }
    let mut other = delay;
    other.source_service.interface_id = "another.operation.profile".into();
    other.vector_index = 7;
    other.selector = 19;
    let alternate = build_delay_shim(&cfg, &other).unwrap();
    assert_eq!(
        (
            alternate.service,
            alternate.vector_index,
            alternate.selector_prefix
        ),
        (other.source_service, 7, vec![19])
    );
}

#[test]
fn delay_service_and_clear_share_one_bank_in_original_ob_and_match_native_delay_fields() {
    let Some(root) = evidence_root() else { return };
    let native: Json = serde_json::from_slice(
        &std::fs::read(root.join("native-ai-backend-delay-field.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(native["schema"], "force-native-ai-delay-field-join-v1");
    assert_eq!(native["status"], "PASS");
    assert_eq!(
        native["sourceImageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(native["controllerFieldOffset"], 0xAF80u32);
    assert_eq!(native["setterCases"], 4);
    assert_eq!(native["consumerCases"], 4);
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&std::fs::read(root.join("service-bindings.json")).unwrap())
            .unwrap();
    assert!(contracts
        .iter()
        .flat_map(|c| &c.bindings)
        .all(|b| matches!(b.target, TargetMapping::Unresolved { .. })));
    let service = contracts
        .iter()
        .find(|c| c.vector_slots == 20)
        .unwrap()
        .service
        .clone();
    let cfg = config(service.clone());
    let delay = delay_config(service.clone());
    let composition = build_service_composition(&cfg, &delay).unwrap();
    let s = &composition.symbols;
    let mut source = program(service).program().clone();
    source.callbacks[0].instructions = Some(vec![
        Instruction::HostCall {
            vector_index: 2,
            arguments: vec![Value::Immediate(3)],
            destination: None,
            source_address: None,
        },
        Instruction::HostCall {
            vector_index: 2,
            arguments: vec![Value::Immediate(8), Value::Argument(0)],
            destination: Some(Destination::Local(0)),
            source_address: None,
        },
        Instruction::Return {
            value: Value::Local(0),
        },
    ]);
    let executable = ExecutableProgram::new(source).unwrap();
    let options = ObOptions {
        target_image_sha256: cfg.target_image_sha256.clone(),
        target_execution_scope: cfg.target_execution_scope.clone(),
        namespace: "controller_runtime".into(),
        adaptations: vec![],
        shims: composition.shims.clone(),
    };
    let artifact = force_msc_ob::compile(
        &executable,
        &BindingRegistry::new(contracts).unwrap(),
        &options,
    )
    .unwrap();
    assert!(artifact.source.syscalls.is_empty());
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let binary = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    assert_eq!(
        unit.globals
            .iter()
            .filter(|(_, name)| name == &s.delay_offset)
            .count(),
        1
    );
    assert_eq!(
        artifact
            .source
            .c_source
            .matches(&format!("{}();", s.invalidate))
            .count(),
        1,
        "one shared reset invocation"
    );
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(i, (_, name))| (name.clone(), i))
        .collect();
    let functions: BTreeMap<_, _> = unit
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), binary.scripts[i].start))
        .collect();
    let mut seq = Sequence {
        banks: vec![vec![0; names.len()]; 2],
        names,
        functions,
        actions: vec![],
        expected: vec![],
    };
    for parent in 0..2 {
        let owner = 0x1100 + parent as u32 * 0x1100;
        let contexts = [owner + 0x10, owner + 0x11, owner + 0x12, owner + 0x13];
        let mut effects = consumer_words(s, &ControllerState::default());
        effects.extend([
            (s.source_owner.clone(), owner),
            (s.generation.clone(), 1),
            (s.active.clone(), 1),
            (s.fault.clone(), 0),
        ]);
        effects.extend(s.contexts.iter().cloned().zip(contexts));
        seq.call(
            &format!("delay-bind-parent{parent}"),
            parent,
            0,
            &s.bind,
            [vec![owner], contexts.to_vec()].concat(),
            vec![],
            effects,
            1,
        );
    }
    for (index, case) in native["cases"].as_array().unwrap().iter().enumerate() {
        let requested = case["argument"].as_u64().unwrap() as u32;
        let expected_setter: ControllerState =
            serde_json::from_value(case["setter"]["state"].clone()).unwrap();
        let expected_consumer: ControllerState =
            serde_json::from_value(case["consumer"]["state"].clone()).unwrap();
        assert_eq!(case["setter"]["returnWord"], 0);
        assert_eq!(
            case["setter"]["otherControllerAndOwnerBytesPreserved"],
            true
        );
        let mut initial = expected_setter.clone();
        initial.delay_offset = 17;
        let mut rust = initial.clone();
        assert_eq!(rust.set_delay_offset(requested), 0);
        assert_eq!(rust, expected_setter);
        let output = rust.consume().unwrap();
        assert_eq!(rust, expected_consumer);
        assert_eq!(
            case["consumer"]["returnWord"].as_u64(),
            Some(u64::from(output.output_mask))
        );
        let mut setup = consumer_words(s, &initial);
        setup.push((cfg.context_flags_symbol.clone(), 0x40));
        let mut effects = consumer_words(s, &expected_setter);
        effects.push((s.fault.clone(), 0));
        seq.call(
            &format!("delay-native-setter-{requested:08X}"),
            0,
            index,
            &s.delay_service,
            vec![1, 0x1110 + index as u32, 8, requested],
            setup,
            effects,
            0,
        );
        let mut effects = consumer_words(s, &expected_consumer);
        effects.push((s.fault.clone(), 0));
        seq.call(
            &format!("delay-native-consumer-{requested:08X}"),
            0,
            index,
            &s.consume,
            vec![1],
            vec![],
            effects,
            output.output_mask,
        );
    }
    for (index, (requested, expected)) in [
        (1u32, 1u32),
        (58, 58),
        (61, 59),
        (0x7FFFFFFF, 59),
        (0x80000000, 59),
    ]
    .into_iter()
    .enumerate()
    {
        seq.call(
            &format!("delay-direct-boundary-{requested:08X}"),
            0,
            index % 4,
            &s.set_delay_offset,
            vec![1, 0x1110 + (index % 4) as u32, requested],
            vec![],
            vec![(s.delay_offset.clone(), expected), (s.fault.clone(), 0)],
            0,
        );
    }
    for context in 0..4 {
        seq.call(
            &format!("delay-context{context}"),
            0,
            context,
            &s.delay_service,
            vec![1, 0x1110 + context as u32, 8, context as u32],
            vec![],
            vec![
                (s.delay_offset.clone(), context as u32),
                (s.fault.clone(), 0),
            ],
            0,
        );
    }
    seq.call(
        "delay-clear-preserves-delay-and-history",
        0,
        3,
        &s.service,
        vec![1, 0x1113, 3],
        seed_words(s, vec![0x5A5A5A5A; 180], 180, 179),
        [clear_words(s), vec![(s.fault.clone(), 0)]].concat(),
        0,
    );
    // Both banks currently have token1. The context belongs to the other bank.
    for (name, parent, token, context, selector, fault) in [
        (
            "delay-equal-token-foreign-parent-context",
            1,
            1,
            0x1110,
            8,
            4,
        ),
        ("delay-unknown-context", 0, 1, 0xDEADBEEF, 8, 4),
        ("delay-zero-context", 0, 1, 0, 8, 4),
        ("delay-wrong-selector", 0, 1, 0x1110, 999, 6),
        ("delay-foreign-token", 1, 99, 0x2210, 8, 1),
    ] {
        seq.call(
            name,
            parent,
            0,
            &s.delay_service,
            vec![token, context, selector, 42],
            vec![(cfg.context_flags_symbol.clone(), 0x40)],
            vec![
                (s.fault.clone(), fault),
                (cfg.context_flags_symbol.clone(), 0x140),
            ],
            u32::MAX,
        );
    }
    seq.call(
        "delay-direct-setter-checks-context",
        1,
        0,
        &s.set_delay_offset,
        vec![1, 0x1110, 42],
        vec![],
        vec![(s.fault.clone(), 4)],
        u32::MAX,
    );
    let mut setup = seed_words(s, vec![0xABCDEF01; 180], 180, 179);
    setup.extend([
        ("controller_runtime_object_2".into(), 1),
        ("controller_runtime_object_3".into(), 0x1112),
        ("controller_runtime_argument_0".into(), u32::MAX),
        ("controller_runtime_available_2".into(), 1),
        (cfg.context_flags_symbol.clone(), 0),
    ]);
    let mut effects = clear_words(s);
    effects.extend([
        (s.delay_offset.clone(), 59),
        (s.fault.clone(), 0),
        ("controller_runtime_callback".into(), 1),
        ("controller_runtime_steps".into(), 3),
        ("controller_runtime_result".into(), 0),
    ]);
    seq.call(
        "delay-backend-clear-and-delay-same-bank",
        0,
        2,
        &artifact.source.execute_symbol,
        vec![1, 100],
        setup,
        effects,
        1,
    );
    let mut effects = consumer_words(s, &ControllerState::default());
    effects.extend([
        (s.source_owner.clone(), 0x3300),
        (s.generation.clone(), 2),
        (s.active.clone(), 1),
        (s.fault.clone(), 0),
    ]);
    effects.extend(
        s.contexts
            .iter()
            .cloned()
            .zip([0x3310, 0x3311, 0x3312, 0x3313]),
    );
    seq.call(
        "delay-rebind",
        0,
        1,
        &s.rebind,
        vec![0x3300, 0x3310, 0x3311, 0x3312, 0x3313],
        vec![],
        effects,
        2,
    );
    seq.call(
        "delay-stale-token",
        0,
        0,
        &s.delay_service,
        vec![1, 0x3310, 8, 42],
        vec![(cfg.context_flags_symbol.clone(), 0)],
        vec![
            (s.fault.clone(), 1),
            (cfg.context_flags_symbol.clone(), 0x100),
        ],
        u32::MAX,
    );
    seq.call(
        "delay-new-token",
        0,
        0,
        &s.delay_service,
        vec![2, 0x3310, 8, u32::MAX],
        vec![],
        vec![(s.fault.clone(), 0), (s.delay_offset.clone(), 59)],
        0,
    );
    let mut effects = consumer_words(s, &ControllerState::default());
    effects.extend([
        (s.source_owner.clone(), 0),
        (s.active.clone(), 0),
        (s.fault.clone(), 0),
    ]);
    effects.extend(s.contexts.iter().cloned().map(|name| (name, 0)));
    seq.call(
        "delay-invalidate",
        0,
        0,
        &s.invalidate,
        vec![],
        vec![],
        effects,
        0,
    );
    seq.call(
        "delay-inactive-token",
        0,
        0,
        &s.delay_service,
        vec![2, 0x3310, 8, 42],
        vec![(cfg.context_flags_symbol.clone(), 0)],
        vec![
            (s.fault.clone(), 1),
            (cfg.context_flags_symbol.clone(), 0x100),
        ],
        u32::MAX,
    );
    seq.call(
        "delay-generation-exhaustion",
        0,
        0,
        &s.bind,
        vec![0x4400, 0x4410, 0x4411, 0x4412, 0x4413],
        vec![(s.generation.clone(), u32::MAX)],
        vec![(s.active.clone(), 0), (s.fault.clone(), 3)],
        0,
    );
    let bytecode = root.join("controller-delay-generated.msc");
    let fixture_path = root.join("controller-delay-ob-fixture.json");
    let output = root.join("controller-delay-ob-result.json");
    std::fs::write(&bytecode, &artifact.bytecode).unwrap();
    std::fs::write(
        root.join("controller-delay-generated.c"),
        &artifact.source.c_source,
    )
    .unwrap();
    let fixture = json!({"bytecodePath":bytecode,"outputPath":output,"globalNames":seq.names,"controllerSymbols":s,"actions":seq.actions,"expected":seq.expected,
        "sourceDelayProof":root.join("native-ai-backend-delay-field.json"),"boundary":"Actual original OB interpreter executes generated shared CLEAR/delay bank. Native source setter+consumer golden4+4 retained. Explicit bound tokens/contexts; no source-owner bridge, service approval or input publication."});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let actual = private_oracle(
        &root,
        "controller-native-ob-oracle.py",
        &fixture_path,
        &output,
        "controller-delay-ob-oracle.log",
    );
    assert_eq!(actual["sourceSha256"], cfg.target_image_sha256);
    assert_eq!(actual["persistentMachineCount"], 1);
    assert_eq!(actual["scriptObjectCount"], 2);
    assert_eq!(actual["contextsPerScript"], 4);
    assert_eq!(actual["globalsReloadedBetweenInvocations"], false);
    let actions = actual["actions"].as_array().unwrap();
    let expected = fixture["expected"].as_array().unwrap();
    assert_eq!(actions.len(), expected.len());
    for (actual, expected) in actions.iter().zip(expected) {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["outcome"],
            json!({"kind":"returned","value":expected["value"]}),
            "{name}:return"
        );
        assert_eq!(
            actual["globals"], expected["globals"],
            "{name}:all persistent banks"
        );
        assert_eq!(actual["nativeErrorFlags"], 0, "{name}");
        assert_eq!(actual["finalStackTop"], 0, "{name}");
        for key in [
            "otherParentBankPreserved",
            "scriptObjectsPreserved",
            "otherVmContextsPreserved",
        ] {
            assert_eq!(actual[key], true, "{name}:{key}");
        }
    }
    eprintln!("controller delay differential:{} original OB actions;4 original source setter+4 consumer joins;no service registry approval",actions.len());
}

#[test]
fn source_consumer_matches_complete_original_arm_and_division_helper() {
    let Some(root) = evidence_root() else { return };
    let output_path = root.join("controller-native-source-consumer-result.json");
    let fixture_path = root.join("controller-native-source-consumer-fixture.json");
    let mut cases = vec![];
    let mut expected = vec![];
    for (name, initial) in consumer_cases() {
        let mut state = initial.clone();
        let result = state.consume().unwrap();
        cases.push(json!({"name":name,"initialState":initial}));
        expected.push(json!({"name":name,"state":state,"result":result}));
    }
    let fixture = json!({"cases":cases,"expected":expected,"outputPath":output_path});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let mut command =
        Command::new(std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into()));
    command
        .arg("-B")
        .arg(root.join("controller-native-source-consumer-oracle.py"))
        .arg(&fixture_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("launch hidden source consumer oracle");
    std::fs::write(
        root.join("controller-native-source-consumer-oracle.log"),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "source consumer oracle failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Json = serde_json::from_slice(&std::fs::read(output_path).unwrap()).unwrap();
    assert_eq!(
        actual["sourceSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(actual["counterIndexNumerator"], (-77_814_240i32) as u32);
    assert_eq!(
        actual["counterIndexByBit"],
        json!((0..32)
            .map(|b| counter_index(b).unwrap())
            .collect::<Vec<_>>())
    );
    let results = actual["cases"].as_array().unwrap();
    assert_eq!(results.len(), fixture["expected"].as_array().unwrap().len());
    for (actual, expected) in results.iter().zip(fixture["expected"].as_array().unwrap()) {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["result"]["state"], expected["state"],
            "{name}: complete native state"
        );
        assert_eq!(
            actual["result"]["returnWord"], expected["result"]["outputMask"],
            "{name}: native return"
        );
        assert_eq!(
            actual["result"]["outputWord"], expected["result"]["outputMask"],
            "{name}: output pointer"
        );
        assert_eq!(
            actual["result"]["unmodeledControllerBytesPreserved"], true,
            "{name}"
        );
        assert_eq!(
            actual["result"]["savedRegistersAndStackPreserved"], true,
            "{name}"
        );
    }
    compare_consumer_msc_to_source(&root, &fixture, &actual);
    for invalid in 0..5 {
        let mut state = ControllerState::default();
        match invalid {
            0 => {
                state.ring.pop();
            }
            1 => {
                state.delay_ring.pop();
            }
            2 => {
                state.counters.pop();
            }
            3 => {
                state.count = 1;
                state.head = 180;
            }
            _ => {
                state.delay_head = 60;
            }
        }
        let before = state.clone();
        assert!(state.consume().is_err());
        assert_eq!(state, before, "invalid storage fails before mutation");
    }
    assert!(counter_index(32).is_err());
}

fn consumer_words(s: &ControllerSymbols, state: &ControllerState) -> Vec<(String, u32)> {
    let mut words = seed_words(s, state.ring.clone(), state.count, state.head);
    words.extend([
        (s.previous_mask.clone(), state.previous_mask),
        (s.output_mask.clone(), state.output_mask),
        (s.delay_head.clone(), state.delay_head),
        (s.delay_offset.clone(), state.delay_offset),
        (s.direction_latch.clone(), state.direction_latch),
        (s.direction_age.clone(), state.direction_age),
    ]);
    words.extend(
        s.delay_ring
            .iter()
            .cloned()
            .zip(state.delay_ring.iter().copied()),
    );
    words.extend(
        s.rising_ages
            .iter()
            .cloned()
            .zip(state.counters.iter().map(|c| c.rising_age)),
    );
    words.extend(
        s.falling_ages
            .iter()
            .cloned()
            .zip(state.counters.iter().map(|c| c.falling_age)),
    );
    words
}

fn enqueue_cases() -> Vec<Json> {
    let base = || {
        let mut state = ControllerState::default();
        state.head = 179;
        state.count = 2;
        state.previous_mask = 0x12345678;
        state.ring = (0..180).map(|i| 0x44000000 | i).collect();
        state.delay_ring = (0..60).map(|i| 0xa5000000 | i).collect();
        state.direction_age = 777;
        state.direction_latch = 0x3c;
        state
    };
    let mut cases = vec![];
    let mut add = |name: String,
                   state: ControllerState,
                   owner: u32,
                   rows: Vec<UnitInputSnapshot>,
                   future: u32,
                   mask: u32| {
        cases.push(json!({"name":name,"initialState":state,"ownerUnitKey":owner,"snapshots":rows,"futureOffset":future,"mask":mask}));
    };
    for index in 0..19 {
        let mut rows = vec![UnitInputSnapshot::default(); 19];
        rows[index] = UnitInputSnapshot {
            unit_key: 37,
            state_byte: 0,
            secondary_flag_byte: 0,
        };
        add(
            format!("owner-row-{index}"),
            base(),
            37,
            rows,
            index as u32 * 7,
            0x8044,
        );
    }
    for flag in [0, 1, 255] {
        for mask in [0, 0x20, 0x40, 0x80, 0x100, 0x1c0, 0x80000000, u32::MAX] {
            let mut rows = vec![UnitInputSnapshot::default(); 19];
            rows[9] = UnitInputSnapshot {
                unit_key: 37,
                state_byte: 8,
                secondary_flag_byte: flag,
            };
            add(
                format!("state8-flag{flag}-mask{mask:08x}"),
                base(),
                37,
                rows,
                1,
                mask,
            );
        }
    }
    for state_byte in [0, 7, 9, 255] {
        let mut rows = vec![UnitInputSnapshot::default(); 19];
        rows[18] = UnitInputSnapshot {
            unit_key: 37,
            state_byte,
            secondary_flag_byte: 0,
        };
        add(
            format!("other-state-{state_byte}"),
            base(),
            37,
            rows,
            3,
            0x1c0,
        );
    }
    add(
        "no-owner".into(),
        base(),
        37,
        vec![UnitInputSnapshot::default(); 19],
        0,
        0x8044,
    );
    add(
        "sentinel-owner255-never-matches".into(),
        base(),
        255,
        vec![UnitInputSnapshot::default(); 19],
        0,
        0x8044,
    );
    for blocked in [false, true] {
        let mut rows = vec![UnitInputSnapshot::default(); 19];
        rows[1] = UnitInputSnapshot {
            unit_key: 37,
            state_byte: if blocked { 8 } else { 0 },
            secondary_flag_byte: 0,
        };
        rows[18] = UnitInputSnapshot {
            unit_key: 37,
            state_byte: if blocked { 0 } else { 8 },
            secondary_flag_byte: 0,
        };
        add(
            format!("duplicate-first-blocked-{blocked}"),
            base(),
            37,
            rows,
            0,
            0x8044,
        );
    }
    for (name, head, count, future, mask, owner) in [
        ("count-extends", 0, 0, 7, 0, 37),
        ("count-preserved", 179, 100, 1, 0x8044, 37),
        ("count-max-preserved", 1, u32::MAX, 3, 0x8048, 37),
        (
            "unsigned-count-cross-high-bit",
            179,
            0x7fffffff,
            0x80000000,
            0x20,
            37,
        ),
        (
            "unsigned-count-does-not-shrink",
            0,
            0x80000001,
            0x7fffffff,
            0x20,
            37,
        ),
        ("future-plus-one-wraps-zero", 0, 0, u32::MAX, 0x8044, 37),
        (
            "head-plus-future-wrap",
            u32::MAX,
            2,
            u32::MAX,
            0x80000000,
            37,
        ),
        ("raw-head180-is-valid-writer-input", 180, 0, 0, 0x8044, 37),
        ("high-bit-unsigned-remainder", 17, 0, 0x80000000, 0x8044, 37),
        ("word-owner-key-max", 0, 0, 0, 0x8044, u32::MAX),
    ] {
        let mut state = base();
        state.head = head;
        state.count = count;
        let mut rows = vec![UnitInputSnapshot::default(); 19];
        rows[0] = UnitInputSnapshot {
            unit_key: owner,
            state_byte: 0,
            secondary_flag_byte: 0,
        };
        add(name.into(), state, owner, rows, future, mask);
    }
    cases
}

fn private_oracle(
    root: &std::path::Path,
    script: &str,
    fixture_path: &std::path::Path,
    output_path: &std::path::Path,
    log: &str,
) -> Json {
    let mut command =
        Command::new(std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into()));
    command.arg("-B").arg(root.join(script)).arg(fixture_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("launch hidden original native oracle");
    std::fs::write(
        root.join(log),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{script} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&std::fs::read(output_path).unwrap()).unwrap()
}

#[test]
fn guarded_enqueue_matches_original_arm_and_explicit_fact_msc() {
    let Some(root) = evidence_root() else { return };
    let fixture_path = root.join("controller-native-source-enqueue-fixture.json");
    let output_path = root.join("controller-native-source-enqueue-result.json");
    let cases = enqueue_cases();
    let mut expected = vec![];
    for case in &cases {
        let mut state: ControllerState =
            serde_json::from_value(case["initialState"].clone()).unwrap();
        let snapshots: Vec<UnitInputSnapshot> =
            serde_json::from_value(case["snapshots"].clone()).unwrap();
        let effect = state
            .enqueue(
                case["ownerUnitKey"].as_u64().unwrap() as u32,
                &snapshots,
                case["futureOffset"].as_u64().unwrap() as u32,
                case["mask"].as_u64().unwrap() as u32,
            )
            .unwrap();
        expected.push(json!({"name":case["name"],"state":state,"effect":effect}));
    }
    let fixture = json!({"cases":cases,"expected":expected,"outputPath":output_path});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let source = private_oracle(
        &root,
        "controller-native-source-enqueue-oracle.py",
        &fixture_path,
        &output_path,
        "controller-native-source-enqueue-oracle.log",
    );
    assert_eq!(
        source["sourceSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(
        source["cases"].as_array().unwrap().len(),
        fixture["expected"].as_array().unwrap().len()
    );
    for (actual, expected) in source["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(fixture["expected"].as_array().unwrap())
    {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["result"]["state"], expected["state"],
            "{name}: source entire bank"
        );
        assert_eq!(
            actual["result"]["effect"], expected["effect"],
            "{name}: trace-derived effect, not native boolean"
        );
        assert_eq!(actual["result"]["returnWord"], 0, "{name}: native zero ABI");
        assert_eq!(
            actual["result"]["unmodeledControllerBytesPreserved"], true,
            "{name}"
        );
        assert_eq!(
            actual["result"]["readOnlyOwnerAndSnapshotStoragePreserved"], true,
            "{name}"
        );
        assert_eq!(
            actual["result"]["savedRegistersAndStackPreserved"], true,
            "{name}"
        );
    }
    compare_enqueue_msc_to_source(&root, &fixture, &source);
    for invalid in 0..4 {
        let mut state = ControllerState::default();
        let mut rows = vec![UnitInputSnapshot::default(); 19];
        match invalid {
            0 => {
                state.ring.pop();
            }
            1 => {
                state.delay_ring.pop();
            }
            2 => {
                state.counters.pop();
            }
            _ => {
                rows.pop();
            }
        }
        let before = state.clone();
        assert!(state.enqueue(37, &rows, 0, 0x8044).is_err());
        assert_eq!(state, before);
    }
}

fn compare_enqueue_msc_to_source(
    root: &std::path::Path,
    source_fixture: &Json,
    source_result: &Json,
) {
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&std::fs::read(root.join("service-bindings.json")).unwrap())
            .unwrap();
    assert!(contracts
        .iter()
        .flat_map(|c| &c.bindings)
        .all(|b| matches!(b.target, TargetMapping::Unresolved { .. })));
    let service = contracts
        .iter()
        .find(|c| c.vector_slots == 20)
        .unwrap()
        .service
        .clone();
    let mut cfg = config(service.clone());
    cfg.source_evidence.push("controller-native-source-enqueue-result.json:original guarded writer and native snapshot getter".into());
    let controller = build(&cfg).unwrap();
    let s = &controller.symbols;
    assert_eq!(controller.enqueue_argument_words, 61);
    let opts = ObOptions {
        target_image_sha256: cfg.target_image_sha256.clone(),
        target_execution_scope: cfg.target_execution_scope.clone(),
        namespace: "controller_runtime".into(),
        adaptations: vec![],
        shims: vec![controller.shim.clone()],
    };
    let artifact = force_msc_ob::compile(
        &program(service),
        &BindingRegistry::new(contracts).unwrap(),
        &opts,
    )
    .unwrap();
    assert!(artifact.source.syscalls.is_empty());
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let binary = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    let index = unit
        .functions
        .iter()
        .position(|f| f.name == s.enqueue)
        .unwrap();
    assert_eq!(unit.functions[index].args.len(), 61);
    let begin = binary.scripts[index].commands().next().unwrap();
    assert_eq!(begin.u32_at(0), Some(61));
    assert!(
        begin.u32_at(1).unwrap() + 62 < 1024,
        "actual61argument prologue fits this fixture; not a general callee headroom proof"
    );
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(i, (_, n))| (n.clone(), i))
        .collect();
    let functions: BTreeMap<_, _> = unit
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), binary.scripts[i].start))
        .collect();
    let mut seq = Sequence {
        banks: vec![vec![0; names.len()]; 2],
        names,
        functions,
        actions: vec![],
        expected: vec![],
    };
    for parent in 0..2 {
        let mut effect = consumer_words(s, &ControllerState::default());
        effect.extend([
            (s.source_owner.clone(), 0x1100 + parent as u32),
            (s.generation.clone(), 1),
            (s.active.clone(), 1),
        ]);
        effect.extend(s.contexts.iter().cloned().zip([11, 22, 33, 44]));
        seq.call(
            &format!("enqueue-bind-{parent}"),
            parent,
            0,
            &s.bind,
            vec![0x1100 + parent as u32, 11, 22, 33, 44],
            vec![],
            effect,
            1,
        );
    }
    for (index, (case, source)) in source_fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(source_result["cases"].as_array().unwrap())
        .enumerate()
    {
        let name = case["name"].as_str().unwrap();
        let initial: ControllerState =
            serde_json::from_value(case["initialState"].clone()).unwrap();
        let final_state: ControllerState =
            serde_json::from_value(source["result"]["state"].clone()).unwrap();
        let rows: Vec<UnitInputSnapshot> =
            serde_json::from_value(case["snapshots"].clone()).unwrap();
        let mut args = vec![
            1,
            case["futureOffset"].as_u64().unwrap() as u32,
            case["mask"].as_u64().unwrap() as u32,
            case["ownerUnitKey"].as_u64().unwrap() as u32,
        ];
        for row in rows {
            // Native facts are bytes. Contaminate unused upper bits to verify
            // that the explicit-word adapter keeps LDRB width semantics.
            args.extend([
                row.unit_key,
                u32::from(row.state_byte) | 0x100,
                u32::from(row.secondary_flag_byte) | 0x100,
            ]);
        }
        let mut effects = consumer_words(s, &final_state);
        effects.push((s.fault.clone(), 0));
        seq.call(
            &format!("enqueue-{name}"),
            index % 2,
            index % 4,
            &s.enqueue,
            args,
            consumer_words(s, &initial),
            effects,
            0,
        );
        seq.actions.last_mut().unwrap()["sourceEnqueueCase"] = json!(name);
    }
    let mut stale_args = vec![0, 0, 0x8044, 37];
    for _ in 0..19 {
        stale_args.extend([37, 0, 0]);
    }
    seq.call(
        "enqueue-stale-token-preserves-bank",
        0,
        3,
        &s.enqueue,
        stale_args,
        vec![],
        vec![(s.fault.clone(), 1)],
        u32::MAX,
    );
    let bytecode_path = root.join("controller-native-enqueue-generated.msc");
    let fixture_path = root.join("controller-native-enqueue-ob-fixture.json");
    let output_path = root.join("controller-native-enqueue-ob-result.json");
    std::fs::write(&bytecode_path, &artifact.bytecode).unwrap();
    std::fs::write(
        root.join("controller-native-enqueue-generated.c"),
        &artifact.source.c_source,
    )
    .unwrap();
    let fixture = json!({"bytecodePath":bytecode_path,"outputPath":output_path,"globalNames":seq.names,"controllerSymbols":s,"actions":seq.actions,"expected":seq.expected,"sourceEnqueueProof":root.join("controller-native-source-enqueue-result.json"),"boundary":"Explicit61word snapshot-facts operation, not sourceAI2/1's3wordargv alias. Source/OB native bytecode results compared; actualOB actor-fact extraction and inputpublication unresolved."});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let actual = private_oracle(
        root,
        "controller-native-ob-oracle.py",
        &fixture_path,
        &output_path,
        "controller-native-enqueue-ob-oracle.log",
    );
    assert_eq!(
        actual["enqueuePatternJoins"].as_array().unwrap().len(),
        source_result["cases"].as_array().unwrap().len()
    );
    let results = actual["actions"].as_array().unwrap();
    let expected = fixture["expected"].as_array().unwrap();
    assert_eq!(results.len(), expected.len());
    for (actual, expected) in results.iter().zip(expected) {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["outcome"],
            json!({"kind":"returned","value":expected["value"]}),
            "{name}: native return"
        );
        assert_eq!(
            actual["globals"], expected["globals"],
            "{name}: complete native banks"
        );
        assert_eq!(actual["nativeErrorFlags"], 0, "{name}: native error");
        assert_eq!(actual["finalStackTop"], 0, "{name}: stack restore");
        for key in [
            "otherParentBankPreserved",
            "scriptObjectsPreserved",
            "otherVmContextsPreserved",
        ] {
            assert_eq!(actual[key], true, "{name}: {key}");
        }
    }
}

fn compare_consumer_msc_to_source(
    root: &std::path::Path,
    source_fixture: &Json,
    source_result: &Json,
) {
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&std::fs::read(root.join("service-bindings.json")).unwrap())
            .unwrap();
    assert!(contracts
        .iter()
        .flat_map(|c| &c.bindings)
        .all(|b| matches!(b.target, TargetMapping::Unresolved { .. })));
    let service = contracts
        .iter()
        .find(|c| c.vector_slots == 20)
        .unwrap()
        .service
        .clone();
    let mut cfg = config(service.clone());
    cfg.source_evidence.push("controller-native-source-consumer-result.json:original complete native consumer and helper".into());
    let controller = build(&cfg).unwrap();
    let s = &controller.symbols;
    let options = ObOptions {
        target_image_sha256: cfg.target_image_sha256.clone(),
        target_execution_scope: cfg.target_execution_scope.clone(),
        namespace: "controller_runtime".into(),
        adaptations: vec![],
        shims: vec![controller.shim.clone()],
    };
    let artifact = force_msc_ob::compile(
        &program(service),
        &BindingRegistry::new(contracts).unwrap(),
        &options,
    )
    .unwrap();
    assert!(artifact.source.syscalls.is_empty());
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let parsed = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(i, (_, n))| (n.clone(), i))
        .collect();
    let functions: BTreeMap<_, _> = unit
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), parsed.scripts[i].start))
        .collect();
    let mut seq = Sequence {
        banks: vec![vec![0; names.len()]; 2],
        names,
        functions,
        actions: vec![],
        expected: vec![],
    };
    for parent in 0..2 {
        let mut effect = consumer_words(s, &ControllerState::default());
        effect.extend([
            (s.source_owner.clone(), 0x1100 + parent as u32),
            (s.generation.clone(), 1),
            (s.active.clone(), 1),
        ]);
        effect.extend(s.contexts.iter().cloned().zip([11, 22, 33, 44]));
        seq.call(
            &format!("consumer-bind-{parent}"),
            parent,
            0,
            &s.bind,
            vec![0x1100 + parent as u32, 11, 22, 33, 44],
            vec![],
            effect,
            1,
        );
    }
    for (index, (source_case, source_actual)) in source_fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(source_result["cases"].as_array().unwrap())
        .enumerate()
    {
        let name = source_case["name"].as_str().unwrap();
        let initial: ControllerState =
            serde_json::from_value(source_case["initialState"].clone()).unwrap();
        let final_state: ControllerState =
            serde_json::from_value(source_actual["result"]["state"].clone()).unwrap();
        let sequence = name
            .strip_prefix("sequence-tick-")
            .map(|s| s.parse::<usize>().unwrap());
        let parent = if sequence.is_some() { 0 } else { index % 2 };
        let context = sequence.unwrap_or(index) % 4;
        let setup = if sequence.is_some_and(|n| n > 0) {
            vec![]
        } else {
            consumer_words(s, &initial)
        };
        let mut effects = consumer_words(s, &final_state);
        effects.push((s.fault.clone(), 0));
        seq.call(
            &format!("consume-{name}"),
            parent,
            context,
            &s.consume,
            vec![1],
            setup,
            effects,
            final_state.output_mask,
        );
        seq.actions.last_mut().unwrap()["sourceConsumerCase"] = json!(name);
    }
    let mut initial = ControllerState::default();
    initial.ring.fill(0xffffffff);
    initial.count = 180;
    initial.head = 179;
    initial.previous_mask = 0x8044;
    initial.output_mask = 0x1234;
    initial.delay_ring = (0..60).map(|i| 0x80000000 | i).collect();
    initial.delay_head = 59;
    initial.delay_offset = 2;
    initial.direction_latch = 0x3c;
    initial.direction_age = 17;
    initial.counters.fill(CounterPair {
        rising_age: 77,
        falling_age: 99,
    });
    let mut effects = clear_words(s);
    effects.push((s.fault.clone(), 0));
    seq.call(
        "clear-preserves-entire-consumer-history",
        0,
        0,
        &s.service,
        vec![1, 0, 3],
        consumer_words(s, &initial),
        effects,
        0,
    );
    let mut effects = consumer_words(s, &ControllerState::default());
    effects.extend([
        (s.active.clone(), 0),
        (s.source_owner.clone(), 0),
        (s.fault.clone(), 0),
    ]);
    effects.extend(s.contexts.iter().cloned().map(|n| (n, 0)));
    seq.call(
        "invalidate-clears-full-consumer-state",
        0,
        1,
        &s.invalidate,
        vec![],
        vec![],
        effects,
        0,
    );
    seq.call(
        "inactive-consumer-rejected",
        0,
        2,
        &s.consume,
        vec![1],
        vec![],
        vec![(s.fault.clone(), 1)],
        u32::MAX,
    );
    for (name, head, delay_head, count) in [
        ("invalid-queue-head", 180, 0, 1),
        ("invalid-delay-head", 0, 60, 0),
        ("negative-queue-head", u32::MAX, 0, 1),
    ] {
        let setup = vec![
            (s.head.clone(), head),
            (s.delay_head.clone(), delay_head),
            (s.count.clone(), count),
        ];
        seq.call(
            name,
            1,
            3,
            &s.consume,
            vec![1],
            setup,
            vec![(s.fault.clone(), 7)],
            u32::MAX,
        );
    }
    let bytecode_path = root.join("controller-native-consumer-generated.msc");
    let fixture_path = root.join("controller-native-consumer-ob-fixture.json");
    let output_path = root.join("controller-native-consumer-ob-result.json");
    std::fs::write(&bytecode_path, &artifact.bytecode).unwrap();
    std::fs::write(
        root.join("controller-native-consumer-generated.c"),
        &artifact.source.c_source,
    )
    .unwrap();
    let fixture = json!({"bytecodePath":bytecode_path,"outputPath":output_path,"globalNames":seq.names,"controllerSymbols":s,"actions":seq.actions,"expected":seq.expected,"sourceConsumerProof":root.join("controller-native-source-consumer-result.json"),"boundary":"Complete original ARM consumer versus generated MSC executed by original OB interpreter; explicit banks/owner tokens, no input writer or native OB publication."});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let mut command =
        Command::new(std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into()));
    command
        .arg("-B")
        .arg(root.join("controller-native-ob-oracle.py"))
        .arg(&fixture_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("launch hidden source-to-target consumer oracle");
    std::fs::write(
        root.join("controller-native-consumer-ob-oracle.log"),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "target consumer oracle failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Json = serde_json::from_slice(&std::fs::read(output_path).unwrap()).unwrap();
    assert_eq!(
        actual["consumerPatternJoins"].as_array().unwrap().len(),
        source_result["cases"].as_array().unwrap().len()
    );
    let actions = actual["actions"].as_array().unwrap();
    let expected = fixture["expected"].as_array().unwrap();
    assert_eq!(actions.len(), expected.len());
    for (actual, expected) in actions.iter().zip(expected) {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["outcome"],
            json!({"kind":"returned","value":expected["value"]}),
            "{name}: native return"
        );
        assert_eq!(
            actual["globals"], expected["globals"],
            "{name}: complete native banks"
        );
        assert_eq!(actual["nativeErrorFlags"], 0, "{name}: native error");
        assert_eq!(actual["finalStackTop"], 0, "{name}: frame restore");
        for key in [
            "otherParentBankPreserved",
            "scriptObjectsPreserved",
            "otherVmContextsPreserved",
        ] {
            assert_eq!(actual[key], true, "{name}: {key}");
        }
    }
}

#[test]
fn controller_bank_persists_across_four_contexts_and_two_original_vm_scripts() {
    let Some(root) = evidence_root() else { return };
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&std::fs::read(root.join("service-bindings.json")).unwrap())
            .unwrap();
    let service = contracts
        .iter()
        .find(|c| c.vector_slots == 20)
        .unwrap()
        .service
        .clone();
    assert!(contracts
        .iter()
        .flat_map(|c| &c.bindings)
        .all(|b| matches!(b.target, TargetMapping::Unresolved { .. })));
    let cfg = config(service.clone());
    let controller = build(&cfg).unwrap();
    let s = &controller.symbols;
    let options = ObOptions {
        target_image_sha256: cfg.target_image_sha256.clone(),
        target_execution_scope: cfg.target_execution_scope.clone(),
        namespace: "controller_runtime".into(),
        adaptations: vec![],
        shims: vec![controller.shim.clone()],
    };
    let artifact = force_msc_ob::compile(
        &program(service),
        &BindingRegistry::new(contracts).unwrap(),
        &options,
    )
    .unwrap();
    assert!(artifact.source.syscalls.is_empty());
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let parsed = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(i, (_, n))| (n.clone(), i))
        .collect();
    let functions: BTreeMap<_, _> = unit
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), parsed.scripts[i].start))
        .collect();
    let mut seq = Sequence {
        banks: vec![vec![0; names.len()]; 2],
        names,
        functions,
        actions: vec![],
        expected: vec![],
    };
    for parent in 0..2 {
        let owner = 0x1100 + parent as u32;
        let contexts: Vec<_> = (0..4).map(|i| owner * 16 + i).collect();
        let mut effects = clear_words(s);
        effects.extend([
            (s.source_owner.clone(), owner),
            (s.generation.clone(), 1),
            (s.active.clone(), 1),
        ]);
        effects.extend(s.contexts.iter().cloned().zip(contexts.iter().copied()));
        seq.call(
            &format!("bind-parent-{parent}"),
            parent,
            0,
            &s.bind,
            [vec![owner], contexts].concat(),
            vec![],
            effects,
            1,
        );
    }
    seq.call(
        "seed-other-parent-sentinels",
        1,
        2,
        &s.context_key,
        vec![1, 2],
        seed_words(s, (0..180).map(|i| 0xdead0000 | i).collect(), 171, 79),
        vec![(s.fault.clone(), 0)],
        0x1101 * 16 + 2,
    );
    // Reuse the eight source clear-state patterns across all four context keys.
    // Separate native VM stacks do not establish source scheduler equivalence.
    let cases: Vec<(&str, Vec<u32>, u32, u32, Vec<usize>, u32)> = vec![
        (
            "nonzero-state",
            vec![0x11223344; 180],
            15,
            9,
            vec![0],
            0xa5a50100,
        ),
        ("empty-bank", vec![0; 180], 0, 0, vec![0], 0xa5a50100),
        (
            "wrapped-full-head179",
            (0..180).map(|i| 1 << (i % 32)).collect(),
            180,
            179,
            vec![0],
            0xa5a50100,
        ),
        (
            "distinct-mask-every-position",
            (0u32..180)
                .map(|i| 0x80000000 ^ i.wrapping_mul(0x01010101))
                .collect(),
            180,
            73,
            vec![0],
            0xa5a50100,
        ),
        (
            "unrelated-controller-sentinels",
            (1..=180).collect(),
            120,
            51,
            vec![0],
            0xa5a50100,
        ),
        (
            "two-contexts-one-controller",
            (0..180).map(|i| u32::MAX - i).collect(),
            180,
            179,
            vec![0, 1, 2, 3],
            0x80000900,
        ),
        (
            "second-controller-isolation",
            (0..180).map(|i| 0xf0f00000 | i).collect(),
            180,
            131,
            vec![1],
            0xa5a50100,
        ),
        (
            "context-flags-and-native-object-preserved",
            vec![0x80000001; 180],
            77,
            121,
            vec![1],
            u32::MAX,
        ),
    ];
    for (name, ring, count, head, contexts, flags) in cases {
        let parent = usize::from(name == "second-controller-isolation");
        for (i, context) in contexts.into_iter().enumerate() {
            let mut setup = if i == 0 {
                seed_words(s, ring.clone(), count, head)
            } else {
                vec![]
            };
            setup.push((cfg.context_flags_symbol.clone(), flags));
            let mut effects = clear_words(s);
            effects.push((s.fault.clone(), 0));
            seq.call(
                &format!("source-{name}-context-{context}"),
                parent,
                context,
                &s.service,
                vec![1, 0xf0000000 | context as u32, 3],
                setup,
                effects,
                0,
            );
        }
    }
    for parent in 0..2 {
        for context in 0..4 {
            seq.call(
                &format!("context-key-parent-{parent}-{context}"),
                parent,
                context,
                &s.context_key,
                vec![1, context as u32],
                vec![],
                vec![(s.fault.clone(), 0)],
                (0x1100 + parent as u32) * 16 + context as u32,
            );
        }
    }
    // Actual generated backend dispatch consumes this shim. Its source owner
    // field deliberately carries the minted bank token, not a Vita pointer.
    let mut setup = seed_words(s, vec![0x55aa55aa; 180], 180, 179);
    setup.extend([
        ("controller_runtime_object_2".into(), 1),
        ("controller_runtime_object_3".into(), 0xabc),
        (cfg.context_flags_symbol.clone(), 0),
        ("controller_runtime_available_2".into(), 1),
    ]);
    let mut effects = clear_words(s);
    effects.extend([
        ("controller_runtime_callback".into(), 1),
        ("controller_runtime_steps".into(), 2),
        ("controller_runtime_result".into(), 0),
    ]);
    seq.call(
        "backend-dispatch-clear",
        0,
        2,
        &artifact.source.execute_symbol,
        vec![1, 100],
        setup,
        effects,
        1,
    );
    let mut effects = clear_words(s);
    effects.extend([
        (s.source_owner.clone(), 0x2200),
        (s.generation.clone(), 2),
        (s.active.clone(), 1),
        (s.fault.clone(), 0),
    ]);
    effects.extend(
        s.contexts
            .iter()
            .cloned()
            .zip([0x2210, 0x2211, 0x2212, 0x2213]),
    );
    seq.call(
        "rebind-new-generation",
        0,
        1,
        &s.rebind,
        vec![0x2200, 0x2210, 0x2211, 0x2212, 0x2213],
        vec![],
        effects,
        2,
    );
    let setup = seed_words(s, vec![0xdeadbeef; 180], 171, 79);
    seq.call(
        "stale-token-rejects-before-ring-write",
        0,
        0,
        &s.service,
        vec![1, 0, 3],
        setup,
        vec![
            (s.fault.clone(), 1),
            (cfg.context_flags_symbol.clone(), 0x100),
        ],
        u32::MAX,
    );
    seq.call(
        "new-token-clears",
        0,
        2,
        &s.service,
        vec![2, 0, 3],
        vec![],
        [clear_words(s), vec![(s.fault.clone(), 0)]].concat(),
        0,
    );
    let mut effects = clear_words(s);
    effects.extend([
        (s.source_owner.clone(), 0),
        (s.active.clone(), 0),
        (s.fault.clone(), 0),
    ]);
    effects.extend(s.contexts.iter().cloned().map(|n| (n, 0)));
    seq.call(
        "invalidate-preserves-generation",
        0,
        0,
        &s.invalidate,
        vec![],
        vec![],
        effects,
        0,
    );
    seq.call(
        "invalidated-token-rejected",
        0,
        1,
        &s.clear,
        vec![2],
        vec![],
        vec![(s.fault.clone(), 1)],
        u32::MAX,
    );
    let mut effects = clear_words(s);
    effects.extend([
        (s.source_owner.clone(), 0x3300),
        (s.generation.clone(), 3),
        (s.active.clone(), 1),
        (s.fault.clone(), 0),
    ]);
    effects.extend(
        s.contexts
            .iter()
            .cloned()
            .zip([0x3310, 0x3311, 0x3312, 0x3313]),
    );
    seq.call(
        "rebind-after-invalidation-mints-fresh-token",
        0,
        2,
        &s.bind,
        vec![0x3300, 0x3310, 0x3311, 0x3312, 0x3313],
        vec![],
        effects,
        3,
    );
    seq.call(
        "zero-owner-rejected",
        0,
        0,
        &s.bind,
        vec![0, 1, 2, 3, 4],
        vec![],
        vec![(s.fault.clone(), 2)],
        0,
    );
    seq.call(
        "generation-exhaustion-no-wrap",
        0,
        1,
        &s.bind,
        vec![0x4400, 1, 2, 3, 4],
        vec![(s.generation.clone(), u32::MAX)],
        vec![(s.active.clone(), 0), (s.fault.clone(), 3)],
        0,
    );
    seq.call(
        "bad-selector-blocks-source-continuation",
        1,
        2,
        &s.service,
        vec![1, 0, 999],
        vec![(cfg.context_flags_symbol.clone(), 0)],
        vec![
            (s.fault.clone(), 6),
            (cfg.context_flags_symbol.clone(), 0x100),
        ],
        u32::MAX,
    );
    let bytecode_path = root.join("controller-native-generated.msc");
    let fixture_path = root.join("controller-native-ob-fixture.json");
    let output_path = root.join("controller-native-ob-result.json");
    std::fs::write(&bytecode_path, &artifact.bytecode).unwrap();
    std::fs::write(
        root.join("controller-native-generated.c"),
        &artifact.source.c_source,
    )
    .unwrap();
    let fixture = json!({"bytecodePath":bytecode_path,"outputPath":output_path,"globalNames":seq.names,"controllerSymbols":s,"actions":seq.actions,"expected":seq.expected,"boundary":"One persistent native interpreter machine with explicit synthetic allocations; all source mappings remain unresolved without native bootstrap/consumer integration."});
    std::fs::write(&fixture_path, serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
    let mut command =
        Command::new(std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into()));
    command
        .arg("-B")
        .arg(root.join("controller-native-ob-oracle.py"))
        .arg(&fixture_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("launch hidden original controller VM oracle");
    std::fs::write(
        root.join("controller-native-ob-oracle.log"),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "native controller oracle failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Json = serde_json::from_slice(&std::fs::read(output_path).unwrap()).unwrap();
    assert_eq!(actual["sourceSha256"], cfg.target_image_sha256);
    assert_eq!(actual["persistentMachineCount"], 1);
    assert_eq!(actual["scriptObjectCount"], 2);
    assert_eq!(actual["contextsPerScript"], 4);
    assert_eq!(actual["globalsReloadedBetweenInvocations"], false);
    assert_eq!(actual["sourcePatternJoins"].as_array().unwrap().len(), 8);
    let actual_actions = actual["actions"].as_array().unwrap();
    let expected = fixture["expected"].as_array().unwrap();
    assert_eq!(actual_actions.len(), expected.len());
    for (actual, expected) in actual_actions.iter().zip(expected) {
        let name = expected["name"].as_str().unwrap();
        assert_eq!(actual["name"], name);
        assert_eq!(
            actual["outcome"],
            json!({"kind":"returned","value":expected["value"]}),
            "{name}: return"
        );
        assert_eq!(
            actual["globals"], expected["globals"],
            "{name}: complete persistent banks"
        );
        assert_eq!(actual["nativeErrorFlags"], 0, "{name}: native error");
        assert_eq!(actual["finalStackTop"], 0, "{name}: stack restore");
        for key in [
            "otherParentBankPreserved",
            "scriptObjectsPreserved",
            "otherVmContextsPreserved",
        ] {
            assert_eq!(actual[key], true, "{name}: {key}");
        }
    }
}
