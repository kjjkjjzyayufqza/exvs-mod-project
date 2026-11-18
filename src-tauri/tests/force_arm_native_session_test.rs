//! Full-source helper/factory/driver paths with explicit synthetic providers.
//! Game bytes and independent Unicorn outcomes live only in ignored local-note.
use app_lib::format::{
    force_arm as arm, force_arm_decode as decode, force_arm_fp as fp, force_native_reloc as reloc,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn n(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}
fn evidence() -> Option<(Value, Value)> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if !root.join("arm-native-session-fixture.json").is_file()
        || !root.join("reloc-fixture.json").is_file()
    {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required native-session fixture missing: {}",
            root.display()
        );
        return None;
    }
    Some((
        serde_json::from_slice(&fs::read(root.join("arm-native-session-fixture.json")).unwrap())
            .unwrap(),
        serde_json::from_slice(&fs::read(root.join("reloc-fixture.json")).unwrap()).unwrap(),
    ))
}
fn load(group: &Value, relocations: &Value) -> reloc::RelocatedImage {
    let row = relocations["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["label"] == group["relocationCase"])
        .unwrap();
    let data = fs::read(row["elf"].as_str().unwrap()).unwrap();
    reloc::load_relocated_elf(
        &data,
        &serde_json::from_value::<Vec<reloc::SegmentPlacement>>(row["placements"].clone()).unwrap(),
        &serde_json::from_value::<Vec<reloc::ImportBinding>>(row["bindings"].clone()).unwrap(),
    )
    .unwrap()
}
fn memory(image: &reloc::RelocatedImage, case: &Value) -> arm::GuestMemory {
    let regions: Vec<arm::GuestRegion> = serde_json::from_value(case["regions"].clone()).unwrap();
    let mut memory = arm::GuestMemory::from_relocated(image, &regions).unwrap();
    for write in case["initialWrites"].as_array().unwrap() {
        let bytes: Vec<u8> = serde_json::from_value(write["bytes"].clone()).unwrap();
        memory.write(n(&write["address"]), &bytes).unwrap();
    }
    memory
}

struct Host<'a> {
    image: &'a str,
    interface: String,
    imports: BTreeMap<(u32, u32, u16, u32), &'a str>,
    expected: &'a [Value],
    events: Vec<Value>,
    include_import_identity: bool,
}
impl arm::Host for Host<'_> {
    fn trap(
        &mut self,
        request: &arm::TrapRequest,
        state: &mut arm::CpuState,
        memory: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        if request.image_sha256 != self.image {
            return Err("host image mismatch".into());
        }
        let (event, operation) = match &request.kind {
            arm::TrapKind::Import {
                library_nid,
                library_version,
                symbol_nid,
            } => {
                let operation = self
                    .imports
                    .get(&(
                        request.target_address,
                        *library_nid,
                        *library_version,
                        *symbol_nid,
                    ))
                    .copied()
                    .ok_or("unbound image-scoped import")?;
                let mut event = json!({"operation":operation,"targetAddress":request.target_address,"arguments":state.registers[..4]});
                if self.include_import_identity {
                    event["libraryNid"] = json!(library_nid);
                    event["libraryVersion"] = json!(library_version);
                    event["symbolNid"] = json!(symbol_nid);
                }
                (event, operation)
            }
            arm::TrapKind::Service {
                interface_id,
                vector_index,
            } => {
                if interface_id != &self.interface {
                    return Err("unexpected service interface".into());
                }
                let count = state.registers[2] as usize;
                if count > 25 {
                    return Err("source service count exceeds explicit provider ABI".into());
                }
                let arguments: Vec<u32> = memory
                    .read(state.registers[3], count * 4)?
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                (
                    json!({"operation":"serviceZero","targetAddress":request.target_address,"arguments":arguments,"vectorIndex":vector_index,"owner":state.registers[0],"callContext":state.registers[1]}),
                    "serviceZero",
                )
            }
            arm::TrapKind::Return => return Err("return handled by interpreter".into()),
        };
        let ordinal = self.events.len();
        if self.expected.get(ordinal) != Some(&event) {
            return Err(format!(
                "host event {ordinal}: actual {event}; expected {:?}",
                self.expected.get(ordinal)
            ));
        }
        self.events.push(event);
        match operation {
            "memset" => {
                let address = state.registers[0];
                let count = state.registers[2] as usize;
                if count > 65536 {
                    return Err("provider memset exceeds cap".into());
                }
                memory.write(address, &vec![state.registers[1] as u8; count])?;
                state.registers[0] = address;
                Ok(arm::TrapResponse::Return)
            }
            "setjmpZero" | "serviceZero" => {
                state.registers[0] = 0;
                Ok(arm::TrapResponse::Return)
            }
            "longjmp" | "divisionZero" => Ok(arm::TrapResponse::Stop(state.registers[1])),
            _ => Err(format!("unsupported provider {operation}")),
        }
    }
}
fn host<'a>(image: &'a reloc::RelocatedImage, group: &'a Value, expected: &'a [Value]) -> Host<'a> {
    Host {
        image: &image.image_sha256,
        interface: format!("{}-source-vector", group["label"].as_str().unwrap()),
        expected,
        events: Vec::new(),
        include_import_identity: false,
        imports: group["importProviders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    (
                        n(&p["targetAddress"]),
                        n(&p["libraryNid"]),
                        u16::try_from(n(&p["libraryVersion"])).unwrap(),
                        n(&p["symbolNid"]),
                    ),
                    p["operation"].as_str().unwrap(),
                )
            })
            .collect(),
    }
}
fn callback(entry: u32) -> [arm::Callback; 1] {
    [arm::Callback {
        index: 0,
        entry_address: entry,
        this_adjustment: 0,
        virtual_offset: None,
    }]
}

