use std::fs;
use std::path::{Path, PathBuf};

use app_lib::format::gui_field_table::GuiCellEdit;
use app_lib::format::gui_pack_clone::{
    clone_gui_pack_for_consumer, extract_workspace_gui_pack, plan_gui_pack_folder, ConsumerGuiCloneRequest,
    ExtractWorkspaceGuiPackRequest, GuiPackFolderMode, GuiPackFolderRequest,
};
use app_lib::format::gui_pack_lookup::{GuiPackContext, GuiPackIndex, GuiPackSource};
use app_lib::format::gui_pack_textures::{
    list_gui_pack_members, replace_gui_texture_from_png, GuiPackMemberKind,
};
use app_lib::format::gui_tables::{
    read_gui_table, read_hud_id_table, write_gui_table, write_hud_id_table, HudIdTableEdit,
    FIELD_DPL_ID, FIELD_ENABLED, FIELD_NUMBER, HUD_LIST_DEFAULT_ROW,
};
use app_lib::nutexb_lib::{card_icon_replace_from_png_with_dds_format, read_nutexb_info};
use tempfile::tempdir;

const LMB_PACK: u32 = 0x1111_1111;
const IMAGE_PACK: u32 = 0x2222_2222;
const ABSENT_PACK: u32 = 0x3333_3333;
const SECOND_LMB_PACK: u32 = 0x5555_5555;
const EMPTY_PACK: u32 = 0x6666_6666;

