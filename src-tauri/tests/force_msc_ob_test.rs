//! Compiler/backend contract tests. Synthetic mappings below are not native ABI proof.
use app_lib::format::force_msc::*;
use app_lib::format::force_msc_bindings::*;
use app_lib::format::force_msc_ob::*;
use app_lib::msc_toolchain;
use std::path::PathBuf;

fn identity() -> ServiceIdentity {
    ServiceIdentity {
        module_image_sha256: "a".repeat(64),
        interface_id: "synthetic.compiler.fixture".into(),
        vector_source_address: None,
    }
}
fn options() -> ObOptions {
    ObOptions {
        target_image_sha256: "c".repeat(64),
        target_execution_scope: scope(),
        namespace: "force_fixture".into(),
        adaptations: vec![],
        shims: vec![],
    }
}
fn scope() -> TargetExecutionScope {
    TargetExecutionScope {
        script_class: "synthetic-script-class".into(),
        linework_owner: "synthetic-linework-owner".into(),
    }
}
fn program(body: Vec<Instruction>) -> Program {
    Program {
        service: identity(),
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
            local_words: 2,
            instructions: Some(body),
        }],
    }
}
struct RecordingHost {
    calls: Vec<HostRequest>,
}
impl Host for RecordingHost {
    fn is_available(&self, identity: &ServiceIdentity, _: u16) -> bool {
        identity == &self::identity()
    }
    fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String> {
        self.calls.push(request.clone());
        Ok(HostReply {
            value: 0,
            context_flags: None,
        })
    }
}

#[test]
fn all_integer_operations_and_handoff_compile_with_actual_unit_toolchain() {
    // Exact integer expectations exercise signed/unsigned boundaries and wrapping.
    let cases = [
        (BinaryOperation::Add, u32::MAX, 2, 1),
        (BinaryOperation::Subtract, 0, 1, u32::MAX),
        (BinaryOperation::Multiply, 0x80000000, 2, 0),
        (
            BinaryOperation::SignedDivide,
            (-199i32) as u32,
            100,
            u32::MAX,
        ),
        (BinaryOperation::BitAnd, 0xf0, 0xaa, 0xa0),
        (BinaryOperation::BitOr, 0xf0, 0x0f, 0xff),
        (BinaryOperation::BitXor, 0xaa, 0xff, 0x55),
        (BinaryOperation::Equal, 7, 7, 1),
        (BinaryOperation::NotEqual, 7, 8, 1),
        (BinaryOperation::UnsignedLessThan, u32::MAX, 0, 0),
        (BinaryOperation::UnsignedLessOrEqual, 0, u32::MAX, 1),
        (BinaryOperation::SignedLessThan, u32::MAX, 0, 1),
        (
            BinaryOperation::SignedLessOrEqual,
            0x80000000,
            0x7fffffff,
            1,
        ),
    ];
    let mut body: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(i, (operation, left, right, _))| Instruction::Binary {
            destination: Destination::Object(4 + i),
            operation: *operation,
            left: Value::Immediate(*left),
            right: Value::Immediate(*right),
        })
        .collect();
    let branch = body.len();
    body.push(Instruction::Branch {
        condition: Value::Object(4),
        if_zero: branch + 1,
        if_nonzero: branch + 2,
    });
    body.push(Instruction::Signal { code: 99 });
    body.push(Instruction::Handoff {
        callback_index: 2,
        arguments: Some(vec![Value::Object(4), Value::Argument(7)]),
        clear_arguments_on_return: true,
    });
    let mut source = program(body);
    source.source_callback_count = 2;
    source.callbacks.push(Callback {
        index: 2,
        source_code_address: None,
        local_words: 0,
        instructions: Some(vec![Instruction::Return {
            value: Value::Argument(0),
        }]),
    });
    let executable = ExecutableProgram::new(source).unwrap();
    let mut state = MachineState::new(&executable.program().layout).unwrap();
    state.arguments[7] = 77;
    let mut host = RecordingHost { calls: vec![] };
    assert!(matches!(
        executable.execute(1, &mut state, &mut host, 100).unwrap(),
        Outcome::Returned { value: 1, .. }
    ));
    for (i, case) in cases.iter().enumerate() {
        assert_eq!(state.object[4 + i], case.3);
    }
    assert_eq!(state.arguments, vec![0; 8]);
    assert_eq!(state.current_callback, Some(2));
    let artifact = compile(
        &executable,
        &BindingRegistry::new(vec![]).unwrap(),
        &options(),
    )
    .unwrap();
    let parsed = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    assert_eq!(parsed.scripts.len(), 3); // empty entry, explicit reset, callable executor
    assert_eq!(
        u32::from_le_bytes(artifact.bytecode[0x1c..0x20].try_into().unwrap()),
        48
    );
    let decoded = msc_toolchain::decompile_in_process(&artifact.bytecode).unwrap();
    assert!(!decoded.c_source.is_empty());
    let rebuilt = msc_toolchain::compile_c(&decoded.c_source, false).unwrap();
    assert_eq!(
        msc_toolchain::binary::parse_msc(&rebuilt)
            .unwrap()
            .scripts
            .len(),
        3
    );
    // This proves real bytecode generation/decoding, not execution by the game VM.
}

