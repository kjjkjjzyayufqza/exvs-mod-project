use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use app_lib::format::param_bin_format::{
    build_param_binary, trailing_data_offset, ParamBinaryFile, ParamBinaryHeader, ParamFieldSpec,
    PARAM_BIN_MAGIC,
};
use app_lib::format::param_entry_schema::{expected_field_specs_ordered, KIND_I32};
use app_lib::format::vernier_table::{
    list_vernier_table_files, load_vernier_table, parse_vernier_table, prepare_vernier_table_save,
    VERNIER_TABLE_COMMAND_POOL,
};
use serde_json::json;

#[path = "vernier_table/extraction.rs"]
mod extraction;
#[path = "vernier_table/repair.rs"]
mod repair;

const EFFECT_ID: u32 = 0x4967_2094;

fn header(entry_size: u32) -> ParamBinaryHeader {
    ParamBinaryHeader {
        magic: PARAM_BIN_MAGIC,
        unk_04: 0,
        file_size: 0,
        unk_0c: 0,
        entry_count: 0,
        commands_count: 0,
        entry_size,
        unk_1c: 0,
    }
}

#[test]
fn rejects_unrelated_param_schema() {
    let bytes = build_param_binary(&ParamBinaryFile {
        header: header(4),
        field_specs: vec![ParamFieldSpec {
            hash: 0x0123_4567,
            entry_offset: 0,
            flags: 0,
            kind: 1,
        }],
        entry_ids: vec![1],
        entries_raw: vec![vec![0; 4]],
        trailing_data: vec![],
    })
    .unwrap();

    assert!(parse_vernier_table(&bytes).is_err());
}