fn put(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `hud_list`-shaped field table: number, dpl_id, enabled.
fn hud_list_bytes(rows: &[(u32, u32, u32, u32)]) -> Vec<u8> {
    let fields = [FIELD_NUMBER, FIELD_DPL_ID, FIELD_ENABLED];
    let row_size = 12;
    let ids_at = 0x20 + fields.len() * 16;
    let rows_at = ids_at + rows.len() * 4;
    let size = rows_at + rows.len() * row_size;
    let mut out = vec![0u8; size];
    put(&mut out, 0x00, 0xCDAB_B8A9);
    put(&mut out, 0x08, size as u32);
    put(&mut out, 0x10, rows.len() as u32);
    put(&mut out, 0x14, fields.len() as u32);
    put(&mut out, 0x18, row_size as u32);
    for (i, hash) in fields.iter().enumerate() {
        put(&mut out, 0x20 + i * 4, *hash);
        let desc = 0x20 + fields.len() * 4 + i * 12;
        put(&mut out, desc, (i * 4) as u32);
        put(&mut out, desc + 8, 1);
    }
    for (i, (row_id, number, pack, enabled)) in rows.iter().enumerate() {
        put(&mut out, ids_at + i * 4, *row_id);
        let row = rows_at + i * row_size;
        put(&mut out, row, *number);
        put(&mut out, row + 4, *pack);
        put(&mut out, row + 8, *enabled);
    }
    out
}

fn id_table_bytes(rows: &[(u32, u32)]) -> Vec<u8> {
    let size = 0x20 + rows.len() * 8;
    let mut out = vec![0u8; size];
    put(&mut out, 0x00, 0xCEAB_B8A9);
    put(&mut out, 0x08, size as u32);
    put(&mut out, 0x10, rows.len() as u32);
    put(&mut out, 0x14, 4);
    for (i, (key, dplid)) in rows.iter().enumerate() {
        put(&mut out, 0x20 + i * 4, *key);
        put(&mut out, 0x20 + rows.len() * 4 + i * 4, *dplid);
    }
    out
}

/// Write `<parent>/<name>/<file>` plus `<parent>/<name>_structure.json`.
fn write_pack(parent: &Path, name: &str, hash: u32, magic: u32, files: &[(&str, &[u8])]) -> PathBuf {
    let indexed: Vec<(u32, &str, &[u8])> =
        files.iter().enumerate().map(|(index, (file, bytes))| (index as u32, *file, *bytes)).collect();
    write_indexed_pack(parent, name, hash, magic, &indexed)
}

/// Same as `write_pack`, with an explicit `fileIndex` per file.
fn write_indexed_pack(parent: &Path, name: &str, hash: u32, magic: u32, files: &[(u32, &str, &[u8])]) -> PathBuf {
    let folder = parent.join(name);
    fs::create_dir_all(&folder).unwrap();
    let mut entries = Vec::new();
    for (index, (file_index, file, bytes)) in files.iter().enumerate() {
        fs::write(folder.join(file), bytes).unwrap();
        let ext = Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or("bin");
        entries.push(serde_json::json!({
            "index": index,
            "fileType": format!(".{ext}"),
            "fileIndex": file_index,
            "fileUrl": format!(".\\{name}\\{file}"),
        }));
    }
    let json_path = parent.join(format!("{name}_structure.json"));
    let json = serde_json::json!({
        "Name": name,
        "HashName": format!("0x{hash:08X}"),
        "Magic": magic,
        "Fhm2dTotalCount": files.len(),
        "UnkCount": 1,
        "SubFileData": entries,
        "SubFileStructure": [],
        "SubFileParseStructure": {"name": "Root", "children": []},
    });
    fs::write(&json_path, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    json_path
}

struct Fixture {
    _dir: tempfile::TempDir,
    context: GuiPackContext,
    hud_list_json: PathBuf,
    hud_id_json: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempdir().unwrap();
    let workspace = dir.path().join("workspace");
    let dplcache = dir.path().join("dplcache");
    fs::create_dir_all(&dplcache).unwrap();
    let flash = workspace.join("009gui").join("flash").join("ingamehud").join("custom");
    fs::create_dir_all(&flash).unwrap();
    write_pack(&flash, "hud_000", LMB_PACK, 1000, &[("0.bin", b"LMB\0screen")]);
    write_pack(&flash, "hud_001", SECOND_LMB_PACK, 1000, &[("0.bin", b"LMB\0other")]);
    let image = workspace.join("009gui").join("image").join("misc");
    fs::create_dir_all(&image).unwrap();
    write_pack(&image, "img_b", IMAGE_PACK, 31, &[("0.nutexb", b"not a texture")]);

    let lists = workspace.join("012list");
    fs::create_dir_all(&lists).unwrap();
    let hud_list = hud_list_bytes(&[
        (0x10, 2, LMB_PACK, 1),
        (0x20, 1, LMB_PACK, 1),
        (HUD_LIST_DEFAULT_ROW, 0, LMB_PACK, 1),
    ]);
    let hud_list_json = write_pack(&lists, "hud_list", 0x5444_0854, 0, &[("hud_list.bin", &hud_list)]);
    let gui = workspace.join("009gui");
    let hud_id = id_table_bytes(&[(1, LMB_PACK), (2, ABSENT_PACK)]);
    let hud_id_json = write_pack(&gui, "hudidtable", 0x1BC4_1B9E, 0, &[("0.bin", &hud_id)]);

    Fixture {
        context: GuiPackContext {
            workspace_root: workspace.display().to_string(),
            dpl_cache_path: dplcache.display().to_string(),
            ob_mod_path: None,
        },
        _dir: dir,
        hud_list_json,
        hud_id_json,
    }
}

#[test]
fn pack_index_reports_workspace_type_and_missing_packs() {
    let f = fixture();
    let gui = Path::new(&f.context.workspace_root).join("009gui");
    write_pack(&gui, "ob_empty", EMPTY_PACK, 1000, &[]);
    let index = GuiPackIndex::build(&f.context).unwrap();
    let lmb = index.status(LMB_PACK).unwrap();
    assert_eq!(lmb.source, GuiPackSource::Workspace);
    assert_eq!(lmb.type_field, Some(1000));
    assert_eq!(lmb.file_count, Some(1));
    assert_eq!(index.status(EMPTY_PACK).unwrap().file_count, Some(0));
    assert_eq!(index.status(ABSENT_PACK).unwrap().file_count, None);
    assert_eq!(index.status(IMAGE_PACK).unwrap().type_field, Some(31));
    assert_eq!(index.status(ABSENT_PACK).unwrap().source, GuiPackSource::Missing);
    assert_eq!(index.status(0).unwrap().source, GuiPackSource::Empty);
}

#[test]
fn preview_uses_the_first_preferred_file_index_that_is_a_texture() {
    let f = fixture();
    let custom = Path::new(&f.context.workspace_root).join("009gui").join("flash").join("ingamehud").join("custom");
    let lmb: &[u8] = b"LMB\0screen";
    write_indexed_pack(&custom, "hud_full", 0xAAAA_0001, 1000, &[(0, "0.nutexb", b"t0"), (5, "5.bin", lmb), (49, "49.nutexb", b"t49")]);
    write_indexed_pack(&custom, "hud_small", 0xAAAA_0002, 1000, &[(0, "0.nutexb", b"t0"), (5, "5.bin", lmb)]);
    write_indexed_pack(&custom, "hud_bare", 0xAAAA_0003, 1000, &[(0, "0.bin", lmb), (49, "49.bin", lmb)]);
    let index = GuiPackIndex::build(&f.context).unwrap();
    let preview = |dplid| index.status_with_preview(dplid, Some(&[49, 0])).unwrap().preview_nutexb_path;

    assert!(preview(0xAAAA_0001).unwrap().ends_with("49.nutexb"));
    assert!(preview(0xAAAA_0002).unwrap().ends_with("0.nutexb"));
    assert_eq!(preview(0xAAAA_0003), None);
    assert_eq!(index.status_with_preview(IMAGE_PACK, None).unwrap(), index.status(IMAGE_PACK).unwrap());
}

#[test]
fn folder_plan_reports_a_package_folder_already_used_by_a_nested_pack() {
    let f = fixture();
    let livemonitor = Path::new(&f.context.workspace_root).join("009gui").join("flash").join("livemonitor");
    // `tournament/pcbinfo` was extracted first, so `tournament/` is already a folder of packs.
    write_pack(&livemonitor.join("tournament"), "pcbinfo", 0xBBBB_0001, 1000, &[("0.bin", b"LMB\0x")]);
    let plan = |structure_name: &str, mode| {
        plan_gui_pack_folder(&GuiPackFolderRequest {
            workspace_root: f.context.workspace_root.clone(),
            package_path: "009gui/flash/livemonitor/tournament".to_string(),
            structure_name: structure_name.to_string(),
            mode,
        })
        .unwrap()
    };

    let same_name = plan("tournament", GuiPackFolderMode::Extract);
    assert_eq!(same_name.relative_path, "009gui/flash/livemonitor/tournament");
    assert!(same_name.exists);
    let suffixed = plan("tournament_a1b2c3d4", GuiPackFolderMode::Extract);
    assert_eq!(suffixed.relative_path, "009gui/flash/livemonitor/tournament/tournament_a1b2c3d4");
    assert!(!suffixed.exists);
    let clone = plan("tournament_mod", GuiPackFolderMode::Clone);
    assert_eq!(clone.relative_path, "009gui/flash/livemonitor/tournament_mod");
    assert!(!clone.exists);

    let error = extract_workspace_gui_pack(ExtractWorkspaceGuiPackRequest {
        dpl_cache_path: f.context.dpl_cache_path.clone(),
        workspace_root: f.context.workspace_root.clone(),
        ob_mod_path: None,
        hash: 0xCCCC_0001,
        package_path: "009gui/flash/livemonitor/tournament".to_string(),
        structure_name: "tournament".to_string(),
    })
    .unwrap_err();
    assert!(error.contains("Choose another folder name"), "{error}");
}

#[test]
fn hud_list_edits_are_checked_against_pack_type_and_existence() {
    let f = fixture();
    let json = f.hud_list_json.display().to_string();
    let edit = |field_hash, value| GuiCellEdit { row_id: 0x20, field_hash, value };

    let written = write_gui_table("hud-list", &json, &[edit(FIELD_DPL_ID, SECOND_LMB_PACK)], &f.context).unwrap();
    let dpl_column = written.table.columns.iter().position(|c| c.hash == FIELD_DPL_ID).unwrap();
    assert_eq!(written.table.rows[1].cells[dpl_column], SECOND_LMB_PACK);
    assert!(Path::new(&format!("{}.orig", written.file_path)).is_file());

    let error = |edits: &[GuiCellEdit]| write_gui_table("hud-list", &json, edits, &f.context).unwrap_err();
    assert!(error(&[edit(FIELD_DPL_ID, IMAGE_PACK)]).contains("needs type 1000"));
    assert!(error(&[edit(FIELD_DPL_ID, ABSENT_PACK)]).contains("is not in the workspace"));
    assert!(error(&[edit(FIELD_DPL_ID, 0)]).contains("not allowed"));
    assert!(error(&[edit(FIELD_ENABLED, 2)]).contains("0 or 1"));
    assert!(error(&[edit(FIELD_NUMBER, 9)]).contains("read-only"));
    let disable_default = GuiCellEdit { row_id: HUD_LIST_DEFAULT_ROW, field_hash: FIELD_ENABLED, value: 0 };
    assert!(error(&[disable_default]).contains("must stay enabled"));

    let reread = read_gui_table("hud-list", &json).unwrap();
    assert_eq!(reread.table.rows[1].cells[dpl_column], SECOND_LMB_PACK);
}

#[test]
fn hud_id_table_rows_with_absent_packs_are_read_only() {
    let f = fixture();
    let json = f.hud_id_json.display().to_string();
    let written = write_hud_id_table(&json, &[HudIdTableEdit { key: 1, dplid: SECOND_LMB_PACK }], &f.context).unwrap();
    assert_eq!(written.table.rows[0].words, vec![SECOND_LMB_PACK]);
    let error = write_hud_id_table(&json, &[HudIdTableEdit { key: 2, dplid: LMB_PACK }], &f.context).unwrap_err();
    assert!(error.contains("read-only"));
    let error = write_hud_id_table(&json, &[HudIdTableEdit { key: 1, dplid: IMAGE_PACK }], &f.context).unwrap_err();
    assert!(error.contains("needs type 1000"));
    assert_eq!(read_hud_id_table(&json).unwrap().table.rows[0].words, vec![SECOND_LMB_PACK]);
}

#[test]
fn consumer_clone_copies_an_extracted_donor_under_a_new_id() {
    let f = fixture();
    let pack = clone_gui_pack_for_consumer(ConsumerGuiCloneRequest {
        dpl_cache_path: f.context.dpl_cache_path.clone(),
        workspace_root: f.context.workspace_root.clone(),
        ob_mod_path: None,
        donor_hash: LMB_PACK,
        consumer_key: "hud_list|0x00000010".to_string(),
        structure_name: "hud_000_skin".to_string(),
        package_path: "009gui/flash/ingamehud/custom/hud_000".to_string(),
    })
    .unwrap();
    assert_ne!(pack.new_hash, LMB_PACK);
    assert_eq!(pack.bind_target, "hud_list|0x00000010");
    let index = GuiPackIndex::build(&f.context).unwrap();
    let status = index.status(pack.new_hash).unwrap();
    assert_eq!(status.source, GuiPackSource::Workspace);
    assert_eq!(status.type_field, Some(1000));
}

#[test]
fn texture_replacement_keeps_shape_and_leaves_lmb_bytes_alone() {
    let dir = tempdir().unwrap();
    let png = |name: &str, size: u32| {
        let path = dir.path().join(name);
        image::RgbaImage::from_pixel(size, size, image::Rgba([10, 20, 30, 255])).save(&path).unwrap();
        path.display().to_string()
    };
    let source_png = png("source.png", 16);
    let staging = dir.path().join("staging.nutexb");
    card_icon_replace_from_png_with_dds_format(
        &staging.display().to_string(),
        &dir.path().display().to_string(),
        &source_png,
        "BC7RgbaUnorm",
    )
    .unwrap();
    let texture = fs::read(&staging).unwrap();
    let lmb = b"LMB\0screen bytes".to_vec();
    let json = write_pack(dir.path(), "screen", LMB_PACK, 1000, &[("0.bin", &lmb), ("1.nutexb", &texture)]);
    let json = json.display().to_string();

    let members = list_gui_pack_members(&json).unwrap();
    assert_eq!(members.type_field, 1000);
    assert_eq!(members.members[0].kind, GuiPackMemberKind::Lmb);
    assert_eq!(members.members[1].kind, GuiPackMemberKind::Nutexb);
    let nutexb_path = members.members[1].file_path.clone();
    let before = read_nutexb_info(&nutexb_path).unwrap();

    let convert = dir.path().join("__convert").display().to_string();
    let wrong = replace_gui_texture_from_png(&nutexb_path, &png("small.png", 8), &convert).unwrap_err();
    assert!(wrong.contains("same size"));
    assert_eq!(fs::read(&nutexb_path).unwrap(), texture);

    let after = replace_gui_texture_from_png(&nutexb_path, &png("same.png", 16), &convert).unwrap();
    assert_eq!((after.width, after.height, after.image_format.clone()), (before.width, before.height, before.image_format));
    assert_eq!(fs::read(dir.path().join("screen").join("0.bin")).unwrap(), lmb);
}