fn contract(target: TargetMapping) -> ServiceContract {
    ServiceContract {
        service: identity(),
        engine_image_sha256: "b".repeat(64),
        vector_slots: 4,
        bindings: vec![ServiceBinding {
            vector_index: 1,
            selector_prefix: vec![9],
            min_argument_words: 3,
            max_argument_words: 3,
            semantic: "synthetic.valueAndClock".into(),
            native_entry: None,
            source_evidence: vec!["synthetic source fixture; not native evidence".into()],
            target,
        }],
    }
}
fn host_program() -> ExecutableProgram {
    ExecutableProgram::new(program(vec![
        Instruction::HostCall {
            vector_index: 1,
            arguments: vec![
                Value::Immediate(9),
                Value::Object(0),
                Value::Immediate(1000),
            ],
            destination: Some(Destination::Local(0)),
            source_address: None,
        },
        Instruction::Return {
            value: Value::Local(0),
        },
    ]))
    .unwrap()
}
fn direct_registry() -> BindingRegistry {
    BindingRegistry::new(vec![contract(TargetMapping::Msc {
        image_sha256: "c".repeat(64),
        execution_scope: Some(scope()),
        syscall: 0x75,
        arguments: vec![
            ArgumentProjection::SourceArgument(1),
            ArgumentProjection::SourceArgument(2),
        ],
        evidence_level: MappingEvidence::NativeAbi,
        evidence: vec!["synthetic compiler positive only; no real engine mapping".into()],
    })])
    .unwrap()
}

fn shared_source_fixture() -> (ExecutableProgram, BindingRegistry, ObOptions) {
    let executable = ExecutableProgram::new(program(vec![
        Instruction::HostCall {
            vector_index: 1,
            arguments: vec![Value::Immediate(3)],
            destination: None,
            source_address: None,
        },
        Instruction::HostCall {
            vector_index: 1,
            arguments: vec![Value::Immediate(8), Value::Immediate(60)],
            destination: Some(Destination::Local(0)),
            source_address: None,
        },
        Instruction::Return {
            value: Value::Local(0),
        },
    ]))
    .unwrap();
    let mut c = contract(TargetMapping::Unresolved {
        reason: "shared-source fixture; not a service approval".into(),
    });
    let template = c.bindings[0].clone();
    c.bindings = [(3, 1), (8, 2)]
        .into_iter()
        .map(|(selector, arity)| {
            let mut binding = template.clone();
            binding.selector_prefix = vec![selector];
            binding.min_argument_words = arity;
            binding.max_argument_words = arity;
            binding
        })
        .collect();
    let source = "int shared_counter; int unused_reset_count;\nvoid shared_reset() { shared_counter = 0; }\nvoid unrelated_reset() { unused_reset_count = unused_reset_count + 1; }\nint shared_clear(int owner, int context, int selector) { shared_counter = 0; return 0; }\nint shared_delay(int owner, int context, int selector, int value) { shared_counter = value; return 0; }\n";
    let clear = MscShim {
        service: identity(),
        vector_index: 1,
        selector_prefix: vec![3],
        argument_words: 1,
        target_image_sha256: "c".repeat(64),
        target_execution_scope: scope(),
        evidence_level: MappingEvidence::NativeAbi,
        source_evidence: vec!["synthetic composition only".into()],
        target_evidence: vec!["synthetic compiler scope only".into()],
        state_ownership: "one synthetic parent bank".into(),
        model_resource_clock_contract: "counter fixture; no native input".into(),
        function_symbol: "shared_clear".into(),
        reset_symbol: "shared_reset".into(),
        msc_source: source.into(),
    };
    let mut delay = clear.clone();
    delay.selector_prefix = vec![8];
    delay.argument_words = 2;
    delay.function_symbol = "shared_delay".into();
    let mut unrelated = clear.clone();
    unrelated.service.interface_id = "another.source.interface".into();
    unrelated.reset_symbol = "unrelated_reset".into();
    let mut o = options();
    o.shims = vec![clear, delay, unrelated];
    (executable, BindingRegistry::new(vec![c]).unwrap(), o)
}