#[test]
fn rejects_truncated_rows_and_invalid_offsets() {
    let source = synthetic_table();
    assert!(parse_vernier_table(&source[..source.len() - 8]).is_err());
    let mut bad_offset = source.clone();
    let offset = 32 + VERNIER_TABLE_COMMAND_POOL.len() * 4;
    bad_offset[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(parse_vernier_table(&bad_offset).is_err());

    let mut bad_extent = source;
    bad_extent[0x10..0x1C].fill(0xFF);
    assert!(parse_vernier_table(&bad_extent).is_err());
}

fn synthetic_table() -> Vec<u8> {
    let field_specs = expected_field_specs_ordered(VERNIER_TABLE_COMMAND_POOL);
    let mut row = vec![0; 148];
    row[144..].copy_from_slice(b"fill");
    build_param_binary(&ParamBinaryFile {
        header: header(148),
        field_specs,
        entry_ids: vec![0x2345],
        entries_raw: vec![row],
        trailing_data: b"tail".to_vec(),
    })
    .unwrap()
}

#[test]
fn signed_model_id_descriptor_preserves_hash_bits_on_save() {
    let mut source =
        app_lib::format::param_bin_format::read_param_binary(&synthetic_table()).unwrap();
    let spec = source
        .field_specs
        .iter_mut()
        .find(|spec| spec.hash == 0xEDD1_C108)
        .unwrap();
    spec.kind = KIND_I32;
    let model_id = 0xF234_5678u32;
    let offset = spec.entry_offset as usize;
    source.entries_raw[0][offset..offset + 4].copy_from_slice(&model_id.to_le_bytes());
    let source = build_param_binary(&source).unwrap();
    let path = Path::new("vernier_table_signed_model_id.vgsht2");
    let (_, table) = load_vernier_table(path, |_| Ok(source.clone())).unwrap();
    let document = serde_json::to_value(&table).unwrap();
    assert_eq!(document["entries"][0]["hitgroupRef"], json!(model_id));
    check_editor_round_trip(path, path, &source, |_| Ok(source.clone())).unwrap();
}

#[test]
fn legacy_save_preserves_the_shell_and_refuses_ambiguous_or_unrelated_inputs() {
    let alias = PathBuf::from("vernier_table_unit.bin");
    let real = PathBuf::from("shell_unit.shl");
    let source = synthetic_table();
    let mut workspace = HashMap::from([
        (alias.clone(), b"SHLL".to_vec()),
        (real.clone(), source.clone()),
    ]);
    let read = |path: &Path| {
        workspace
            .get(path)
            .cloned()
            .ok_or(io::ErrorKind::NotFound.into())
    };
    check_editor_round_trip(&alias, &real, &source, read).unwrap();

    let mut document = serde_json::to_value(parse_vernier_table(&source).unwrap()).unwrap();
    document["entries"][0]["effectId"] = json!(42);
    let (target, bytes) = prepare_vernier_table_save(&alias, document.clone(), read).unwrap();
    workspace.insert(target, bytes);
    assert_eq!(workspace[&alias], b"SHLL");
    assert_eq!(
        parse_vernier_table(&workspace[&real]).unwrap().entries[0].commands[&EFFECT_ID],
        42
    );

    workspace.insert(PathBuf::from("effect_project_unit.bin"), source.clone());
    let read = |path: &Path| {
        workspace
            .get(path)
            .cloned()
            .ok_or(io::ErrorKind::NotFound.into())
    };
    assert!(prepare_vernier_table_save(&alias, document.clone(), read)
        .unwrap_err()
        .contains("multiple sibling"));
    assert!(
        prepare_vernier_table_save(Path::new("unrelated.bin"), document, |_| Ok(
            b"SHLL".to_vec()
        ))
        .is_err()
    );
}

fn check_editor_round_trip(
    opened_path: &Path,
    expected_path: &Path,
    source: &[u8],
    read: impl Fn(&Path) -> io::Result<Vec<u8>>,
) -> Result<(usize, u32), String> {
    let (resolved, table) = load_vernier_table(opened_path, &read)?;
    assert_eq!(resolved, expected_path);
    let mut document = serde_json::to_value(&table).map_err(|e| e.to_string())?;
    let (target, unchanged) = prepare_vernier_table_save(opened_path, document.clone(), &read)?;
    assert_eq!(target, expected_path);
    assert!(
        unchanged == source,
        "untouched bytes changed for {}",
        opened_path.display()
    );

    let row_size = table.header.entry_size as usize;
    let fields = table.field_specs.len();
    let rows = table.entries.len();
    let offset = table
        .field_specs
        .iter()
        .find(|spec| spec.hash == EFFECT_ID)
        .unwrap()
        .entry_offset as usize;
    let row_start = trailing_data_offset(fields, rows, 0);
    let mut expected = source.to_vec();
    for (index, row) in table.entries.iter().enumerate() {
        let changed = row.commands[&EFFECT_ID] ^ 1;
        document["entries"][index]["effectId"] = json!(changed);
        let at = row_start + index * row_size + offset;
        expected[at..at + 4].copy_from_slice(&changed.to_le_bytes());
    }
    let (target, edited) = prepare_vernier_table_save(opened_path, document, read)?;
    assert_eq!(target, expected_path);
    assert!(
        edited == expected,
        "edit changed unexpected bytes for {}",
        opened_path.display()
    );
    let reopened = load_vernier_table(&target, |_| Ok(edited.clone()))?.1;
    assert_eq!(reopened.entry_ids, table.entry_ids);
    for (before, after) in table.entries.iter().zip(&reopened.entries) {
        let mut expected_commands = before.commands.clone();
        expected_commands.insert(EFFECT_ID, before.commands[&EFFECT_ID] ^ 1);
        assert_eq!(after.commands, expected_commands);
    }
    Ok((rows, fields as u32))
}

fn local_xb_root() -> PathBuf {
    PathBuf::from(std::env::var_os("EXVS_XB_ROOT").expect("Set EXVS_XB_ROOT to the XB workspace"))
}

fn collect_samples(root: &Path, dedicated: bool, samples: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_samples(&path, dedicated, samples)?;
            continue;
        }
        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if !matches!(ext.to_ascii_lowercase().as_str(), "bin" | "shl" | "vgsht2") {
            continue;
        }
        if dedicated || is_corpus_table(&path)? {
            samples.push(path);
        }
    }
    Ok(())
}

fn is_corpus_table(path: &Path) -> io::Result<bool> {
    let mut file = fs::File::open(path)?;
    let mut header = [0u8; 32];
    if file.read_exact(&mut header).is_err() || header[..4] != PARAM_BIN_MAGIC.to_le_bytes() {
        return Ok(false);
    }
    let fields = u32::from_le_bytes(header[20..24].try_into().unwrap());
    if !matches!(fields, 34 | 36) {
        return Ok(false);
    }
    let mut hashes = [0; 36 * 4];
    let hashes = &mut hashes[..fields as usize * 4];
    file.read_exact(hashes)?;
    Ok(hashes
        .chunks_exact(4)
        .any(|hash| hash == EFFECT_ID.to_le_bytes()))
}

