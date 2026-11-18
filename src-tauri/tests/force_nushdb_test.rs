//! Authored resource checks for EXVS Mod Project; game bytes stay in local evidence.
use app_lib::format::force_nushdb::{
    build_force_nushdb, effective_shader_name, parse_force_nushdb, NativeShaderMode,
    NativeShaderStage, NushdbProgram,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use ssbh_lib::formats::shdr::Shdr;
use std::{fs, io::Cursor, path::PathBuf};

fn evidence() -> PathBuf {
    std::env::var_os("FORCE_RESEARCH_EVIDENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let repository = option_env!("CARGO_MANIFEST_DIR")
                .map(|value| PathBuf::from(value).parent().unwrap().to_path_buf())
                .unwrap_or_else(|| {
                    PathBuf::from(file!())
                        .ancestors()
                        .nth(3)
                        .expect("absolute standalone test source")
                        .to_path_buf()
                });
            repository.join("local-note/force-nz999-port/evidence")
        })
}

fn read(name: &str) -> Value {
    serde_json::from_slice(&fs::read(evidence().join(name)).unwrap()).unwrap()
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn canonical() -> (Value, Vec<Vec<u8>>) {
    let oracle = read("nushdb-contract-canonical-native.json");
    assert_eq!(oracle["status"], "PASS");
    let inputs = oracle["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            let bytes = fs::read(member["path"].as_str().unwrap()).unwrap();
            assert_eq!(digest(&bytes), member["sha256"]);
            bytes
        })
        .collect();
    (oracle, inputs)
}

