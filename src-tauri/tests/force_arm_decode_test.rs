//! Validate source bytes against normalized operations before guest execution.
//! Private native fixtures and providers remain outside Git.

use app_lib::format::{force_arm as arm, force_arm_decode as decode, force_native_reloc as reloc};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn evidence() -> Option<(Value, Value)> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if !root.join("arm-fixture.json").is_file() || !root.join("reloc-fixture.json").is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required ARM/relocation fixture is missing: {}",
            root.display()
        );
        return None;
    }
    Some((
        serde_json::from_slice(&fs::read(root.join("arm-fixture.json")).unwrap()).unwrap(),
        serde_json::from_slice(&fs::read(root.join("reloc-fixture.json")).unwrap()).unwrap(),
    ))
}

fn n(value: &Value) -> u32 {
    u32::try_from(value.as_u64().unwrap()).unwrap()
}

struct FixtureHost<'a> {
    image: &'a str,
    providers: BTreeMap<(u32, u32, u16, u32), &'a str>,
    expected: &'a [Value],
    replies: &'a [Value],
    events: Vec<Value>,
}

impl arm::Host for FixtureHost<'_> {
    fn trap(
        &mut self,
        request: &arm::TrapRequest,
        state: &mut arm::CpuState,
        memory: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        if request.image_sha256 != self.image {
            return Err("fixture image identity mismatch".into());
        }
        match &request.kind {
            arm::TrapKind::Return => Err("return trap must be handled by engine".into()),
            arm::TrapKind::Import {
                library_nid,
                library_version,
                symbol_nid,
            } => {
                let key = (
                    request.target_address,
                    *library_nid,
                    *library_version,
                    *symbol_nid,
                );
                match self.providers.get(&key).copied() {
                    Some("longjmp") => Ok(arm::TrapResponse::Stop(state.registers[1])),
                    Some("memset") => {
                        let (address, fill, count) = (
                            state.registers[0],
                            state.registers[1] as u8,
                            state.registers[2] as usize,
                        );
                        if count > 65_536 {
                            return Err("fixture memset exceeds cap".into());
                        }
                        memory.write(address, &vec![fill; count])?;
                        state.registers[0] = address;
                        Ok(arm::TrapResponse::Return)
                    }
                    Some("stackFail") => Err("source stack guard failed".into()),
                    _ => Err(format!("unbound/unsupported fixture import {key:?}")),
                }
            }
            arm::TrapKind::Service {
                interface_id,
                vector_index,
            } => {
                if interface_id.is_empty() {
                    return Err("empty source service identity".into());
                }
                let count = state.registers[2] as usize;
                if count > 25 {
                    return Err("fixture argument count exceeds declared ABI".into());
                }
                let bytes = memory.read(state.registers[3], count * 4)?;
                let args: Vec<u32> = bytes
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                let event = json!({
                    "vectorIndex": vector_index,
                    "arguments": args,
                    "owner": state.registers[0],
                    "callContext": state.registers[1],
                    "sourceAddress": request.source_address,
                });
                let ordinal = self.events.len();
                let expected = self
                    .expected
                    .get(ordinal)
                    .ok_or("unexpected additional native service request")?;
                if &event != expected {
                    return Err(format!(
                        "native request {ordinal} mismatch: actual {event}; expected {expected}"
                    ));
                }
                self.events.push(event);
                let reply = self.replies.get(ordinal).ok_or("missing explicit reply")?;
                for write in reply["writeWords"]
                    .as_array()
                    .ok_or("invalid word effects")?
                {
                    memory.write_u32(n(&write["address"]), n(&write["value"]))?;
                }
                state.registers[0] = n(&reply["returnValue"]);
                Ok(arm::TrapResponse::Return)
            }
        }
    }
}