#[test]
fn exact_shared_source_emits_one_bank_and_only_used_declaration_resets() {
    let (program, registry, options) = shared_source_fixture();
    let artifact = compile(&program, &registry, &options).unwrap();
    assert!(artifact.source.syscalls.is_empty());
    let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    assert_eq!(
        unit.globals
            .iter()
            .filter(|(_, name)| name == "shared_counter")
            .count(),
        1
    );
    for name in [
        "shared_clear",
        "shared_delay",
        "shared_reset",
        "unrelated_reset",
    ] {
        assert_eq!(unit.functions.iter().filter(|f| f.name == name).count(), 1);
    }
    // Both used declarations share one reset. The unrelated interface has an
    // identical entry name/source but must not acquire reset ownership by name.
    assert_eq!(
        artifact.source.c_source.matches("shared_reset();").count(),
        1
    );
    assert_eq!(
        artifact
            .source
            .c_source
            .matches("unrelated_reset();")
            .count(),
        0
    );
    assert_eq!(
        msc_toolchain::binary::parse_msc(&artifact.bytecode)
            .unwrap()
            .scripts
            .len(),
        unit.functions.len()
    );
}

#[test]
fn shared_source_never_bypasses_metadata_arity_or_collision_validation() {
    let (program, registry, options) = shared_source_fixture();
    for control in 0..8 {
        let mut bad = options.clone();
        match control {
            0 => bad.shims[1]
                .msc_source
                .push_str("// different source, same symbol inventory\n"),
            1 => bad.shims[1].argument_words = 3,
            2 => bad.shims[1].target_execution_scope.linework_owner = "wrong parent scope".into(),
            3 => bad.shims[1].evidence_level = MappingEvidence::SourceOnly,
            4 => bad.shims[1].source_evidence.clear(),
            5 => bad.shims[1].function_symbol = "missing_entry".into(),
            6 => {
                bad.shims[1] = bad.shims[0].clone();
            }
            _ => {
                for shim in &mut bad.shims {
                    shim.msc_source.push_str("int shared_counter;\n");
                }
            }
        }
        assert!(
            emit_source(&program, &registry, &bad).is_err(),
            "control{control}"
        );
    }
}

#[test]
fn explicit_resource_and_clock_policies_compile_and_missing_policies_fail() {
    let executable = host_program();
    let registry = direct_registry();
    assert!(emit_source(&executable, &registry, &options())
        .unwrap_err()
        .contains("explicit adaptation"));
    let mut options = options();
    options.adaptations.push(BindingAdaptations {
        vector_index: 1,
        selector_prefix: vec![9],
        values: vec![
            ProjectionAdaptation {
                projection: ProjectionValue::SourceArgument(1),
                source_units: "synthetic source key".into(),
                target_units: "synthetic target key".into(),
                evidence: vec!["test-only resource join".into()],
                adaptation: AdaptationKind::WordMap {
                    entries: vec![
                        WordRemap {
                            source: 7,
                            target: 11,
                        },
                        WordRemap {
                            source: 11,
                            target: 12,
                        },
                    ],
                },
            },
            ProjectionAdaptation {
                projection: ProjectionValue::SourceArgument(2),
                source_units: "synthetic hundredths".into(),
                target_units: "synthetic ticks minus one".into(),
                evidence: vec!["test-only unit conversion".into()],
                adaptation: AdaptationKind::SignedRatio {
                    numerator: 1,
                    denominator: 100,
                    bias: -1,
                },
            },
        ],
    });
    let artifact = compile(&executable, &registry, &options).unwrap();
    assert_eq!(artifact.source.syscalls, [0x75]);
    let parsed = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    assert!(parsed
        .scripts
        .iter()
        .flat_map(|s| s.commands())
        .any(|c| c.u32_at(1) == Some(0x75)));
    assert!(!msc_toolchain::decompile_in_process(&artifact.bytecode)
        .unwrap()
        .c_source
        .is_empty());
    options.target_image_sha256 = "d".repeat(64);
    assert!(emit_source(&executable, &registry, &options)
        .unwrap_err()
        .contains("matched image"));
}