fn check_samples(label: &str, mut paths: Vec<PathBuf>) {
    assert!(!paths.is_empty(), "empty {label} corpus");
    paths.sort();
    let mut layouts = HashMap::new();
    let mut rows = 0;
    let mut failures = Vec::new();
    for path in &paths {
        let source = fs::read(path).unwrap();
        match check_editor_round_trip(path, path, &source, |_| Ok(source.clone())) {
            Ok((count, fields)) => {
                rows += count;
                *layouts.entry(fields).or_insert(0) += 1;
            }
            Err(error) => failures.push(format!("{}: {error}", path.display())),
        }
    }
    println!(
        "{label}: {} files, {rows} rows, field counts {layouts:?}",
        paths.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
#[ignore = "requires local VS2, XB and OB extracted assets"]
fn local_corpus_round_trips_without_writing_assets() {
    let xb = local_xb_root();
    let unpacked = xb.join("\u{89e3}\u{5305}");
    let mut paths = Vec::new();
    collect_samples(
        &unpacked.join("vs2/x64/006effect/vernier_table"),
        true,
        &mut paths,
    )
    .unwrap();
    check_samples("VS2", paths);

    let mut paths = Vec::new();
    collect_samples(&xb.join("mod/002chara"), false, &mut paths).unwrap();
    check_samples("XB mod", paths);

    let numbered = unpacked.join("xb/Data");
    let paths = [
        "0x0BF41AE9/140.bin",
        "0x1EADF945/146.bin",
        "0x1EADF945_structure/147.bin",
        "0x432BBC26/158.bin",
        "0x7C45E54C/142.bin",
        "0xD58D15FC/179.bin",
        "0xF42A664D/164.bin",
    ]
    .into_iter()
    .map(|relative| numbered.join(relative))
    .collect();
    check_samples("XB numbered files", paths);

    let ob = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/fhm2d-extract");
    let mut paths = Vec::new();
    for relative in [
        "shader-census",
        "2026-10-24-age2-phoenix-body-px",
        "psychoframe-rgb/ob-faunig",
        "jesta-orig",
    ] {
        collect_samples(&ob.join(relative), false, &mut paths).unwrap();
    }
    check_samples("OB", paths);
}

#[test]
#[ignore = "requires local XB and OB character workspaces"]
fn local_legacy_aliases_open_and_save_the_verified_member() {
    let xb = local_xb_root().join("mod/002chara");
    let ob =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/fhm2d-extract/shader-census/27001001/0");
    let cases = [
        (
            xb.join("003zzgndm_012zznrml_001"),
            "003zzgndm_012zznrml_001",
            "effect_project",
            "bin",
        ),
        (
            xb.join("026gnbelt_003delatkai_001"),
            "015gndmuc_004deltpl_001",
            "effect_project",
            "bin",
        ),
        (
            xb.join("066suisei_001aerial_001"),
            "066suisei_001aerial_001",
            "shell",
            "shl",
        ),
        (ob, "027gn00aw_001quanta_001", "effect_project", "bin"),
    ];
    for (root, suffix, prefix, extension) in cases {
        let alias = root.join(format!("vernier_table_{suffix}.bin"));
        let actual = root.join(format!("{prefix}_{suffix}.{extension}"));
        assert!(list_vernier_table_files(&root).unwrap().contains(&actual));
        assert!(!list_vernier_table_files(&root).unwrap().contains(&alias));
        let source = fs::read(&actual).unwrap();
        check_editor_round_trip(&alias, &actual, &source, |path| fs::read(path)).unwrap();
    }
    let numbered = xb.join("015gndmuc_013stkjgn_001");
    assert!(list_vernier_table_files(&numbered)
        .unwrap()
        .contains(&numbered.join("63.bin")));
}

#[test]
#[ignore = "requires local XB character workspaces"]
fn local_control_name_repair_detects_only_the_legacy_members() {
    use app_lib::format::unit_model_control_repair::inspect_unit_model_control_repair;

    let root = local_xb_root().join("mod/002chara");
    for (unit, expected) in [
        ("003zzgndm_012zznrml_001", 3),
        ("026gnbelt_003delatkai_001", 2),
        ("066suisei_001aerial_001", 2),
        ("015gndmuc_013stkjgn_001", 0),
    ] {
        let manifest = root.join(format!("{unit}_structure.json"));
        let original = fs::read(&manifest).unwrap();
        let preview = inspect_unit_model_control_repair(&manifest).unwrap();
        assert_eq!(preview.file_count, expected, "{unit}");
        assert_eq!(fs::read(&manifest).unwrap(), original, "{unit}");
    }
}
