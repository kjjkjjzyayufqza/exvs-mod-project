//! Saved/defined native continuation state; volatile call effects are excluded.
use app_lib::format::{
    force_arm as arm, force_arm_continuation as continuation, force_arm_decode as decode,
    force_native_reloc as reloc,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn evidence() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    if !root.join("force-libc-continuation-oracle.json").is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required continuation oracle missing"
        );
        return None;
    }
    Some(root)
}
fn read(root: &std::path::Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(root.join(name)).unwrap()).unwrap()
}
fn n(value: &Value) -> u32 {
    u32::try_from(value.as_u64().unwrap()).unwrap()
}

fn attest_inputs(root: &std::path::Path, fixture: &Value) {
    let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let survey_bytes = fs::read(root.join("force-libc-continuation-survey.json")).unwrap();
    assert_eq!(digest(&survey_bytes), fixture["survey_sha256"]);
    let survey: Value = serde_json::from_slice(&survey_bytes).unwrap();
    assert_eq!(
        survey["corresponding_selected_export_bytes_identical"],
        true
    );
    assert_eq!(
        digest(&fs::read(survey["sources"][0]["path"].as_str().unwrap()).unwrap()),
        fixture["source_sha256"]
    );
    assert_eq!(
        digest(&fs::read(root.join("arm-native-session-fixture.json")).unwrap()),
        fixture["driver_inputs"]["source_fixture_sha256"]
    );
    assert_eq!(
        digest(&fs::read(root.join("reloc-fixture.json")).unwrap()),
        fixture["driver_inputs"]["relocation_fixture_sha256"]
    );
}

#[test]
fn actual_libc_bytes_match_saved_buffer_and_defined_restoration() {
    let Some(root) = evidence() else { return };
    let fixture = read(&root, "force-libc-continuation-oracle.json");
    attest_inputs(&root, &fixture);
    assert_eq!(fixture["case_count"], 32);
    for case in fixture["cases"].as_array().unwrap() {
        let initial: arm::CpuState = serde_json::from_value(case["initial"].clone()).unwrap();
        let mut current: arm::CpuState = serde_json::from_value(case["current"].clone()).unwrap();
        let native: arm::CpuState =
            serde_json::from_value(case["native_restored"].clone()).unwrap();
        let expected: Vec<u8> = serde_json::from_value(case["saved_bytes"].clone()).unwrap();
        let saved = continuation::LibcJumpBuffer::capture(&initial, n(&case["cookie"]));
        assert_eq!(saved.to_bytes().as_slice(), expected);
        assert_eq!(
            continuation::LibcJumpBuffer::from_bytes(&expected).unwrap(),
            saved
        );
        let previous = current.clone();
        let transfer = saved.restore_saved_state(
            &mut current,
            n(&case["cookie"]),
            n(&case["requested_value"]),
        );
        assert_eq!(current.registers[0], native.registers[0]);
        assert_eq!(current.registers[4..12], native.registers[4..12]);
        assert_eq!(current.registers[13..15], native.registers[13..15]);
        assert_eq!(current.vfp, native.vfp);
        assert_eq!(current.fpscr, native.fpscr);
        assert_eq!(transfer.return_pointer & !1, native.registers[15]);
        assert_eq!(transfer.return_pointer & 1 != 0, native.thumb);
        assert_eq!(current.registers[1..4], previous.registers[1..4]);
        assert_eq!(current.registers[12], previous.registers[12]);
        assert_eq!(current.registers[15], previous.registers[15]);
        assert_eq!(current.thumb, previous.thumb);
        assert_eq!(
            serde_json::to_value(current.nzcv).unwrap(),
            serde_json::to_value(previous.nzcv).unwrap()
        );
    }
}

fn empty_image() -> reloc::RelocatedImage {
    reloc::RelocatedImage {
        image_sha256: "0".repeat(64),
        module_name: "continuation-fixture".into(),
        module_nid: 0,
        module_relocation_records: 0,
        module_relocation_patches: 0,
        segments: Vec::new(),
        patches: Vec::new(),
        imports: Vec::new(),
    }
}

