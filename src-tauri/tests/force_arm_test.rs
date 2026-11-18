//! Public normalized-IR semantics and private original-byte differential.
//! Native fixtures/providers remain in local-note; this is not a binary decoder.

use app_lib::format::{force_arm as arm, force_native_reloc as reloc};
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
fn actual_relocated_callbacks_match_original_unicorn_states_and_requests() {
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

const CODE: u32 = 0x4000_0000;
const DATA: u32 = 0x2000_0000;
const RETURN: u32 = 0x3000_0001;

struct NoHost;
impl arm::Host for NoHost {
    fn trap(
        &mut self,
        _: &arm::TrapRequest,
        _: &mut arm::CpuState,
        _: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        Err("unexpected synthetic host call".into())
    }
}

fn put16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn synthetic_image(words: &[u32]) -> reloc::RelocatedImage {
    assert!(words.len() * 4 <= 256);
    let mut bytes = vec![0; 768];
    bytes[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    for (at, value) in [(16, 0xfe04), (18, 40), (40, 52), (42, 32), (44, 1)] {
        put16(&mut bytes, at, value);
    }
    put32(&mut bytes, 20, 1);
    put32(&mut bytes, 24, 256);
    put32(&mut bytes, 28, 52);
    for (index, value) in [1, 256, 0x1000_0000, 0, 512, 512, 5, 16]
        .into_iter()
        .enumerate()
    {
        put32(&mut bytes, 52 + index * 4, value);
    }
    put16(&mut bytes, 514, 0x0101);
    bytes[516..524].copy_from_slice(b"arm-test");
    bytes[543] = 6;
    for (index, word) in words.iter().enumerate() {
        put32(&mut bytes, 256 + index * 4, *word);
    }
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

fn r(register: u8) -> arm::Operand {
    arm::Operand::Register {
        register,
        shift: None,
    }
}
fn imm(value: u32) -> arm::Operand {
    arm::Operand::Immediate { value, carry: None }
}
fn mem(displacement: i32) -> arm::Operand {
    arm::Operand::Memory {
        base: 1,
        index: None,
        displacement,
        subtract_index: false,
        shift: None,
    }
}
fn instruction(
    index: u32,
    word: u32,
    opcode: arm::Opcode,
    operands: Vec<arm::Operand>,
) -> arm::Instruction {
    arm::Instruction {
        address: CODE + index * 4,
        thumb: false,
        bytes: word.to_le_bytes().to_vec(),
        mnemonic: format!("{opcode:?}"),
        opcode,
        condition: arm::Condition::Al,
        update_flags: false,
        writeback: false,
        post_index: false,
        operands,
    }
}
fn make_program(
    image: &reloc::RelocatedImage,
    instructions: Vec<arm::Instruction>,
) -> arm::Program {
    arm::Program {
        image_sha256: image.image_sha256.clone(),
        instructions,
        callbacks: vec![arm::Callback {
            index: 1,
            entry_address: CODE,
            this_adjustment: 0,
            virtual_offset: None,
        }],
        traps: vec![arm::Trap {
            target_address: RETURN,
            kind: arm::TrapKind::Return,
        }],
    }
}
fn memory(image: &reloc::RelocatedImage) -> arm::GuestMemory {
    arm::GuestMemory::from_relocated(
        image,
        &[arm::GuestRegion {
            address: DATA,
            flags: 6,
            bytes: Vec::new(),
            memory_bytes: 4096,
        }],
    )
    .unwrap()
}
fn state() -> arm::CpuState {
    let mut state = arm::CpuState::default();
    state.registers[14] = RETURN;
    state
}

#[test]
fn nzcv_arithmetic_and_conditional_pc_interworking_are_explicit() {
    for (opcode, word, input, output, expected) in [
        (
            arm::Opcode::Add,
            0xe290_1001,
            0x7fff_ffff,
            0x8000_0000,
            (true, false, false, true),
        ),
        (
            arm::Opcode::Add,
            0xe290_1001,
            u32::MAX,
            0,
            (false, true, true, false),
        ),
        (
            arm::Opcode::Sub,
            0xe250_1001,
            0,
            u32::MAX,
            (true, false, false, false),
        ),
        (
            arm::Opcode::Sub,
            0xe250_1001,
            0x8000_0000,
            0x7fff_ffff,
            (false, false, true, true),
        ),
    ] {
        let image = synthetic_image(&[word, 0xe12f_ff1e]);
        let mut first = instruction(0, word, opcode, vec![r(1), r(0), imm(1)]);
        first.update_flags = true;
        let program = make_program(
            &image,
            vec![
                first,
                instruction(1, 0xe12f_ff1e, arm::Opcode::Bx, vec![r(14)]),
            ],
        );
        let mut initial = state();
        initial.registers[0] = input;
        let execution =
            arm::execute_callback(&program, memory(&image), initial, 1, 20, &mut NoHost).unwrap();
        assert_eq!(execution.state.registers[1], output);
        let f = execution.state.nzcv;
        assert_eq!((f.n, f.z, f.c, f.v), expected);
        assert!(execution.state.thumb);
        assert_eq!(execution.state.registers[15], RETURN & !1);
    }
    let words = [0xe3a0_0001, 0x1a00_0000, 0xe3a0_0002, 0xe12f_ff1e];
    let image = synthetic_image(&words);
    let mut branch = instruction(1, words[1], arm::Opcode::B, vec![imm(CODE + 12)]);
    branch.condition = arm::Condition::Ne;
    let program = make_program(
        &image,
        vec![
            instruction(0, words[0], arm::Opcode::Mov, vec![r(0), imm(1)]),
            branch,
            instruction(2, words[2], arm::Opcode::Mov, vec![r(0), imm(2)]),
            instruction(3, words[3], arm::Opcode::Bx, vec![r(14)]),
        ],
    );
    for (zero, expected) in [(false, 1), (true, 2)] {
        let mut initial = state();
        initial.nzcv.z = zero;
        let result =
            arm::execute_callback(&program, memory(&image), initial, 1, 20, &mut NoHost).unwrap();
        assert_eq!(result.state.registers[0], expected);
    }
}

#[test]
fn little_endian_subword_memory_and_vfp_bit_transfers() {
    let words = [
        0xe581_0000,
        0xe5d1_2003,
        0xe1d1_30b2,
        0xe1d1_40d3,
        0xe5c1_0004,
        0xe12f_ff1e,
    ];
    let image = synthetic_image(&words);
    let program = make_program(
        &image,
        vec![
            instruction(0, words[0], arm::Opcode::Str, vec![r(0), mem(0)]),
            instruction(1, words[1], arm::Opcode::Ldrb, vec![r(2), mem(3)]),
            instruction(2, words[2], arm::Opcode::Ldrh, vec![r(3), mem(2)]),
            instruction(3, words[3], arm::Opcode::Ldrsb, vec![r(4), mem(3)]),
            instruction(4, words[4], arm::Opcode::Strb, vec![r(0), mem(4)]),
            instruction(5, words[5], arm::Opcode::Bx, vec![r(14)]),
        ],
    );
    let mut initial = state();
    initial.registers[0] = 0x89ab_cdef;
    initial.registers[1] = DATA;
    let execution =
        arm::execute_callback(&program, memory(&image), initial, 1, 20, &mut NoHost).unwrap();
    assert_eq!(
        execution.memory.read(DATA, 5).unwrap(),
        [0xef, 0xcd, 0xab, 0x89, 0xef]
    );
    assert_eq!(
        &execution.state.registers[2..5],
        &[0x89, 0x89ab, 0xffff_ff89]
    );

    let words = [0xec41_0b10, 0xec53_2b10, 0xe12f_ff1e];
    let image = synthetic_image(&words);
    let program = make_program(
        &image,
        vec![
            instruction(
                0,
                words[0],
                arm::Opcode::Vmov,
                vec![
                    arm::Operand::Vfp {
                        index: 0,
                        double: true,
                    },
                    r(0),
                    r(1),
                ],
            ),
            instruction(
                1,
                words[1],
                arm::Opcode::Vmov,
                vec![
                    r(2),
                    r(3),
                    arm::Operand::Vfp {
                        index: 0,
                        double: true,
                    },
                ],
            ),
            instruction(2, words[2], arm::Opcode::Bx, vec![r(14)]),
        ],
    );
    let mut initial = state();
    initial.registers[0] = 0x0123_4567;
    initial.registers[1] = 0x89ab_cdef;
    initial.fpscr = 0x0100_0000;
    let result =
        arm::execute_callback(&program, memory(&image), initial, 1, 20, &mut NoHost).unwrap();
    assert_eq!(result.state.vfp[0], 0x89ab_cdef_0123_4567);
    assert_eq!(&result.state.registers[2..4], &[0x0123_4567, 0x89ab_cdef]);
    assert_eq!(result.state.fpscr, 0x0100_0000);
}

#[test]
fn unsupported_stale_unmapped_unaligned_and_budget_failures_are_errors() {
    let image = synthetic_image(&[0xe591_0000, 0xe12f_ff1e]);
    let valid = make_program(
        &image,
        vec![
            instruction(0, 0xe591_0000, arm::Opcode::Ldr, vec![r(0), mem(0)]),
            instruction(1, 0xe12f_ff1e, arm::Opcode::Bx, vec![r(14)]),
        ],
    );
    let mut initial = state();
    initial.registers[1] = DATA;
    let mut stale = valid.clone();
    stale.instructions[0].bytes[0] ^= 1;
    assert!(
        arm::execute_callback(&stale, memory(&image), initial.clone(), 1, 20, &mut NoHost)
            .unwrap_err()
            .contains("stale")
    );
    let mut gap = valid.clone();
    gap.instructions[0].opcode = arm::Opcode::Unsupported;
    assert!(
        arm::execute_callback(&gap, memory(&image), initial.clone(), 1, 20, &mut NoHost)
            .unwrap_err()
            .contains("unsupported")
    );
    let mut missing = valid.clone();
    missing.instructions.remove(0);
    assert!(arm::execute_callback(
        &missing,
        memory(&image),
        initial.clone(),
        1,
        20,
        &mut NoHost
    )
    .unwrap_err()
    .contains("missing normalized"));
    let mut bad_identity = valid.clone();
    bad_identity.image_sha256 = "0".repeat(64);
    assert!(arm::execute_callback(
        &bad_identity,
        memory(&image),
        initial.clone(),
        1,
        20,
        &mut NoHost
    )
    .unwrap_err()
    .contains("identity"));
    initial.registers[1] = DATA + 1;
    assert!(
        arm::execute_callback(&valid, memory(&image), initial.clone(), 1, 20, &mut NoHost)
            .unwrap_err()
            .contains("unaligned")
    );
    initial.registers[1] = 0x7777_0000;
    assert!(
        arm::execute_callback(&valid, memory(&image), initial, 1, 20, &mut NoHost)
            .unwrap_err()
            .contains("unmapped")
    );
    let image = synthetic_image(&[0xeaff_fffe]);
    let looping = make_program(
        &image,
        vec![instruction(0, 0xeaff_fffe, arm::Opcode::B, vec![imm(CODE)])],
    );
    assert!(
        arm::execute_callback(&looping, memory(&image), state(), 1, 3, &mut NoHost)
            .unwrap_err()
            .contains("budget")
    );
    let mut mem = memory(&image);
    assert!(mem.write_u32(CODE, 0).is_err());
    assert!(mem.read(DATA + 4095, 2).is_err());
    assert!(arm::GuestMemory::from_relocated(
        &image,
        &[arm::GuestRegion {
            address: DATA,
            flags: 6,
            bytes: Vec::new(),
            memory_bytes: 64 * 1024 * 1024
        }]
    )
    .unwrap_err()
    .contains("64 MiB"));
    assert!(arm::GuestMemory::from_relocated(
        &image,
        &[arm::GuestRegion {
            address: CODE,
            flags: 6,
            bytes: Vec::new(),
            memory_bytes: 4
        }]
    )
    .is_err());
}
