//! Public structural reflection checks. Shader bodies stay in ignored local data.
use app_lib::format::force_dxbc::{parse_dxbc, parse_dxbc_signatures, DxbcStage};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn string(bytes: &mut Vec<u8>, value: &[u8]) -> u32 {
    let offset = bytes.len() as u32;
    bytes.extend_from_slice(value);
    bytes.push(0);
    offset
}

fn rdef(stage: u32) -> Vec<u8> {
    let mut r = vec![0u8; 192];
    let target = match stage {
        0 => 0xffff,
        1 => 0xfffe,
        2 => 0x4753,
        3 => 0x4853,
        4 => 0x4453,
        5 => 0x4353,
        _ => unreachable!(),
    };
    for (at, value) in [
        (0, 1),
        (4, 92),
        (8, 1),
        (12, 60),
        (16, (target << 16) | 0x500),
        (32, 60),
        (36, 24),
        (40, 32),
        (44, 40),
        (48, 36),
        (52, 12),
    ] {
        put(&mut r, at, value);
    }
    r[28..32].copy_from_slice(b"RD11");
    let resource = string(&mut r, b"data");
    let buffer = string(&mut r, b"Params");
    let variable = string(&mut r, b"value");
    let creator = string(&mut r, b"reflection-test");
    for (at, value) in [
        (24, creator),
        (60, resource),
        (64, 5),
        (68, 6),
        (72, 1),
        (76, 16),
        (80, 0),
        (84, 1),
        (92, buffer),
        (96, 1),
        (100, 116),
        (104, 16),
        (116, variable),
        (120, 0),
        (124, 4),
        (132, 156),
    ] {
        put(&mut r, at, value);
    }
    r
}
fn container(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut output = vec![0u8; 32 + chunks.len() * 4];
    output[..4].copy_from_slice(b"DXBC");
    put(&mut output, 20, 1);
    put(&mut output, 28, chunks.len() as u32);
    for (index, (tag, bytes)) in chunks.iter().enumerate() {
        while output.len() & 3 != 0 {
            output.push(0);
        }
        let at = output.len() as u32;
        put(&mut output, 32 + index * 4, at);
        output.extend_from_slice(*tag);
        output.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        output.extend_from_slice(bytes);
    }
    let size = output.len() as u32;
    put(&mut output, 24, size);
    output
}
fn program(stage: u32, body: &[u32]) -> Vec<u8> {
    let mut tokens = vec![(stage << 16) | 0x50, (body.len() + 2) as u32];
    tokens.extend_from_slice(body);
    words(&tokens)
}
fn shader(stage: u32, r: Vec<u8>, body: &[u32]) -> Vec<u8> {
    container(&[(b"RDEF", r), (b"SHEX", program(stage, body))])
}
const GROUP: [u32; 4] = [0x0400009b, 8, 1, 1];

#[test]
fn all_fifty_five_original_blobs_match_independent_reflection_corpus() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("dxbc-reflection-fixture.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required DXBC corpus missing: {}",
            path.display()
        );
        return;
    }
    let corpus: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(corpus["schema"], "force-dxbc-reflection-corpus-v1");
    let rows = corpus["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 55);
    let mut counts = [0usize; 2];
    let mut resources = 0;
    let mut buffers = 0;
    let mut variables = 0;
    for row in rows {
        let bytes = fs::read(row["path"].as_str().unwrap()).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            row["sha256"].as_str().unwrap()
        );
        assert_eq!(bytes.len() as u64, row["bytes"].as_u64().unwrap());
        let reflected = parse_dxbc(&bytes).unwrap_or_else(|e| panic!("{}: {e}", row["name"]));
        assert_eq!(
            serde_json::to_value(&reflected).unwrap(),
            row["expected"],
            "{}",
            row["name"]
        );
        match reflected.stage {
            DxbcStage::Compute => {
                counts[0] += 1;
                assert!(reflected.thread_group.is_some());
            }
            DxbcStage::Pixel => {
                counts[1] += 1;
                assert_eq!(reflected.thread_group, None);
            }
            _ => panic!("unexpected fixture stage"),
        }
        resources += reflected.resources.len();
        buffers += reflected.constant_buffers.len();
        variables += reflected
            .constant_buffers
            .iter()
            .map(|b| b.variables.len())
            .sum::<usize>();
    }
    assert_eq!(counts, [44, 11]);
    assert_eq!((resources, buffers, variables), (482, 342, 476));
}