#[test]
fn strict_buffer_and_guest_memory_boundaries_preserve_data_on_failure() {
    use continuation::{LibcJumpBuffer, LIBC_JUMP_BUFFER_BYTES};
    for length in [0, 4, 104, 107, 109, 512] {
        assert!(LibcJumpBuffer::from_bytes(&vec![0; length]).is_err());
    }
    let mut state = arm::CpuState::default();
    state.registers[13] = 0x20001000;
    state.registers[14] = 0x30000001;
    state.fpscr = 0x01400010;
    let saved = LibcJumpBuffer::capture(&state, 0xa5123456);
    let mut memory = arm::GuestMemory::from_relocated(
        &empty_image(),
        &[
            arm::GuestRegion {
                address: 0x1000,
                flags: 6,
                bytes: vec![0xa5; 128],
                memory_bytes: 128,
            },
            arm::GuestRegion {
                address: 0x2000,
                flags: 4,
                bytes: vec![0x5a; 128],
                memory_bytes: 128,
            },
        ],
    )
    .unwrap();
    let before = memory.read(0x1000, 128).unwrap().to_vec();
    assert!(saved.write_guest(&mut memory, 0x1001).is_err());
    assert!(saved.write_guest(&mut memory, 0x1018).is_err());
    assert!(saved.write_guest(&mut memory, 0x2000).is_err());
    assert!(LibcJumpBuffer::read_guest(&memory, 0xfffffff0).is_err());
    assert_eq!(memory.read(0x1000, 128).unwrap(), before);
    saved.write_guest(&mut memory, 0x1004).unwrap();
    assert_eq!(LibcJumpBuffer::read_guest(&memory, 0x1004).unwrap(), saved);
    assert_eq!(memory.read(0x1000, 4).unwrap(), &[0xa5; 4]);
    assert_eq!(
        memory
            .read(0x1004 + LIBC_JUMP_BUFFER_BYTES as u32, 16)
            .unwrap(),
        &[0xa5; 16]
    );
    let mut restored = state.clone();
    let transfer = saved.restore_saved_state(&mut restored, 0, 0);
    assert_ne!(transfer.stack_pointer, state.registers[13]);
    assert_ne!(transfer.return_pointer, state.registers[14]);
    assert_eq!(transfer.return_value, 1);
}

struct ResumingHost {
    cookie: u32,
    events: Vec<Value>,
}
impl arm::Host for ResumingHost {
    fn trap(
        &mut self,
        request: &arm::TrapRequest,
        state: &mut arm::CpuState,
        memory: &mut arm::GuestMemory,
    ) -> Result<arm::TrapResponse, String> {
        match &request.kind {
            arm::TrapKind::Import {
                library_nid,
                symbol_nid,
                ..
            } => {
                if *library_nid != 0xbe43bb07 {
                    return Err("unproved non-libc import".into());
                }
                let args = state.registers;
                match *symbol_nid {
                    0x50b326ce => {
                        self.events
                            .push(json!({"operation":"setjmpCapture","arguments":[args[0]]}));
                        continuation::LibcJumpBuffer::capture(state, self.cookie)
                            .write_guest(memory, args[0])?;
                        state.registers[0] = 0;
                    }
                    0x2d81c8c8 => {
                        self.events.push(
                            json!({"operation":"longjmpResume","arguments":[args[0],args[1]]}),
                        );
                        continuation::LibcJumpBuffer::read_guest(memory, args[0])?
                            .restore_saved_state(state, self.cookie, args[1]);
                    }
                    0x6dc1f0d8 => {
                        if args[2] > 65536 {
                            return Err("fixture memset exceeds budget".into());
                        }
                        self.events
                            .push(json!({"operation":"memset","arguments":args[..3]}));
                        memory.write(args[0], &vec![args[1] as u8; args[2] as usize])?;
                    }
                    _ => return Err("unproved libc import".into()),
                }
            }
            arm::TrapKind::Service { vector_index, .. } => {
                let count = state.registers[2] as usize;
                if count > 25 {
                    return Err("fixture service argv exceeds budget".into());
                }
                let args: Vec<_> = memory
                    .read(state.registers[3], count * 4)?
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                self.events.push(
                    json!({"operation":"serviceZero","vectorIndex":vector_index,"arguments":args,
                    "owner":state.registers[0],"callContext":state.registers[1]}),
                );
                state.registers[0] = 0;
            }
            arm::TrapKind::Return => return Err("return is owned by guest executor".into()),
        }
        Ok(arm::TrapResponse::Return)
    }
}

