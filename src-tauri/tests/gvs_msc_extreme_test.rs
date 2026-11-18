//! Offline real-GVS MSC save/readback tests. Original game assets remain read-only.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use app_lib::gvs::model_preview::GvsAssetType;
use app_lib::gvs::msc::{
    compile_gvs_source, decompile_gvs_bytes, gvs_compile_msc, gvs_decompile_msc,
    gvs_verify_msc_roundtrip_from_c,
};
use exvs_gvs::package;
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use exvs_ps4_common::{
    archive::{ArchiveHeader, ArchiveIndex, NodeFields},
    archive_write::{ArchiveDraft, DataSource},
};
use serde_json::json;

#[path = "gvs_msc_shared_tail_cases.rs"]
mod gvs_shared_tail_tests;

const SOURCE: &str = r"E:\XB\gvs_mod\002chara\001gundam_001gundam_001";
const SLOTS: [&str; 3] = ["0.bscex", "1.cscex", "2.dscex"];

fn case() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tmp/gvs-unit-model-editor/extreme-msc")
}
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let destination = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).unwrap();
        }
    }
}
fn hashes(package: &Path) -> BTreeMap<String, String> {
    let manifest: package::GvsManifest =
        serde_json::from_slice(&fs::read(package::structure_sidecar(package)).unwrap()).unwrap();
    manifest
        .files
        .iter()
        .map(|entry| {
            (
                entry.path.clone(),
                sha256_hex(&fs::read(package.join(&entry.path)).unwrap()),
            )
        })
        .collect()
}
fn copied(name: &str) -> PathBuf {
    let package = case()
        .join(name)
        .join(format!("run-{}", std::process::id()))
        .join("001gundam_001gundam_001");
    assert!(
        !package.exists(),
        "Use a new evidence directory or explicitly retain the previous run"
    );
    copy_tree(Path::new(SOURCE), &package);
    fs::copy(
        package::structure_sidecar(Path::new(SOURCE)),
        package::structure_sidecar(&package),
    )
    .unwrap();
    package
}
fn decompile(binary: &Path) {
    gvs_decompile_msc(
        text(binary),
        text(&binary.with_extension("c")),
        text(&binary.with_extension("txt")),
        GvsAssetType::Gvs,
    )
    .unwrap();
}
fn save(binary: &Path) -> Result<(), String> {
    gvs_compile_msc(
        text(&binary.with_extension("c")),
        text(binary),
        GvsAssetType::Gvs,
    )
}

fn slot_permutation(bytes: &[u8]) -> Vec<usize> {
    let table = (u32::from_le_bytes(bytes[0x10..0x14].try_into().unwrap()) as usize + 0x30)
        .div_ceil(0x10)
        * 0x10;
    let count = u32::from_le_bytes(bytes[0x18..0x1c].try_into().unwrap()) as usize;
    let offsets: Vec<u32> = (0..count)
        .map(|index| {
            u32::from_le_bytes(
                bytes[table + index * 4..table + index * 4 + 4]
                    .try_into()
                    .unwrap(),
            )
        })
        .collect();
    let mut sorted = offsets.clone();
    sorted.sort_unstable();
    offsets
        .iter()
        .map(|offset| sorted.iter().position(|value| value == offset).unwrap())
        .collect()
}

fn callback_targets(source: &str) -> Vec<String> {
    source
        .lines()
        .filter(|line| {
            line.contains("sys_1(0x10002, 0x1, ") && !line.contains("sys_1(0x10002, 0x1, 0, 0)")
        })
        .map(|line| {
            line.rsplit(", ")
                .next()
                .unwrap()
                .trim()
                .trim_end_matches(");")
                .to_owned()
        })
        .collect()
}