#[test]
fn synthetic_framing_preserves_profiles_custom_data_and_extended_headers() {
    // The custom payload resembles a group declaration; its length skips it.
    // The final standard record exercises a two-token extension chain. These
    // are framing tests, not executable-opcode or operand-grammar validation.
    let body = [
        53, 6, 0x0400009b, 33, 33, 33, 0x0400009b, 8, 1, 1, 0x83000000, 0x80000001, 1,
    ];
    let reflected = parse_dxbc(&shader(5, rdef(5), &body)).unwrap();
    assert_eq!(reflected.thread_group, Some([8, 1, 1]));
    assert_eq!(reflected.instruction_count, 3);
    assert_eq!(reflected.token_count, 15);
    assert_eq!(reflected.resources[0].samples, 16);
    assert_eq!(reflected.constant_buffers[0].name, "Params");
    assert_eq!(reflected.constant_buffers[0].variables[0].size, 4);
    for (id, stage) in [
        (0, DxbcStage::Pixel),
        (1, DxbcStage::Vertex),
        (2, DxbcStage::Geometry),
        (3, DxbcStage::Hull),
        (4, DxbcStage::Domain),
    ] {
        let reflected = parse_dxbc(&shader(id, rdef(id), &[])).unwrap();
        assert_eq!(reflected.stage, stage);
        assert_eq!(reflected.thread_group, None);
    }
    let mut sentinel = rdef(5);
    put(&mut sentinel, 76, u32::MAX);
    let reflected = parse_dxbc(&shader(5, sentinel, &GROUP)).unwrap();
    assert_eq!(reflected.resources[0].samples, u32::MAX);
}

#[test]
fn malformed_container_and_reflection_metadata_fail_before_amplification() {
    let good = shader(5, rdef(5), &GROUP);
    assert!(parse_dxbc(&good).is_ok());
    for size in [0, 3, 20, 31, 39, good.len() - 1] {
        assert!(parse_dxbc(&good[..size]).is_err());
    }
    assert!(parse_dxbc(&vec![0u8; 8 * 1024 * 1024 + 1]).is_err());
    for (at, value) in [
        (20, 2),
        (24, u32::MAX),
        (28, 65),
        (32, u32::MAX),
        (32, 41),
        (32, 0),
    ] {
        let mut b = good.clone();
        put(&mut b, at, value);
        assert!(parse_dxbc(&b).is_err(), "container field{at}={value}");
    }
    let first = u32::from_le_bytes(good[32..36].try_into().unwrap());
    let mut duplicate = good.clone();
    put(&mut duplicate, 36, first);
    assert!(parse_dxbc(&duplicate).is_err());
    let mut length = good.clone();
    put(&mut length, first as usize + 4, u32::MAX);
    assert!(parse_dxbc(&length).is_err());
    assert!(parse_dxbc(&container(&[
        (b"RDEF", rdef(5)),
        (b"RDEF", rdef(5)),
        (b"SHEX", program(5, &GROUP))
    ]))
    .is_err());
    assert!(parse_dxbc(&container(&[
        (b"RDEF", rdef(5)),
        (b"SHDR", program(5, &GROUP)),
        (b"SHEX", program(5, &GROUP))
    ]))
    .is_err());
    assert!(parse_dxbc(&container(&[(b"DXIL", vec![0; 8])])).is_err());
    assert!(parse_dxbc(&container(&[(b"SHEX", program(5, &GROUP))])).is_err());
    assert!(parse_dxbc(&container(&[(b"RDEF", rdef(5))])).is_err());
    for (at, value) in [
        (0, 65),
        (8, 65),
        (4, u32::MAX),
        (12, u32::MAX),
        (4, 60),
        (96, 1025),
        (120, u32::MAX),
        (124, 17),
        (80, u32::MAX),
        (84, 0),
        (60, 0),
        (16, 0xffff0500),
        (44, 24),
        (132, u32::MAX),
    ] {
        let mut r = rdef(5);
        put(&mut r, at, value);
        assert!(
            parse_dxbc(&shader(5, r, &GROUP)).is_err(),
            "RDEF field{at}={value}"
        );
    }
    let mut name = rdef(5);
    let at = string(&mut name, &[b'x'; 129]);
    put(&mut name, 60, at);
    assert!(parse_dxbc(&shader(5, name, &GROUP)).is_err());
    let mut name = rdef(5);
    let at = string(&mut name, &[0xc3, 0xa9]);
    put(&mut name, 60, at);
    assert!(parse_dxbc(&shader(5, name, &GROUP)).is_err());
    let mut name = rdef(5);
    let at = name.len() as u32;
    name.extend_from_slice(b"abcd");
    put(&mut name, 60, at);
    assert!(parse_dxbc(&shader(5, name, &GROUP)).is_err());
}

