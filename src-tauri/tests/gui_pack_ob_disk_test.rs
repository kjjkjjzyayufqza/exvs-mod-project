//! End-to-end GUI pack editing against real OB packs.
//!
//! Opt-in: set `EXVS2_OB_DPLCACHE` to an OB `dplcache_release` folder and run
//! `cargo test --test gui_pack_ob_disk_test -- --ignored --nocapture`.
//! Packs are read from dplcache only; every write lands in a temp workspace
//! laid out the way the workspace Init flow lays it out.

use std::fs;
use std::path::{Path, PathBuf};

use app_lib::format::fhm2d::{extract_fhm2d_to_folder_impl, Fhm2dFormat};
use app_lib::format::gui_field_table::GuiCellEdit;
use app_lib::format::gui_pack_clone::{
    clone_gui_pack_for_consumer, extract_workspace_gui_pack, ClonedPack, ConsumerGuiCloneRequest,
    ExtractWorkspaceGuiPackRequest,
};
use app_lib::format::gui_pack_lookup::{GuiPackContext, GuiPackIndex, GuiPackSource, GUI_TYPE_IMAGE};
use app_lib::format::gui_pack_textures::{
    list_gui_pack_members, replace_gui_texture_from_png, GuiPackMember, GuiPackMemberKind,
};
use app_lib::format::gui_tables::{
    read_gui_table, read_hud_id_table, write_gui_table, write_hud_id_table, HudIdTableEdit, FIELD_DPLID_L,
    FIELD_DPL_ID, FIELD_ENABLED, GUI_TABLE_SPECS, HUD_LIST_DEFAULT_ROW,
};
use app_lib::nutexb_lib::{export_nutexb_to_png, read_nutexb_info};
use tempfile::tempdir;

const MACHINE_SELECT_HUD_TYPE: u32 = 1_850_781_301;
const MACHINE_SELECT_PACK: u32 = 0xB13A_12EF;
const HUD_000_PACK: u32 = 0x61BF_1FD2;
const EMPTY_STUB_PACK: u32 = 0xA495_5680;
/// HUD types whose packs are absent from OB (inventory doc).
const ABSENT_PACK_HUD_TYPES: [i32; 3] = [780_087_680, 1_388_991_587, -1_494_567_113];
/// Title table cells whose pack is absent from OB dplcache (table, row, field, pack).
const OB_ABSENT_TITLE_PACKS: [(&str, u32, &str, u32); 8] = [
    ("shougou-titles", 0x7197_45DA, "image", 0xBB22_CA3B),
    ("shougou-titles", 0x98F4_E0EF, "image", 0x5241_6F0E),
    ("shougou-titles", 0xEFF3_D079, "image", 0x2546_5F98),
    ("shougou-titles", 0xF252_E4FE, "image", 0x38E7_6B1F),
    ("shougou-list-1", 0x170C_0E15, "dplid", 0x3DDB_0FF4),
    ("shougou-list-1", 0x1930_3E0A, "dplid", 0x33E7_3FEB),
    ("shougou-list-1", 0x695A_CA85, "dplid", 0x438D_CB64),
    ("shougou-list-1", 0xF73E_5F26, "dplid", 0xDDE9_5EC7),
];

struct Workspace {
    _dir: tempfile::TempDir,
    root: PathBuf,
    context: GuiPackContext,
}

fn dplcache() -> PathBuf {
    let path = std::env::var("EXVS2_OB_DPLCACHE").expect("set EXVS2_OB_DPLCACHE to the OB dplcache_release folder");
    let path = PathBuf::from(path);
    assert!(path.is_dir(), "{} is not a folder", path.display());
    path
}

fn workspace() -> Workspace {
    let dir = tempdir().unwrap();
    let root = dir.path().join("workspace");
    fs::create_dir_all(root.join("009gui")).unwrap();
    Workspace {
        context: GuiPackContext {
            workspace_root: root.display().to_string(),
            dpl_cache_path: dplcache().display().to_string(),
            ob_mod_path: None,
        },
        root,
        _dir: dir,
    }
}

