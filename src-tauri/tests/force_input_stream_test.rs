//! Generic stream effects compare directly to bounded original OB instructions.
//! Private PE/oracle fixtures are not game files shipped in the repository.
use app_lib::format::force_input_stream::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

fn mappings() -> Vec<Vec<u32>> {
    (0..INPUT_ROWS)
        .map(|row| {
            (0..INPUT_MAP_BITS)
                .map(|bit| {
                    (bit as u32 + row as u32 * 17 + 1)
                        .wrapping_mul(0x9e37_79b9)
                        .rotate_left((bit % 31) as u32)
                })
                .collect()
        })
        .collect()
}

fn initial() -> InputHistory {
    let mut state = InputHistory::default();
    for (r, row) in state.rows.iter_mut().enumerate() {
        for (i, word) in row.iter_mut().enumerate() {
            *word = 0xa5a5_1234_0000_0000 | ((r as u64) << 16) | i as u64;
        }
    }
    state
}

fn reads(state: &InputHistory, counter: u32, row: u32) -> Vec<Value> {
    [0, row]
        .into_iter()
        .map(|r| {
            json!({"row":r,"readCounter":counter,"raw":state.read(r,counter).unwrap(),
                   "mask":state.mode_zero_mask(r,counter).unwrap()})
        })
        .collect()
}

fn internal(name: &str, state: InputHistory, counter: u32, samples: Vec<DeviceSample>) -> Value {
    let maps = mappings();
    let mut expected = state.clone();
    expected.publish_internal(counter, &maps, &samples).unwrap();
    let row = samples.first().map_or(7, |s| s.row);
    json!({"name":name,"kind":"internal","initialHistory":state,"expectedHistory":expected,
           "writeCounter":counter,"mappings":maps,"samples":samples,
           "reads":reads(&expected,counter,row)})
}

fn external(name: &str, state: InputHistory, counter: u32, blocks: Vec<InputBlock>) -> Value {
    let mut expected = state.clone();
    let mut remaining = blocks.clone();
    let mut next = counter;
    let effect = expected.import_external(&mut next, &mut remaining).unwrap();
    json!({"name":name,"kind":"external","initialHistory":state,"expectedHistory":expected,
           "nextCounter":counter,"expectedNextCounter":next,"blocks":blocks,
           "expectedBlocks":remaining,"expectedEffect":effect,"reads":reads(&expected,counter,7)})
}

fn block(type_word: u32, bytes: &[u8]) -> InputBlock {
    InputBlock {
        type_word,
        bytes: bytes.to_vec(),
    }
}