#[test]
fn malformed_instruction_lengths_chains_and_thread_groups_are_rejected() {
    for body in [
        vec![],
        vec![0],
        vec![0x7f000000],
        vec![53],
        vec![53, 1],
        vec![53, u32::MAX],
        vec![0x81000000],
        vec![0x82000000, 0x80000001],
        vec![0x0300009b, 1, 1],
        vec![0x0400089b, 1, 1, 1],
        vec![0x0400009b, 0, 1, 1],
        vec![0x0400009b, 1024, 2, 1],
        vec![0x0400009b, 1, 1, 65],
        vec![0x0400009b, u32::MAX, u32::MAX, u32::MAX],
        vec![0x0400009b, 1, 1, 1, 0x0400009b, 1, 1, 1],
    ] {
        assert!(
            parse_dxbc(&shader(5, rdef(5), &body)).is_err(),
            "bad token body {body:?}"
        );
    }
    assert!(parse_dxbc(&shader(0, rdef(0), &GROUP)).is_err());
    let mut tokens = program(5, &GROUP);
    put(&mut tokens, 4, u32::MAX);
    assert!(parse_dxbc(&container(&[(b"RDEF", rdef(5)), (b"SHEX", tokens)])).is_err());
    let mut tokens = program(5, &GROUP);
    put(&mut tokens, 0, 0x00050051);
    assert!(parse_dxbc(&container(&[(b"RDEF", rdef(5)), (b"SHEX", tokens)])).is_err());
}

fn signature_chunk(rows: &[(&[u8], u32, u32, u32, u32, u8, u8)]) -> Vec<u8> {
    let mut result = vec![0; 8 + rows.len() * 24];
    put(&mut result, 0, rows.len() as u32);
    put(&mut result, 4, 8);
    for (index, &(semantic, semantic_index, system, component, register, mask, rw)) in
        rows.iter().enumerate()
    {
        let name = string(&mut result, semantic);
        let at = 8 + index * 24;
        for (field, value) in [
            (0, name),
            (4, semantic_index),
            (8, system),
            (12, component),
            (16, register),
        ] {
            put(&mut result, at + field, value);
        }
        result[at + 20] = mask;
        result[at + 21] = rw;
    }
    result
}

fn signature_shader(stage: u32, input: Vec<u8>, output: Vec<u8>) -> Vec<u8> {
    container(&[
        (b"RDEF", rdef(stage)),
        (b"SHEX", program(stage, &[])),
        (b"ISGN", input),
        (b"OSGN", output),
    ])
}

