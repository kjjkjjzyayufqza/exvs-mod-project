//! Effect-folder imports keep a structure the reference packer packs correctly: `SubFileData`
//! grouped by type and numbered by position, tree items following their rows, and an imported
//! model folder listing skeleton, mesh, model, joint table (`fhm2d_pack_order`).

use std::fs;
use std::path::{Path, PathBuf};

use app_lib::format::effect_folder::{import_effect_file, import_effect_model_folder};
use app_lib::format::fhm2d::SubFileStructureEntry;
use app_lib::format::fhm2d_pack_order::check_structure_for_packer;
use serde_json::{json, Value};

const PACK: &str = "eff_pack";

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn efxbn_bytes() -> Vec<u8> {
    let mut bytes = b"EFXB".to_vec();
    bytes.resize(0x20, 0);
    bytes
}

/// A pack shaped like `000common_001`: `0/0` holds one colour map and one EFXBN.
fn write_pack(dir: &Path) -> (PathBuf, PathBuf) {
    let root = dir.join(PACK);
    write(&root.join("0/0/eff_a.nutexb"), b"tex");
    write(&root.join("0/0/eff_a.efxbn"), &efxbn_bytes());
    let row = |index: usize, file_type: &str, name: &str| {
        json!({ "index": index, "fileType": file_type, "fileIndex": index, "fileUrl": format!(".\\{PACK}\\0\\0\\{name}"), "fileBaseName": "eff_a" })
    };
    let item = |index: usize, unk2: &str| {
        json!({ "type": "Item", "unk1": "00000000", "fileIndex": index, "unk2": unk2, "unk2_1": 0, "unk3": 7, "unk4": 0, "originalFileIndex": index })
    };
    let folder = |count: usize, unk1: &str| {
        json!({ "type": "Folder", "unk1": unk1, "folderCount": count, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 })
    };
    let structure = json!({
        "Name": PACK,
        "HashName": "0x0000ABCD",
        "Magic": 30,
        "Fhm2dTotalCount": 2,
        "UnkCount": 3,
        "SubFileData": [row(0, ".nutexb", "eff_a.nutexb"), row(1, ".efxbn", "eff_a.efxbn")],
        "SubFileStructure": [
            folder(1, "00000000"),
            folder(2, "01000000"),
            item(0, "01000000"),
            item(1, "00000000"),
            { "type": "EndMark", "endMarkCount": 2 }
        ],
    });
    let structure_path = dir.join(format!("{PACK}_structure.json"));
    fs::write(&structure_path, serde_json::to_string_pretty(&structure).unwrap()).unwrap();
    (root, structure_path)
}

fn url_name(rows: &[Value], file_index: i32) -> String {
    rows[file_index as usize]["fileUrl"].as_str().unwrap().rsplit('\\').next().unwrap().to_string()
}

#[test]
fn imports_keep_rows_grouped_by_type_and_models_in_load_order() {
    let temp = tempfile::tempdir().unwrap();
    let (root, structure_path) = write_pack(temp.path());
    let source = temp.path().join("source");
    write(&source.join("eff_b.nutexb"), b"tex");
    write(&source.join("eff_c.efxbn"), &efxbn_bytes());
    for name in ["eff_m.numdlb", "eff_m.jnttbl", "eff_m__maya__.numshb", "eff_m__maya__.nusktb"] {
        write(&source.join("eff_m").join(name), if name.ends_with(".jnttbl") { b"" } else { b"data" });
    }
    let root_text = root.to_string_lossy().to_string();
    let structure_text = structure_path.to_string_lossy().to_string();
    let file = |path: PathBuf, kind: &str, hash: i32| {
        import_effect_file(&root_text, Some(&structure_text), Some(&path.to_string_lossy()), kind, hash, None).unwrap();
    };
    file(source.join("eff_b.nutexb"), "nutexb", 11);
    import_effect_model_folder(&root_text, Some(&structure_text), Some(&source.join("eff_m").to_string_lossy()), 12, Some("eff_m"))
        .unwrap();
    file(source.join("eff_c.efxbn"), "efxbn", 13);

    let document: Value = serde_json::from_str(&fs::read_to_string(&structure_path).unwrap()).unwrap();
    check_structure_for_packer(&document).unwrap();
    let rows = document["SubFileData"].as_array().unwrap().clone();
    let types: Vec<&str> = rows.iter().map(|row| row["fileType"].as_str().unwrap()).collect();
    assert_eq!(types, [".nutexb", ".nutexb", ".nusktb", ".numshb", ".numdlb", ".efxbn", ".bin", ".efxbn"]);

    let tree: Vec<SubFileStructureEntry> = serde_json::from_value(document["SubFileStructure"].clone()).unwrap();
    let items: Vec<(String, String)> = tree
        .iter()
        .filter_map(|entry| match entry {
            SubFileStructureEntry::Item { file_index, unk2, .. } => Some((unk2[..2].to_string(), url_name(&rows, *file_index))),
            _ => None,
        })
        .collect();
    let expected = [
        ("01", "eff_a.nutexb"),
        ("01", "eff_b.nutexb"),
        ("10", "eff_m__maya__.nusktb"),
        ("30", "eff_m__maya__.numshb"),
        ("40", "eff_m.numdlb"),
        ("50", "eff_m.jnttbl"),
        ("00", "eff_a.efxbn"),
        ("00", "eff_c.efxbn"),
    ];
    let expected: Vec<(String, String)> = expected.iter().map(|(kind, name)| (kind.to_string(), name.to_string())).collect();
    assert_eq!(items, expected, "registration order with every item pointing at its own row");
}