/// Same call the workspace Init button makes (`fhm2d_list`, no list file name).
fn init_pack(ws: &Workspace, hash: u32, relative_folder: &str) -> String {
    let source = dplcache().join(format!("0x{hash:08X}.fhm2d"));
    let out_dir = ws.root.join(relative_folder);
    fs::create_dir_all(out_dir.parent().unwrap()).unwrap();
    let format = Fhm2dFormat::parse_cli("fhm2d_list").unwrap();
    extract_fhm2d_to_folder_impl(
        source.to_str().unwrap(),
        out_dir.to_str().unwrap(),
        Some(format),
        None,
        false,
    )
    .unwrap();
    let json = format!("{}_structure.json", out_dir.display());
    assert!(Path::new(&json).is_file(), "Init did not write {json}");
    json
}

fn clone_for(ws: &Workspace, donor: u32, consumer: &str, name: &str, package_path: &str) -> ClonedPack {
    clone_gui_pack_for_consumer(ConsumerGuiCloneRequest {
        dpl_cache_path: ws.context.dpl_cache_path.clone(),
        workspace_root: ws.context.workspace_root.clone(),
        ob_mod_path: None,
        donor_hash: donor,
        consumer_key: consumer.to_string(),
        structure_name: name.to_string(),
        package_path: package_path.to_string(),
    })
    .unwrap()
}

/// Export a member to PNG and replace it with that PNG; the texture keeps its shape.
fn swap_texture_with_its_own_png(ws: &Workspace, pack_folder: &Path, texture: &GuiPackMember) {
    let before = read_nutexb_info(&texture.file_path).unwrap();
    let png = ws.root.join("export").join(format!("{}.png", texture.file_index));
    export_nutexb_to_png(&texture.file_path, png.to_str().unwrap()).unwrap();
    let convert_dir = pack_folder.join("__convert");
    let after =
        replace_gui_texture_from_png(&texture.file_path, png.to_str().unwrap(), convert_dir.to_str().unwrap()).unwrap();
    println!(
        "replaced {} {}x{} {} mips {}",
        texture.file_name, after.width, after.height, after.image_format, after.mipmap_count
    );
    assert_eq!(
        (after.width, after.height, &after.image_format, after.mipmap_count, after.layer_count),
        (before.width, before.height, &before.image_format, before.mipmap_count, before.layer_count)
    );
}

fn changed_bytes(path: &str) -> usize {
    let edited = fs::read(path).unwrap();
    let original = fs::read(format!("{path}.orig")).unwrap();
    assert_eq!(edited.len(), original.len(), "{path} changed size");
    edited.iter().zip(&original).filter(|(a, b)| a != b).count()
}

#[test]
#[ignore = "needs EXVS2_OB_DPLCACHE with the OB dplcache_release folder"]
fn hud_index_repoints_a_real_hud_type_to_a_clone() {
    let ws = workspace();
    let json = init_pack(&ws, 0x1BC4_1B9E, "009gui/hudidtable");
    let table = read_hud_id_table(&json).unwrap().table;
    println!("hudidtable rows: {}", table.rows.len());

    let index = GuiPackIndex::build(&ws.context).unwrap();
    let mut absent: Vec<i32> = table
        .rows
        .iter()
        .filter(|row| index.status(row.words[0]).unwrap().source == GuiPackSource::Missing)
        .map(|row| row.key as i32)
        .collect();
    absent.sort_unstable();
    let mut expected = ABSENT_PACK_HUD_TYPES.to_vec();
    expected.sort_unstable();
    assert_eq!(absent, expected);

    let machine_select = table.rows.iter().find(|row| row.key == MACHINE_SELECT_HUD_TYPE).unwrap();
    assert_eq!(machine_select.words[0], MACHINE_SELECT_PACK);
    // OB ships HUD type -2085957871's pack as a 66-byte stub with no files.
    assert_eq!(index.status(EMPTY_STUB_PACK).unwrap().file_count, Some(0));
    assert!(index.status(MACHINE_SELECT_PACK).unwrap().file_count.unwrap() > 0);

    let clone = clone_for(
        &ws,
        MACHINE_SELECT_PACK,
        &format!("hudidtable|0x{MACHINE_SELECT_HUD_TYPE:08X}"),
        "machineselect_mod",
        "009gui/flash/game/machineselect",
    );
    println!("machineselect clone: 0x{:08X} at {}", clone.new_hash, clone.output_path);
    let edit = HudIdTableEdit { key: MACHINE_SELECT_HUD_TYPE, dplid: clone.new_hash };
    let saved = write_hud_id_table(&json, &[edit], &ws.context).unwrap();
    let row = saved.table.rows.iter().find(|row| row.key == MACHINE_SELECT_HUD_TYPE).unwrap();
    assert_eq!(row.words[0], clone.new_hash);
    assert!(changed_bytes(&saved.file_path) <= 4);

    let absent_key = ABSENT_PACK_HUD_TYPES[0] as u32;
    let error = write_hud_id_table(&json, &[HudIdTableEdit { key: absent_key, dplid: clone.new_hash }], &ws.context)
        .unwrap_err();
    assert!(error.contains("read-only"), "{error}");
}

