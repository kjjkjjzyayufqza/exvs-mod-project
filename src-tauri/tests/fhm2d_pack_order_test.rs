//! The reference packer's row order (`fhm2d_pack_order`): rows grouped by type in type table
//! order, tree items following their rows, the structure gate, and the packed type layout check.

use std::io::Write;

use app_lib::format::fhm2d::SubFileStructureEntry;
use app_lib::format::fhm2d_pack_order::{check_packed_layout, check_structure_for_packer, PackerRowOrder};
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde_json::{json, Value};

const OB_MAGIC: [u8; 4] = [0xB9, 0xB7, 0xB2, 0xCD];
const META_OFFSET: usize = 0x30;
const TYPE_TABLE_OFFSET: usize = 0x24;
const TYPE_RECORD_SIZE: usize = 0x20;
const SUB_ENTRY_HEADER_SIZE: usize = 0x28;

fn item(file_index: i32, unk2: &str) -> SubFileStructureEntry {
    SubFileStructureEntry::Item {
        unk1: "00000000".into(),
        file_index,
        unk2: unk2.into(),
        unk2_1: 0,
        unk3: 0,
        unk4: 0,
        original_file_index: file_index,
        display_name: None,
    }
}

fn folder(count: i32, unk3: i32) -> SubFileStructureEntry {
    SubFileStructureEntry::Folder {
        unk1: "00000000".into(),
        folder_count: count,
        unk2: "00000000".into(),
        unk2_1: 0,
        unk3,
        unk4: 0,
        unk5: 0,
        unk6: 0,
    }
}

fn end() -> SubFileStructureEntry {
    SubFileStructureEntry::EndMark { end_mark_count: 1 }
}

fn document(types: &[&str], tree: Vec<SubFileStructureEntry>) -> Value {
    let rows: Vec<Value> = types
        .iter()
        .enumerate()
        .map(|(index, file_type)| json!({ "index": index, "fileType": file_type, "fileIndex": index, "fileUrl": format!("{index}{file_type}") }))
        .collect();
    json!({ "SubFileData": rows, "SubFileStructure": tree })
}

#[test]
fn rows_follow_the_packer_type_table_order() {
    let rows = [
        (0, ".efxbn"),
        (1, ".nutexb"),
        (2, ".numdlb"),
        (3, ".bin"),
        (4, ".nusktb"),
        (5, ".nutexb"),
        (6, ".numshb"),
    ];
    let order = PackerRowOrder::new(&rows).unwrap();
    assert_eq!(order.rows, vec![1, 5, 4, 6, 2, 0, 3]);
}

#[test]
fn tree_items_follow_their_rows() {
    let order = PackerRowOrder::new(&[(0, ".efxbn"), (1, ".nutexb")]).unwrap();
    let mut tree = vec![item(0, "00000000"), item(1, "01000000")];
    order.remap_tree(&mut tree).unwrap();
    let indices: Vec<(i32, i32)> = tree
        .iter()
        .map(|entry| match entry {
            SubFileStructureEntry::Item { file_index, original_file_index, .. } => (*file_index, *original_file_index),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(indices, vec![(1, 1), (0, 0)]);
    assert!(order.remap_tree(&mut [item(7, "00000000")]).is_err());
    assert!(PackerRowOrder::new(&[(0, ".bin"), (0, ".efxbn")]).is_err());
}

#[test]
fn structure_check_rejects_a_texture_after_the_effects() {
    let tree = vec![folder(2, 0), item(0, "00000000"), item(1, "01000000"), end()];
    let error = check_structure_for_packer(&document(&[".efxbn", ".nutexb"], tree)).unwrap_err();
    assert!(error.contains("row 1"), "{error}");
    let tree = vec![folder(2, 0), item(0, "01000000"), item(1, "00000000"), end()];
    check_structure_for_packer(&document(&[".nutexb", ".efxbn"], tree)).unwrap();
}

#[test]
fn structure_check_rejects_a_file_index_that_is_not_the_row_position() {
    let mut doc = document(&[".nutexb", ".efxbn"], vec![folder(2, 0), item(0, "01000000"), item(1, "00000000"), end()]);
    doc["SubFileData"][1]["fileIndex"] = json!(5);
    let error = check_structure_for_packer(&doc).unwrap_err();
    assert!(error.contains("fileIndex 5"), "{error}");
}

#[test]
fn structure_check_rejects_a_model_before_its_mesh() {
    let types = [".nusktb", ".numshb", ".numdlb", ".bin"];
    let model = |order: [(i32, &str); 4]| {
        let mut tree = vec![folder(1, 0), folder(4, 2)];
        tree.extend(order.iter().map(|(index, unk2)| item(*index, unk2)));
        tree.extend([end(), end()]);
        document(&types, tree)
    };
    check_structure_for_packer(&model([(0, "10000000"), (1, "30000000"), (2, "40000000"), (3, "50000000")])).unwrap();
    let error =
        check_structure_for_packer(&model([(3, "50000000"), (2, "40000000"), (1, "30000000"), (0, "10000000")])).unwrap_err();
    assert!(error.contains("load order"), "{error}");
}

/// A pack with no file data: `types` are `(id, buffer size, declared files)`, `files` are
/// `(type index, offset, size)`, one raw (chunk-less) sub-entry each.
fn pack(types: &[(u32, u64, u32)], files: &[(u32, u64, u64)]) -> Vec<u8> {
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

#[test]
fn packed_layout_accepts_files_inside_their_buffers() {
    let bytes = pack(&[(0x0B, 64, 2), (0, 16, 1)], &[(0, 0, 32), (0, 32, 32), (1, 0, 16)]);
    let layout = check_packed_layout(&bytes).unwrap();
    assert_eq!(layout[0].data_end, 64);
    assert_eq!(layout[1].files, 1);
}

#[test]
fn packed_layout_rejects_a_file_placed_past_its_buffer() {
    // The appended texture shape: counted as a texture, placed in type 0 after its files.
    let bytes = pack(&[(0x0B, 64, 2), (0, 16, 1)], &[(0, 0, 32), (1, 0, 16), (1, 16, 32)]);
    let error = check_packed_layout(&bytes).unwrap_err();
    assert!(error.contains("declares 2 files"), "{error}");
    let bytes = pack(&[(0x0B, 32, 1), (0, 16, 2)], &[(0, 0, 32), (1, 0, 16), (1, 16, 32)]);
    let error = check_packed_layout(&bytes).unwrap_err();
    assert!(error.contains("write past"), "{error}");
}

/// Optional: `FHM2D_LAYOUT_PACKS` lists packed `.fhm2d` files (`;`-separated) that must pass.
#[test]
fn listed_packs_have_a_consistent_layout() {
    let Ok(list) = std::env::var("FHM2D_LAYOUT_PACKS") else {
        return;
    };
    for path in list.split(';').filter(|path| !path.is_empty()) {
        let bytes = std::fs::read(path).unwrap();
        check_packed_layout(&bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
    }
}