#[test]
fn actual_whole_division_helpers_factories_contexts_and_drivers_match_oracle() {
    let Some((fixture, relocations)) = evidence() else {
        return;
    };
    assert_eq!(fixture["schema"], "force-native-session-oracle-v1");
    let mut total = 0;
    for group in fixture["groups"].as_array().unwrap() {
        let image = load(group, &relocations);
        assert_eq!(image.image_sha256, group["imageSha256"]);
        let traps: Vec<arm::Trap> = serde_json::from_value(group["traps"].clone()).unwrap();
        for case in group["cases"].as_array().unwrap() {
            let mut provider = host(&image, group, case["expectedEvents"].as_array().unwrap());
            let state: arm::CpuState = serde_json::from_value(case["initial"].clone()).unwrap();
            let result = decode::execute_native_callback(
                &image,
                &callback(n(&case["entryAddress"])),
                &traps,
                memory(&image, case),
                state,
                0,
                20_000,
                &mut provider,
            )
            .unwrap_or_else(|e| panic!("{} / {}: {e}", group["label"], case["name"]));
            let execution = result.execution;
            assert_eq!(
                serde_json::to_value(&execution.state).unwrap(),
                case["expectedState"],
                "{} / {}",
                group["label"],
                case["name"]
            );
            assert_eq!(
                serde_json::to_value(&execution.halt).unwrap(),
                case["expectedOutcome"]
            );
            assert_eq!(execution.steps, case["expectedSteps"].as_u64().unwrap());
            assert_eq!(
                result.decoded_sites.len(),
                case["expectedSites"].as_u64().unwrap() as usize
            );
            assert_eq!(provider.events, provider.expected);
            for check in case["memoryChecks"].as_array().unwrap() {
                let digest = Sha256::digest(
                    execution
                        .memory
                        .read(n(&check["address"]), n(&check["length"]) as usize)
                        .unwrap(),
                );
                assert_eq!(
                    format!("{digest:x}"),
                    check["sha256"].as_str().unwrap(),
                    "memory {} / {}",
                    group["label"],
                    case["name"]
                );
            }
            total += 1;
        }
    }
    assert_eq!(total, 114);
}