#[test]
fn legacy_signatures_preserve_types_masks_and_stage_specific_mask_meaning() {
    let input = signature_chunk(&[
        (b"TEXCOORD", 0, 0, 3, 0, 3, 1),
        (b"TEXCOORD", 1, 0, 3, 0, 12, 0),
        (b"SV_InstanceID", 0, 8, 1, 1, 1, 1),
    ]);
    // Never-written output bits may be outside the allocated component mask.
    let output = signature_chunk(&[(b"COLOR", 0, 0, 3, 0, 3, 12)]);
    for (stage, expected) in [
        (0, DxbcStage::Pixel),
        (1, DxbcStage::Vertex),
        (2, DxbcStage::Geometry),
        (3, DxbcStage::Hull),
        (4, DxbcStage::Domain),
    ] {
        let reflected =
            parse_dxbc_signatures(&signature_shader(stage, input.clone(), output.clone())).unwrap();
        assert_eq!(reflected.stage, expected);
        assert_eq!(reflected.input.len(), 3);
        assert_eq!(reflected.input[0].semantic, "TEXCOORD");
        assert_eq!(reflected.input[1].semantic_index, 1);
        assert_eq!(reflected.input[1].mask, 12);
        assert_eq!(reflected.input[1].read_write_mask, 0);
        assert_eq!(reflected.input[2].component_type, 1);
        assert_eq!(reflected.input[2].system_value, 8);
        assert_eq!(reflected.output[0].mask, 3);
        assert_eq!(reflected.output[0].read_write_mask, 12);
        assert!(reflected
            .input
            .iter()
            .chain(&reflected.output)
            .all(|p| p.stream == 0));
        assert_eq!(reflected.clone(), reflected);
    }
    let depth = signature_chunk(&[(b"SV_Depth", 0, 65, 3, u32::MAX, 1, 14)]);
    assert!(parse_dxbc_signatures(&signature_shader(0, signature_chunk(&[]), depth)).is_ok());
    let compute = parse_dxbc_signatures(&shader(5, rdef(5), &GROUP)).unwrap();
    assert_eq!(compute.stage, DxbcStage::Compute);
    assert!(compute.input.is_empty() && compute.output.is_empty());
    assert!(parse_dxbc_signatures(&shader(1, rdef(1), &[])).is_err());
}

#[test]
fn malformed_legacy_signatures_fail_on_ranges_names_enums_and_aliases() {
    let good = signature_chunk(&[(b"POSITION", 0, 0, 3, 0, 7, 7)]);
    let empty = signature_chunk(&[]);
    let check = |input: Vec<u8>| {
        assert!(parse_dxbc_signatures(&signature_shader(1, input, empty.clone())).is_err());
    };
    for length in [0, 7, 8, 31, good.len() - 1] {
        check(good[..length].to_vec());
    }
    for (offset, value) in [
        (0, 129),
        (0, u32::MAX),
        (4, 0),
        (4, 12),
        (8, 0),
        (8, 31),
        (8, u32::MAX),
        (16, 17),
        (16, 69),
        (16, u32::MAX),
        (20, 0),
        (20, 4),
        (20, u32::MAX),
        (24, 32),
        (24, u32::MAX),
    ] {
        let mut bad = good.clone();
        put(&mut bad, offset, value);
        check(bad);
    }
    for (offset, value) in [(28, 0), (28, 16), (29, 8), (29, 128), (30, 1), (31, 1)] {
        let mut bad = good.clone();
        bad[offset] = value;
        check(bad);
    }
    for name in [
        &b""[..],
        &b"9BAD"[..],
        &b"TEX COORD"[..],
        &b"bad\x01name"[..],
        &b"\xc3\xa9"[..],
        &[b'x'; 129][..],
    ] {
        check(signature_chunk(&[(name, 0, 0, 3, 0, 7, 7)]));
    }
    // Same spelling/index remains ambiguous even at a different register.
    check(signature_chunk(&[
        (b"POSITION", 0, 0, 3, 0, 7, 7),
        (b"position", 0, 0, 3, 1, 7, 7),
    ]));
    check(signature_chunk(&[
        (b"A", 0, 0, 3, 0, 3, 1),
        (b"B", 0, 0, 3, 0, 2, 0),
    ]));
    for tag in [b"ISG1", b"ISG5", b"OSG1", b"OSG5", b"PSG1"] {
        let bytes = container(&[
            (b"RDEF", rdef(1)),
            (b"SHEX", program(1, &[])),
            (b"ISGN", good.clone()),
            (b"OSGN", empty.clone()),
            (tag, empty.clone()),
        ]);
        assert!(parse_dxbc_signatures(&bytes)
            .unwrap_err()
            .contains("unsupported"));
    }
    for tag in [b"ISGN", b"OSGN"] {
        let bytes = container(&[
            (b"RDEF", rdef(1)),
            (b"SHEX", program(1, &[])),
            (b"ISGN", good.clone()),
            (b"OSGN", empty.clone()),
            (tag, empty.clone()),
        ]);
        assert!(parse_dxbc_signatures(&bytes).is_err());
    }
    let mut truncated = signature_shader(1, good, empty);
    // Container framing remains the existing parser's responsibility.
    put(&mut truncated, 44, u32::MAX);
    assert!(parse_dxbc_signatures(&truncated).is_err());
}