#[test]
fn unresolved_source_service_can_only_use_an_explicit_reviewed_stateful_shim() {
    let executable = host_program();
    let registry = BindingRegistry::new(vec![contract(TargetMapping::Unresolved {
        reason: "No direct alias: source truncation and target rounding differ".into(),
    })])
    .unwrap();
    assert!(emit_source(&executable, &registry, &options())
        .unwrap_err()
        .contains("No direct alias"));
    let mut options = options();
    options.shims.push(MscShim { service:identity(),vector_index:1,selector_prefix:vec![9],argument_words:3,target_image_sha256:"c".repeat(64),target_execution_scope:scope(),evidence_level:MappingEvidence::NativeAbi,source_evidence:vec!["synthetic fixture only".into()],target_evidence:vec!["synthetic fixture only; not an OB clock mapping".into()],state_ownership:"shim counter resets only through explicit module reset".into(),model_resource_clock_contract:"synthetic numeric accumulator; no game resources or clock".into(),function_symbol:"fixture_shim".into(),reset_symbol:"fixture_shim_reset".into(),msc_source:"int fixture_counter;\nvoid fixture_shim_reset() { fixture_counter = 0; }\nint fixture_shim(int owner, int context, int selector, int value, int time) { fixture_counter = fixture_counter + value; return fixture_counter; }".into() });
    let mut unused = options.shims[0].clone();
    unused.selector_prefix = vec![10];
    unused.function_symbol = "unused_shim".into();
    unused.reset_symbol = "unused_shim_reset".into();
    unused.msc_source = unused.msc_source.replace("fixture_", "unused_");
    options.shims.push(unused);
    let artifact = compile(&executable, &registry, &options).unwrap();
    assert!(artifact.source.syscalls.is_empty());
    assert!(
        !artifact.source.c_source.contains("unused_shim"),
        "unmatched selector adapter must own no generated reset or definitions"
    );
    assert_eq!(
        msc_toolchain::binary::parse_msc(&artifact.bytecode)
            .unwrap()
            .scripts
            .len(),
        5
    );
    options.shims[0].target_execution_scope.linework_owner = "different-owner".into();
    assert!(emit_source(&executable, &registry, &options)
        .unwrap_err()
        .contains("execution scope"));
    options.shims[0].target_execution_scope = scope();
    options.shims[0].evidence_level = MappingEvidence::SourceOnly;
    assert!(emit_source(&executable, &registry, &options)
        .unwrap_err()
        .contains("native evidence"));
}

#[test]
fn actual_source_profile_refuses_unresolved_ob_bindings() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if !root.join("msc-motion-profile.json").is_file()
        || !root.join("service-bindings.json").is_file()
    {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required external Force profiles missing"
        );
        return;
    }
    let executable =
        ExecutableProgram::from_json(&std::fs::read(root.join("msc-motion-profile.json")).unwrap())
            .unwrap();
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&std::fs::read(root.join("service-bindings.json")).unwrap())
            .unwrap();
    let registry = BindingRegistry::new(contracts).unwrap();
    let error = emit_source(&executable, &registry, &options()).unwrap_err();
    assert!(
        error.contains("slot 4"),
        "expected exact unresolved source model service, got {error}"
    );
    assert!(
        !error.contains("no image-scoped"),
        "source identity join must succeed before target rejection"
    );
}

#[test]
fn backend_rejects_same_image_wrong_class_owner_and_legacy_unscoped_mapping() {
    let executable = host_program();
    let registry = direct_registry();
    let mut opts = options();
    opts.target_execution_scope.script_class = "other-script-class".into();
    assert!(emit_source(&executable, &registry, &opts)
        .unwrap_err()
        .contains("execution scope"));
    opts = options();
    opts.target_execution_scope.linework_owner = "other-linework-owner".into();
    assert!(emit_source(&executable, &registry, &opts)
        .unwrap_err()
        .contains("execution scope"));
    let mut contracts = registry.contracts().to_vec();
    if let TargetMapping::Msc {
        execution_scope, ..
    } = &mut contracts[0].bindings[0].target
    {
        *execution_scope = None;
    }
    let legacy = BindingRegistry::new(contracts).unwrap();
    assert!(emit_source(&executable, &legacy, &options())
        .unwrap_err()
        .contains("execution scope"));
}

#[test]
fn native_begin_minimum_entry_bound_matches_compiled_frame() {
    for (arguments, last_local_count) in [(8, 940), (25, 923)] {
        let mut source = program(vec![Instruction::Return {
            value: Value::Immediate(0),
        }]);
        source.layout.argument_words = arguments;
        source.layout.return_byte_offset = 8 + arguments as u32 * 4;
        source.layout.error_vector_byte_offset = source.layout.return_byte_offset + 4;
        source.layout.flags_byte_offset = source.layout.return_byte_offset + 8;
        source.layout.jump_buffer_byte_offset = source.layout.return_byte_offset + 16;
        source.callbacks[0].local_words = last_local_count;
        let registry = BindingRegistry::new(vec![]).unwrap();
        let executable = ExecutableProgram::new(source.clone()).unwrap();
        let artifact = compile(&executable, &registry, &options()).unwrap();
        assert_eq!(artifact.source.execute_frame_words, 1020);
        assert_eq!(artifact.source.prologue_max_entry_stack_words, 3);
        let unit = msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
        let index = unit
            .functions
            .iter()
            .position(|f| f.name == artifact.source.execute_symbol)
            .unwrap();
        let file = msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
        assert_eq!(
            file.scripts[index].commands().next().unwrap().u32_at(1),
            Some(1020)
        );
        source.callbacks[0].local_words += 1;
        assert!(emit_source(
            &ExecutableProgram::new(source).unwrap(),
            &registry,
            &options()
        )
        .unwrap_err()
        .contains("native BEGIN"));
    }
}