#[test]
fn actual_dynamic_member_registries_and_native_existence_methods_cover_all_entries() {
    let Some((fixture, relocations)) = evidence() else {
        return;
    };
    let mut count = 0;
    for group in fixture["groups"].as_array().unwrap() {
        let image = load(group, &relocations);
        let descriptor: decode::MemberTable =
            serde_json::from_value(group["table"].clone()).unwrap();
        let registry = decode::read_member_registry(&image, descriptor).unwrap();
        assert_eq!(registry.null_indices, vec![0]);
        assert_eq!(
            registry.callbacks.len() + registry.null_indices.len(),
            descriptor.count as usize
        );
        for entry in &registry.callbacks {
            let original = &group["registry"][entry.index as usize];
            assert_eq!(entry.entry_address, n(&original["entryAddress"]));
            assert_eq!(
                entry.this_adjustment,
                (n(&original["adjustment"]) as i32) >> 1
            );
        }
        count += registry.callbacks.len();
        let traps: Vec<arm::Trap> = serde_json::from_value(group["traps"].clone()).unwrap();
        let base = &group["cases"][0];
        for case in group["existenceCases"].as_array().unwrap() {
            let mut state = arm::CpuState::default();
            state.registers[0] = 0x10000000;
            state.registers[1] = n(&case["index"]);
            state.registers[13] = 0x2000ff00;
            state.registers[14] = 0x30001001;
            let mut provider = host(&image, group, &[]);
            let result = decode::execute_native_callback(
                &image,
                &callback(n(&group["vtable"]["existenceMethod"])),
                &traps,
                memory(&image, base),
                state,
                0,
                100,
                &mut provider,
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(&result.execution.state).unwrap(),
                case["expectedState"]
            );
            assert_eq!(result.execution.state.registers[0], n(&case["result"]));
            assert_eq!(result.execution.steps, case["steps"].as_u64().unwrap());
        }
        assert!(decode::read_member_registry(
            &image,
            decode::MemberTable {
                count: 65537,
                ..descriptor
            }
        )
        .is_err());
        assert!(decode::read_member_registry(
            &image,
            decode::MemberTable {
                address: u32::MAX - 3,
                count: 2,
                ..descriptor
            }
        )
        .is_err());
    }
    assert_eq!(count, 373);
}

#[test]
fn finite_vfp_math_rounding_flags_and_unproved_domains_are_explicit() {
    let (one, _) = fp::uint32_to_double(1, 0).unwrap();
    let (three, _) = fp::uint32_to_double(3, 0).unwrap();
    assert_eq!(one, 0x3ff0000000000000);
    assert_eq!(
        fp::uint32_to_double(u32::MAX, 0).unwrap().0,
        0x41efffffffe00000
    );
    for mode in 0..4 {
        let fpscr = mode << 22;
        let (bits, flags) = fp::divide_unsigned_origin(one, three, fpscr).unwrap();
        assert_eq!(bits, 0x3fd5555555555555 + u64::from(mode == 1));
        assert_eq!(flags, fpscr | 16);
        assert_eq!(
            fp::double_to_uint32_zero(bits, fpscr).unwrap(),
            (0, fpscr | 16)
        );
    }
    assert_eq!(
        fp::divide_unsigned_origin(0, three, 0x10).unwrap(),
        (0, 0x10)
    );
    for special in [
        0x7ff0000000000000,
        0x7ff8000000000001,
        0x8000000000000000,
        1,
        0x3fe0000000000000,
    ] {
        assert!(fp::divide_unsigned_origin(special, one, 0).is_err());
    }
    for special in [
        0x7ff0000000000000,
        0x8000000000000000,
        1,
        0x41f0000000000000,
    ] {
        assert!(fp::double_to_uint32_zero(special, 0).is_err());
    }
    assert!(fp::divide_unsigned_origin(one, 0, 0).is_err());
    for unsupported in [0x100, 0x8000, 0x10000, 0x100000] {
        assert!(fp::uint32_to_double(1, unsupported).is_err());
    }
}

