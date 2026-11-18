//! Plan §12 fixtures for effect-folder validation and repack routing.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use app_lib::format::effect_folder::{
    commit_effect_pack_output, repack_effect_folder_from_structure,
    structure_should_use_effect_folder_repack, validate_effect_folder_for_repack,
    write_efxbn_file, EFFECT_FOLDER_COMMON_PACK_NAME, EfxbnSummary,
};
use app_lib::format::fhm2d_pack_order::check_packed_layout;
use app_lib::nutexb_lib::{image_to_nutexb, read_nutexb_info};
use crc32fast::hash as crc32_hash;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde_json::json;
use ssbh_data::mesh_data::{AttributeData, MeshData, MeshObjectData, VectorData};

const OB_MAGIC: [u8; 4] = [0xB9, 0xB7, 0xB2, 0xCD];
const META_OFFSET: usize = 0x30;
const TYPE_TABLE_OFFSET: usize = 0x24;
const TYPE_RECORD_SIZE: usize = 0x20;
const SUB_ENTRY_HEADER_SIZE: usize = 0x28;

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn write_plausible_nutexb(dir: &Path, stem: &str) {
    fs::create_dir_all(dir).unwrap();
    let png = dir.join(format!("{stem}.png"));
    let out = dir.join(format!("{stem}.nutexb"));
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
    img.save(&png).unwrap();
    image_to_nutexb(
        png.to_str().unwrap(),
        out.to_str().unwrap(),
        stem,
        "BC7RgbaUnorm",
        false,
    )
    .unwrap();
    read_nutexb_info(out.to_str().unwrap()).unwrap();
}

fn efxbn_header_only() -> Vec<u8> {
    let mut bytes = b"EFXB".to_vec();
    bytes.resize(0x20, 0);
    bytes[0x04..0x08].copy_from_slice(&2u32.to_le_bytes());
    bytes[0x08..0x0c].copy_from_slice(&0x20u32.to_le_bytes());
    bytes
}