#[test]
fn actual_resources_match306_records_and_original_descriptor_names() {
    let (oracle, inputs) = canonical();
    let mut checked = 0;
    for (member_index, bytes) in inputs.iter().enumerate() {
        let parsed = parse_force_nushdb(bytes).unwrap();
        let rows = oracle["members"][member_index]["rows"].as_array().unwrap();
        assert_eq!(parsed.entries.len(), rows.len());
        for (index, entry) in parsed.entries.iter().enumerate() {
            let row = &rows[index];
            assert_eq!(entry.name, row["name"].as_str().unwrap());
            assert_eq!(entry.record_offset as u64, row["recordOffset"]);
            assert_eq!(entry.name_offset as u64, row["nameOffset"]);
            assert_eq!(entry.bytecode_offset as u64, row["binaryOffset"]);
            assert_eq!(entry.bytecode_bytes as u64, row["binarySize"]);
            assert_eq!(entry.stage.code(), row["nativeStage"]);
            assert_eq!(entry.mode.code(), row["modeWord"]);
            assert_eq!(digest(entry.bytecode), row["binarySha256"]);
            assert_eq!(entry.reserved, [0; 16]);
            let native = oracle["native"]["actualCases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["memberIndex"] == member_index && case["recordIndex"] == index)
                .unwrap();
            assert_eq!(entry.effective_name, native["name"]);
            checked += 1;
        }
    }
    assert_eq!(checked, 306);
}

#[test]
fn existing_ssbh_writer_preserves_supported_stages_and_all_three_modes() {
    let (_, inputs) = canonical();
    let parsed: Vec<_> = inputs
        .iter()
        .map(|bytes| parse_force_nushdb(bytes).unwrap())
        .collect();
    let mut owned = Vec::new();
    for stage in [
        NativeShaderStage::Vertex,
        NativeShaderStage::Geometry,
        NativeShaderStage::Pixel,
        NativeShaderStage::Compute,
    ] {
        let source = parsed
            .iter()
            .flat_map(|resource| &resource.entries)
            .find(|entry| entry.stage == stage)
            .unwrap();
        for mode in [
            NativeShaderMode::Direct,
            NativeShaderMode::Debug,
            NativeShaderMode::Optimized,
        ] {
            owned.push((
                format!("force_writer_stage{}_mode{}", stage.code(), mode.code()),
                stage,
                mode,
                source.bytecode,
            ));
        }
    }
    let programs: Vec<_> = owned
        .iter()
        .map(|(name, stage, mode, code)| NushdbProgram {
            name,
            stage: *stage,
            mode: *mode,
            bytecode: code,
        })
        .collect();
    let bytes = build_force_nushdb(&programs).unwrap();
    let parsed = parse_force_nushdb(&bytes).unwrap();
    let Shdr::V12 { shaders } = Shdr::read(&mut Cursor::new(&bytes)).unwrap();
    assert_eq!(shaders.elements.len(), 12);
    for ((program, entry), independent) in programs.iter().zip(parsed.entries).zip(shaders.elements)
    {
        assert_eq!(entry.name, program.name);
        assert_eq!(entry.stage, program.stage);
        assert_eq!(entry.mode, program.mode);
        assert_eq!(entry.bytecode, program.bytecode);
        assert_eq!(independent.name.to_str().unwrap(), program.name);
        assert_eq!(independent.shader_stage as u32, program.stage.code());
        assert_eq!(independent.unk3, program.mode.code());
        assert_eq!(independent.shader_binary.elements, program.bytecode);
        assert_eq!(independent.binary_size as usize, program.bytecode.len());
    }
}

#[test]
fn generated_reference_programs_produce_a_provenance_bound_resource_candidate() {
    let gate = read("force-generated-u8-program-supervised-gate.json");
    let receipt = &gate["receipts"][0];
    let folder = evidence().join(receipt["folder"].as_str().unwrap());
    for (name, expected) in receipt["files_sha256"].as_object().unwrap() {
        assert_eq!(digest(&fs::read(folder.join(name)).unwrap()), *expected);
    }
    let result: Value =
        serde_json::from_slice(&fs::read(folder.join("u8-program-result.json")).unwrap()).unwrap();
    let vs_identity = read("model-render-vs-identity.json");
    let vertex = fs::read(vs_identity["vs_blob"]["path"].as_str().unwrap()).unwrap();
    assert_eq!(digest(&vertex), vs_identity["vs_blob"]["sha256"]);
    assert_eq!(digest(&vertex), result["original_vs_sha256"]);
    let main: app_lib::format::force_effect_program::CompiledProgram =
        serde_json::from_value(result["compiled"].clone()).unwrap();
    let alternate: app_lib::format::force_effect_program::CompiledProgram =
        serde_json::from_value(result["alternate_compiled"].clone()).unwrap();
    assert_eq!(digest(&main.bytecode), result["bytecode_sha256"]);
    assert_eq!(
        digest(&alternate.bytecode),
        result["alternate_bytecode_sha256"]
    );
    let programs = [
        NushdbProgram {
            name: "force_reference_modelVS",
            stage: NativeShaderStage::Vertex,
            mode: NativeShaderMode::Direct,
            bytecode: &vertex,
        },
        NushdbProgram {
            name: "force_reference_u8_evenPS",
            stage: NativeShaderStage::Pixel,
            mode: NativeShaderMode::Direct,
            bytecode: &main.bytecode,
        },
        NushdbProgram {
            name: "force_reference_u8_half_upPS",
            stage: NativeShaderStage::Pixel,
            mode: NativeShaderMode::Direct,
            bytecode: &alternate.bytecode,
        },
    ];
    let bytes = build_force_nushdb(&programs).unwrap();
    let parsed = parse_force_nushdb(&bytes).unwrap();
    let artifact = evidence().join("nushdb-generated-u8-reference.nushdb");
    fs::write(&artifact, &bytes).unwrap();
    let metadata = json!({
        "schema":"force-generated-reference-nushdb-v1",
        "status":"PASS",
        "artifact":{"path":artifact,"bytes":bytes.len(),"sha256":digest(&bytes)},
        "entries":parsed.entries,
        "inputGateSha256":digest(&fs::read(evidence().join("force-generated-u8-program-supervised-gate.json")).unwrap()),
        "inputGateLibrarySha256":gate["library_sha256"],
        "sourceResultSha256":digest(&fs::read(folder.join("u8-program-result.json")).unwrap()),
        "sourceMainHlslSha256":result["source_sha256"],
        "sourceAlternateHlslSha256":result["alternate_source_sha256"],
        "originalVsSha256":result["original_vs_sha256"],
        "originalVsB0Bytes":272,
        "generatedPsB0Bytes":16,
        "separateStageBindingRequired":true,
        "compilerOrGraphicsExecutedThisTest":false,
        "nativeRegistrationProved":false,
        "nativeDeviceExecuted":false,
        "sourceStorageLifetimeProved":false,
        "fullActualEffectsConverted":0,
        "deploymentReady":false,
        "inGameAccepted":false
    });
    fs::write(
        evidence().join("nushdb-generated-u8-reference.json"),
        serde_json::to_vec_pretty(&metadata).unwrap(),
    )
    .unwrap();
    assert_eq!(metadata["entries"].as_array().unwrap().len(), 3);
}

#[test]
fn malformed_and_nonportable_inputs_are_rejected_without_native_calls() {
    let (_, inputs) = canonical();
    let resource = parse_force_nushdb(&inputs[0]).unwrap();
    let entry = &resource.entries[0];
    let base = |name, mode| NushdbProgram {
        name,
        stage: NativeShaderStage::Compute,
        mode,
        bytecode: entry.bytecode,
    };
    assert!(build_force_nushdb(&[
        base("force_duplicate", NativeShaderMode::Debug),
        base("force_duplicate", NativeShaderMode::Optimized),
    ])
    .unwrap_err()
    .contains("unsuffixed provider key"));
    assert!(build_force_nushdb(&[
        base("force_collision", NativeShaderMode::Optimized),
        base("force_collision:Opt", NativeShaderMode::Direct),
    ])
    .is_err());
    assert!(effective_shader_name(&"x".repeat(64), NativeShaderMode::Optimized).is_err());
    assert!(effective_shader_name("embedded\0name", NativeShaderMode::Direct).is_err());
    assert!(effective_shader_name("non_ascii_é", NativeShaderMode::Direct).is_err());
    for (field, value) in [
        (24, u64::MAX),
        (32, 1025),
        (entry.record_offset, 1),
        (entry.record_offset + 16, 1),
        (entry.record_offset + 24, 99),
        (entry.record_offset + 32, 1u64 << 32),
    ] {
        let mut corrupt = inputs[0].clone();
        corrupt[field..field + 8].copy_from_slice(&value.to_le_bytes());
        assert!(parse_force_nushdb(&corrupt).is_err(), "field{field}");
    }
    for (field, value) in [
        (20, 0u32),
        (entry.record_offset + 8, 4),
        (entry.record_offset + 12, 3),
    ] {
        let mut corrupt = inputs[0].clone();
        corrupt[field..field + 4].copy_from_slice(&value.to_le_bytes());
        assert!(parse_force_nushdb(&corrupt).is_err(), "field{field}");
    }
    let empty = build_force_nushdb(&[]).unwrap();
    assert!(parse_force_nushdb(&empty).unwrap().entries.is_empty());
}