const CODE: u32 = 0x40000000;
fn tiny(code: &[u8], pointer: u32, adjustment: u32, flags: u32) -> reloc::RelocatedImage {
    let mut bytes = vec![0u8; 768];
    bytes[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    for (at, value) in [(16, 0xfe04u16), (18, 40), (40, 52), (42, 32), (44, 1)] {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (at, value) in [(20, 1u32), (24, 256), (28, 52)] {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (i, value) in [1u32, 256, 0x10000000, 0, 512, 512, flags, 16]
        .into_iter()
        .enumerate()
    {
        bytes[52 + i * 4..56 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[514..516].copy_from_slice(&0x101u16.to_le_bytes());
    bytes[516..527].copy_from_slice(b"native-test");
    bytes[543] = 6;
    bytes[256..256 + code.len()].copy_from_slice(code);
    bytes[384..388].copy_from_slice(&pointer.to_le_bytes());
    bytes[388..392].copy_from_slice(&adjustment.to_le_bytes());
    reloc::load_relocated_elf(
        &bytes,
        &[reloc::SegmentPlacement {
            program_index: 0,
            runtime_address: CODE,
        }],
        &[],
    )
    .unwrap()
}
struct NoHost;
impl arm::Host for NoHost {
    fn trap(
        &mut self,
        _: &arm::TrapRequest,
        _: &mut arm::CpuState,
        _: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        Err("unexpected provider".into())
    }
}
fn tiny_run(
    image: &reloc::RelocatedImage,
    steps: u64,
    traps: &[arm::Trap],
) -> Result<decode::NativeExecution, String> {
    let memory = arm::GuestMemory::from_relocated(image, &[])?;
    let mut state = arm::CpuState::default();
    state.registers[14] = 0x60000001;
    decode::execute_native_callback(
        image,
        &callback(CODE | 1),
        traps,
        memory,
        state,
        0,
        steps,
        &mut NoHost,
    )
}

#[test]
fn dynamic_fetch_registry_aliases_bounds_permissions_and_witnesses_fail_closed() {
    let traps = [arm::Trap {
        target_address: 0x60000001,
        kind: arm::TrapKind::Return,
    }];
    let image = tiny(&[1, 0x20, 0x70, 0x47], CODE | 1, 0, 5);
    assert_eq!(
        tiny_run(&image, 3, &traps)
            .unwrap()
            .execution
            .state
            .registers[0],
        1
    );
    assert!(tiny_run(&image, 1, &traps).unwrap_err().contains("budget"));
    let table = decode::MemberTable {
        address: CODE + 128,
        first_index: 4,
        count: 1,
    };
    assert_eq!(
        decode::read_member_registry(&image, table)
            .unwrap()
            .callbacks[0]
            .index,
        4
    );
    let virtual_table = tiny(&[0x70, 0x47], CODE | 1, 1, 5);
    assert!(decode::read_member_registry(&virtual_table, table)
        .unwrap_err()
        .contains("virtual"));
    let bad_pointer = tiny(&[0x70, 0x47], 0x60000001, 0, 5);
    assert!(decode::read_member_registry(&bad_pointer, table).is_err());
    let adjusted = tiny(&[0x70, 0x47], CODE | 1, (-8i32) as u32, 5);
    assert_eq!(
        decode::read_member_registry(&adjusted, table)
            .unwrap()
            .callbacks[0]
            .this_adjustment,
        -4
    );
    assert!(tiny_run(&tiny(&[1, 0x20, 0x70, 0x47], CODE | 1, 0, 4), 3, &traps).is_err());
    assert!(tiny_run(&tiny(&[8, 0xbf], CODE | 1, 0, 5), 3, &traps).is_err());
    let mut hidden = traps.to_vec();
    hidden.push(arm::Trap {
        target_address: CODE | 1,
        kind: arm::TrapKind::Return,
    });
    assert!(tiny_run(&image, 3, &hidden).unwrap_err().contains("bypass"));
    let writable = tiny(&[1, 0x20, 0x70, 0x47], CODE | 1, 0, 7);
    let mut memory = arm::GuestMemory::from_relocated(&writable, &[]).unwrap();
    memory.write(CODE, &[2, 0x20]).unwrap();
    assert!(decode::execute_native_callback(
        &writable,
        &callback(CODE | 1),
        &traps,
        memory,
        arm::CpuState::default(),
        0,
        3,
        &mut NoHost
    )
    .unwrap_err()
    .contains("witness"));
    // Only the proved positive-immediate post-index LDR family is accepted.
    assert!(matches!(
        decode::decode_instruction(&tiny(&[0x55, 0xf8, 4, 0x1b], CODE | 1, 0, 5), CODE, true)
            .unwrap()
            .opcode,
        arm::Opcode::Ldr
    ));
    for code in [
        [0x55, 0xf8, 4, 0x5b],
        [0x5f, 0xf8, 4, 0x1b],
        [0x55, 0xf8, 4, 0xfb],
    ] {
        assert!(decode::decode_instruction(&tiny(&code, CODE | 1, 0, 5), CODE, true).is_err());
    }
}

fn survey_phase_differences(actual: &decode::NativeExecution, expected: &Value) -> Vec<Value> {
    let mut differences = Vec::new();
    let state = serde_json::to_value(&actual.execution.state).unwrap();
    for field in ["registers", "nzcv", "thumb", "vfp", "fpscr"] {
        if state[field] != expected["expectedState"][field] {
            differences.push(json!({"field":field,"actual":state[field],"expected":expected["expectedState"][field]}));
        }
    }
    let outcome = json!({"kind":expected["outcome"]["kind"],"value":expected["outcome"]["value"]});
    let actual_outcome = serde_json::to_value(&actual.execution.halt).unwrap();
    if actual_outcome != outcome {
        differences.push(json!({"field":"outcome","actual":actual_outcome,"expected":outcome}));
    }
    if Some(actual.execution.steps) != expected["steps"].as_u64() {
        differences.push(
            json!({"field":"steps","actual":actual.execution.steps,"expected":expected["steps"]}),
        );
    }
    let sites: Vec<(u32, bool)> = actual
        .decoded_sites
        .iter()
        .map(|s| (s.address, s.thumb))
        .collect();
    let expected_sites: Vec<(u32, bool)> =
        serde_json::from_value(expected["siteIds"].clone()).unwrap();
    if sites != expected_sites {
        let missing: Vec<_> = expected_sites
            .iter()
            .filter(|s| sites.binary_search(s).is_err())
            .take(8)
            .collect();
        let additional: Vec<_> = sites
            .iter()
            .filter(|s| expected_sites.binary_search(s).is_err())
            .take(8)
            .collect();
        differences.push(json!({"field":"decodedSites","actualCount":sites.len(),"expectedCount":expected_sites.len(),"firstMissing":missing,"firstAdditional":additional}));
    }
    differences
}

fn collect_decode_probe(image: &reloc::RelocatedImage, group: &Value, details: &mut Vec<Value>) {
    for site in group["sites"].as_array().unwrap() {
        let address = n(&site["address"]);
        let thumb = site["thumb"].as_bool().unwrap();
        let decoded = decode::decode_instruction(image, address, thumb);
        let issue = match &decoded {
            Err(error) => Some(format!("decode error: {error}")),
            Ok(instruction)
                if matches!(
                    instruction.opcode,
                    arm::Opcode::Ubfx | arm::Opcode::Bfi | arm::Opcode::Bfc
                ) =>
            {
                let operands = &instruction.operands;
                let immediate = |index: usize| match operands.get(index) {
                    Some(arm::Operand::Immediate { value, .. }) => Some(*value),
                    _ => None,
                };
                match operands
                    .len()
                    .checked_sub(2)
                    .and_then(|at| immediate(at).zip(immediate(at + 1)))
                {
                    Some((lsb, width)) if width == 0 || lsb >= 32 || width > 32 - lsb => Some(
                        format!("invalid normalized bitfield range lsb={lsb} width={width}"),
                    ),
                    Some(_) => None,
                    None => {
                        Some("non-immediate or incomplete normalized bitfield range".to_owned())
                    }
                }
            }
            Ok(_) => None,
        };
        if let Some(issue) = issue {
            let callback_indices: Vec<u32> = group["records"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|record| {
                    ["context", "driver"].iter().any(|phase| {
                        record[*phase]["siteIds"].as_array().is_some_and(|sites| {
                            sites.iter().any(|s| {
                                s[0].as_u64() == Some(u64::from(address))
                                    && s[1].as_bool() == Some(thumb)
                            })
                        })
                    })
                })
                .map(|record| n(&record["callbackIndex"]))
                .collect();
            details.push(json!({"module":group["label"],"imageSha256":image.image_sha256,"address":address,"addressHex":format!("{address:#010x}"),"thumb":thumb,"bytes":site["bytes"],"capstoneMnemonic":site["mnemonic"],"capstoneOperands":site["operands"],"rustDecodedDebug":format!("{decoded:?}"),"issue":issue,"callbackIndices":callback_indices}));
        }
    }
}

#[test]
fn all_registered_native_drivers_match_or_report_exact_semantic_gaps() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let fixture_path = root.join("arm-all-driver-fixture.json");
    if !fixture_path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required all-driver fixture missing: {}",
            fixture_path.display()
        );
        return;
    }
    let bytes = fs::read(&fixture_path).unwrap();
    let fixture: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(fixture["schema"], "force-all-native-driver-survey-v1");
    let relocations: Value =
        serde_json::from_slice(&fs::read(root.join("reloc-fixture.json")).unwrap()).unwrap();
    let mut gaps = Vec::new();
    let decode_probe = std::env::var("FORCE_ARM_DECODE_PROBE").as_deref() == Ok("1");
    let mut decode_details = Vec::new();
    let mut cases = Vec::new();
    let mut checked = 0usize;
    let mut completed = 0usize;
    let mut bounded_stops = 0usize;
    for group in fixture["groups"].as_array().unwrap() {
        let image = load(group, &relocations);
        assert_eq!(image.image_sha256, group["imageSha256"]);
        if decode_probe {
            collect_decode_probe(&image, group, &mut decode_details);
        }
        let traps: Vec<arm::Trap> = serde_json::from_value(group["traps"].clone()).unwrap();
        let regions: Vec<arm::GuestRegion> =
            serde_json::from_value(group["regions"].clone()).unwrap();
        for record in group["records"].as_array().unwrap() {
            checked += 1;
            let index = n(&record["callbackIndex"]);
            let mut memory = arm::GuestMemory::from_relocated(&image, &regions).unwrap();
            for write in group["baselineWrites"].as_array().unwrap() {
                let data: Vec<u8> = serde_json::from_value(write["bytes"].clone()).unwrap();
                memory.write(n(&write["address"]), &data).unwrap();
            }
            let context = &record["context"];
            let mut provider = host(&image, group, context["events"].as_array().unwrap());
            provider.include_import_identity = true;
            let result = decode::execute_native_callback(
                &image,
                &callback(n(&group["vtable"]["contextBuilder"])),
                &traps,
                memory,
                serde_json::from_value(context["initial"].clone()).unwrap(),
                0,
                fixture["limits"]["contextSteps"].as_u64().unwrap(),
                &mut provider,
            );
            let context_result = match result {
                Ok(value) => value,
                Err(error) => {
                    gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"context","error":error}));
                    continue;
                }
            };
            let mut differences = survey_phase_differences(&context_result, context);
            if provider.events != provider.expected {
                differences.push(json!({"field":"contextEvents","actualCount":provider.events.len(),"expectedCount":provider.expected.len()}));
            }
            let context_address = n(&context["initial"]["registers"][1]);
            if context_result
                .execution
                .memory
                .read_u32(context_address)
                .unwrap()
                != n(&record["entryAddress"])
                || context_result
                    .execution
                    .memory
                    .read_u32(context_address + 4)
                    .unwrap()
                    != n(&record["adjustment"])
            {
                differences.push(json!({"field":"contextMemberPointer","error":"source context does not name selected registry entry"}));
            }
            if !differences.is_empty() {
                gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"context","differences":differences}));
                continue;
            }
            let driver = &record["driver"];
            assert_eq!(
                record["callbackEntryReached"], true,
                "Native source must actually enter desired callback"
            );
            let witness = &driver["desiredEntryWitness"];
            let entry = n(&record["entryAddress"]);
            assert_eq!(n(&witness["address"]), entry & !1);
            assert_eq!(witness["thumb"].as_bool().unwrap(), entry & 1 != 0);
            let witness_bytes: Vec<u8> = serde_json::from_value(witness["bytes"].clone()).unwrap();
            assert_eq!(
                image.read(entry & !1, witness_bytes.len()).unwrap(),
                witness_bytes.as_slice()
            );
            let limited = driver["outcome"]["kind"] == "stepLimit";
            let budget = if limited {
                driver["steps"].as_u64().unwrap()
            } else {
                fixture["limits"]["driverSteps"].as_u64().unwrap()
            };
            let mut provider = host(&image, group, driver["events"].as_array().unwrap());
            provider.include_import_identity = true;
            let result = decode::execute_native_callback(
                &image,
                &callback(n(&group["vtable"]["driver"])),
                &traps,
                context_result.execution.memory,
                serde_json::from_value(driver["initial"].clone()).unwrap(),
                0,
                budget,
                &mut provider,
            );
            if limited {
                match result {
                    Err(error) if error.contains("step budget exhausted") => {
                        if provider.events == provider.expected {bounded_stops+=1;cases.push(json!({"module":group["label"],"callbackIndex":index,"status":"explicitStepBudget","nativeEntryReached":true,"rustPartialEntryTraceAvailable":false,"budget":budget}));}
                        else {gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"driver","error":"step-limited provider sequence differs","actualEvents":provider.events.len(),"expectedEvents":provider.expected.len()}));}
                    }
                    Err(error) => gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"driver","expected":"step budget error only","error":error})),
                    Ok(_) => gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"driver","error":"unexpected completion of source step-limited case"})),
                }
                continue;
            }
            let result = match result {
                Ok(value) => value,
                Err(error) => {
                    gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"driver","entryAddress":entry,"expectedOutcome":driver["outcome"],"error":error}));
                    continue;
                }
            };
            let mut differences = survey_phase_differences(&result, driver);
            if provider.events != provider.expected {
                differences.push(json!({"field":"driverEvents","actualCount":provider.events.len(),"expectedCount":provider.expected.len()}));
            }
            if !result
                .decoded_sites
                .iter()
                .any(|site| site.address == entry & !1 && site.thumb == (entry & 1 != 0))
            {
                differences.push(json!({"field":"callbackEntryWitness","error":"selected callback entry was not fetched"}));
            }
            for check in record["memoryChecks"].as_array().unwrap() {
                let actual = format!(
                    "{:x}",
                    Sha256::digest(
                        result
                            .execution
                            .memory
                            .read(n(&check["address"]), n(&check["length"]) as usize)
                            .unwrap()
                    )
                );
                if actual != check["sha256"].as_str().unwrap() {
                    differences.push(json!({"field":"memoryDigest","address":check["address"],"actual":actual,"expected":check["sha256"]}));
                }
            }
            if !differences.is_empty() {
                gaps.push(json!({"module":group["label"],"callbackIndex":index,"phase":"driver","differences":differences}));
            } else {
                completed += 1;
                cases.push(json!({"module":group["label"],"callbackIndex":index,"status":"matched","nativeOutcome":driver["outcome"],"entryWitnessChecked":true,"steps":result.execution.steps}));
            }
        }
    }
    assert_eq!(checked, 373);
    let report = json!({"schema":"force-all-driver-rust-gap-report-v1","fixtureSha256":format!("{:x}",Sha256::digest(&bytes)),"attempted":checked,"matchedTerminalCases":completed,"explicitStepBudgetCases":bounded_stops,"gapCount":gaps.len(),"gaps":gaps,"cases":cases,"scope":"Terminal comparison includes full CPU/FPSCR, context member identities, source events, memory hashes, steps and fetched entry bytes/ISA. Exact native first-entry ordinal is oracle-only. Step-budget cases prove explicit error policy, not successful callback completion or OB parity."});
    fs::write(
        root.join("arm-all-driver-rust-gap-report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    if decode_probe {
        let detail = json!({"schema":"force-all-driver-decode-gap-detail-v1","fixtureSha256":format!("{:x}",Sha256::digest(&bytes)),"siteCount":fixture["groups"].as_array().unwrap().iter().map(|g|g["sites"].as_array().unwrap().len()).sum::<usize>(),"detailCount":decode_details.len(),"details":decode_details,"scope":"Optional diagnostic only: current public decoder results for actual native-survey sites; emits only decoding errors or invalid normalized bitfield ranges. This does not count as a separate passing semantic test."});
        fs::write(
            root.join("arm-all-driver-decode-gap-detail.json"),
            serde_json::to_vec_pretty(&detail).unwrap(),
        )
        .unwrap();
    }
    assert!(
        report["gaps"].as_array().unwrap().is_empty(),
        "All-driver semantic gaps: {} (see arm-all-driver-rust-gap-report.json)",
        report["gapCount"]
    );
    assert_eq!(completed, 371);
    assert_eq!(bounded_stops, 2);
}