#[test]
fn decoded_bytes_execute_all_seventeen_native_fixture_cases() {
    let Some((fixture, relocations)) = evidence() else {
        return;
    };
    assert_eq!(fixture["schema"], "force-normalized-arm-oracle-v1");
    let mut cases = 0;
    for group in fixture["groups"].as_array().unwrap() {
        let source = relocations["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["label"] == group["relocationCase"])
            .unwrap();
        let elf = fs::read(source["elf"].as_str().unwrap()).unwrap();
        let placements: Vec<reloc::SegmentPlacement> =
            serde_json::from_value(source["placements"].clone()).unwrap();
        let bindings: Vec<reloc::ImportBinding> =
            serde_json::from_value(source["bindings"].clone()).unwrap();
        let image = reloc::load_relocated_elf(&elf, &placements, &bindings).unwrap();
        let program: arm::Program = serde_json::from_value(group["program"].clone()).unwrap();
        let program = decode::validate_program(&image, &program).unwrap();
        assert_eq!(program.image_sha256, image.image_sha256);
        for case in group["cases"].as_array().unwrap() {
            let regions: Vec<arm::GuestRegion> =
                serde_json::from_value(case["regions"].clone()).unwrap();
            let mut memory = arm::GuestMemory::from_relocated(&image, &regions).unwrap();
            for write in case["initialWrites"].as_array().unwrap() {
                let start = n(&write["address"]);
                for (index, value) in write["words"].as_array().unwrap().iter().enumerate() {
                    memory
                        .write_u32(start + index as u32 * 4, n(value))
                        .unwrap();
                }
            }
            let providers = group["importProviders"]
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
                .collect();
            let mut host = FixtureHost {
                image: &program.image_sha256,
                providers,
                expected: case["expectedEvents"].as_array().unwrap(),
                replies: case["hostResponses"].as_array().unwrap(),
                events: Vec::new(),
            };
            let state = serde_json::from_value(case["initial"].clone()).unwrap();
            let execution = arm::execute_callback(
                &program,
                memory,
                state,
                n(&group["callbackIndex"]),
                100_000,
                &mut host,
            )
            .unwrap_or_else(|error| panic!("{}: {error}", case["name"]));
            assert_eq!(
                serde_json::to_value(&execution.state).unwrap(),
                case["expectedState"],
                "final register/NZCV/VFP state: {}",
                case["name"]
            );
            assert_eq!(
                serde_json::to_value(&execution.halt).unwrap(),
                case["expectedOutcome"]
            );
            assert_eq!(execution.steps, case["expectedSteps"].as_u64().unwrap());
            assert_eq!(host.events.as_slice(), host.expected);
            for (address_key, words_key) in [
                ("objectAddress", "objectFinalWords"),
                ("contextAddress", "contextFinalWords"),
            ] {
                let start = n(&case[address_key]);
                for (index, value) in case[words_key].as_array().unwrap().iter().enumerate() {
                    assert_eq!(
                        execution.memory.read_u32(start + index as u32 * 4).unwrap(),
                        n(value)
                    );
                }
            }
            cases += 1;
        }
    }
    assert_eq!(cases, 17);
}

#[test]
fn matching_bytes_do_not_authorize_forged_operations_flags_or_targets() {
    let Some((fixture, relocations)) = evidence() else {
        return;
    };
    for group in fixture["groups"].as_array().unwrap() {
        let source = relocations["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["label"] == group["relocationCase"])
            .unwrap();
        let elf = fs::read(source["elf"].as_str().unwrap()).unwrap();
        let placements: Vec<reloc::SegmentPlacement> =
            serde_json::from_value(source["placements"].clone()).unwrap();
        let bindings: Vec<reloc::ImportBinding> =
            serde_json::from_value(source["bindings"].clone()).unwrap();
        let image = reloc::load_relocated_elf(&elf, &placements, &bindings).unwrap();
        let original: arm::Program = serde_json::from_value(group["program"].clone()).unwrap();
        let mut forged = original.clone();
        forged.instructions[0].opcode = arm::Opcode::Nop;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.instructions[0].condition = arm::Condition::Eq;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.instructions[0].update_flags = !forged.instructions[0].update_flags;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        let operand = forged
            .instructions
            .iter_mut()
            .flat_map(|i| &mut i.operands)
            .find_map(|o| match o {
                arm::Operand::Immediate { value, .. } => Some(value),
                _ => None,
            })
            .unwrap();
        *operand ^= 1;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.instructions[0].writeback = true;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.callbacks[0].entry_address ^= 1;
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.callbacks[0].virtual_offset = Some(0);
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.traps.push(arm::Trap {
            target_address: original.callbacks[0].entry_address,
            kind: arm::TrapKind::Return,
        });
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut forged = original.clone();
        forged.instructions.push(original.instructions[0].clone());
        assert!(decode::validate_program(&image, &forged).is_err());
        let mut display_only = original.clone();
        display_only.instructions[0].mnemonic = "untrusted display annotation".into();
        assert!(decode::validate_program(&image, &display_only).is_ok());
        let mut oversized = original.clone();
        oversized.instructions[0].mnemonic = "x".repeat(65);
        assert!(decode::validate_program(&image, &oversized).is_err());
        let mut oversized = original.clone();
        oversized.instructions[0].bytes = vec![0; 5];
        assert!(decode::validate_program(&image, &oversized).is_err());
        let mut oversized = original.clone();
        oversized.instructions[0].operands = vec![
            arm::Operand::Immediate {
                value: 0,
                carry: None
            };
            17
        ];
        assert!(decode::validate_program(&image, &oversized).is_err());
        let mut oversized = original.clone();
        for trap in &mut oversized.traps {
            if let arm::TrapKind::Service { interface_id, .. } = &mut trap.kind {
                *interface_id = "x".repeat(129);
                break;
            }
        }
        assert!(decode::validate_program(&image, &oversized).is_err());
        let mut misaligned = original.clone();
        misaligned.traps.push(arm::Trap {
            target_address: 0x6000_0002,
            kind: arm::TrapKind::Return,
        });
        assert!(decode::validate_program(&image, &misaligned).is_err());
    }
}

const CODE: u32 = 0x4000_0000;

fn small_image(code: &[u8]) -> reloc::RelocatedImage {
    small_image_at(code, 0)
}

fn small_image_at(code: &[u8], offset: usize) -> reloc::RelocatedImage {
    assert!(offset + code.len() <= 512);
    assert!(offset + code.len() <= 256 || offset >= 348);
    let mut bytes = vec![0u8; 768];
    bytes[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    for (at, value) in [(16, 0xfe04u16), (18, 40), (40, 52), (42, 32), (44, 1)] {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (at, value) in [(20, 1u32), (24, 256), (28, 52)] {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (i, value) in [1u32, 256, 0x1000_0000, 0, 512, 512, 5, 16]
        .into_iter()
        .enumerate()
    {
        let at = 52 + i * 4;
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[514..516].copy_from_slice(&0x0101u16.to_le_bytes());
    bytes[516..527].copy_from_slice(b"decode-test");
    bytes[543] = 6;
    bytes[256 + offset..256 + offset + code.len()].copy_from_slice(code);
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

#[test]
fn unsupported_state_forms_and_cfg_resource_limits_remain_explicit() {
    // MOVS r0,#1; BX lr. Both instructions are decoded from the guest image.
    let image = small_image(&[1, 0x20, 0x70, 0x47]);
    let instruction = decode::decode_instruction(&image, CODE, true).unwrap();
    assert!(matches!(instruction.opcode, arm::Opcode::Mov));
    assert!(instruction.update_flags);
    assert!(decode::decode_instruction(&image, CODE + 1, true).is_err());
    assert!(decode::decode_instruction(&image, CODE + 2, false).is_err());
    assert!(decode::decode_instruction(&image, 0x7777_0000, true).is_err());
    let graph = decode::decode_cfg(
        &image,
        &[decode::DecodeSite {
            address: CODE,
            thumb: true,
        }],
        decode::DecodeLimits::default(),
    )
    .unwrap();
    assert_eq!(graph.instructions.len(), 2);
    assert!(graph.complete);
    let limited = decode::DecodeLimits {
        instructions: 1,
        edges: 4,
        pending: 4,
    };
    assert!(decode::decode_cfg(
        &image,
        &[decode::DecodeSite {
            address: CODE,
            thumb: true
        }],
        limited
    )
    .unwrap_err()
    .contains("limit"));
    // IT EQ requires predicate-state tracking; the current whitelist rejects it.
    assert!(decode::decode_instruction(&small_image(&[8, 0xbf]), CODE, true).is_err());
    // SVC, unsupported VFP arithmetic and post-index remain explicit errors.
    assert!(decode::decode_instruction(&small_image(&[0, 0xdf]), CODE, true).is_err());
    assert!(
        decode::decode_instruction(&small_image(&0xee30_0b00u32.to_le_bytes()), CODE, false)
            .is_err()
    );
    assert!(matches!(
        decode::decode_instruction(&small_image(&0xec41_0b10u32.to_le_bytes()), CODE, false)
            .unwrap()
            .opcode,
        arm::Opcode::Vmov
    ));
    assert!(
        decode::decode_instruction(&small_image(&0xe491_0004u32.to_le_bytes()), CODE, false)
            .is_err()
    );
    let truncated = small_image_at(&[0, 0xf0], 510);
    assert!(decode::decode_instruction(&truncated, CODE + 510, true).is_err());
    let loop_image = small_image(&[0xfe, 0xe7]);
    let graph = decode::decode_cfg(
        &loop_image,
        &[decode::DecodeSite {
            address: CODE,
            thumb: true,
        }],
        decode::DecodeLimits {
            instructions: 1,
            edges: 1,
            pending: 1,
        },
    )
    .unwrap();
    assert_eq!(graph.instructions.len(), 1);
    assert_eq!(graph.edges.len(), 1);
    assert!(graph.complete);
    let indirect = small_image(&[0, 0x47]);
    let graph = decode::decode_cfg(
        &indirect,
        &[decode::DecodeSite {
            address: CODE,
            thumb: true,
        }],
        decode::DecodeLimits::default(),
    )
    .unwrap();
    assert!(!graph.complete);
    assert_eq!(graph.gaps.len(), 1);
    assert!(decode::decode_cfg(&indirect, &[], decode::DecodeLimits::default()).is_err());
}

#[test]
fn architectural_pc_bias_and_exchange_are_decoded_from_encoding() {
    let cases: Vec<(Vec<u8>, bool, u32, u32)> = vec![
        (0xea00_0000u32.to_le_bytes().to_vec(), false, 0, 8),
        (0xeb00_0000u32.to_le_bytes().to_vec(), false, 0, 8),
        (0xfa00_0000u32.to_le_bytes().to_vec(), false, 0, 9),
        (vec![0, 0xe0], true, 0, 4),
        (vec![0, 0xd0], true, 0, 4),
        (vec![0, 0xb1], true, 0, 4),
        (vec![0, 0xb9], true, 0, 4),
        (vec![0, 0xf0, 0, 0x80], true, 0, 4),
        (vec![0, 0xf0, 0, 0xb8], true, 0, 4),
        (vec![0, 0xf0, 0, 0xf8], true, 0, 4),
        (vec![0, 0xf0, 0, 0xe8], true, 0, 4),
        (vec![0, 0xf0, 0, 0xe8], true, 2, 4),
    ];
    for (bytes, thumb, offset, target) in cases {
        let image = small_image_at(&bytes, offset as usize);
        let instruction = decode::decode_instruction(&image, CODE + offset, thumb).unwrap();
        match instruction.operands.last().unwrap() {
            arm::Operand::Immediate { value, .. } => {
                assert_eq!(*value, CODE + target, "{bytes:02x?} @{offset} {thumb}")
            }
            other => panic!("branch did not produce absolute typed target: {other:?}"),
        }
    }
    // ADR.W r0,PC,#0 at A%4=2 requires Align(A+4,4); no unsafe ADD alias.
    let adr = small_image_at(&[0x0f, 0xf2, 0, 0], 2);
    assert!(decode::decode_instruction(&adr, CODE + 2, true).is_err());
}

struct NoHost;
impl arm::Host for NoHost {
    fn trap(
        &mut self,
        _: &arm::TrapRequest,
        _: &mut arm::CpuState,
        _: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        Err("unexpected synthetic host".into())
    }
}

#[test]
fn both_blx_directions_execute_and_cfg_keeps_conditional_returns() {
    let mut arm_to_thumb = 0xfa00_0000u32.to_le_bytes().to_vec();
    arm_to_thumb.extend_from_slice(&0xe12f_ff14u32.to_le_bytes());
    arm_to_thumb.extend_from_slice(&[0x70, 0x47]);
    let thumb_to_arm = vec![0, 0xf0, 2, 0xe8, 0x20, 0x47, 0, 0, 0x1e, 0xff, 0x2f, 0xe1];
    for (bytes, entry_thumb, return_address) in [
        (arm_to_thumb, false, 0x6000_0001u32),
        (thumb_to_arm, true, 0x6000_0000u32),
    ] {
        let image = small_image(&bytes);
        let sites = [
            decode::DecodeSite {
                address: CODE,
                thumb: entry_thumb,
            },
            decode::DecodeSite {
                address: CODE + 4,
                thumb: entry_thumb,
            },
            decode::DecodeSite {
                address: CODE + 8,
                thumb: !entry_thumb,
            },
        ];
        let instructions = sites
            .iter()
            .map(|s| decode::decode_instruction(&image, s.address, s.thumb).unwrap())
            .collect();
        let program = arm::Program {
            image_sha256: image.image_sha256.clone(),
            instructions,
            callbacks: vec![arm::Callback {
                index: 1,
                entry_address: CODE | u32::from(entry_thumb),
                this_adjustment: 0,
                virtual_offset: None,
            }],
            traps: vec![arm::Trap {
                target_address: return_address,
                kind: arm::TrapKind::Return,
            }],
        };
        let mut state = arm::CpuState::default();
        state.registers[4] = return_address;
        let memory = arm::GuestMemory::from_relocated(&image, &[]).unwrap();
        let result =
            decode::execute_validated_callback(&image, &program, memory, state, 1, 20, &mut NoHost)
                .unwrap();
        assert_eq!(result.steps, 3);
        assert_eq!(result.state.registers[15], return_address & !1);
        assert_eq!(result.state.thumb, return_address & 1 != 0);
        assert_eq!(
            result.state.registers[14],
            (CODE + 4) | u32::from(entry_thumb)
        );
        let graph =
            decode::decode_cfg(&image, &sites[..1], decode::DecodeLimits::default()).unwrap();
        assert!(graph
            .edges
            .iter()
            .any(|e| e.source == sites[0] && e.target == Some(sites[2])));
    }
    for conditional in [0x112f_ff1eu32, 0x18bd_8000, 0x1590_f000] {
        let mut bytes = conditional.to_le_bytes().to_vec();
        bytes.extend_from_slice(&0xe12f_ff1eu32.to_le_bytes());
        let image = small_image(&bytes);
        let graph = decode::decode_cfg(
            &image,
            &[decode::DecodeSite {
                address: CODE,
                thumb: false,
            }],
            decode::DecodeLimits::default(),
        )
        .unwrap();
        assert!(
            graph.edges.iter().any(|e| e.source.address == CODE
                && e.target
                    == Some(decode::DecodeSite {
                        address: CODE + 4,
                        thumb: false
                    })),
            "conditional return {conditional:#x} lost false path"
        );
        assert_eq!(graph.instructions.len(), 2);
    }
}

#[test]
fn bitfield_insert_and_zero_alias_match_all_native_encoded_ranges() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("arm-bitfield-fixture.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required bitfield oracle missing: {}",
            path.display()
        );
        return;
    }
    let oracle: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(oracle["schema"], "force-arm-bitfield-native-v1");
    assert_eq!(n(&oracle["codeAddress"]), CODE);
    assert_eq!(oracle["caseCount"], 2112);
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2112);
    let full_state = |partial: &Value| {
        let mut value = partial.clone();
        value["vfp"] = oracle["commonStateLanes"]["vfp"].clone();
        value["fpscr"] = oracle["commonStateLanes"]["fpscr"].clone();
        value
    };
    let mut forms = [0usize; 4];
    for case in cases {
        let thumb = case["thumb"].as_bool().unwrap();
        let clear = case["operation"] == "bfc";
        forms[usize::from(thumb) * 2 + usize::from(clear)] += 1;
        let bytes: Vec<u8> = serde_json::from_value(case["bytes"].clone()).unwrap();
        let image = small_image(&bytes);
        let instruction = decode::decode_instruction(&image, CODE, thumb)
            .unwrap_or_else(|error| panic!("{}: {error}", case["capstone"]));
        assert!(if clear {
            matches!(instruction.opcode, arm::Opcode::Bfc)
        } else {
            matches!(instruction.opcode, arm::Opcode::Bfi)
        });
        let operand_count = if clear { 3 } else { 4 };
        assert_eq!(instruction.operands.len(), operand_count);
        let width = n(&case["msb"]) - n(&case["lsb"]) + 1;
        assert!(
            matches!(instruction.operands[operand_count - 2], arm::Operand::Immediate { value, .. } if value == n(&case["lsb"]))
        );
        assert!(
            matches!(instruction.operands[operand_count - 1], arm::Operand::Immediate { value, .. } if value == width)
        );
        let program = arm::Program {
            image_sha256: image.image_sha256.clone(),
            instructions: vec![instruction],
            callbacks: vec![arm::Callback {
                index: 1,
                entry_address: CODE | u32::from(thumb),
                this_adjustment: 0,
                virtual_offset: None,
            }],
            traps: Vec::new(),
        };
        // Validate raw semantics first. The later in-image observation stop is
        // deliberate one-instruction unit instrumentation, never a native API
        // trap policy: production validate/native routes still reject it.
        let mut program = decode::validate_program(&image, &program).unwrap();
        program.traps.push(arm::Trap {
            target_address: (CODE + 4) | u32::from(thumb),
            kind: arm::TrapKind::Return,
        });
        let memory = arm::GuestMemory::from_relocated(&image, &[]).unwrap();
        let state: arm::CpuState = serde_json::from_value(full_state(&case["initial"])).unwrap();
        let result = arm::execute_callback(&program, memory, state, 1, 1, &mut NoHost)
            .unwrap_or_else(|error| panic!("{}: {error}", case["capstone"]));
        assert_eq!(result.steps, 1);
        assert_eq!(case["instructions"], 1);
        assert_eq!(
            serde_json::to_value(&result.state).unwrap(),
            full_state(&case["expectedState"]),
            "{} / {:?}",
            case["capstone"],
            bytes
        );
    }
    assert_eq!(forms, [528; 4]);
    let rejects = oracle["rejects"].as_array().unwrap();
    assert_eq!(rejects.len(), 131);
    for case in rejects {
        let bytes: Vec<u8> = serde_json::from_value(case["bytes"].clone()).unwrap();
        let thumb = case["thumb"].as_bool().unwrap();
        assert!(
            decode::decode_instruction(&small_image(&bytes), CODE, thumb).is_err(),
            "{} / {:?}",
            case["reason"],
            bytes
        );
    }
}