#[test]
fn actual_source_drivers_return_through_restored_continuations_and_match_live_data() {
    let Some(root) = evidence() else { return };
    let fixture = read(&root, "force-libc-continuation-oracle.json");
    let sessions = read(&root, "arm-native-session-fixture.json");
    let relocations = read(&root, "reloc-fixture.json");
    attest_inputs(&root, &fixture);
    assert_eq!(fixture["source_driver_cases"], 4);
    assert_eq!(fixture["source_driver_resume_cases"], 2);
    assert_eq!(fixture["source_driver_control_cases"], 2);
    for case in fixture["driver_cases"].as_array().unwrap() {
        let group = sessions["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["label"] == case["module"])
            .unwrap();
        let row = relocations["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["label"] == case["relocation_case"])
            .unwrap();
        let image = reloc::load_relocated_elf(
            &fs::read(row["elf"].as_str().unwrap()).unwrap(),
            &serde_json::from_value::<Vec<reloc::SegmentPlacement>>(row["placements"].clone())
                .unwrap(),
            &serde_json::from_value::<Vec<reloc::ImportBinding>>(row["bindings"].clone()).unwrap(),
        )
        .unwrap();
        assert_eq!(image.image_sha256, group["imageSha256"]);
        let regions =
            serde_json::from_value::<Vec<arm::GuestRegion>>(case["regions"].clone()).unwrap();
        let mut memory = arm::GuestMemory::from_relocated(&image, &regions).unwrap();
        for write in case["initial_writes"].as_array().unwrap() {
            memory
                .write(
                    n(&write["address"]),
                    &serde_json::from_value::<Vec<u8>>(write["bytes"].clone()).unwrap(),
                )
                .unwrap();
        }
        let callbacks = [arm::Callback {
            index: 0,
            entry_address: n(&case["entry_address"]),
            this_adjustment: 0,
            virtual_offset: None,
        }];
        let mut host = ResumingHost {
            cookie: n(&case["cookie"]),
            events: Vec::new(),
        };
        let result = decode::execute_native_callback(
            &image,
            &callbacks,
            &serde_json::from_value::<Vec<arm::Trap>>(group["traps"].clone()).unwrap(),
            memory,
            serde_json::from_value(case["initial"].clone()).unwrap(),
            0,
            50000,
            &mut host,
        )
        .unwrap();
        let expected: arm::CpuState = serde_json::from_value(case["native_final"].clone()).unwrap();
        assert!(
            matches!(result.execution.halt, arm::HaltReason::Returned(value) if value == expected.registers[0])
        );
        assert_eq!(
            result.execution.state.registers[4..12],
            expected.registers[4..12]
        );
        assert_eq!(result.execution.state.registers[13], expected.registers[13]);
        assert_eq!(result.execution.state.vfp, expected.vfp);
        assert_eq!(result.execution.state.fpscr, expected.fpscr);
        assert_eq!(host.events, *case["events"].as_array().unwrap());
        for check in case["live_memory_checks"].as_array().unwrap() {
            let bytes: Vec<u8> = serde_json::from_value(check["bytes"].clone()).unwrap();
            assert_eq!(
                result
                    .execution
                    .memory
                    .read(n(&check["address"]), bytes.len())
                    .unwrap(),
                bytes,
                "{} live data",
                case["module"]
            );
        }
    }
}

#[test]
fn all_registered_source_drivers_match_original_libc_resumption_oracle() {
    let Some(root) = evidence() else { return };
    let fixture = read(&root, "force-libc-all-driver-oracle.json");
    let source = read(&root, "arm-all-driver-fixture.json");
    let relocations = read(&root, "reloc-fixture.json");
    for (name, digest) in fixture["inputs_sha256"].as_object().unwrap() {
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(root.join(name)).unwrap())),
            digest.as_str().unwrap()
        );
    }
    assert_eq!(fixture["callbacks_attempted"], 373);
    assert_eq!(fixture["terminal_drivers"], 373);
    assert_eq!(fixture["explicit_budget_drivers"], 0);
    assert_eq!(fixture["drivers_with_actual_native_longjmp"], 107);
    let mut compared = 0;
    for native_group in fixture["groups"].as_array().unwrap() {
        let group = source["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["label"] == native_group["label"])
            .unwrap();
        let row = relocations["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["label"] == group["relocationCase"])
            .unwrap();
        let image = reloc::load_relocated_elf(
            &fs::read(row["elf"].as_str().unwrap()).unwrap(),
            &serde_json::from_value::<Vec<reloc::SegmentPlacement>>(row["placements"].clone())
                .unwrap(),
            &serde_json::from_value::<Vec<reloc::ImportBinding>>(row["bindings"].clone()).unwrap(),
        )
        .unwrap();
        assert_eq!(image.image_sha256, native_group["image_sha256"]);
        let regions =
            serde_json::from_value::<Vec<arm::GuestRegion>>(group["regions"].clone()).unwrap();
        let traps = serde_json::from_value::<Vec<arm::Trap>>(group["traps"].clone()).unwrap();
        for native in native_group["records"].as_array().unwrap() {
            let record = group["records"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["callbackIndex"] == native["callbackIndex"])
                .unwrap();
            let mut memory = arm::GuestMemory::from_relocated(&image, &regions).unwrap();
            for write in group["baselineWrites"].as_array().unwrap() {
                memory
                    .write(
                        n(&write["address"]),
                        &serde_json::from_value::<Vec<u8>>(write["bytes"].clone()).unwrap(),
                    )
                    .unwrap();
            }
            for (phase, entry) in [("context", "contextBuilder"), ("driver", "driver")] {
                let mut host = ResumingHost {
                    cookie: n(&native["cookie"]),
                    events: Vec::new(),
                };
                let callbacks = [arm::Callback {
                    index: 0,
                    entry_address: n(&group["vtable"][entry]),
                    this_adjustment: 0,
                    virtual_offset: None,
                }];
                let result = decode::execute_native_callback(
                    &image,
                    &callbacks,
                    &traps,
                    memory,
                    serde_json::from_value(record[phase]["initial"].clone()).unwrap(),
                    0,
                    50000,
                    &mut host,
                )
                .unwrap_or_else(|e| {
                    panic!(
                        "{} callback{} {phase}: {e}",
                        group["label"], native["callbackIndex"]
                    )
                });
                let expected: arm::CpuState =
                    serde_json::from_value(native[phase]["state"].clone()).unwrap();
                assert!(
                    matches!(result.execution.halt, arm::HaltReason::Returned(value) if value == expected.registers[0]),
                    "{} callback{} {phase} outcome",
                    group["label"],
                    native["callbackIndex"]
                );
                assert_eq!(
                    result.execution.state.registers[4..12],
                    expected.registers[4..12]
                );
                assert_eq!(result.execution.state.registers[13], expected.registers[13]);
                assert_eq!(result.execution.state.vfp, expected.vfp);
                assert_eq!(result.execution.state.fpscr, expected.fpscr);
                assert_eq!(
                    host.events,
                    *native[phase]["events"].as_array().unwrap(),
                    "{} callback{} {phase} events",
                    group["label"],
                    native["callbackIndex"]
                );
                memory = result.execution.memory;
            }
            for check in native["live_memory_checks"].as_array().unwrap() {
                let actual = Sha256::digest(
                    memory
                        .read(n(&check["address"]), n(&check["length"]) as usize)
                        .unwrap(),
                );
                assert_eq!(
                    format!("{actual:x}"),
                    check["sha256"].as_str().unwrap(),
                    "{} callback{} live data",
                    group["label"],
                    native["callbackIndex"]
                );
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 373);
}