/// One block, one bound colour map at `texture_id`, optional model id at `nudHandle`.
fn efxbn_sampling(texture_id: i32, model_id: i32) -> Vec<u8> {
    let model_control_offset = 0x18 + 0x370;
    let file_size = model_control_offset + 0xb8;
    let mut bytes = vec![0u8; file_size];
    bytes[0..4].copy_from_slice(b"EFXB");
    bytes[0x04..0x08].copy_from_slice(&2u32.to_le_bytes());
    bytes[0x08..0x0c].copy_from_slice(&(file_size as u32).to_le_bytes());
    bytes[0x0c..0x10].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
    bytes[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    let block = 0x18usize;
    bytes[block + 0x28..block + 0x2c].copy_from_slice(&1u32.to_le_bytes());
    bytes[block + 0x140..block + 0x144].copy_from_slice(&model_id.to_le_bytes());
    bytes[block + 0x150..block + 0x154].copy_from_slice(&0i32.to_le_bytes());
    bytes[block + 0x154..block + 0x158].copy_from_slice(&(-1i32).to_le_bytes());
    bytes[model_control_offset..model_control_offset + 4].copy_from_slice(&1u32.to_le_bytes());
    bytes[model_control_offset + 4..model_control_offset + 8]
        .copy_from_slice(&texture_id.to_le_bytes());
    bytes
}

fn efxbn_with_animation(animation_id: i32) -> Vec<u8> {
    let mut bytes = efxbn_sampling(0, 0);
    bytes[0x18 + 0x290..0x18 + 0x294].copy_from_slice(&animation_id.to_le_bytes());
    bytes
}

fn efxbn_lookup_index_equals_file_index(lookup: u32) -> Vec<u8> {
    let mut bytes = efxbn_sampling(0, 0);
    let block = 0x18usize;
    bytes[block + 0x20..block + 0x24].copy_from_slice(&1u32.to_le_bytes());
    bytes[block + 0x24..block + 0x28].copy_from_slice(&lookup.to_le_bytes());
    bytes
}

fn top_folder() -> serde_json::Value {
    json!({ "type": "Folder", "folderCount": 1, "unk1": "00000000", "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 })
}

fn inner_folder(item_count: i32) -> serde_json::Value {
    json!({ "type": "Folder", "folderCount": item_count, "unk1": "00000000", "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 })
}

fn effect_pack_tree(items: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    let count = items.len() as i32;
    std::iter::once(top_folder())
        .chain(std::iter::once(inner_folder(count)))
        .chain(items)
        .chain([json!({ "type": "EndMark", "endMarkCount": 2 })])
        .collect()
}

fn single_efxbn_tree(file_index: i32, unk3: i32) -> Vec<serde_json::Value> {
    effect_pack_tree(vec![item(file_index, "00000000", unk3)])
}

fn minimal_structure(
    dir: &Path,
    pack_name: &str,
    rows: Vec<serde_json::Value>,
    tree: Vec<serde_json::Value>,
) -> (PathBuf, PathBuf) {
    let root = dir.join(pack_name);
    let structure = dir.join(format!("{pack_name}_structure.json"));
    let structure_json = json!({
        "Name": pack_name,
        "HashName": "0x0000ABCD",
        "Magic": 30,
        "Fhm2dTotalCount": rows.len(),
        "UnkCount": tree.len(),
        "SubFileData": rows,
        "SubFileStructure": tree,
    });
    fs::write(&structure, serde_json::to_string_pretty(&structure_json).unwrap()).unwrap();
    (root, structure)
}

fn row(index: usize, file_type: &str, rel: &str) -> serde_json::Value {
    json!({
        "index": index,
        "fileType": file_type,
        "fileIndex": index,
        "fileUrl": format!(".\\{rel}"),
        "fileBaseName": Path::new(rel).file_stem().unwrap().to_string_lossy(),
    })
}

fn item(index: i32, unk2: &str, unk3: i32) -> serde_json::Value {
    json!({
        "type": "Item",
        "unk1": "00000000",
        "fileIndex": index,
        "unk2": unk2,
        "unk2_1": 0,
        "unk3": unk3,
        "unk4": 0,
        "originalFileIndex": index,
    })
}

fn model_folder(items: Vec<serde_json::Value>, model_hash: i32) -> Vec<serde_json::Value> {
    vec![
        json!({
            "type": "Folder",
            "unk1": "00000000",
            "folderCount": 1,
            "unk2": "00000000",
            "unk2_1": 0,
            "unk3": 2,
            "unk4": 0,
            "unk5": model_hash,
            "unk6": 0,
        }),
        json!({
            "type": "Folder",
            "unk1": "00000000",
            "folderCount": items.len() as i32,
            "unk2": "00000000",
            "unk2_1": 0,
            "unk3": 0,
            "unk4": 0,
            "unk5": 0,
            "unk6": 0,
        }),
    ]
    .into_iter()
    .chain(items)
    .chain([json!({ "type": "EndMark", "endMarkCount": 2 })])
    .collect()
}

fn write_effect_mesh(path: &Path) {
    use glam::{Vec2, Vec3, Vec4};
    MeshData {
        major_version: 1,
        minor_version: 8,
        is_vs2: true,
        objects: vec![MeshObjectData {
            name: "shape".to_string(),
            subindex: 0,
            parent_bone_name: String::new(),
            positions: vec![AttributeData {
                name: "Position0".to_string(),
                data: VectorData::Vector3(vec![Vec3::ZERO; 3]),
            }],
            normals: vec![AttributeData {
                name: "Normal0".to_string(),
                data: VectorData::Vector3(vec![Vec3::Z; 3]),
            }],
            binormals: vec![AttributeData {
                name: "Binormal0".to_string(),
                data: VectorData::Vector3(vec![Vec3::Y; 3]),
            }],
            tangents: vec![AttributeData {
                name: "Tangent0".to_string(),
                data: VectorData::Vector3(vec![Vec3::X; 3]),
            }],
            texture_coordinates: vec![AttributeData {
                name: "TextureCoordinate0".to_string(),
                data: VectorData::Vector2(vec![Vec2::ZERO; 3]),
            }],
            color_sets: vec![AttributeData {
                name: "HalfFloat2_0".to_string(),
                data: VectorData::Vector4(vec![Vec4::ONE; 3]),
            }],
            vertex_indices: vec![0, 1, 2],
            ..Default::default()
        }],
    }
    .write_to_file(path)
    .unwrap();
}

fn write_model_part_files(dir: &Path, joint_empty: bool) {
    fs::create_dir_all(dir).unwrap();
    write(&dir.join("m.nusktb"), b"skel");
    write_effect_mesh(&dir.join("m.numshb"));
    write(&dir.join("m.numdlb"), b"modl");
    if joint_empty {
        write(&dir.join("812.bin"), b"");
    } else {
        write(&dir.join("812.bin"), b"j");
    }
}

fn pack_valid_layout() -> Vec<u8> {
    pack_bad_layout(
        &[(0x0B, 64, 2), (0, 16, 1)],
        &[(0, 0, 32), (0, 32, 32), (1, 0, 16)],
    )
}

fn pack_bad_layout(types: &[(u32, u64, u32)], files: &[(u32, u64, u64)]) -> Vec<u8> {
    let mut meta = vec![0u8; TYPE_TABLE_OFFSET];
    meta[0x18..0x1C].copy_from_slice(&(types.len() as u32).to_le_bytes());
    meta[0x1C..0x20].copy_from_slice(&(files.len() as u32).to_le_bytes());
    for (id, buffer, count) in types {
        let mut record = vec![0u8; TYPE_RECORD_SIZE];
        record[..4].copy_from_slice(&id.to_le_bytes());
        record[0x10..0x18].copy_from_slice(&buffer.to_le_bytes());
        record[0x18..0x1C].copy_from_slice(&16u32.to_le_bytes());
        record[0x1C..0x20].copy_from_slice(&count.to_le_bytes());
        meta.extend(record);
    }
    for (type_index, offset, _) in files {
        meta.extend(type_index.to_le_bytes());
        meta.extend(offset.to_le_bytes());
    }
    for (index, (_, _, size)) in files.iter().enumerate() {
        let mut entry = vec![0u8; SUB_ENTRY_HEADER_SIZE + 4];
        entry[0x08..0x10].copy_from_slice(&size.to_le_bytes());
        entry[0x18..0x1C].copy_from_slice(&1u32.to_le_bytes());
        entry[SUB_ENTRY_HEADER_SIZE..].copy_from_slice(&(index as u32).to_le_bytes());
        meta.extend(entry);
    }
    let tree_start = meta.len() as u32;
    meta[0x10..0x14].copy_from_slice(&tree_start.to_le_bytes());
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&meta).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut bytes = vec![0u8; META_OFFSET];
    bytes[..4].copy_from_slice(&OB_MAGIC);
    bytes[0x20..0x24].copy_from_slice(&(compressed.len() as u32).to_le_bytes());
    bytes.extend(compressed);
    bytes
}

fn write_empty_common_pack(parent: &Path) {
    let common = parent.join(EFFECT_FOLDER_COMMON_PACK_NAME);
    fs::create_dir_all(common.join("0/0")).unwrap();
    let structure = parent.join(format!("{EFFECT_FOLDER_COMMON_PACK_NAME}_structure.json"));
    fs::write(
        &structure,
        serde_json::to_string_pretty(&json!({
            "Name": EFFECT_FOLDER_COMMON_PACK_NAME,
            "HashName": "0x00000001",
            "Magic": 30,
            "Fhm2dTotalCount": 0,
            "UnkCount": 0,
            "SubFileData": [],
            "SubFileStructure": [],
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn structure_routing_detects_effect_vs_character() {
    let temp = tempfile::tempdir().unwrap();
    let char_structure = temp.path().join("chara_structure.json");
    fs::write(
        &char_structure,
        serde_json::to_string_pretty(&json!({
            "SubFileData": [row(0, ".numdlb", "chara\\body.numdlb")],
            "SubFileStructure": [],
        }))
        .unwrap(),
    )
    .unwrap();
    write(&temp.path().join("chara/body.numdlb"), b"mdl");

    let (_, effect_structure) = minimal_structure(
        temp.path(),
        "eff_pack",
        vec![
            row(0, ".nutexb", "eff_pack\\0\\0\\tex.nutexb"),
            row(1, ".efxbn", "eff_pack\\0\\0\\1.efxbn"),
        ],
        effect_pack_tree(vec![item(0, "01000000", 1), item(1, "00000000", 2)]),
    );
    write_plausible_nutexb(&temp.path().join("eff_pack/0/0"), "tex");
    write(&temp.path().join("eff_pack/0/0/1.efxbn"), &efxbn_header_only());

    assert!(!structure_should_use_effect_folder_repack(char_structure.to_string_lossy().as_ref()).unwrap());
    assert!(structure_should_use_effect_folder_repack(effect_structure.to_string_lossy().as_ref()).unwrap());
}

#[test]
fn registration_order_after_sampled_texture_errors_and_repack_writes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let tex_hash = 0x44A1_0001_i32;
    let pack = "reg_order";
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![
            row(0, ".nutexb", &format!("{pack}\\0\\0\\late.nutexb")),
            row(1, ".efxbn", &format!("{pack}\\0\\0\\1.efxbn")),
        ],
        effect_pack_tree(vec![item(1, "00000000", 7), item(0, "01000000", tex_hash)]),
    );
    write_plausible_nutexb(&temp.path().join(format!("{pack}/0/0")), "late");
    write(
        &temp.path().join(format!("{pack}/0/0/1.efxbn")),
        &efxbn_sampling(tex_hash, 0),
    );

    let validation = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.code == "registration-order"),
        "{:?}",
        validation.errors
    );

    let output = temp.path().join("out.fhm2d");
    let repack = repack_effect_folder_from_structure(
        structure.to_string_lossy().as_ref(),
        output.to_string_lossy().as_ref(),
        true,
        None,
    );
    assert!(repack.is_err());
    assert!(!output.exists());
}

#[test]
fn texture_only_in_sibling_common_skips_registration_order() {
    let temp = tempfile::tempdir().unwrap();
    let tex_hash = 0x55B2_0002_i32;
    write_empty_common_pack(temp.path());
    let common = temp.path().join(EFFECT_FOLDER_COMMON_PACK_NAME);
    write_plausible_nutexb(&common.join("0/0"), "shared_tex");
    let common_structure = temp.path().join(format!("{EFFECT_FOLDER_COMMON_PACK_NAME}_structure.json"));
    fs::write(
        &common_structure,
        serde_json::to_string_pretty(&json!({
            "Name": EFFECT_FOLDER_COMMON_PACK_NAME,
            "HashName": "0x00000001",
            "Magic": 30,
            "Fhm2dTotalCount": 1,
            "UnkCount": 3,
            "SubFileData": [row(0, ".nutexb", &format!("{EFFECT_FOLDER_COMMON_PACK_NAME}\\0\\0\\shared_tex.nutexb"))],
            "SubFileStructure": effect_pack_tree(vec![item(0, "01000000", tex_hash)]),
        }))
        .unwrap(),
    )
    .unwrap();

    let pack = "unit_only";
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![row(0, ".efxbn", &format!("{pack}\\0\\0\\0.efxbn"))],
        single_efxbn_tree(0, 9),
    );
    write(
        &temp.path().join(format!("{pack}/0/0/0.efxbn")),
        &efxbn_sampling(tex_hash, 0),
    );

    let validation = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(
        !validation
            .errors
            .iter()
            .any(|e| e.code == "registration-order"),
        "{:?}",
        validation.errors
    );
}

#[test]
fn nutexb_wrong_kind_tag_errors() {
    let temp = tempfile::tempdir().unwrap();
    let (_, structure) = minimal_structure(
        temp.path(),
        "kind_tag",
        vec![row(0, ".nutexb", "kind_tag\\tex.nutexb")],
        effect_pack_tree(vec![item(0, "00000000", 1)]),
    );
    write_plausible_nutexb(&temp.path().join("kind_tag"), "tex");
    let result = validate_effect_folder_for_repack(
        temp.path().join("kind_tag").to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(result.errors.iter().any(|e| e.code == "kind-tag"));
}

#[test]
fn model_folder_bad_load_order_names_file_indexes() {
    let temp = tempfile::tempdir().unwrap();
    let pack = "bad_model";
    let model_dir = format!("{pack}\\0\\0\\m");
    write_model_part_files(&temp.path().join(&model_dir), true);
    let (_, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![
            row(0, ".nusktb", &format!("{model_dir}\\m.nusktb")),
            row(1, ".numshb", &format!("{model_dir}\\m.numshb")),
            row(2, ".numdlb", &format!("{model_dir}\\m.numdlb")),
            row(3, ".bin", &format!("{model_dir}\\812.bin")),
        ],
        model_folder(
            vec![
                item(3, "50000000", 0),
                item(2, "40000000", 0),
                item(1, "30000000", 0),
                item(0, "10000000", 0),
            ],
            42,
        ),
    );
    let result = validate_effect_folder_for_repack(
        temp.path().join(pack).to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    let msg = result
        .errors
        .iter()
        .find(|e| e.code == "structure-model-folder-type")
        .map(|e| e.message.clone())
        .unwrap_or_default();
    assert!(msg.contains("fileIndex"), "{msg}");
}

#[test]
fn model_folder_legal_order_and_joint_bin_file_type_pass() {
    let temp = tempfile::tempdir().unwrap();
    let pack = "good_model";
    let model_dir = format!("{pack}\\0\\0\\m");
    write_model_part_files(&temp.path().join(&model_dir), true);
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![
            row(0, ".nusktb", &format!("{model_dir}\\m.nusktb")),
            row(1, ".numshb", &format!("{model_dir}\\m.numshb")),
            row(2, ".numdlb", &format!("{model_dir}\\m.numdlb")),
            row(3, ".bin", &format!("{model_dir}\\812.bin")),
        ],
        model_folder(
            vec![
                item(0, "10000000", 0),
                item(1, "30000000", 0),
                item(2, "40000000", 0),
                item(3, "50000000", 0),
            ],
            42,
        ),
    );
    let structure_text = fs::read_to_string(&structure).unwrap();
    assert!(structure_text.contains(r#""fileType": ".bin""#));
    let result = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(
        !result
            .errors
            .iter()
            .any(|e| e.code == "structure-model-folder-type"),
        "{:?}",
        result.errors
    );
}

#[test]
fn typed_model_payload_hash_validation_uses_native_context() {
    let temp = tempfile::tempdir().unwrap();
    let pack = "typed_model_hashes";
    let model_dir = format!("{pack}\\0\\0\\m");
    let model_path = temp.path().join(&model_dir);
    write_model_part_files(&model_path, true);
    write(&model_path.join("m.jnttbl"), b"");
    ssbh_data::matl_data::MatlData {
        major_version: 1,
        minor_version: 6,
        entries: Vec::new(),
    }
    .write_to_file(model_path.join("m.numatb"))
    .unwrap();
    let model_rows = vec![
        row(0, ".nusktb", &format!("{model_dir}\\m.nusktb")),
        row(1, ".numatb", &format!("{model_dir}\\m.numatb")),
        row(2, ".numshb", &format!("{model_dir}\\m.numshb")),
        row(3, ".numdlb", &format!("{model_dir}\\m.numdlb")),
        row(4, ".jnttbl", &format!("{model_dir}\\m.jnttbl")),
    ];
    let model_items = vec![
        item(0, "10000000", 0),
        item(1, "21000000", 1),
        item(2, "30000000", 0),
        item(3, "40000000", 0),
        item(4, "50000000", 0),
    ];
    let model_hash = crc32_hash(b"m") as i32;
    let tree = |model_kind: i32,
                hash: i32,
                payloads: &[serde_json::Value],
                resources: &[serde_json::Value]| {
        let mut entries = vec![
            top_folder(),
            inner_folder(1 + resources.len() as i32),
            json!({
                "type": "Folder", "unk1": "00000000", "folderCount": payloads.len(),
                "unk2": "00000000", "unk2_1": 0, "unk3": model_kind,
                "unk4": 0, "unk5": hash, "unk6": 0,
            }),
        ];
        entries.extend_from_slice(payloads);
        entries.push(json!({ "type": "EndMark", "endMarkCount": 1 }));
        entries.extend_from_slice(resources);
        entries.push(json!({ "type": "EndMark", "endMarkCount": 2 }));
        entries
    };
    let validate = |rows, entries| {
        let (root, structure) = minimal_structure(temp.path(), pack, rows, entries);
        validate_effect_folder_for_repack(
            root.to_string_lossy().as_ref(),
            Some(structure.to_string_lossy().as_ref()),
        )
    };
    let valid = validate(model_rows.clone(), tree(2, model_hash, &model_items, &[]));
    assert!(valid.valid, "{:?}", valid.errors);

    let mut rows = model_rows;
    let mut resources = Vec::new();
    for (index, name, hash) in [(5, "effect_zero", 0), (6, "effect_wrong", 1)] {
        let file = format!("{pack}\\0\\0\\{name}.efxbn");
        write(&temp.path().join(&file), &efxbn_header_only());
        rows.push(row(index, ".efxbn", &file));
        resources.push(item(
            i32::try_from(index).expect("fixture fileIndex fits i32"),
            "00000000",
            hash,
        ));
    }
    for (index, name, hash) in [(7, "texture_zero", 0), (8, "texture_wrong", 1)] {
        let dir = temp.path().join(format!("{pack}\\0\\0"));
        write_plausible_nutexb(&dir, name);
        rows.push(row(
            index,
            ".nutexb",
            &format!("{pack}\\0\\0\\{name}.nutexb"),
        ));
        resources.push(item(
            i32::try_from(index).expect("fixture fileIndex fits i32"),
            "01000000",
            hash,
        ));
    }
    let registered = validate(rows.clone(), tree(2, model_hash, &model_items, &resources));
    let mismatches: Vec<_> = registered
        .errors
        .iter()
        .filter(|error| error.code == "stem-hash-mismatch")
        .collect();
    assert_eq!(mismatches.len(), 4, "{:?}", registered.errors);
    for name in [
        "effect_zero",
        "effect_wrong",
        "texture_zero",
        "texture_wrong",
    ] {
        assert!(
            mismatches.iter().any(|error| error
                .item
                .as_deref()
                .is_some_and(|item| item.contains(name))),
            "{name}: {mismatches:?}"
        );
    }

    let bad_folder = validate(rows.clone(), tree(2, 0, &model_items, &resources));
    assert!(
        bad_folder
            .errors
            .iter()
            .any(|error| error.phase == "models" && error.code == "stem-hash-mismatch"),
        "{:?}",
        bad_folder.errors
    );

    let mut malformed_items = model_items.clone();
    malformed_items[0] = item(0, "00000000", 0);
    let malformed = validate(
        rows.clone(),
        tree(2, model_hash, &malformed_items, &resources),
    );
    assert!(
        malformed
            .errors
            .iter()
            .any(|error| error.code == "structure-model-folder-type"),
        "{:?}",
        malformed.errors
    );
    assert!(
        malformed
            .errors
            .iter()
            .any(|error| error.code == "stem-hash-mismatch"
                && error
                    .item
                    .as_deref()
                    .is_some_and(|item| item.ends_with("m.nusktb"))),
        "{:?}",
        malformed.errors
    );

    let wrong_context = validate(rows, tree(0, model_hash, &model_items, &resources));
    for extension in ["nusktb", "numatb", "numshb", "numdlb", "jnttbl"] {
        assert!(
            wrong_context
                .errors
                .iter()
                .any(|error| error.code == "stem-hash-mismatch"
                    && error
                        .item
                        .as_deref()
                        .is_some_and(|item| item.ends_with(&format!("m.{extension}")))),
            "{extension}: {:?}",
            wrong_context.errors
        );
    }
}

#[test]
fn duplicate_effect_hash_errors_cross_registry_passes() {
    let temp = tempfile::tempdir().unwrap();
    let shared = 0xABCD_1234_u32 as i32;
    let (_, dup_structure) = minimal_structure(
        temp.path(),
        "dup",
        vec![
            row(0, ".efxbn", "dup\\0\\0\\0.efxbn"),
            row(1, ".efxbn", "dup\\0\\0\\1.efxbn"),
        ],
        effect_pack_tree(vec![item(0, "00000000", shared), item(1, "00000000", shared)]),
    );
    write(&temp.path().join("dup/0/0/0.efxbn"), &efxbn_header_only());
    write(&temp.path().join("dup/0/0/1.efxbn"), &efxbn_header_only());
    let dup = validate_effect_folder_for_repack(
        temp.path().join("dup").to_string_lossy().as_ref(),
        Some(dup_structure.to_string_lossy().as_ref()),
    );
    assert!(dup.errors.iter().any(|e| e.code == "duplicate-hash"));

    let (_, cross_structure) = minimal_structure(
        temp.path(),
        "cross",
        vec![
            row(0, ".nutexb", "cross\\0\\0\\0.nutexb"),
            row(1, ".efxbn", "cross\\0\\0\\1.efxbn"),
        ],
        effect_pack_tree(vec![item(0, "01000000", shared), item(1, "00000000", shared)]),
    );
    write_plausible_nutexb(&temp.path().join("cross/0/0"), "0");
    write(&temp.path().join("cross/0/0/1.efxbn"), &efxbn_header_only());
    let cross = validate_effect_folder_for_repack(
        temp.path().join("cross").to_string_lossy().as_ref(),
        Some(cross_structure.to_string_lossy().as_ref()),
    );
    assert!(
        !cross.errors.iter().any(|e| e.code == "duplicate-hash"),
        "{:?}",
        cross.errors
    );
}

#[test]
fn index_named_efxbn_stem_does_not_require_crc_match() {
    let temp = tempfile::tempdir().unwrap();
    let hash = 0x1234_5678_i32;
    let (_, structure) = minimal_structure(
        temp.path(),
        "idx_pack",
        vec![row(0, ".efxbn", "idx_pack\\167.efxbn")],
        vec![item(0, "00000000", hash)],
    );
    write(&temp.path().join("idx_pack/167.efxbn"), &efxbn_header_only());
    let result = validate_effect_folder_for_repack(
        temp.path().join("idx_pack").to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(
        !result
            .errors
            .iter()
            .any(|error| error.code == "stem-hash-mismatch"),
        "{:?}",
        result.errors
    );
}

#[test]
fn smoke_stem_lowercase_crc_rules() {
    let temp = tempfile::tempdir().unwrap();
    let stored = crc32_hash(b"smoke_001") as i32;
    let wrong = crc32_hash(b"Smoke_001") as i32;
    assert_ne!(stored, wrong);
    let (_, structure) = minimal_structure(
        temp.path(),
        "tex_pack",
        vec![row(0, ".nutexb", "tex_pack\\smoke_001.nutexb")],
        vec![item(0, "01000000", stored)],
    );
    write_plausible_nutexb(&temp.path().join("tex_pack"), "smoke_001");
    let pass = validate_effect_folder_for_repack(
        temp.path().join("tex_pack").to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(!pass.errors.iter().any(|e| e.code == "stem-hash-mismatch"));

    let (_, bad_structure) = minimal_structure(
        temp.path(),
        "tex_pack_bad",
        vec![row(0, ".nutexb", "tex_pack_bad\\smoke_001.nutexb")],
        vec![item(0, "01000000", wrong)],
    );
    write_plausible_nutexb(&temp.path().join("tex_pack_bad"), "smoke_001");
    let fail = validate_effect_folder_for_repack(
        temp.path().join("tex_pack_bad").to_string_lossy().as_ref(),
        Some(bad_structure.to_string_lossy().as_ref()),
    );
    assert!(fail.errors.iter().any(|e| e.code == "stem-hash-mismatch"));
}

#[test]
fn lookup_index_equal_to_file_index_is_not_missing_file() {
    let temp = tempfile::tempdir().unwrap();
    let pack = "lookup";
    let (_, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![
            row(0, ".nutexb", &format!("{pack}\\0\\0\\0.nutexb")),
            row(1, ".efxbn", &format!("{pack}\\0\\0\\1.efxbn")),
        ],
        effect_pack_tree(vec![item(0, "01000000", 1), item(1, "00000000", 2)]),
    );
    write_plausible_nutexb(&temp.path().join(format!("{pack}/0/0")), "0");
    write(
        &temp.path().join(format!("{pack}/0/0/1.efxbn")),
        &efxbn_lookup_index_equals_file_index(0),
    );
    let result = validate_effect_folder_for_repack(
        temp.path().join(pack).to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(
        !result
            .errors
            .iter()
            .any(|e| e.code == "missing-file" && e.message.contains("fileIndex 0")),
        "{:?}",
        result.errors
    );
}

#[test]
fn sibling_absent_model_id_warns_valid_true() {
    let temp = tempfile::tempdir().unwrap();
    let model_id = 0x7777_0001_i32;
    let pack = "lonely";
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![row(0, ".efxbn", &format!("{pack}\\0\\0\\0.efxbn"))],
        single_efxbn_tree(0, 1),
    );
    write(
        &temp.path().join(format!("{pack}/0/0/0.efxbn")),
        &efxbn_sampling(0, model_id),
    );
    let result = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(result.valid);
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.code == "shared-pack-absent"),
        "{:?}",
        result.warnings
    );
}

#[test]
fn sibling_present_unknown_model_id_warns_valid_true() {
    let temp = tempfile::tempdir().unwrap();
    write_empty_common_pack(temp.path());
    let model_id = 0x0888_0002_i32;
    let pack = "with_common";
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![row(0, ".efxbn", &format!("{pack}\\0\\0\\0.efxbn"))],
        single_efxbn_tree(0, 1),
    );
    write(
        &temp.path().join(format!("{pack}/0/0/0.efxbn")),
        &efxbn_sampling(0, model_id),
    );
    let result = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(result.valid, "{:?}", result.errors);
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.code == "unresolved-model"),
        "{:?}",
        result.warnings
    );
}

#[test]
fn animation_id_miss_is_warning_valid_true() {
    let temp = tempfile::tempdir().unwrap();
    let anim = 0x0999_0003_i32;
    let pack = "anim_miss";
    let (root, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![row(0, ".efxbn", &format!("{pack}\\0\\0\\0.efxbn"))],
        single_efxbn_tree(0, 1),
    );
    write(
        &temp.path().join(format!("{pack}/0/0/0.efxbn")),
        &efxbn_with_animation(anim),
    );
    let result = validate_effect_folder_for_repack(
        root.to_string_lossy().as_ref(),
        Some(structure.to_string_lossy().as_ref()),
    );
    assert!(result.valid);
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.code == "unresolved-animation"),
        "{:?}",
        result.warnings
    );
}

#[test]
fn commit_effect_pack_output_removes_bad_layout_and_keeps_good_pack() {
    let temp = tempfile::tempdir().unwrap();
    let bad_bytes = pack_bad_layout(
        &[(0x0B, 64, 2), (0, 16, 1)],
        &[(0, 0, 32), (1, 0, 16), (1, 16, 32)],
    );
    check_packed_layout(&bad_bytes).unwrap_err();
    let bad_path = temp.path().join("bad.fhm2d");
    let bad_err = commit_effect_pack_output(bad_path.to_string_lossy().as_ref(), &bad_bytes)
        .unwrap_err();
    assert!(bad_err.contains("Packed layout check failed"), "{bad_err}");
    assert!(bad_err.contains("declares 2 files"), "{bad_err}");
    assert!(!bad_path.exists());

    let good_bytes = pack_valid_layout();
    check_packed_layout(&good_bytes).unwrap();
    let good_path = temp.path().join("good.fhm2d");
    commit_effect_pack_output(good_path.to_string_lossy().as_ref(), &good_bytes).unwrap();
    assert!(good_path.is_file());
    assert_eq!(fs::read(&good_path).unwrap(), good_bytes);
}

#[test]
fn packed_layout_short_type_table_fails_and_repack_leaves_no_output_on_validation_error() {
    let bytes = pack_bad_layout(
        &[(0x0B, 64, 2), (0, 16, 1)],
        &[(0, 0, 32), (1, 0, 16), (1, 16, 32)],
    );
    let layout_err = check_packed_layout(&bytes).unwrap_err();
    assert!(layout_err.contains("declares 2 files"), "{layout_err}");

    let temp = tempfile::tempdir().unwrap();
    let tex_hash = 0x44A1_0001_i32;
    let pack = "layout_gate";
    let (_, structure) = minimal_structure(
        temp.path(),
        pack,
        vec![
            row(0, ".nutexb", &format!("{pack}\\0\\0\\late.nutexb")),
            row(1, ".efxbn", &format!("{pack}\\0\\0\\1.efxbn")),
        ],
        effect_pack_tree(vec![item(1, "00000000", 7), item(0, "01000000", tex_hash)]),
    );
    write_plausible_nutexb(&temp.path().join(format!("{pack}/0/0")), "late");
    write(
        &temp.path().join(format!("{pack}/0/0/1.efxbn")),
        &efxbn_sampling(tex_hash, 0),
    );
    let output = temp.path().join("blocked.fhm2d");
    assert!(repack_effect_folder_from_structure(
        structure.to_string_lossy().as_ref(),
        output.to_string_lossy().as_ref(),
        true,
        None,
    )
    .is_err());
    assert!(!output.exists());
}

#[test]
fn write_efxbn_refuses_nonzero_trailing_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let path = root.join("sample.efxbn");
    write(&path, &efxbn_header_only());
    let mut with_tail = efxbn_header_only();
    with_tail.extend([1, 2, 3, 4]);
    let size = with_tail.len() as u32;
    with_tail[0x08..0x0c].copy_from_slice(&size.to_le_bytes());
    fs::write(&path, &with_tail).unwrap();
    let summary: EfxbnSummary =
        app_lib::format::effect_folder::parse_efxbn_file(path.to_string_lossy().as_ref()).unwrap();
    let err = write_efxbn_file(
        root.to_string_lossy().as_ref(),
        path.to_string_lossy().as_ref(),
        &summary,
    )
    .unwrap_err();
    assert!(err.contains("trailing"));
    assert_eq!(fs::read(&path).unwrap(), with_tail);
}