#[test]
#[ignore = "needs EXVS2_OB_DPLCACHE with the OB dplcache_release folder"]
fn hud_skin_clone_takes_a_texture_swap_and_keeps_lmb_bytes() {
    let ws = workspace();
    let json = init_pack(&ws, 0x5444_0854, "012list/hud_list");
    let document = read_gui_table("hud-list", &json).unwrap();
    let dpl = document.table.columns.iter().position(|c| c.hash == FIELD_DPL_ID).unwrap();
    let enabled = document.table.columns.iter().position(|c| c.hash == FIELD_ENABLED).unwrap();
    let default_row = document.table.rows.iter().find(|row| row.row_id == HUD_LIST_DEFAULT_ROW).unwrap();
    assert_eq!(default_row.cells[dpl], HUD_000_PACK);
    assert_eq!(default_row.cells[enabled], 1);
    println!("hud_list rows: {}", document.table.rows.len());

    let clone = clone_for(
        &ws,
        HUD_000_PACK,
        &format!("hud-list|0x{HUD_LIST_DEFAULT_ROW:08X}"),
        "hud_000_mod",
        "009gui/flash/ingamehud/custom/hud_000",
    );
    let repoint = GuiCellEdit { row_id: HUD_LIST_DEFAULT_ROW, field_hash: FIELD_DPL_ID, value: clone.new_hash };
    let saved = write_gui_table("hud-list", &json, &[repoint], &ws.context).unwrap();
    let row = saved.table.rows.iter().find(|row| row.row_id == HUD_LIST_DEFAULT_ROW).unwrap();
    assert_eq!(row.cells[dpl], clone.new_hash);
    assert!(changed_bytes(&saved.file_path) <= 4);
    let disable = GuiCellEdit { row_id: HUD_LIST_DEFAULT_ROW, field_hash: FIELD_ENABLED, value: 0 };
    assert!(write_gui_table("hud-list", &json, &[disable], &ws.context).unwrap_err().contains("must stay enabled"));

    let members = list_gui_pack_members(&clone.structure_json_path).unwrap();
    assert_eq!(members.type_field, 1000);
    let texture = members.members.iter().find(|m| m.kind == GuiPackMemberKind::Nutexb).expect("hud_000 has a texture");
    let lmb_before: Vec<(String, Vec<u8>)> = members
        .members
        .iter()
        .filter(|m| m.kind == GuiPackMemberKind::Lmb)
        .map(|m| (m.file_path.clone(), fs::read(&m.file_path).unwrap()))
        .collect();
    assert!(!lmb_before.is_empty(), "hud_000 has an LMB file");
    let structure_before = fs::read(&clone.structure_json_path).unwrap();
    swap_texture_with_its_own_png(&ws, Path::new(&clone.output_path), texture);
    for (path, bytes) in &lmb_before {
        assert_eq!(&fs::read(path).unwrap(), bytes, "{path} changed");
    }
    assert_eq!(fs::read(&clone.structure_json_path).unwrap(), structure_before);
}