#[test]
fn original_model_and_corpus_signatures_match_microsoft_native_reflection() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("signature-native-reflection.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required native signature corpus missing"
        );
        return;
    }
    let corpus: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(corpus["schema"], 1);
    let rows = corpus["programs"].as_array().unwrap();
    assert_eq!(rows.len(), 56);
    assert_eq!(corpus["program_count"], rows.len());
    let mut model_vs = false;
    let mut model_ps = false;
    let mut native_parameters = 0;
    let mut normalizations = 0;
    for row in rows {
        let bytes = fs::read(row["path"].as_str().unwrap()).unwrap();
        assert_eq!(bytes.len() as u64, row["bytes"].as_u64().unwrap());
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            row["sha256"].as_str().unwrap()
        );
        let signatures =
            parse_dxbc_signatures(&bytes).unwrap_or_else(|e| panic!("{}: {e}", row["name"]));
        assert_eq!(
            serde_json::to_value(&signatures).unwrap(),
            row["expected"],
            "{}",
            row["name"]
        );
        for (direction, parameters) in
            [("input", &signatures.input), ("output", &signatures.output)]
        {
            let native = row["native"][direction].as_array().unwrap();
            assert_eq!(parameters.len(), native.len());
            native_parameters += native.len();
            for (index, (parameter, descriptor)) in parameters.iter().zip(native).enumerate() {
                assert_eq!(parameter.semantic, descriptor["semantic"].as_str().unwrap());
                for (actual, field) in [
                    (parameter.semantic_index, "semantic_index"),
                    (parameter.component_type, "component_type"),
                    (parameter.register, "register"),
                    (u32::from(parameter.mask), "mask"),
                    (u32::from(parameter.read_write_mask), "read_write_mask"),
                    (parameter.stream, "stream"),
                ] {
                    assert_eq!(u64::from(actual), descriptor[field].as_u64().unwrap());
                }
                let native_system = descriptor["system_value"].as_u64().unwrap();
                if native_system != u64::from(parameter.system_value) {
                    assert_eq!(direction, "output");
                    assert_eq!(parameter.semantic, "SV_TARGET");
                    assert_eq!((parameter.system_value, native_system), (0, 64));
                    let witnesses = row["normalizations"].as_array().unwrap();
                    assert!(witnesses.iter().any(|witness| {
                        witness["direction"] == direction
                            && witness["index"] == index
                            && witness["field"] == "system_value"
                            && witness["raw"] == 0
                            && witness["native"] == 64
                    }));
                    normalizations += 1;
                }
            }
        }
        if row["name"] == "efxDrawModelVS" {
            model_vs = true;
            assert_eq!(signatures.stage, DxbcStage::Vertex);
            assert_eq!(signatures.input.len(), 8);
            assert_eq!(signatures.output.len(), 4);
            let color = signatures
                .input
                .iter()
                .find(|p| p.semantic == "COLOR")
                .unwrap();
            assert_eq!(
                (color.component_type, color.mask, color.read_write_mask),
                (3, 15, 15)
            );
            let unused = signatures
                .input
                .iter()
                .find(|p| p.semantic == "BINORMAL")
                .unwrap();
            assert_eq!((unused.mask, unused.read_write_mask), (7, 0));
        }
        if row["name"] == "efxDrawModelPS" {
            model_ps = true;
            assert_eq!(signatures.stage, DxbcStage::Pixel);
            let uv = signatures
                .input
                .iter()
                .find(|p| p.semantic == "TEXCOORD" && p.semantic_index == 1)
                .unwrap();
            assert_eq!((uv.component_type, uv.mask, uv.read_write_mask), (3, 15, 3));
        }
    }
    assert!(model_vs && model_ps);
    assert_eq!(native_parameters, 75);
    assert_eq!(normalizations, 11);
    assert_eq!(corpus["native_parameter_count"], native_parameters);
    assert_eq!(corpus["raw_native_difference_count"], normalizations);
}