fn cases() -> Vec<Value> {
    let mut out = Vec::new();
    for bit in 0..43 {
        out.push(internal(
            &format!("raw-onehot-{bit}"),
            initial(),
            250 + bit,
            vec![DeviceSample {
                row: bit % 8,
                facts: DeviceFacts {
                    buttons: 1u64 << bit,
                    ..Default::default()
                },
            }],
        ));
    }
    out.push(internal(
        "overlap-duplicates-high-bit",
        initial(),
        256,
        vec![
            DeviceSample {
                row: 2,
                facts: DeviceFacts {
                    buttons: u64::MAX,
                    ..Default::default()
                },
            },
            DeviceSample {
                row: 7,
                facts: DeviceFacts {
                    buttons: 0x1234,
                    ..Default::default()
                },
            },
            DeviceSample {
                row: 2,
                facts: DeviceFacts {
                    buttons: 1u64 << 63,
                    ..Default::default()
                },
            },
        ],
    ));
    let analog = [
        ("negative-directions", [-1.0f32, -1.0, 0.0, 0.0]),
        ("positive-directions", [1.0, 1.0, 0.0, 0.0]),
        ("signed-zero", [-0.0, -0.0, -0.0, -0.0]),
        ("radius-equal", [0.0, 0.0, 0.3, 0.0]),
        ("radius-above", [0.0, 0.0, f32::from_bits(0x3e99_999b), 0.0]),
        ("radius-below", [0.0, 0.0, f32::from_bits(0x3e99_9999), 0.0]),
        ("quiet-nans", [f32::NAN, f32::NAN, f32::NAN, 1.0]),
        (
            "infinities",
            [f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY, 0.0],
        ),
    ];
    for (name, [x, y, rx, ry]) in analog {
        out.push(internal(
            name,
            initial(),
            255,
            vec![DeviceSample {
                row: 3,
                facts: DeviceFacts {
                    left_x_bits: x.to_bits(),
                    left_y_bits: y.to_bits(),
                    right_x_bits: rx.to_bits(),
                    right_y_bits: ry.to_bits(),
                    ..Default::default()
                },
            }],
        ));
    }
    for (name, last, counter) in [
        ("past-guard", 10, 9),
        ("counter-max", 0, u32::MAX),
        ("counter-wrap-guard", u32::MAX, 0),
    ] {
        let mut state = initial();
        state.last_counter = last;
        out.push(internal(
            name,
            state,
            counter,
            vec![DeviceSample {
                row: 7,
                facts: DeviceFacts {
                    buttons: u64::MAX,
                    ..Default::default()
                },
            }],
        ));
    }
    out.push(internal("no-configured-devices", initial(), 123, vec![]));
    out.push(external(
        "full-then-short-prefix",
        initial(),
        255,
        vec![
            block(0, &[1, 2, 3, 4, 5, 6, 7, 8]),
            block(0, &[0xab]),
            block(0, &[0xcd, 0xef]),
        ],
    ));
    out.push(external(
        "short-first-zero-prefix",
        initial(),
        256,
        vec![block(0, &[0xfe])],
    ));
    out.push(external(
        "max-block-length",
        initial(),
        1,
        vec![block(0, &[0x55; 64])],
    ));
    out.push(external(
        "skip-unready-oversize",
        initial(),
        10,
        vec![
            block(7, &[1, 2, 3]),
            block(0, &[0x66; 65]),
            block(0, &[0xff; 8]),
        ],
    ));
    out.push(external(
        "empty-stops-before-later",
        initial(),
        10,
        vec![block(0, &[]), block(0, &[0xff; 8])],
    ));
    out.push(external(
        "skip-before-empty",
        initial(),
        10,
        vec![block(1, &[1]), block(0, &[]), block(0, &[2])],
    ));
    let mut guarded = initial();
    guarded.last_counter = 10;
    out.push(external(
        "guarded-copy-retains-prefix",
        guarded,
        9,
        vec![block(0, &[1, 2, 3, 4, 5, 6, 7, 8]), block(0, &[9])],
    ));
    out.push(external(
        "unsigned-counter-wrap",
        initial(),
        u32::MAX,
        vec![
            block(0, &[0xff; 8]),
            block(0, &[0x11; 8]),
            block(0, &[0x22]),
        ],
    ));
    out.push(external(
        "no-ready-block",
        initial(),
        10,
        vec![block(1, &[1]), block(0, &[0; 65])],
    ));
    for (read, write, offset) in [
        (0, 0, 0),
        (10, 10, 0),
        (10, 11, 0),
        (255, 256, 4),
        (u32::MAX, u32::MAX, 0),
        (u32::MAX, 1, 1),
        (0, u32::MAX, u32::MAX),
    ] {
        let timeline = InputTimeline {
            read_counter: read,
            write_counter: write,
            lookahead: offset,
        };
        let mut expected = timeline;
        expected.advance();
        let state = initial();
        out.push(
            json!({"name":format!("timeline-{read}-{write}-{offset}"),"kind":"timeline",
            "initialHistory":state,"expectedHistory":state,"timeline":timeline,
            "expectedTimeline":expected,"reads":reads(&state,read,7)}),
        );
    }
    out
}

#[test]
fn malformed_stream_inputs_reject_before_mutation() {
    let mut state = initial();
    let before = state.clone();
    let mut maps = mappings();
    maps[7].pop();
    assert!(state.publish_internal(0, &maps, &[]).is_err());
    assert_eq!(state, before);
    assert!(state.read(8, 0).is_err());
    assert!(map_device(&DeviceFacts::default(), &[]).is_err());
    state.rows[0].pop();
    let mut next = 0;
    let mut blocks = vec![block(0, &[1])];
    assert!(state.import_external(&mut next, &mut blocks).is_err());
    assert_eq!(next, 0);
    assert_eq!(blocks, vec![block(0, &[1])]);
}

#[test]
fn original_ob_producers_and_keyed_consumer_match_generic_stream() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let oracle = root.join("input-native-stream-oracle.py");
    if !oracle.is_file() || !PathBuf::from("E:/OBHK0.3_v27/vsac27_Release.exe").is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required OB stream fixture absent"
        );
        eprintln!("Original OB stream fixture absent; native gate skipped");
        return;
    }
    let cases = cases();
    let fixture = root.join("input-native-stream-fixture.json");
    std::fs::write(
        &fixture,
        serde_json::to_vec(&json!({"cases":cases})).unwrap(),
    )
    .unwrap();
    let mut command = Command::new("python");
    command.arg(&oracle).arg(&fixture);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .expect("run bounded original OB stream oracle");
    let log = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    std::fs::write(root.join("input-native-stream-oracle.log"), &log).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&log));
    let proof: Value = serde_json::from_slice(
        &std::fs::read(root.join("input-native-stream-result.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(proof["status"], "PASS");
    assert_eq!(proof["cases"].as_array().unwrap().len(), cases.len());
    assert!(proof["originalInstructions"].as_u64().unwrap() > 25_000);
    assert!(proof["mappedNativePages"].as_u64().unwrap() <= 32);
}