#[test]
#[ignore = "needs EXVS2_OB_DPLCACHE with the OB dplcache_release folder"]
fn image_packs_extract_in_place_and_swap_one_texture_per_format() {
    let ws = workspace();
    let packs = [
        (0x3661_09C2, "009gui/image/ms/ms_ms_l/ms_ms_l_001_001_001", "ms_ms_l_001_001_001"),
        (0x1846_EC7B, "009gui/image/ingame_hud/stamp/un_l_0001", "un_l_0001"),
    ];
    for (hash, package_path, name) in packs {
        let extracted = extract_workspace_gui_pack(ExtractWorkspaceGuiPackRequest {
            dpl_cache_path: ws.context.dpl_cache_path.clone(),
            workspace_root: ws.context.workspace_root.clone(),
            ob_mod_path: None,
            hash,
            package_path: package_path.to_string(),
            structure_name: name.to_string(),
        })
        .unwrap();
        let members = list_gui_pack_members(&extracted.structure_json_path).unwrap();
        assert_eq!(members.type_field, GUI_TYPE_IMAGE, "{name}");
        let mut seen_formats = Vec::new();
        for member in members.members.iter().filter(|m| m.kind == GuiPackMemberKind::Nutexb) {
            let format = member.texture.as_ref().unwrap().image_format.clone();
            if seen_formats.contains(&format) {
                continue;
            }
            swap_texture_with_its_own_png(&ws, Path::new(&extracted.folder_path), member);
            seen_formats.push(format);
        }
        println!("{name}: formats {seen_formats:?}");
        assert!(!seen_formats.is_empty(), "{name} has no texture");
    }
}

#[test]
#[ignore = "needs EXVS2_OB_DPLCACHE with the OB dplcache_release folder"]
fn collection_tables_read_validate_and_save_on_real_data() {
    let ws = workspace();
    let packs = [
        (0x0C94_8B3A, "012list/shougou_list"),
        (0xE492_63F1, "012list/tag_list"),
        (0xED5C_1B36, "012list/stamp_list"),
        (0xB338_D64D, "012list/skill_list"),
        (0x8940_7144, "012list/ob_89407144"),
        (0x1E21_646B, "012list/ob_1e21646b"),
    ];
    let jsons: Vec<(u32, String)> = packs.iter().map(|(hash, folder)| (*hash, init_pack(&ws, *hash, folder))).collect();
    let index = GuiPackIndex::build(&ws.context).unwrap();

    let mut invalid = Vec::new();
    for spec in GUI_TABLE_SPECS.iter().filter(|spec| spec.id != "hud-list") {
        let json = &jsons.iter().find(|(hash, _)| *hash == spec.pack_hash).unwrap().1;
        let document = read_gui_table(spec.id, json).unwrap();
        let before = invalid.len();
        for field in spec.pack_fields {
            let column = document.table.columns.iter().position(|c| c.hash == field.hash).unwrap();
            for row in &document.table.rows {
                if let Err(error) = index.require(row.cells[column], field.required_type, field.allow_zero) {
                    invalid.push(format!("{} row 0x{:08X} {}: {error}", spec.id, row.row_id, field.label));
                }
            }
        }
        println!("{}: {} rows, {} invalid pack cells", spec.id, document.table.rows.len(), invalid.len() - before);
    }
    // Every other pack cell of OB names an existing pack of the column's type.
    assert_eq!(invalid, OB_ABSENT_TITLE_PACKS.map(|(table, row, field, pack)| {
        format!("{table} row 0x{row:08X} {field}: 0x{pack:08X}.fhm2d is not in the workspace, the OB mod folder or dplcache")
    }));

    let stamp_json = &jsons.iter().find(|(hash, _)| *hash == 0xED5C_1B36).unwrap().1;
    let stamps = read_gui_table("stamp-list", stamp_json).unwrap();
    let left = stamps.table.columns.iter().position(|c| c.hash == FIELD_DPLID_L).unwrap();
    let first = &stamps.table.rows[0];
    let other = stamps
        .table
        .rows
        .iter()
        .map(|row| row.cells[left])
        .find(|id| *id != 0 && *id != first.cells[left])
        .expect("stamp_list has a second left image");
    assert_eq!(index.status(other).unwrap().type_field, Some(GUI_TYPE_IMAGE));
    let edit = GuiCellEdit { row_id: first.row_id, field_hash: FIELD_DPLID_L, value: other };
    let saved = write_gui_table("stamp-list", stamp_json, &[edit], &ws.context).unwrap();
    assert_eq!(saved.table.rows[0].cells[left], other);
    assert!(changed_bytes(&saved.file_path) <= 4);
}
