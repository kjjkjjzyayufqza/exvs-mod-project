//! Actual native-byte lifting evidence for EXVS Mod Project; source bytes stay local.
use app_lib::format::force_arm_decode::{decode_instruction, read_member_registry, MemberTable};
use app_lib::format::force_msc::{
    ContinuationPolicy, ExecutableProgram, ExecutionLayout, Host, HostReply, HostRequest,
    MachineState, Outcome, ServiceIdentity,
};
use app_lib::format::force_native_lift::*;
use app_lib::format::force_native_reloc::{
    load_relocated_elf, ImportBinding, RelocatedImage, SegmentPlacement,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(option_env!("CARGO_MANIFEST_DIR").unwrap_or("src-tauri"))
                .join("../local-note/force-nz999-port/evidence")
        })
}
fn read(name: &str) -> Value {
    serde_json::from_slice(&fs::read(root().join(name)).unwrap()).unwrap()
}
fn fixtures_ready(original_ob: bool) -> bool {
    let directory = root();
    let required = [
        "arm-all-driver-fixture.json",
        "reloc-fixture.json",
        "native-ai-backend-nonzero-oracle.json",
        "service-bindings.json",
    ];
    let mut present = required.iter().all(|name| directory.join(name).is_file());
    if present {
        let relocations = read("reloc-fixture.json");
        present = relocations["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| {
                case["label"]
                    .as_str()
                    .is_some_and(|label| label.starts_with("ai-"))
            })
            .all(|case| PathBuf::from(case["elf"].as_str().unwrap()).is_file());
    }
    if original_ob {
        present &= directory.join("msc-vm-x64-oracle.py").is_file()
            && directory.join("native-ai-lift-ob-oracle.py").is_file()
            && directory.join("native-ai-lift-budget-probe.json").is_file()
            && PathBuf::from("E:/OBHK0.3_v27/vsac27_Release.exe").is_file();
    }
    if !present {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required private native lifting fixture/original image missing"
        );
        eprintln!("External native lifting gate skipped: private input/oracle unavailable");
    }
    present
}
fn deferred_ready(original_ob: bool) -> bool {
    if !fixtures_ready(false) { return false; }
    let present = root().join("native-lift-extension-native-oracle.json").is_file()
        && (!original_ob || (root().join("msc-vm-x64-oracle.py").is_file()
            && PathBuf::from("E:/OBHK0.3_v27/vsac27_Release.exe").is_file()));
    assert!(present || std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(), "required private deferred native/OB proof missing");
    if !present { eprintln!("External deferred-native gate skipped: private input/oracle unavailable"); }
    present
}
fn n(value: &Value) -> u32 {
    value.as_u64().unwrap() as u32
}
fn sha(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}
fn import(value: &Value) -> NativeImportIdentity {
    NativeImportIdentity {
        library_nid: n(&value["libraryNid"]),
        library_version: n(&value["libraryVersion"]) as u16,
        symbol_nid: n(&value["symbolNid"]),
    }
}
fn fixture() -> (
    Vec<u8>,
    Value,
    Value,
    RelocatedImage,
    MemberTable,
    NativeLiftLayout,
) {
    let all = read("arm-all-driver-fixture.json");
    let group = all["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "ai")
        .unwrap()
        .clone();
    let reloc = read("reloc-fixture.json");
    let relocation = reloc["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == group["relocationCase"])
        .unwrap()
        .clone();
    let elf = fs::read(relocation["elf"].as_str().unwrap()).unwrap();
    assert_eq!(sha(&elf), relocation["elfSha256"]);
    let image = relink(&elf, &relocation);
    let table: MemberTable = serde_json::from_value(group["table"].clone()).unwrap();
    let registry = read_member_registry(&image, table).unwrap();
    let oracle = read("native-ai-backend-nonzero-oracle.json");
    assert_eq!(oracle["schema"], "force-native-ai-backend-nonzero-v1");
    assert_eq!(oracle["status"], "PASS");
    assert_eq!(oracle["sourceImageSha256"], image.image_sha256);
    assert_eq!(oracle["actualNativeCases"], 10);
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 10);
    let index = n(&oracle["sourceCallbackIndex"]);
    let source = registry
        .callbacks
        .iter()
        .find(|source| source.index == index)
        .unwrap();
    let address = source.entry_address & !1;
    let end = registry
        .callbacks
        .iter()
        .map(|source| source.entry_address & !1)
        .filter(|entry| *entry > address)
        .min()
        .unwrap();
    let arguments = n(&group["arguments"]["count"]) as usize;
    let return_offset = 8 + arguments as u32 * 4;
    let mut layout = NativeLiftLayout {
        source: ServiceIdentity {
            module_image_sha256: image.image_sha256.clone(), interface_id: "force.ai.wrapper.v1".into(),
            vector_source_address: None,
        },
        semantic: ExecutionLayout {
            object_words: 12, argument_words: arguments, return_byte_offset: return_offset,
            error_vector_byte_offset: return_offset + 4, flags_byte_offset: return_offset + 8,
            jump_buffer_byte_offset: return_offset + 12, owner_object_word: 2, call_context_object_word: 3,
        },
        wrapper: ContinuationPolicy {
            entry_block_mask: 0x100, post_call_block_mask: 0x100, post_call_or_mask: 0x200,
            missing_vector_or_mask: 0x900, host_signal_code: 11, clear_arguments_after_return_mask: 1,
        },
        expected_this_adjustment: source.this_adjustment,
        argument_registers: (1..=3).map(|register| NativeArgumentRegister {
            register, argument: register as usize - 1,
        }).collect(),
        stack_arguments: vec![], context_pointer_offset: 4, owner_offset: 8,
        call_context_offset: 12, vector_pointer_offset: 16, vector_slots: 20,
        available_services: vec![2], immutable_words: vec![], signal_imports: vec![],
        code: vec![NativeCodeRange {
            address, bytes: end - address, sha256: sha(image.read(address, (end - address) as usize).unwrap()),
        }],
        stack_bytes: 128, instruction_limit: 512, work_limit: 8192,
        host_effects: NativeHostEffects::ReplyFlagsAndDisjointExternalState,
        host_effect_evidence: vec!["note70 controlled provider: only reply/flags; disjoint opaque provider state; preserved AAPCS saved/SP".into()],
        source_abi_evidence: vec!["note70 original context builder/driver and member table; invocation-scoped symbolic this/object projections".into()],
        context_continuation: None,
    };
    for binding in relocation["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|binding| binding["kind"] == "variable")
    {
        layout.immutable_words.push(ImmutableImportedWord {
            import: import(binding), bytes: [0; 4], sha256: sha(&[0; 4]),
            evidence: vec!["controlled native fixture imported-word bank: sealed during invocation; no host/native object/stack alias".into()],
        });
    }
    for provider in group["importProviders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|provider| provider["operation"] == "longjmp")
    {
        layout.signal_imports.push(import(provider));
    }
    (elf, relocation, group, image, table, layout)
}
fn relink(elf: &[u8], relocation: &Value) -> RelocatedImage {
    let placements: Vec<SegmentPlacement> =
        serde_json::from_value(relocation["placements"].clone()).unwrap();
    let bindings: Vec<ImportBinding> =
        serde_json::from_value(relocation["bindings"].clone()).unwrap();
    load_relocated_elf(elf, &placements, &bindings).unwrap()
}
fn continuation_layout(image: &RelocatedImage, table: MemberTable, index: u32, mut layout: NativeLiftLayout) -> NativeLiftLayout {
    let registry = read_member_registry(image, table).unwrap();
    let source = registry.callbacks.iter().find(|row| row.index == index).unwrap();
    let address = source.entry_address & !1;
    let end = registry.callbacks.iter().map(|row| row.entry_address & !1).filter(|next| *next > address).min().unwrap();
    layout.code = vec![NativeCodeRange { address, bytes: end-address, sha256: sha(image.read(address,(end-address) as usize).unwrap()) }];
    layout.expected_this_adjustment = source.this_adjustment;
    layout.semantic.object_words = 15;
    layout.available_services.clear();
    layout.context_continuation = Some(NativeContextContinuationProjection {
        member_entry_byte_offset:0, member_adjustment_byte_offset:4, argument_base_byte_offset:8,
        member_entry_object_word:12, member_adjustment_object_word:13, member_ir_index_object_word:14,
        jump_buffer_bytes:108, signal_code:1,
        registry_sha256:sha(image.read(table.address,table.count as usize*8).unwrap()),
        registry_immutability_evidence:vec!["note77: source code/data registry sealed during invocation; no source/SDK/host writable alias".into()],
        driver_abi_evidence:vec!["native-lift-extension-native-oracle.json: real108-byte SDK buffer; actual driver code1 returns without next-target execution".into()],
    });
    layout
}
struct NoServices;
impl Host for NoServices {
    fn is_available(&self, _: &ServiceIdentity, _: u16) -> bool { false }
    fn invoke(&mut self, _: &HostRequest) -> Result<HostReply,String> { Err("deferred producer unexpectedly invoked a service".into()) }
}
fn deferred_state(artifact: &NativeLiftArtifact, case: &Value) -> MachineState {
    let mut state = MachineState::new(&artifact.program.layout).unwrap();
    state.object[2]=101; state.object[3]=202;
    state.arguments=case["initialArgumentWords"].as_array().unwrap().iter().map(n).collect();
    state.context_flags=n(&case["entryFlags"]);
    state.context_return=n(&case["initialContextReturnWord"]);
    state.error_vector=n(&case["initialContextErrorVector"]);
    let projection=artifact.contract.context_continuation.as_ref().unwrap();
    state.object[projection.member_entry_object_word]=n(&case["initialContextMemberEntry"]);
    state.object[projection.member_adjustment_object_word]=n(&case["initialContextEncodedAdjustment"]);
    state.object[projection.member_ir_index_object_word]=artifact.ir_callback_index;
    state
}
#[derive(Default)]
struct Capture {
    reply: u32,
    post_flags: Option<u32>,
    calls: Vec<HostRequest>,
}
impl Host for Capture {
    fn is_available(&self, _: &ServiceIdentity, vector_index: u16) -> bool {
        vector_index == 2
    }
    fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String> {
        self.calls.push(request.clone());
        Ok(HostReply {
            value: self.reply,
            context_flags: self.post_flags,
        })
    }
}
fn run(
    program: &ExecutableProgram,
    index: u32,
    case: &Value,
) -> (u32, u32, MachineState, Capture, usize) {
    let mut state = MachineState::new(&program.program().layout).unwrap();
    state.object[2] = 101;
    state.object[3] = 202;
    state.arguments[0] = n(&case["sourceArgument0"]);
    state.context_flags = n(&case["explicitEntryFlags"]);
    let mut host = Capture {
        reply: n(&case["explicitServiceReply"]),
        post_flags: case["explicitPostFlags"].as_u64().map(|word| word as u32),
        calls: vec![],
    };
    let (status, value, steps) = match program
        .execute(index, &mut state, &mut host, 10_000)
        .unwrap()
    {
        Outcome::Returned { value, steps, .. } => (1, value, steps),
        Outcome::BlockedAtEntry { .. } => (2, 0, 0),
        Outcome::SourceSignal { code, steps, .. } => {
            assert_eq!(code, 11);
            (3, 0, steps)
        }
    };
    (status, value, state, host, steps)
}

#[test]
fn actual_native_bytes_lift_ten_nonzero_flag_and_signed_wrap_controls() {
    if !fixtures_ready(false) {
        return;
    }
    let (_, _, _, image, table, layout) = fixture();
    let oracle = read("native-ai-backend-nonzero-oracle.json");
    let index = n(&oracle["sourceCallbackIndex"]);
    let artifact = lift_native_member(&image, table, index, &layout).unwrap();
    assert_eq!(artifact.source_entry, n(&oracle["sourceCallbackEntry"]));
    let registry = read_member_registry(&image, table).unwrap();
    assert_eq!(artifact.native_callback_index, index);
    assert_eq!(
        artifact.ir_callback_index,
        artifact.semantic_callback_index(index).unwrap()
    );
    assert_eq!(
        artifact.program.source_callback_count,
        registry.callbacks.len()
    );
    assert_eq!(artifact.callback_indices.len(), registry.callbacks.len());
    assert_eq!(artifact.null_native_indices, registry.null_indices);
    for (source, mapping) in registry.callbacks.iter().zip(&artifact.callback_indices) {
        assert_eq!(source.index, mapping.native_index);
        assert_eq!(source.entry_address, mapping.source_entry);
        assert_eq!(source.this_adjustment, mapping.this_adjustment);
    }
    for null in &artifact.null_native_indices {
        assert!(artifact.semantic_callback_index(*null).is_err());
    }
    assert!(!artifact.native_provider_approval && !artifact.target_installation_proven);
    assert_eq!(artifact.program.continuation.post_call_block_mask, 0);
    let program = ExecutableProgram::new(artifact.program.clone()).unwrap();
    for case in oracle["cases"].as_array().unwrap() {
        let (status, value, state, host, _) = run(&program, artifact.ir_callback_index, case);
        assert_eq!(
            value,
            n(&case["driver"]["outcome"]["value"]),
            "{}",
            case["name"]
        );
        assert_eq!(state.context_flags, n(&case["finalContextFlags"]));
        let expected: Vec<_> = case["driver"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["operation"] == "explicitControlledService")
            .collect();
        assert_eq!(host.calls.len(), expected.len());
        for (call, expected) in host.calls.iter().zip(expected) {
            assert_eq!(call.vector_index as u32, n(&expected["vectorIndex"]));
            assert_eq!(
                call.arguments,
                expected["arguments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(n)
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                (call.owner, call.call_context),
                (n(&expected["owner"]), n(&expected["callContext"]))
            );
        }
        assert_eq!(
            status,
            if n(&case["explicitEntryFlags"]) != 0 {
                2
            } else if !case["explicitPostFlags"].is_null() {
                3
            } else {
                1
            }
        );
    }
    // Source labels can have any base and null rows; semantic indices are the
    // explicit dense nonnull mapping, not a cast or maximum source index.
    let shifted_table = MemberTable {
        first_index: 300,
        ..table
    };
    let shifted_native = index - table.first_index + shifted_table.first_index;
    let shifted = lift_native_member(&image, shifted_table, shifted_native, &layout).unwrap();
    assert_eq!(shifted.ir_callback_index, artifact.ir_callback_index);
    assert_eq!(
        shifted.program.source_callback_count,
        artifact.program.source_callback_count
    );
    assert_eq!(
        serde_json::to_value(&shifted.program).unwrap(),
        serde_json::to_value(&artifact.program).unwrap()
    );
    assert_eq!(
        shifted.null_native_indices,
        registry
            .null_indices
            .iter()
            .map(|index| index - table.first_index + shifted_table.first_index)
            .collect::<Vec<_>>()
    );
    let shifted_program = ExecutableProgram::new(shifted.program).unwrap();
    let case = &oracle["cases"][0];
    assert_eq!(
        run(&shifted_program, shifted.ir_callback_index, case).1,
        run(&program, artifact.ir_callback_index, case).1
    );
    // A selected one-row subtable preserves its own native extent explicitly;
    // the full original source table above is neither changed nor truncated.
    let slice = MemberTable {
        address: table.address + (index - table.first_index) * 8,
        first_index: 900,
        count: 1,
    };
    let scoped = lift_native_member(&image, slice, slice.first_index, &layout).unwrap();
    assert_eq!(scoped.native_member_table.address, slice.address);
    assert_eq!(scoped.native_member_table.count, 1);
    assert_eq!(scoped.program.source_callback_count, 1);
    assert_eq!(scoped.ir_callback_index, 1);
    assert_eq!(scoped.callback_indices[0].native_index, 900);
    assert_eq!(
        scoped.callback_indices[0].source_entry,
        artifact.source_entry
    );
    fs::write(
        root().join("native-ai-lift-actual-artifact.json"),
        serde_json::to_vec_pretty(&artifact).unwrap(),
    )
    .unwrap();
}

fn replace(elf: &mut [u8], image: &RelocatedImage, address: u32, bytes: &[u8]) {
    let segment = image
        .segments
        .iter()
        .find(|segment| {
            address >= segment.runtime_address
                && address + bytes.len() as u32 <= segment.runtime_address + segment.file_bytes
        })
        .unwrap();
    let source = app_lib::format::force_native::inspect(elf).unwrap();
    let program = &source.programs[segment.program_index];
    let offset = program.file_offset as usize + (address - segment.runtime_address) as usize;
    elf[offset..offset + bytes.len()].copy_from_slice(bytes);
}
fn replace_body(
    elf: &mut [u8],
    image: &RelocatedImage,
    table: MemberTable,
    index: u32,
    layout: &NativeLiftLayout,
    body: &[u8],
) {
    let range = &layout.code[0];
    let registry = read_member_registry(image, table).unwrap();
    let member = registry
        .callbacks
        .iter()
        .find(|source| source.index == index)
        .unwrap();
    assert_eq!(
        member.entry_address & 1,
        1,
        "authored controls require actual Thumb entry"
    );
    let entry = member.entry_address & !1;
    assert_eq!(entry, range.address);
    assert_eq!(body.len() % 2, 0);
    let end = entry.checked_add(range.bytes).unwrap();
    let unpatched = |start: u32, bytes: usize| {
        let end = start.checked_add(bytes as u32).unwrap();
        image.patches.iter().all(|patch| {
            let patch_end = patch.runtime_address.checked_add(4).unwrap();
            start >= patch_end || patch.runtime_address >= end
        })
    };
    assert!(
        unpatched(entry, 2),
        "authored branch would overwrite a live relocation"
    );
    let target = ((entry + 2)..end)
        .step_by(2)
        .find(|&start| {
            start
                .checked_add(body.len() as u32)
                .is_some_and(|stop| stop <= end)
                && unpatched(start, body.len())
        })
        .expect("selected source region has no relocation-free authored-body span");
    let delta = (target as i64 - (entry as i64 + 4)) / 2;
    assert!((-1024..=1023).contains(&delta));
    replace(
        elf,
        image,
        entry,
        &(0xE000 | (delta as u16 & 0x07FF)).to_le_bytes(),
    );
    replace(elf, image, target, body);
}
fn refresh(layout: &mut NativeLiftLayout, image: &RelocatedImage) {
    layout.source.module_image_sha256 = image.image_sha256.clone();
    for range in &mut layout.code {
        range.sha256 = sha(image.read(range.address, range.bytes as usize).unwrap());
    }
}
fn half(bytes: &mut Vec<u8>, word: u16) {
    bytes.extend_from_slice(&word.to_le_bytes());
}
fn mov16(bytes: &mut Vec<u8>, register: u16, value: u16, top: bool) {
    half(
        bytes,
        (if top { 0xF2C0 } else { 0xF240 }) | ((value >> 12) & 15) | (((value >> 11) & 1) << 10),
    );
    half(
        bytes,
        (((value >> 8) & 7) << 12) | (register << 8) | (value & 255),
    );
}
fn branch(bytes: &mut [u8], at: usize, target: usize, condition: Option<u16>) {
    let delta = (target as i32 - (at as i32 + 4)) / 2;
    let word = if let Some(condition) = condition {
        0xD000 | (condition << 8) | (delta as u16 & 255)
    } else {
        0xE000 | (delta as u16 & 0x7FF)
    };
    bytes[at..at + 2].copy_from_slice(&word.to_le_bytes());
}

#[test]
fn decoded_constant_mutation_and_guard_cfg_joins_are_not_callback_templates() {
    if !fixtures_ready(false) {
        return;
    }
    let (mut elf, relocation, _, image, table, mut layout) = fixture();
    let oracle = read("native-ai-backend-nonzero-oracle.json");
    let index = n(&oracle["sourceCallbackIndex"]);
    let original = lift_native_member(&image, table, index, &layout).unwrap();
    let bound = original.witnesses.iter().find_map(|witness| {
        let instruction = decode_instruction(&image, witness.address, witness.thumb).unwrap();
        if !matches!(&instruction.opcode, app_lib::format::force_arm::Opcode::Add) { return None; }
        if let [app_lib::format::force_arm::Operand::Register { register: 5, .. },
            app_lib::format::force_arm::Operand::Register { register: 6, .. },
            app_lib::format::force_arm::Operand::Immediate { value: 2, .. }] = instruction.operands.as_slice() {
            Some(witness)
        } else { None }
    }).unwrap();
    assert_eq!(bound.bytes.len(), 2);
    let changed = u16::from_le_bytes(bound.bytes.as_slice().try_into().unwrap()) ^ (1 << 6);
    replace(&mut elf, &image, bound.address, &changed.to_le_bytes());
    let changed = relink(&elf, &relocation);
    refresh(&mut layout, &changed);
    let lifted = lift_native_member(&changed, table, index, &layout).unwrap();
    let ir_index = lifted.ir_callback_index;
    let program = ExecutableProgram::new(lifted.program).unwrap();
    let case = oracle["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "nonzero5")
        .unwrap();
    let (_, value, _, host, _) = run(&program, ir_index, case);
    assert_eq!(value, 7);
    assert_eq!(
        host.calls
            .iter()
            .map(|call| call.arguments[1])
            .collect::<Vec<_>>(),
        [5, 6, 7]
    );

    // Authored CFG: one predecessor compares1 with2, another compares two
    // identical sealed guard reads; merged flags must be materialized on BOTH.
    let (mut elf, relocation, _, image, table, mut layout) = fixture();
    let guard = image
        .imports
        .iter()
        .find(|import| import.kind == app_lib::format::force_native_reloc::ImportKind::Variable)
        .unwrap()
        .target_address;
    let mut body = Vec::new();
    half(&mut body, 0xB510);
    half(&mut body, 0x2900);
    let to_guard = body.len();
    half(&mut body, 0);
    half(&mut body, 0x2001);
    half(&mut body, 0x2802);
    let to_join = body.len();
    half(&mut body, 0);
    let guard_at = body.len();
    mov16(&mut body, 2, guard as u16, false);
    mov16(&mut body, 2, (guard >> 16) as u16, true);
    half(&mut body, 0x6813);
    half(&mut body, 0x429B);
    let join = body.len();
    let to_equal = body.len();
    half(&mut body, 0);
    half(&mut body, 0x2009);
    half(&mut body, 0xBD10);
    let equal = body.len();
    half(&mut body, 0x2007);
    half(&mut body, 0xBD10);
    branch(&mut body, to_guard, guard_at, Some(0));
    branch(&mut body, to_join, join, None);
    branch(&mut body, to_equal, equal, Some(0));
    replace_body(&mut elf, &image, table, index, &layout, &body);
    let changed = relink(&elf, &relocation);
    refresh(&mut layout, &changed);
    let artifact = lift_native_member(&changed, table, index, &layout).unwrap();
    let ir_index = artifact.ir_callback_index;
    let program = ExecutableProgram::new(artifact.program).unwrap();
    for (argument, expected) in [(0, 7), (1, 9)] {
        let mut case = case.clone();
        case["sourceArgument0"] = json!(argument);
        assert_eq!(run(&program, ir_index, &case).1, expected);
    }
}

#[test]
fn source_mutations_unknown_aliases_and_unproved_contracts_fail_closed() {
    if !fixtures_ready(false) {
        return;
    }
    let (mut elf, relocation, _, image, table, layout) = fixture();
    let index = n(&read("native-ai-backend-nonzero-oracle.json")["sourceCallbackIndex"]);
    let mut bad = layout.clone();
    bad.host_effects = NativeHostEffects::Unproved;
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.immutable_words.clear();
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.immutable_words[0].sha256 = "0".repeat(64);
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.code[0].sha256 = "0".repeat(64);
    let error = lift_native_member(&image, table, index, &bad).unwrap_err();
    assert!(error.contains("differs from its SHA witness"), "{error}");
    let mut bad = layout.clone();
    bad.available_services.clear();
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.expected_this_adjustment += 4;
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.vector_pointer_offset = bad.context_pointer_offset;
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.stack_bytes = 64;
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let mut bad = layout.clone();
    bad.instruction_limit = 1;
    assert!(lift_native_member(&image, table, index, &bad).is_err());
    let source_registry = read_member_registry(&image, table).unwrap();
    for null in source_registry.null_indices {
        assert!(lift_native_member(&image, table, null, &layout).is_err());
    }
    assert!(lift_native_member(&image, table, table.first_index + table.count, &layout).is_err());
    replace(&mut elf, &image, layout.code[0].address, &[0x00, 0xDE]);
    let changed = relink(&elf, &relocation);
    assert!(lift_native_member(&changed, table, index, &layout).is_err());
    let mut fresh = layout.clone();
    refresh(&mut fresh, &changed);
    assert!(lift_native_member(&changed, table, index, &fresh).is_err());

    // A full-width vector index65538 must not truncate to declared slot2.
    let (mut elf, relocation, _, image, table, mut layout) = fixture();
    let mut body = Vec::new();
    half(&mut body, 0xB510);
    half(&mut body, 0x6904);
    mov16(&mut body, 2, 8, false);
    mov16(&mut body, 2, 4, true);
    half(&mut body, 0x18A4);
    half(&mut body, 0x6820);
    half(&mut body, 0x2001);
    half(&mut body, 0xBD10);
    replace_body(&mut elf, &image, table, index, &layout, &body);
    let changed = relink(&elf, &relocation);
    refresh(&mut layout, &changed);
    assert!(lift_native_member(&changed, table, index, &layout)
        .unwrap_err()
        .contains("16-bit slot"));

    let rejects = |body: Vec<u8>, expected: &str| {
        let (mut elf, relocation, _, image, table, mut layout) = fixture();
        replace_body(&mut elf, &image, table, index, &layout, &body);
        let changed = relink(&elf, &relocation);
        refresh(&mut layout, &changed);
        let error = lift_native_member(&changed, table, index, &layout).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    };
    // Store into an allocated scratch slot, deallocate it, then read the old
    // bytes through an alias. A saved tag must not revive dead frame storage.
    let mut dead_stack = Vec::new();
    for word in [
        0xB510, 0xB082, 0x2001, 0x9000, 0xB002, 0x466A, 0x3A08, 0x6810, 0xBD10,
    ] {
        half(&mut dead_stack, word);
    }
    rejects(dead_stack, "deallocated");
    // A valid aligned callee may reuse below-SP storage. Deallocation followed
    // by a service call and reallocation must not revive the old stack tag.
    let mut reallocated_stack = Vec::new();
    for word in [
        0xB510, 0x4604, 0xB082, 0x2001, 0x9000, 0xB002, 0x68A0, 0x68E1, 0x6924, 0x68A4, 0x2200,
        0x466B, 0x47A0, 0xB082, 0x9800,
    ] {
        half(&mut reallocated_stack, word);
    }
    rejects(reallocated_stack, "uninitialized");
    // A native store to the imported guard cannot be waived by its immutable
    // declaration. It is rejected even if later code would compare equal.
    let (_, _, _, image, _, _) = fixture();
    let guard = image
        .imports
        .iter()
        .find(|import| import.kind == app_lib::format::force_native_reloc::ImportKind::Variable)
        .unwrap()
        .target_address;
    let mut guard_write = Vec::new();
    half(&mut guard_write, 0xB510);
    mov16(&mut guard_write, 2, guard as u16, false);
    mov16(&mut guard_write, 2, (guard >> 16) as u16, true);
    for word in [0x2000, 0x6010, 0xBD10] {
        half(&mut guard_write, word);
    }
    rejects(guard_write, "alias");
    // Both branch alternatives are decoded. One enters the second halfword of
    // a wide MOVW; it must never be accepted as a second instruction stream.
    let mut middle = Vec::new();
    for word in [0xB510, 0x2900, 0xD000] {
        half(&mut middle, word);
    }
    mov16(&mut middle, 0, 0, false);
    half(&mut middle, 0xBD10);
    rejects(middle, "middle");
    let mut indirect = Vec::new();
    for word in [0xB510, 0x460C, 0x4720] {
        half(&mut indirect, word);
    }
    rejects(indirect, "indirect");
    // Well-typed owner/context/vector aliases still do not permit a public
    // service call from a4-byte-misaligned stack.
    let mut unaligned_call = Vec::new();
    for word in [
        0xB510, 0xB081, 0x4604, 0x68A0, 0x68E1, 0x6924, 0x68A4, 0x2200, 0x466B, 0x47A0,
    ] {
        half(&mut unaligned_call, word);
    }
    rejects(unaligned_call, "8-byte aligned");
}

#[test]
fn emitted_lifted_program_matches_actual_controls_in_original_ob_interpreter() {
    if !fixtures_ready(true) {
        return;
    }
    use app_lib::format::force_msc_bindings::{
        BindingRegistry, MappingEvidence, ServiceContract, TargetExecutionScope,
    };
    use app_lib::format::force_msc_ob::{compile, MscShim, ObOptions};
    let (_, _, _, image, table, layout) = fixture();
    let source_oracle = read("native-ai-backend-nonzero-oracle.json");
    let index = n(&source_oracle["sourceCallbackIndex"]);
    let lifted = lift_native_member(&image, table, index, &layout).unwrap();
    let ir_index = lifted.ir_callback_index;
    let program = ExecutableProgram::new(lifted.program).unwrap();
    let contracts: Vec<ServiceContract> =
        serde_json::from_value(read("service-bindings.json")).unwrap();
    let registry = BindingRegistry::new(contracts).unwrap();
    let target = "cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76";
    let scope = TargetExecutionScope {
        script_class: "isolated-native-lift-control-fixture".into(),
        linework_owner: "synthetic-parent-in-original-OB-VM".into(),
    };
    // Controlled observation provider, not the real guarded controller service.
    // It has exactly the same reply/flag test inputs as the original ARM oracle.
    let shim = MscShim {
        service: layout.source.clone(), vector_index: 2, selector_prefix: vec![1], argument_words: 3,
        target_image_sha256: target.into(), target_execution_scope: scope.clone(),
        evidence_level: MappingEvidence::NativeAbi,
        source_evidence: vec!["native-ai-backend-nonzero-oracle.json controlled service inputs".into()],
        target_evidence: vec!["original OB interpreter under explicit synthetic parent/global storage".into()],
        state_ownership: "Fixture only; globals belong to the synthetic parent; no real actor or input publication".into(),
        model_resource_clock_contract: "No game state, model, resources or clock service; capture/reply/flag controls only".into(),
        function_symbol: "lift_capture".into(), reset_symbol: "lift_capture_reset".into(),
        msc_source: "\
int lift_capture_count; int lift_capture_owner; int lift_capture_context;
int lift_capture_offset0; int lift_capture_offset1;
int lift_capture_mask0; int lift_capture_mask1;
int lift_capture_reply; int lift_capture_post;
void lift_capture_reset() { lift_capture_count = 0; }
int lift_capture(int owner, int context, int selector, int future, int mask) {
lift_capture_owner = owner; lift_capture_context = context;
if (selector != 1) { ai_lift_vm_flags = ai_lift_vm_flags | 0x100; return 0xFFFFFFFF; }
if (lift_capture_count == 0) { lift_capture_offset0 = future; lift_capture_mask0 = mask; }
else { lift_capture_offset1 = future; lift_capture_mask1 = mask; }
lift_capture_count = lift_capture_count + 1;
if (lift_capture_post != 0) { ai_lift_vm_flags = lift_capture_post; }
return lift_capture_reply;
}".into(),
    };
    let options = ObOptions {
        target_image_sha256: target.into(),
        target_execution_scope: scope,
        namespace: "ai_lift_vm".into(),
        adaptations: vec![],
        shims: vec![shim],
    };
    let artifact = compile(&program, &registry, &options).unwrap();
    let unit =
        app_lib::msc_toolchain::compile::parse::parse_unit(&artifact.source.c_source).unwrap();
    let names: BTreeMap<_, _> = unit
        .globals
        .iter()
        .enumerate()
        .map(|(index, (_, name))| (name.clone(), index))
        .collect();
    let entry_index = unit
        .functions
        .iter()
        .position(|function| function.name == artifact.source.execute_symbol)
        .unwrap();
    let parsed = app_lib::msc_toolchain::binary::parse_msc(&artifact.bytecode).unwrap();
    let entry = parsed.scripts[entry_index].start;
    let budget = read("native-ai-lift-budget-probe.json");
    assert_eq!(budget["schema"], "force-native-ai-lift-budget-probe-v1");
    assert_eq!(budget["status"], "PASS");
    assert_eq!(budget["bytecodeSha256"], sha(&artifact.bytecode));
    assert_eq!(budget["sourceSha256"], target);
    assert_eq!(budget["before"]["outcome"]["kind"], "instructionBudget");
    assert_eq!(budget["after"]["result"], 1);
    let native_limit = n(&budget["totalInstructionLimit"]);
    assert!(native_limit > 2_000_000 && native_limit <= 6_000_000);
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for case in source_oracle["cases"].as_array().unwrap() {
        let (status, value, final_state, host, steps) = run(&program, ir_index, case);
        let mut initial = BTreeMap::<String, Value>::new();
        let mut put = |name: String, word: u32| {
            initial.insert(names[&name].to_string(), json!(word));
        };
        for i in 0..layout.semantic.object_words {
            put(
                format!("ai_lift_vm_object_{i}"),
                if i == 2 {
                    101
                } else if i == 3 {
                    202
                } else {
                    0
                },
            );
        }
        for i in 0..layout.semantic.argument_words {
            put(
                format!("ai_lift_vm_argument_{i}"),
                if i == 0 {
                    n(&case["sourceArgument0"])
                } else {
                    0
                },
            );
        }
        put("ai_lift_vm_flags".into(), n(&case["explicitEntryFlags"]));
        put("ai_lift_vm_available_2".into(), 1);
        put(
            "lift_capture_reply".into(),
            n(&case["explicitServiceReply"]),
        );
        put(
            "lift_capture_post".into(),
            case["explicitPostFlags"].as_u64().unwrap_or(0) as u32,
        );
        let mut words = BTreeMap::<String, Value>::new();
        let mut expect = |name: &str, word: u32| {
            words.insert(names[name].to_string(), json!(word));
        };
        expect("ai_lift_vm_flags", final_state.context_flags);
        expect("ai_lift_vm_context_return", final_state.context_return);
        expect("ai_lift_vm_error_vector", final_state.error_vector);
        expect(
            "ai_lift_vm_callback",
            final_state.current_callback.unwrap_or(0),
        );
        expect("ai_lift_vm_fault", 0);
        expect("ai_lift_vm_steps", steps as u32);
        expect("ai_lift_vm_available_2", 1);
        expect("ai_lift_vm_result", value);
        expect("ai_lift_vm_signal", if status == 3 { 11 } else { 0 });
        expect("lift_capture_count", host.calls.len() as u32);
        expect(
            "lift_capture_owner",
            if host.calls.is_empty() { 0 } else { 101 },
        );
        expect(
            "lift_capture_context",
            if host.calls.is_empty() { 0 } else { 202 },
        );
        for slot in 0..2 {
            expect(&format!("lift_capture_offset{slot}"), 0);
            expect(&format!("lift_capture_mask{slot}"), 0);
        }
        expect("lift_capture_reply", n(&case["explicitServiceReply"]));
        expect(
            "lift_capture_post",
            case["explicitPostFlags"].as_u64().unwrap_or(0) as u32,
        );
        for (slot, call) in host.calls.iter().enumerate() {
            expect(&format!("lift_capture_offset{slot}"), call.arguments[1]);
            expect(&format!("lift_capture_mask{slot}"), call.arguments[2]);
        }
        for (slot, value) in final_state.object.iter().enumerate() {
            expect(&format!("ai_lift_vm_object_{slot}"), *value);
        }
        for (slot, value) in final_state.arguments.iter().enumerate() {
            expect(&format!("ai_lift_vm_argument_{slot}"), *value);
        }
        cases.push(json!({
            "name":case["name"], "entry":entry, "arguments":[ir_index,10000],
            "initialGlobals":initial, "readGlobals":words.keys().map(|word|word.parse::<usize>().unwrap()).collect::<Vec<_>>(),
            "hostReplies":[], "instructionLimit":native_limit
        }));
        expected.push(json!({"name":case["name"],"status":status,"globals":words}));
    }
    let bytecode = root().join("native-ai-lift-ob-generated.msc");
    let source = root().join("native-ai-lift-ob-generated.c");
    let fixture = root().join("native-ai-lift-ob-fixture.json");
    let result = root().join("native-ai-lift-ob-result.json");
    fs::write(&bytecode, &artifact.bytecode).unwrap();
    fs::write(source, &artifact.source.c_source).unwrap();
    fs::write(&fixture, serde_json::to_vec_pretty(&json!({
        "bytecodePath":bytecode, "outputPath":result, "cases":cases, "expected":expected,
        "nativeCallbackIndex":lifted.native_callback_index, "irCallbackIndex":ir_index,
        "nativeMemberTable":lifted.native_member_table, "nullNativeIndices":lifted.null_native_indices,
        "callbackIndices":lifted.callback_indices,
        "budgetProbeSha256":sha(&fs::read(root().join("native-ai-lift-budget-probe.json")).unwrap()),
        "boundary":"Fresh emitted lift executes original OB VM with an image-bound measured CPU allowance; capture provider is synthetic, not registry approval or real controller publication or performance acceptance."
    })).unwrap()).unwrap();
    let python = std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(|| "python".into());
    let mut command = Command::new(python);
    command
        .arg("-B")
        .arg(root().join("native-ai-lift-ob-oracle.py"))
        .arg(&fixture);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .output()
        .expect("owned background original OB interpreter oracle");
    fs::write(
        root().join("native-ai-lift-ob-oracle.log"),
        [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Value = serde_json::from_slice(&fs::read(result).unwrap()).unwrap();
    assert_eq!(actual["schema"], "force-native-ai-lift-ob-differential-v1");
    assert_eq!(actual["fixtureSha256"], sha(&fs::read(&fixture).unwrap()));
    assert_eq!(
        actual["wrapperSha256"],
        sha(&fs::read(root().join("native-ai-lift-ob-oracle.py")).unwrap())
    );
    assert_eq!(actual["sourceSha256"], target);
    assert_eq!(actual["cases"].as_array().unwrap().len(), 10);
    for (actual, expected) in actual["cases"].as_array().unwrap().iter().zip(expected) {
        assert_eq!(actual["name"], expected["name"]);
        assert_eq!(
            actual["result"]["outcome"],
            json!({"kind":"returned","value":expected["status"]})
        );
        assert_eq!(
            actual["result"]["globals"], expected["globals"],
            "{}",
            actual["name"]
        );
        assert_eq!(actual["result"]["nativeErrorFlags"], 0);
        assert_eq!(actual["result"]["nativeErrorCode"], 0);
        assert_eq!(actual["result"]["finalStackTop"], 0);
        assert_eq!(actual["result"]["finalFrameBase"], 0);
        assert!(n(&actual["result"]["nativeInstructionCount"]) <= native_limit);
    }
}

#[test]
fn actual_deferred_members_match_real_libc_driver_and_original_ob_without_dispatching_target() {
    if !deferred_ready(true) { return; }
    use app_lib::format::force_msc_bindings::{BindingRegistry, ServiceContract, TargetExecutionScope};
    use app_lib::format::force_msc_ob::{compile, ObOptions};
    let (_, _, _, image, table, layout) = fixture();
    let native = read("native-lift-extension-native-oracle.json");
    assert_eq!(native["schema"], "force-native-lift-extension-native-v1");
    assert_eq!(native["status"], "PASS");
    assert_eq!(native["sourceImageSha256"], image.image_sha256);
    assert_eq!(native["actualNativeCases"], 12);
    assert_eq!(native["contextAbi"]["jumpBufferBytes"], 108);
    assert_eq!(native["nativeProviderApproval"], false);
    let native_cases = native["cases"].as_array().unwrap();
    assert_eq!(native_cases.len(),12);
    let indices = native_cases.iter().map(|case| n(&case["nativeCallbackIndex"])).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(indices.len(),4);
    let artifacts = indices.iter().map(|index| {
        let projection=continuation_layout(&image,table,*index,layout.clone());
        lift_native_member(&image,table,*index,&projection).unwrap()
    }).collect::<Vec<_>>();
    // Compose only already-lifted bodies; no authored IR recipe or target body
    // is introduced. Each independent artifact has the same full registry.
    let mut combined=artifacts[0].program.clone();
    for artifact in &artifacts {
        assert!(!artifact.native_provider_approval && !artifact.target_installation_proven);
        assert_eq!(artifact.native_member_table_sha256,artifacts[0].native_member_table_sha256);
        for source in &artifact.program.callbacks {
            if source.instructions.is_some() {
                *combined.callbacks.iter_mut().find(|row|row.index==source.index).unwrap()=source.clone();
            }
        }
    }
    let executable=ExecutableProgram::new(combined).unwrap();
    let contracts:Vec<ServiceContract>=serde_json::from_value(read("service-bindings.json")).unwrap();
    let registry=BindingRegistry::new(contracts).unwrap();
    let target="cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76";
    let options=ObOptions { target_image_sha256:target.into(), target_execution_scope:TargetExecutionScope {
        script_class:"isolated-deferred-context-fixture".into(), linework_owner:"synthetic-parent-with-retained-native-member-shadow".into(),
    }, namespace:"deferred_vm".into(), adaptations:vec![], shims:vec![] };
    let compiled=compile(&executable,&registry,&options).unwrap();
    let unit=app_lib::msc_toolchain::compile::parse::parse_unit(&compiled.source.c_source).unwrap();
    let names:BTreeMap<_,_>=unit.globals.iter().enumerate().map(|(index,(_,name))|(name.clone(),index)).collect();
    let function=unit.functions.iter().position(|row|row.name==compiled.source.execute_symbol).unwrap();
    let binary=app_lib::msc_toolchain::binary::parse_msc(&compiled.bytecode).unwrap();
    let entry=binary.scripts[function].start;
    let mut requests=Vec::new();
    let mut expected=Vec::new();
    for case in native_cases {
        let artifact=artifacts.iter().find(|row|row.native_callback_index==n(&case["nativeCallbackIndex"])).unwrap();
        assert_eq!(artifact.source_entry,n(&case["sourceEntry"]));
        let initial=deferred_state(artifact,case);
        let mut state=initial.clone();
        let outcome=executable.execute(artifact.ir_callback_index,&mut state,&mut NoServices,10000).unwrap();
        let (status,signal,steps)=match outcome {
            Outcome::SourceSignal {code,steps,..}=>{assert_eq!(code,1);assert_eq!(case["sourceEntryReached"],true);(3,code,steps)},
            Outcome::BlockedAtEntry {..}=>{assert_eq!(case["sourceEntryReached"],false);(2,0,0)},
            Outcome::Returned {..}=>panic!("deferred producer must retain its actual signal; ordinary return is not equivalent"),
        };
        assert_eq!(case["actualDriverReturnValue"],0);
        assert_eq!(case["pendingTargetExecuted"],false);
        assert_eq!(state.context_flags,n(&case["finalContextFlags"]));
        assert_eq!(state.context_return,n(&case["finalContextReturnWord"]));
        assert_eq!(state.error_vector,n(&case["finalContextErrorVector"]));
        assert_eq!(state.arguments,case["finalArgumentWords"].as_array().unwrap().iter().map(n).collect::<Vec<_>>());
        assert_eq!(&state.arguments[1..],&initial.arguments[1..]);
        let projection=artifact.contract.context_continuation.as_ref().unwrap();
        assert_eq!(state.object[projection.member_entry_object_word],n(&case["finalContextMemberEntry"]));
        assert_eq!(state.object[projection.member_adjustment_object_word],n(&case["finalContextEncodedAdjustment"]));
        let pending=artifact.pending_native_member(&state).unwrap();
        assert_eq!(pending.native_index,n(&case["pendingNativeIndex"]));
        assert_eq!(pending.ir_index,n(&case["pendingIrIndex"]));
        if signal==1 {
            assert!(executable.program().callbacks.iter().find(|row|row.index==pending.ir_index).unwrap().instructions.is_none());
            assert_ne!(state.current_callback,Some(pending.ir_index));
        }
        let mut globals=BTreeMap::<String,Value>::new();
        let mut want=BTreeMap::<String,Value>::new();
        for (field,word) in initial.object.iter().enumerate() { globals.insert(names[&format!("deferred_vm_object_{field}")].to_string(),json!(word)); }
        for (field,word) in initial.arguments.iter().enumerate() { globals.insert(names[&format!("deferred_vm_argument_{field}")].to_string(),json!(word)); }
        for (name,word) in [("flags",initial.context_flags),("context_return",initial.context_return),("error_vector",initial.error_vector)] {
            globals.insert(names[&format!("deferred_vm_{name}")].to_string(),json!(word));
        }
        for (field,word) in state.object.iter().enumerate() { want.insert(names[&format!("deferred_vm_object_{field}")].to_string(),json!(word)); }
        for (field,word) in state.arguments.iter().enumerate() { want.insert(names[&format!("deferred_vm_argument_{field}")].to_string(),json!(word)); }
        for (name,word) in [("flags",state.context_flags),("context_return",state.context_return),("error_vector",state.error_vector),
            ("callback",state.current_callback.unwrap_or(0)),("result",n(&case["actualDriverReturnValue"])),("signal",signal),("fault",0),("steps",steps as u32)] {
            want.insert(names[&format!("deferred_vm_{name}")].to_string(),json!(word));
        }
        assert_eq!(want.len(),names.len());
        requests.push(json!({"name":case["name"],"entry":entry,"arguments":[artifact.ir_callback_index,10000],"initialGlobals":globals,
            "readGlobals":want.keys().map(|key|key.parse::<usize>().unwrap()).collect::<Vec<_>>(),"hostReplies":[],"instructionLimit":2000000}));
        expected.push(json!({"name":case["name"],"status":status,"sourceSignalCode":signal,"globals":want,"nativeCallbackIndex":artifact.native_callback_index,
            "pendingNativeIndex":pending.native_index,"pendingIrIndex":pending.ir_index,"steps":steps}));
    }
    let bytecode=root().join("native-lift-extension-ob-generated.msc");
    let request=root().join("native-lift-extension-ob-fixture.json");
    let result=root().join("native-lift-extension-ob-result.json");
    fs::write(&bytecode,&compiled.bytecode).unwrap();
    fs::write(root().join("native-lift-extension-ob-generated.c"),&compiled.source.c_source).unwrap();
    fs::write(root().join("native-lift-extension-artifacts.json"),serde_json::to_vec_pretty(&artifacts).unwrap()).unwrap();
    fs::write(&request,serde_json::to_vec_pretty(&json!({"bytecodePath":bytecode,"outputPath":result,"cases":requests,"expected":expected,
        "nativeOracleSha256":sha(&fs::read(root().join("native-lift-extension-native-oracle.json")).unwrap()),
        "boundary":"Four authenticated native producers; SourceSignal1 retains exact pending member/arguments and yields. Unsupported next callbacks remain unexecuted; no provider or scheduler approval."})).unwrap()).unwrap();
    let mut command=Command::new(std::env::var_os("FORCE_VM_PYTHON").unwrap_or_else(||"python".into()));
    command.arg("-B").arg(root().join("msc-vm-x64-oracle.py")).arg(&request);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
    let output=command.output().unwrap();
    fs::write(root().join("native-lift-extension-ob-oracle.log"),[output.stdout.as_slice(),output.stderr.as_slice()].concat()).unwrap();
    assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
    let observed:Value=serde_json::from_slice(&fs::read(result).unwrap()).unwrap();
    assert_eq!(observed["sourceSha256"],target);
    assert_eq!(observed["bytecodeSha256"],sha(&compiled.bytecode));
    assert_eq!(observed["cases"].as_array().unwrap().len(),12);
    for (actual,expected) in observed["cases"].as_array().unwrap().iter().zip(expected) {
        assert_eq!(actual["name"],expected["name"]);
        assert_eq!(actual["result"]["outcome"],json!({"kind":"returned","value":expected["status"]}));
        assert_eq!(actual["result"]["globals"],expected["globals"],"{}",actual["name"]);
        for field in ["nativeErrorFlags","nativeErrorCode","finalStackTop","finalFrameBase"] {assert_eq!(actual["result"][field],0);}
        assert!(actual["result"]["hostEvents"].as_array().unwrap().is_empty());
        assert!(n(&actual["result"]["nativeInstructionCount"])<=2000000);
    }
}