#[test]
fn real_gvs_three_slots_edit_save_reopen_and_full_archive_readback() {
    assert!(
        Path::new(SOURCE).is_dir(),
        "Real GVS fixture is required; no silent skips"
    );
    let original_hashes = hashes(Path::new(SOURCE));
    let original_sidecar = fs::read(package::structure_sidecar(Path::new(SOURCE))).unwrap();
    let source_archive = Path::new(r"E:\shadps4\PKG\GundamV\archives\7C\7C45E54C.bin");
    let original_archive_sha = sha256_file(source_archive).unwrap();
    let package = copied("rust-positive");
    let before = hashes(&package);
    let mut rows = Vec::new();
    for name in SLOTS {
        let binary = package.join("msc").join(name);
        let original = fs::read(&binary).unwrap();
        decompile(&binary);
        let source = binary.with_extension("c");
        let mut c = fs::read_to_string(&source).unwrap();
        if name == "0.bscex" {
            let previous = app_lib::msc_toolchain::decompile_in_process(&original).unwrap();
            assert!(
                previous.c_source.contains("sys_1(0x10001, 0, 0x1, 0x5f73)"),
                "The default EXVS2 decompiler must remain unchanged"
            );
            let previous_bytes =
                app_lib::msc_toolchain::compile_in_process(&previous.c_source).unwrap();
            let previous_report =
                app_lib::msc_roundtrip::compare_msc_roundtrip_bytes(&original, &previous_bytes);
            assert!(
                !previous_report.is_match,
                "The real fixture must reproduce the pre-fix generic path"
            );
            eprintln!("Previous generic GVS path: {previous_report:?}");
            assert!(
                c.contains("sys_1(0x10001, 0, 0x1, func_139)"),
                "Real thinker must be an exact entry-table symbol"
            );
            assert!(!c.contains("sys_1(0x10001, 0, 0x1, 0x5f73)"));
        }
        assert_eq!(
            compile_gvs_source(&c, &original).unwrap(),
            original,
            "stock bytes and function table: {name}"
        );
        c.push_str("\n// AI decision (2026-11-08): comment-only persistence probe; no runtime edits.\n// Origin: AI-assisted MSC test; original global/func/sys owners are preserved.\n// End, origin is AI-assisted MSC test; comment-only source edit.\n");
        fs::write(&source, &c).unwrap();
        for checker in [
            "check_msc_ai_blocks.py",
            "check_msc_opaque_func_ptrs.py",
            "check_msc_action_shape.py",
        ] {
            let output = Command::new("python")
                .arg(
                    case()
                        .ancestors()
                        .nth(3)
                        .unwrap()
                        .join("tools")
                        .join(checker),
                )
                .arg(&source)
                .output()
                .unwrap();
            fs::create_dir_all(case().join("rust-checkers")).unwrap();
            fs::write(
                case()
                    .join("rust-checkers")
                    .join(format!("{name}-{checker}.log")),
                [output.stdout.clone(), output.stderr.clone()].concat(),
            )
            .unwrap();
            assert!(
                output.status.success(),
                "{checker}: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let verify =
            gvs_verify_msc_roundtrip_from_c(text(&source), text(&binary), GvsAssetType::Gvs)
                .unwrap();
        assert!(
            verify.is_match,
            "comment-only edit must retain every original byte: {verify:?}"
        );
        save(&binary).unwrap();
        assert_eq!(fs::read(&binary).unwrap(), original, "saved stock {name}");
        let reopened = decompile_gvs_bytes(&fs::read(&binary).unwrap()).unwrap();
        assert_eq!(
            compile_gvs_source(&reopened.c_source, &original).unwrap(),
            original,
            "reopened {name}"
        );
        rows.push(json!({"name": name, "bytes": original.len(), "originalSha256": sha256_hex(&original), "savedSha256": sha256_hex(&fs::read(&binary).unwrap()), "editedCSha256": sha256_hex(c.as_bytes()), "stockByteIdentical": true, "reopenedByteIdentical": true}));
    }
    assert_eq!(
        hashes(&package),
        before,
        "comment-only saves cannot alter any manifest member"
    );
    // Real, pure-value user edit: func_15 still returns integer zero on this branch.
    // This grows code before func_139, exercising an actual relocated thinker.
    let binary = package.join("msc/0.bscex");
    let c_path = binary.with_extension("c");
    let original = fs::read(&binary).unwrap();
    let c = fs::read_to_string(&c_path).unwrap();
    let registry_callbacks = callback_targets(&c);
    assert_eq!(
        registry_callbacks.len(),
        17,
        "The real fixture must cover every original registry callback"
    );
    assert!(registry_callbacks
        .iter()
        .all(|name| name.starts_with("func_")));
    let edited = c.replacen("return 0;", "// AI decision (2026-11-08): pure-value expression relocation probe.\n// func_15 returns the same integer zero; no state or resource writes are added.\n// Origin: AI-assisted GVS MSC toolchain test; return 0 is equivalent to return (0 + 0).\nreturn (0 + 0);\n// End, origin is AI-assisted GVS MSC toolchain test; pure expression only.", 1);
    assert_ne!(edited, c);
    fs::write(&c_path, &edited).unwrap();
    for checker in [
        "check_msc_ai_blocks.py",
        "check_msc_opaque_func_ptrs.py",
        "check_msc_action_shape.py",
    ] {
        let output = Command::new("python")
            .arg(
                case()
                    .ancestors()
                    .nth(3)
                    .unwrap()
                    .join("tools")
                    .join(checker),
            )
            .arg(&c_path)
            .output()
            .unwrap();
        fs::write(
            case()
                .join("rust-checkers")
                .join(format!("equivalent-{checker}.log")),
            [output.stdout.clone(), output.stderr.clone()].concat(),
        )
        .unwrap();
        assert!(
            output.status.success(),
            "{checker}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    save(&binary).unwrap();
    let changed = fs::read(&binary).unwrap();
    assert_ne!(
        changed, original,
        "A real expression edit must change bytecode"
    );
    assert_eq!(
        slot_permutation(&changed),
        slot_permutation(&original),
        "Every original slot must retain its function identity"
    );
    let old_file = app_lib::msc_toolchain::binary::parse_msc(&original).unwrap();
    let new_file = app_lib::msc_toolchain::binary::parse_msc(&changed).unwrap();
    let old_thinker = old_file
        .scripts
        .iter()
        .find(|function| function.name == "func_139")
        .unwrap()
        .start;
    let new_thinker = new_file
        .scripts
        .iter()
        .find(|function| function.name == "func_139")
        .unwrap()
        .start;
    assert!(
        new_thinker > old_thinker,
        "Earlier expression growth must relocate the thinker"
    );
    let reopened = decompile_gvs_bytes(&changed).unwrap();
    assert!(reopened.c_source.contains("0 + 0"));
    assert!(reopened
        .c_source
        .contains("sys_1(0x10001, 0, 0x1, func_139)"));
    assert_eq!(
        callback_targets(&reopened.c_source),
        registry_callbacks,
        "Every registry callback must retain its original function identity after code growth"
    );
    assert_eq!(
        compile_gvs_source(&reopened.c_source, &changed).unwrap(),
        changed
    );
    fs::write(case().join("equivalent-reopened.c"), &reopened.c_source).unwrap();
    save(&binary).unwrap();
    assert_eq!(
        fs::read(&binary).unwrap(),
        changed,
        "Repeated save must stay stable"
    );
    let after = hashes(&package);
    let changed_paths: Vec<&str> = before
        .iter()
        .filter_map(|(path, digest)| (after[path] != *digest).then_some(path.as_str()))
        .collect();
    assert_eq!(changed_paths, ["msc/0.bscex"]);
    let equivalent = json!({"function":"func_15","beforeExpression":"return 0","afterExpression":"return (0 + 0)","sourceBytes":original.len(),"savedBytes":changed.len(),"sourceSha256":sha256_hex(&original),"savedSha256":sha256_hex(&changed),"oldThinkerOffset":old_thinker,"newThinkerOffset":new_thinker,"registryCallbackCount":registry_callbacks.len(),"registryCallbackIdentitiesPreserved":true,"slotPermutationIdentical":true,"reopenedExpressionPresent":true,"reopenedCompileByteIdentical":true,"repeatedSaveByteIdentical":true});
    let packed = package::build_package_bytes(&package).unwrap();
    let output = case().join("rust-positive/repacked.bin");
    fs::write(&output, &packed).unwrap();
    let index = ArchiveIndex::read_path(&output).unwrap();
    let manifest = package::load_manifest(&package).unwrap();
    let count = manifest.files.len();
    assert_eq!(index.files.len(), manifest.files.len());
    for (file, entry) in manifest.files.iter().enumerate() {
        assert_eq!(index.files[file].type_id, entry.type_id, "type {file}");
        assert_eq!(
            index.read_file(&output, file as u32).unwrap(),
            fs::read(package.join(&entry.path)).unwrap(),
            "member {file} {}",
            entry.path
        );
    }
    assert_eq!(hashes(Path::new(SOURCE)), original_hashes);
    assert_eq!(
        fs::read(package::structure_sidecar(Path::new(SOURCE))).unwrap(),
        original_sidecar
    );
    assert_eq!(sha256_file(source_archive).unwrap(), original_archive_sha);
    fs::write(case().join("rust-positive-report.json"), serde_json::to_vec_pretty(&json!({"grade":"E1/L1 only; no in-game validation", "passed":true,"package":text(&package), "slots":rows,"equivalentEdit":equivalent,"changedMembers":changed_paths,"sourceArchiveSha256":original_archive_sha,"archiveSha256":sha256_hex(&packed),"archiveBytes":packed.len(),"members":count,"allMembersByteIdentical":true,"sourceUnchanged":true})).unwrap()).unwrap();
}

#[test]
fn real_gvs_three_slots_reject_syntax_and_stale_changes_without_overwrite() {
    let package = copied("rust-negative");
    let mut checked = 0;
    for name in SLOTS {
        let binary = package.join("msc").join(name);
        decompile(&binary);
        let c = binary.with_extension("c");
        let original_c = fs::read_to_string(&c).unwrap();
        let original = fs::read(&binary).unwrap();
        let before = hashes(&package);
        for invalid in [
            "void broken( {",
            "int ;",
            "void broken() { unknown_missing_symbol(); }",
            "void broken() { return (1 + ); }",
        ] {
            fs::write(&c, format!("{original_c}\n{invalid}\n")).unwrap();
            let error = save(&binary).expect_err("invalid C must fail");
            assert_eq!(
                hashes(&package),
                before,
                "compile error overwrote a member: {error}"
            );
            checked += 1;
        }
        fs::write(&c, &original_c).unwrap();
        let mut external = original.clone();
        external[0x0c] ^= 1;
        fs::write(&binary, &external).unwrap();
        assert!(save(&binary)
            .unwrap_err()
            .contains("changed after decompile"));
        assert_eq!(fs::read(&binary).unwrap(), external);
        fs::write(&binary, &original).unwrap();
        let sidecar = package::structure_sidecar(&package);
        let manifest_bytes = fs::read(&sidecar).unwrap();
        fs::write(&sidecar, [manifest_bytes.clone(), b"\n".to_vec()].concat()).unwrap();
        assert!(save(&binary)
            .unwrap_err()
            .contains("changed after decompile"));
        assert_eq!(fs::read(&binary).unwrap(), original);
        fs::write(&sidecar, manifest_bytes).unwrap();
        checked += 2;
    }
    let outside = case().join("outside.dscex");
    fs::write(&outside, fs::read(package.join("msc/2.dscex")).unwrap()).unwrap();
    let before = fs::read(&outside).unwrap();
    assert!(gvs_compile_msc(
        text(&outside.with_extension("c")),
        text(&outside),
        GvsAssetType::Gvs
    )
    .is_err());
    assert_eq!(fs::read(&outside).unwrap(), before);
    checked += 1;
    let unlisted = package.join("msc/unlisted.dscex");
    fs::write(&unlisted, &before).unwrap();
    assert!(gvs_compile_msc(
        text(&unlisted.with_extension("c")),
        text(&unlisted),
        GvsAssetType::Gvs
    )
    .unwrap_err()
    .contains("manifest member"));
    assert_eq!(fs::read(&unlisted).unwrap(), before);
    let slot_one = package.join("msc/1.cscex");
    let slot_one_before = fs::read(&slot_one).unwrap();
    assert!(gvs_compile_msc(
        text(&package.join("msc/0.c")),
        text(&slot_one),
        GvsAssetType::Gvs
    )
    .unwrap_err()
    .contains("sibling C file"));
    assert_eq!(fs::read(&slot_one).unwrap(), slot_one_before);
    assert!(serde_json::from_value::<GvsAssetType>(json!("exvs2")).is_err());
    checked += 3;
    fs::write(
        case().join("rust-negative-report.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"negativeCases":checked,"allFailedSavesPreservedMembers":true}),
        )
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn gvs_pointer_relocation_preserves_table_slots_and_unknown_pointer_is_blocked() {
    let original = app_lib::msc_toolchain::compile_in_process(
        "void func_0() { } void func_1() { } void main() { sys_1(0x10001, 0, 1, func_1); sys_1(0x10002, 1, 0, 0); sys_1(0x10002, 1, 0x12345678, func_1); }",
    )
    .unwrap();
    let mut unsorted = original.clone();
    let table = (u32::from_le_bytes(original[0x10..0x14].try_into().unwrap()) as usize + 0x30)
        .div_ceil(0x10)
        * 0x10;
    let a = unsorted[table..table + 4].to_vec();
    let b = unsorted[table + 4..table + 8].to_vec();
    unsorted[table..table + 4].copy_from_slice(&b);
    unsorted[table + 4..table + 8].copy_from_slice(&a);
    let c = decompile_gvs_bytes(&unsorted).unwrap().c_source;
    assert_eq!(compile_gvs_source(&c, &unsorted).unwrap(), unsorted);
    let grown = c.replacen(
        "void func_0()\r\n{",
        "void func_0()\r\n{\r\n    sys_0(0);",
        1,
    );
    assert_ne!(grown, c);
    let saved = compile_gvs_source(&grown, &unsorted).unwrap();
    assert_ne!(saved, unsorted);
    let reopened = decompile_gvs_bytes(&saved).unwrap().c_source;
    assert!(reopened.contains("sys_1(0x10001, 0, 0x1, func_1)"));
    assert_eq!(compile_gvs_source(&reopened, &saved).unwrap(), saved);
    let commented =
        format!("{c}\n// sys_1(0x10001, 0, 1, 0x99999);\n/* sys_1(0x10001, 0, 1, (0x99999)); */\n");
    assert_eq!(
        compile_gvs_source(&commented, &unsorted).unwrap(),
        unsorted,
        "Comment text cannot be interpreted as a syscall"
    );
    for raw in [
        "0x99999",
        "0x1",
        "42",
        "(0x5f73)",
        "0x5f73 + 0",
        "missing_callback",
    ] {
        let broken = c.replace(
            "sys_1(0x10001, 0, 0x1, func_1)",
            &format!("sys_1 ( 65537 , 0 , 1 , {raw} )"),
        );
        assert_ne!(broken, c);
        assert!(compile_gvs_source(&broken, &unsorted)
            .unwrap_err()
            .contains("opaque offset"));
    }
    for call in [
        "set_main(0x10)",
        "callFunc3(0x10)",
        "callFunc3(0x10 + 0)",
        "(*0x10)()",
        "(*(0x10 + 0))()",
        "sys_1(0x10001 + 0, 0, 1, 0x10)",
        "sys_1(0x10002 + 0, 1, 0x12345678, 0x10)",
        "sys_1(0x10001, 2, 0x23, 0x10)",
        "sys_1(0x10001, 0xa, 0, 0x10)",
        "sys_1(0x10002, 0, 0, 0x10)",
        "sys_1(0x10002, 2, 0, 0x10)",
        "sys_2(0, 2, 0x10)",
        "sys_2(0, 3, 0x10)",
        "sys_2(0, 4, 0x10)",
        "sys_2(0, 6, 0x10)",
        "sys_2(0, 7, 0x10)",
        "sys_2(0, 8, 0x10)",
    ] {
        let broken = c.replacen(
            "void main()\r\n{",
            &format!("void main()\r\n{{\r\n    {call};"),
            1,
        );
        assert_ne!(broken, c);
        assert!(
            compile_gvs_source(&broken, &unsorted)
                .unwrap_err()
                .contains("opaque offset"),
            "{call}"
        );
    }
    assert!(
        compile_gvs_source(&format!("{c}\nvoid new_helper() {{}}"), &unsorted)
            .unwrap_err()
            .contains("declarations or order")
    );
    assert!(
        compile_gvs_source(&c.replace("func_1", "renamed_function"), &unsorted)
            .unwrap_err()
            .contains("declarations or order")
    );
    let unknown = app_lib::msc_toolchain::compile_in_process(
        "void main() { sys_1(0x10001, 0, 1, 0x99999); }",
    )
    .unwrap();
    assert!(decompile_gvs_bytes(&unknown)
        .unwrap_err()
        .contains("Unresolved GVS MSC thinker"));
    let unknown_registry = c.replace(
        "sys_1(0x10002, 0x1, 0x12345678, func_1)",
        "sys_1(0x10002, 1, 0x12345678, (0x99999))",
    );
    assert_ne!(unknown_registry, c);
    assert!(compile_gvs_source(&unknown_registry, &unsorted)
        .unwrap_err()
        .contains("opaque offset"));
    for length in [0, 15, 63] {
        assert!(decompile_gvs_bytes(&original[..length]).is_err());
    }
    let mut invalid_table = original.clone();
    invalid_table[0x18..0x1c].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decompile_gvs_bytes(&invalid_table).is_err());
}

#[test]
#[cfg(windows)]
fn locked_identity_rolls_back_binary_and_preserves_the_edited_source() {
    use std::os::windows::fs::OpenOptionsExt;
    fs::create_dir_all(case()).unwrap();
    let temp = tempfile::tempdir_in(case()).unwrap();
    let source = temp.path().join("synthetic.bin");
    let original = app_lib::msc_toolchain::compile_in_process(
        "void func_0() {} void func_1() {} void main() { sys_1(0x10001, 0, 1, func_1); }",
    )
    .unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader {
        kind: 10,
        ..ArchiveHeader::default()
    });
    draft
        .add_file(&[], 0, NodeFields::default(), DataSource::bytes(original))
        .unwrap();
    draft.write_path(&source).unwrap();
    let package_dir = temp.path().join("package");
    package::extract_package(&source, &package_dir, false).unwrap();
    let manifest = package::load_manifest(&package_dir).unwrap();
    let binary = package_dir.join(&manifest.files[0].path);
    decompile(&binary);
    let c = binary.with_extension("c");
    let source_text = fs::read_to_string(&c).unwrap();
    let edited = source_text.replacen("void func_0()\r\n{", "void func_0()\r\n{\r\n// AI decision (2026-11-08): synthetic compiler-only relocation probe.\r\n// Origin: AI-assisted MSC test; no real game source is modified.\r\n    sys_0(0);\r\n// End, origin is AI-assisted MSC test; synthetic fixture only.", 1);
    assert_ne!(edited, source_text);
    fs::write(&c, &edited).unwrap();
    let before = fs::read(&binary).unwrap();
    assert_ne!(compile_gvs_source(&edited, &before).unwrap(), before);
    let identity = c.with_extension("gvs-msc.json");
    let before_identity = fs::read(&identity).unwrap();
    // Permit reads/writes but deny delete/rename, so staging succeeds and persist fails.
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2)
        .open(&identity)
        .unwrap();
    let error = save(&binary).unwrap_err();
    assert!(error.contains("original member restored"), "{error}");
    assert_eq!(fs::read(&binary).unwrap(), before);
    assert_eq!(fs::read(&identity).unwrap(), before_identity);
    assert_eq!(fs::read_to_string(&c).unwrap(), edited);
    drop(locked);
    save(&binary).unwrap();
    assert_ne!(fs::read(&binary).unwrap(), before);

    let mut deep_relative = PathBuf::new();
    for depth in 0..9 {
        deep_relative.push(format!("level-{depth}"));
    }
    deep_relative.push(binary.file_name().unwrap());
    let deep = package_dir.join(&deep_relative);
    fs::create_dir_all(deep.parent().unwrap()).unwrap();
    fs::rename(&binary, &deep).unwrap();
    let mut manifest = package::load_manifest(&package_dir).unwrap();
    manifest.files[0].path = deep_relative.to_string_lossy().replace('\\', "/");
    package::save_manifest(&package_dir, &manifest).unwrap();
    decompile(&deep);
    let before_deep_save = fs::read(&deep).unwrap();
    save(&deep).unwrap();
    assert_eq!(
        fs::read(&deep).unwrap(),
        before_deep_save,
        "Deep members must retain the same manifest and sibling-source guards"
    );
}
