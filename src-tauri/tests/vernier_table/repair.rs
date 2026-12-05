use std::collections::HashMap;
use std::path::{Path, PathBuf};

use app_lib::format::effect_project::EFFECT_PROJECT_COMMAND_POOL;
use app_lib::format::param_bin_format::{
    build_param_binary, ParamBinaryFile, ParamBinaryHeader, PARAM_BIN_MAGIC,
};
use app_lib::format::param_entry_schema::{expected_field_specs_ordered, ParamCommandPool};
use app_lib::format::unit_model_control_repair::plan_unit_model_control_repair;
use app_lib::format::vernier_table::VERNIER_TABLE_COMMAND_POOL;
use serde_json::{json, Value};

fn empty_table(pool: ParamCommandPool) -> Vec<u8> {
    build_param_binary(&ParamBinaryFile {
        header: ParamBinaryHeader {
            magic: PARAM_BIN_MAGIC,
            unk_04: 0,
            file_size: 0,
            unk_0c: 0,
            entry_count: 0,
            commands_count: pool.len() as u32,
            entry_size: 4 * pool.len() as u32,
            unk_1c: 0,
        },
        field_specs: expected_field_specs_ordered(pool),
        entry_ids: Vec::new(),
        entries_raw: Vec::new(),
        trailing_data: Vec::new(),
    })
    .unwrap()
}

fn fixture() -> (PathBuf, Value, HashMap<PathBuf, Vec<u8>>) {
    let manifest = PathBuf::from("workspace/unit_structure.json");
    let controls = [
        "shell_demo.shl",
        "vernier_table_demo.bin",
        "effect_project_demo.bin",
    ];
    let indices = [129, 130, 152];
    let urls = controls.map(|name| format!(".\\unit\\0\\{name}"));
    let doc = json!({
        "Name": "demo",
        "Magic": 10,
        "SubFileData": [
            { "index": 0, "fileIndex": indices[0], "fileType": ".bin", "fileUrl": urls[0], "fileBaseName": "shell_demo", "extra": 12 },
            { "index": 1, "fileIndex": indices[1], "fileType": ".bin", "fileUrl": urls[1], "fileBaseName": "vernier_table_demo" },
            { "index": 2, "fileIndex": indices[2], "fileType": ".bin", "fileUrl": urls[2], "fileBaseName": "effect_project_demo" },
        ],
        "SubFileStructure": [
            { "type": "Folder", "folderCount": 3 },
            { "type": "Item", "fileIndex": 130, "Name": "vernier_table_demo", "originalFileIndex": 130, "unk3": 99 },
            { "type": "Item", "fileIndex": 152, "Name": "effect_project_demo", "originalFileIndex": 152 },
            { "type": "Item", "fileIndex": 129, "Name": "shell_demo", "originalFileIndex": 129 },
            { "type": "EndMark", "endMarkCount": 1 },
        ],
        "SubFileParseStructure": {"name": "0", "children": [{"name": "130"}]},
    });
    let bytes = [
        empty_table(EFFECT_PROJECT_COMMAND_POOL),
        b"SHLL\x64\0\0\0\0\0\0\0\0\0\0\0".to_vec(),
        empty_table(VERNIER_TABLE_COMMAND_POOL),
    ];
    let files = controls
        .into_iter()
        .zip(bytes)
        .map(|(name, data)| (Path::new("workspace/unit/0").join(name), data))
        .collect();
    (manifest, doc, files)
}

#[test]
fn control_repair_rotates_payloads_and_preserves_native_manifest_records() {
    let (manifest, original, mut files) = fixture();
    let bytes = serde_json::to_vec(&original).unwrap();
    let plan = plan_unit_model_control_repair(&manifest, &bytes, |p| {
        files.get(p).cloned().ok_or_else(|| p.display().to_string())
    })
    .unwrap();
    assert_eq!(plan.file_count(), 3);
    plan.apply(|p, data| {
        files.insert(p.to_path_buf(), data.to_vec());
        Ok(())
    })
    .unwrap();

    let mut expected = original.clone();
    for (index, (name, ext)) in [
        ("effect_project_demo", "bin"),
        ("shell_demo", "shl"),
        ("vernier_table_demo", "bin"),
    ]
    .into_iter()
    .enumerate()
    {
        expected["SubFileData"][index]["fileUrl"] = json!(format!(".\\unit\\0\\{name}.{ext}"));
        expected["SubFileData"][index]["fileBaseName"] = json!(name);
    }
    expected["SubFileStructure"][1]["Name"] = json!("shell_demo");
    expected["SubFileStructure"][2]["Name"] = json!("vernier_table_demo");
    expected["SubFileStructure"][3]["Name"] = json!("effect_project_demo");
    let repaired: Value = serde_json::from_slice(&files[&manifest]).unwrap();
    assert_eq!(repaired, expected);
    let named = |file: &str| &files[&Path::new("workspace/unit/0").join(file)];
    assert_eq!(
        named("effect_project_demo.bin"),
        &empty_table(EFFECT_PROJECT_COMMAND_POOL)
    );
    assert!(named("shell_demo.shl").starts_with(b"SHLL"));
    assert_eq!(
        named("vernier_table_demo.bin"),
        &empty_table(VERNIER_TABLE_COMMAND_POOL)
    );

    let second = plan_unit_model_control_repair(&manifest, &files[&manifest], |p| {
        files.get(p).cloned().ok_or_else(|| p.display().to_string())
    })
    .unwrap();
    assert_eq!(second.file_count(), 0);
}

#[test]
fn control_repair_rolls_back_payloads_when_manifest_replacement_fails() {
    let (manifest, structure, mut files) = fixture();
    let bytes = serde_json::to_vec(&structure).unwrap();
    files.insert(manifest.clone(), bytes.clone());
    let before = files.clone();
    let plan = plan_unit_model_control_repair(&manifest, &bytes, |p| {
        files.get(p).cloned().ok_or_else(|| p.display().to_string())
    })
    .unwrap();
    let error = plan
        .apply(|p, data| {
            if p == manifest {
                return Err("simulated manifest replacement failure".to_string());
            }
            files.insert(p.to_path_buf(), data.to_vec());
            Ok(())
        })
        .unwrap_err();
    assert!(
        error.contains("simulated manifest replacement failure"),
        "{error}"
    );
    assert_eq!(files, before);
}

#[test]
fn control_repair_rejects_a_manifest_path_to_another_package() {
    let (manifest, mut structure, files) = fixture();
    structure["SubFileData"][0]["fileUrl"] = json!(".\\different-unit\\0\\shell_demo.shl");
    let error =
        plan_unit_model_control_repair(&manifest, &serde_json::to_vec(&structure).unwrap(), |p| {
            files.get(p).cloned().ok_or_else(|| p.display().to_string())
        })
        .err()
        .expect("cross-package paths must be rejected");
    assert!(error.contains("outside"), "{error}");
}
