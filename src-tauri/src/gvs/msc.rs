//! GVS-only MSC editing: preserve native function-table slots and reject stale saves.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use exvs_gvs::package;
use exvs_ps4_common::digest::sha256_hex;
use serde::{Deserialize, Serialize};

use super::model_preview::GvsAssetType;
use crate::msc_roundtrip::{compare_msc_roundtrip_bytes, MscRoundtripCompareReport};
use crate::msc_toolchain::{self, compile, profile::ScriptProfile, DecompileOutput};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditIdentity {
    original_path: String,
    original_sha256: String,
    manifest_sha256: String,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn member(path: &Path) -> Result<(PathBuf, PathBuf), String> {
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    if !matches!(
        path.extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("bscex" | "cscex" | "dscex" | "mismsexc" | "mscsb")
    ) {
        return Err("GVS MSC requires a script member extension".into());
    }
    for root in path.ancestors().skip(1) {
        let sidecar = package::structure_sidecar(root);
        if !sidecar.is_file() {
            continue;
        }
        let manifest = package::load_manifest(root).map_err(String::from)?;
        let matched = manifest.files.iter().any(|entry| {
            let relative = Path::new(&entry.path);
            !relative.is_absolute()
                && !relative
                    .components()
                    .any(|part| matches!(part, std::path::Component::ParentDir))
                && root.join(relative).canonicalize().ok().as_ref() == Some(&path)
        });
        if !matched || !path.starts_with(root) {
            return Err("GVS MSC writes require a GVS manifest member".into());
        }
        return Ok((path, sidecar));
    }
    Err("GVS MSC requires a GVS package manifest".into())
}

fn source_path(binary: &Path, source: &Path) -> Result<PathBuf, String> {
    let expected = binary.with_extension("c");
    let parent = source
        .parent()
        .ok_or("MSC source has no directory")?
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if parent.join(source.file_name().ok_or("MSC source has no filename")?) != expected {
        return Err("GVS MSC source must be the member's sibling C file".into());
    }
    if source.exists() && source.canonicalize().map_err(|error| error.to_string())? != expected {
        return Err("GVS MSC source cannot redirect through a symlink".into());
    }
    Ok(expected)
}

fn identity(binary: &Path, manifest: &Path) -> Result<EditIdentity, String> {
    Ok(EditIdentity {
        original_path: binary.to_string_lossy().into_owned(),
        original_sha256: sha256_hex(&read(binary)?),
        manifest_sha256: sha256_hex(&read(manifest)?),
    })
}

fn check_identity(expected: &EditIdentity, actual: &EditIdentity) -> Result<(), String> {
    if expected.original_path != actual.original_path
        || expected.original_sha256 != actual.original_sha256
        || expected.manifest_sha256 != actual.manifest_sha256
    {
        return Err(
            "The GVS MSC member or manifest changed after decompile; decompile again before saving"
                .into(),
        );
    }
    Ok(())
}

fn staged_write(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let mut staged = tempfile::Builder::new()
        .prefix(".gvs-msc-")
        .tempfile_in(path.parent().ok_or("MSC output has no directory")?)
        .map_err(|error| error.to_string())?;
    staged.write_all(bytes).map_err(|error| error.to_string())?;
    staged
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    Ok(staged)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    staged_write(path, bytes)?
        .persist(path)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// The GVS thinker registration names a code address, not an ordinary numeric ID.
/// Resolve only an exact entry-table address; unknown values remain a hard error.
pub fn decompile_gvs_bytes(bytes: &[u8]) -> Result<DecompileOutput, String> {
    table_offsets(bytes)?;
    let mut result = msc_toolchain::decompile_gvs_in_process(bytes)?;
    let file = msc_toolchain::binary::parse_msc(bytes)?;
    // The shared decompiler emits global0 even when a script has no globals.
    // GVS keeps the source header's allocation, including unused trailing slots.
    let required = file
        .scripts
        .iter()
        .flat_map(|script| script.commands())
        .filter_map(|command| {
            if matches!(command.op, 0x0B | 0x14 | 0x15 | 0x1C..=0x24 | 0x3F..=0x45)
                && command.u32_at(0) == Some(1)
            {
                command.u32_at(1).map(|slot| slot as usize + 1)
            } else {
                None
            }
        })
        .max()
        .unwrap_or(0);
    let allocated = file.unk as usize;
    if allocated < required || allocated > 0x10000 {
        return Err("GVS MSC global allocation is inconsistent with its referenced slots".into());
    }
    let global_index = |line: &str| {
        line.strip_prefix("int global")
            .or_else(|| line.strip_prefix("float global"))
            .and_then(|suffix| suffix.trim().strip_suffix(';'))
            .and_then(|suffix| suffix.parse::<usize>().ok())
    };
    let declared = result.c_source.lines().filter_map(global_index).count();
    let mut adjusted = String::new();
    for line in result.c_source.split_inclusive('\n') {
        let index = global_index(line.trim_end());
        if index.map_or(true, |slot| slot < allocated) {
            adjusted.push_str(line);
        }
        if declared > 0 && index == declared.checked_sub(1) {
            for slot in declared..allocated {
                adjusted.push_str(&format!(
                    "int global{slot};{}",
                    if cfg!(windows) { "\r\n" } else { "\n" }
                ));
            }
        }
    }
    result.c_source = adjusted;
    let thinker_prefix = "sys_1(0x10001, 0, 0x1, ";
    let registry_prefix = "sys_1(0x10002, 0x1, ";
    let mut lines = Vec::new();
    for line in result.c_source.split_inclusive('\n') {
        let field = line
            .find(thinker_prefix)
            .map(|at| (at + thinker_prefix.len(), "thinker"))
            .or_else(|| {
                line.find(registry_prefix).and_then(|at| {
                    let tail = &line[at + registry_prefix.len()..];
                    tail.find(", ")
                        .map(|comma| (at + registry_prefix.len() + comma + 2, "registry callback"))
                })
            });
        if let Some((at, kind)) = field {
            let value = &line[at..];
            if let Some(hex) = value
                .strip_prefix("0x")
                .and_then(|text| text.split_once(')').map(|pair| pair.0))
            {
                let pointer = u32::from_str_radix(hex, 16).map_err(|error| error.to_string())?;
                let target = file
                    .scripts
                    .iter()
                    .find(|script| script.start == pointer)
                    .ok_or_else(|| {
                        format!("Unresolved GVS MSC {kind} pointer 0x{pointer:x}; save is blocked")
                    })?;
                let name = if file.entry_point == target.start {
                    "main"
                } else {
                    &target.name
                };
                lines.push(format!("{}{name}{}", &line[..at], &value[2 + hex.len()..]));
                continue;
            }
        }
        lines.push(line.to_owned());
    }
    result.c_source = lines.concat();
    Ok(result)
}

fn table_offsets(bytes: &[u8]) -> Result<Vec<u32>, String> {
    if bytes.len() < 0x40 {
        return Err("GVS MSC header is truncated".into());
    }
    ScriptProfile::detect(bytes)?;
    let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("validated header"));
    let end = word(0x10);
    let table = (end as usize + 0x30).div_ceil(0x10) * 0x10;
    let count = word(0x18) as usize;
    if end < 0x10 || count == 0 || table.saturating_add(count.saturating_mul(4)) > bytes.len() {
        return Err("GVS MSC function table is truncated or empty".into());
    }
    let offsets: Vec<u32> = (0..count).map(|index| word(table + index * 4)).collect();
    if offsets
        .iter()
        .any(|offset| *offset < 0x10 || *offset >= end)
        || !offsets.contains(&word(0x14))
    {
        return Err("GVS MSC function-table address is out of range".into());
    }
    let strings = (table + count * 4).div_ceil(0x10) * 0x10;
    let string_size = word(0x20) as usize;
    let string_count = word(0x24) as usize;
    if string_count > 0
        && (string_size == 0
            || strings.saturating_add(string_size.saturating_mul(string_count)) > bytes.len())
    {
        return Err("GVS MSC string table is truncated".into());
    }
    Ok(offsets)
}

fn opaque_thinker(unit: &compile::parse::Unit) -> Option<String> {
    use crate::msc_toolchain::compile::parse::{Expr, Function, Stmt};
    fn constant(value: &Expr) -> Option<u32> {
        match value {
            Expr::Int(value) => Some(*value),
            Expr::Unary { op, expr } => {
                let value = constant(expr)?;
                match op.as_str() {
                    "-" => Some(0u32.wrapping_sub(value)),
                    "~" => Some(!value),
                    "!" => Some(u32::from(value == 0)),
                    _ => None,
                }
            }
            Expr::Binary { op, left, right } => {
                let left = constant(left)?;
                let right = constant(right)?;
                match op.as_str() {
                    "+" => Some(left.wrapping_add(right)),
                    "-" => Some(left.wrapping_sub(right)),
                    "*" => Some(left.wrapping_mul(right)),
                    "/" if right != 0 => Some((left as i32).wrapping_div(right as i32) as u32),
                    "%" if right != 0 => Some((left as i32).wrapping_rem(right as i32) as u32),
                    "&" => Some(left & right),
                    "|" => Some(left | right),
                    "^" => Some(left ^ right),
                    "<<" => left.checked_shl(right),
                    ">>" => (left as i32).checked_shr(right).map(|value| value as u32),
                    "==" => Some(u32::from(left == right)),
                    "!=" => Some(u32::from(left != right)),
                    "<" => Some(u32::from((left as i32) < (right as i32))),
                    ">" => Some(u32::from((left as i32) > (right as i32))),
                    "<=" => Some(u32::from((left as i32) <= (right as i32))),
                    ">=" => Some(u32::from((left as i32) >= (right as i32))),
                    "&&" => Some(u32::from(left != 0 && right != 0)),
                    "||" => Some(u32::from(left != 0 || right != 0)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    fn symbol(value: &Expr, functions: &[Function]) -> bool {
        match value {
            Expr::Ident(name) => functions.iter().any(|function| &function.name == name),
            Expr::Unary { op, expr } if op == "&" => symbol(expr, functions),
            _ => false,
        }
    }
    fn expression(value: &Expr, functions: &[Function]) -> bool {
        match value {
            Expr::Call { callee, args } => {
                let syscall = matches!(callee.as_ref(), Expr::Ident(name) if name == "sys_1");
                let argument = |index| args.get(index).and_then(constant);
                let table = argument(0);
                let method = argument(1);
                let empty_registry = syscall
                    && table == Some(0x10002)
                    && method == Some(1)
                    && argument(2) == Some(0)
                    && argument(3) == Some(0);
                let callback = syscall
                    && !empty_registry
                    && ((table == Some(0x10001) && method == Some(0) && argument(2) == Some(1))
                        || (table == Some(0x10002) && method == Some(1)));
                if callback && (args.len() != 4 || !symbol(&args[3], functions)) {
                    return true;
                }
                // Mirror the remaining address-bearing fields typed by cfg.rs.
                // Existing native variable callbacks and null clears are dynamic,
                // while a nonzero numeric address must never survive code growth.
                let typed_pointer = if syscall
                    && matches!(
                        (table, method),
                        (Some(0x10001), Some(0x02 | 0x0a | 0x10))
                            | (Some(0x10002), Some(0x00 | 0x02))
                    ) {
                    Some(3)
                } else if matches!(callee.as_ref(), Expr::Ident(name) if name == "sys_2")
                    && argument(0) == Some(0)
                    && matches!(argument(1), Some(2 | 3 | 4 | 6 | 7 | 8))
                {
                    Some(2)
                } else {
                    None
                };
                if let Some(index) = typed_pointer {
                    let valid = args.get(index).is_some_and(|value| {
                        symbol(value, functions)
                            || matches!(value, Expr::Ident(_))
                            || constant(value) == Some(0)
                    });
                    if !valid {
                        return true;
                    }
                }
                if matches!(callee.as_ref(), Expr::Ident(name) if name == "set_main" || name == "callFunc3")
                    && !args.first().is_some_and(|value| {
                        symbol(value, functions) || matches!(value, Expr::Ident(_))
                    })
                {
                    return true;
                }
                if matches!(callee.as_ref(), Expr::Unary { op, expr } if op == "*" && constant(expr).is_some())
                {
                    return true;
                }
                expression(callee, functions)
                    || args.iter().any(|argument| expression(argument, functions))
            }
            Expr::Unary { expr, .. } => expression(expr, functions),
            Expr::Binary { left, right, .. } | Expr::Assign { left, right, .. } => {
                expression(left, functions) || expression(right, functions)
            }
            _ => false,
        }
    }
    fn statement(value: &Stmt, functions: &[Function]) -> bool {
        match value {
            Stmt::Expr(value)
            | Stmt::Return(Some(value))
            | Stmt::Decl {
                init: Some(value), ..
            } => expression(value, functions),
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                expression(cond, functions)
                    || then_body.iter().any(|value| statement(value, functions))
                    || else_body
                        .as_ref()
                        .is_some_and(|body| body.iter().any(|value| statement(value, functions)))
            }
            Stmt::While { cond, body } => {
                expression(cond, functions) || body.iter().any(|value| statement(value, functions))
            }
            Stmt::Switch {
                cond,
                cases,
                default,
            } => {
                expression(cond, functions)
                    || cases.iter().any(|(_, value)| statement(value, functions))
                    || default
                        .as_ref()
                        .is_some_and(|value| statement(value, functions))
            }
            _ => false,
        }
    }
    unit.functions
        .iter()
        .find(|function| {
            function
                .body
                .iter()
                .any(|value| statement(value, &unit.functions))
        })
        .map(|function| function.name.clone())
}

fn compile_preserving_slots(source: &str, original: &[u8]) -> Result<Vec<u8>, String> {
    let baseline = decompile_gvs_bytes(original)?;
    let old_unit = compile::parse::parse_unit(&baseline.c_source)?;
    let unit = compile::parse::parse_unit(source)?;
    let profile = ScriptProfile::detect(original)?;
    if let Some(function) = opaque_thinker(&unit) {
        return Err(format!("GVS MSC callbacks in {function} require a function symbol or runtime variable, never an opaque offset"));
    }
    if profile == ScriptProfile::Mission {
        return msc_toolchain::compile_in_process_with_profile(source, profile);
    }
    let offsets = table_offsets(original)?;
    let mut sorted = offsets.clone();
    sorted.sort_unstable();
    if sorted.windows(2).any(|pair| pair[0] == pair[1]) || sorted.len() != old_unit.functions.len()
    {
        return Err(
            "GVS MSC has duplicate or missing function-table identities; save is blocked".into(),
        );
    }
    let old_slots: HashMap<&str, usize> = old_unit
        .functions
        .iter()
        .zip(&sorted)
        .map(|(function, offset)| {
            (
                function.name.as_str(),
                offsets
                    .iter()
                    .position(|value| value == offset)
                    .expect("same offsets"),
            )
        })
        .collect();
    let names: Vec<String> = unit
        .functions
        .iter()
        .map(|function| function.name.clone())
        .collect();
    if names.iter().map(String::as_str).ne(old_unit
        .functions
        .iter()
        .map(|function| function.name.as_str()))
    {
        return Err("Changing GVS MSC function declarations or order is unsupported; retain the original declarations before saving".into());
    }
    let order: Vec<usize> = names.iter().map(|name| old_slots[name.as_str()]).collect();
    let scripts = compile::lower::lower_unit(&unit, false, profile)?;
    Ok(compile::emit::emit_file(
        &scripts,
        &names,
        &[],
        profile,
        unit.globals.len() as u32,
        &order,
    ))
}

/// Every editable stock binary must first reproduce all bytes, including its slot table.
pub fn compile_gvs_source(source: &str, original: &[u8]) -> Result<Vec<u8>, String> {
    let baseline = decompile_gvs_bytes(original)?;
    let unchanged = compile_preserving_slots(&baseline.c_source, original)?;
    if unchanged != original {
        let report = compare_msc_roundtrip_bytes(original, &unchanged);
        return Err(format!(
            "GVS MSC stock roundtrip is not byte-faithful at {:?}; save is blocked",
            report.first_divergence_offset
        ));
    }
    compile_preserving_slots(source, original)
}

#[tauri::command]
pub fn gvs_decompile_msc(
    input_path: String,
    output_path: String,
    log_path: String,
    r#type: GvsAssetType,
) -> Result<(), String> {
    let GvsAssetType::Gvs = r#type;
    let _guard = super::unit_model_modding::operation_lock()
        .lock()
        .map_err(|error| error.to_string())?;
    let (binary, manifest) = member(Path::new(&input_path))?;
    let source = source_path(&binary, Path::new(&output_path))?;
    let expected_log = source.with_extension("txt");
    if Path::new(&log_path).file_name() != expected_log.file_name()
        || Path::new(&log_path)
            .parent()
            .ok_or("MSC log has no directory")?
            .canonicalize()
            .map_err(|error| error.to_string())?
            != expected_log.parent().expect("source parent")
    {
        return Err("GVS MSC log must be the source's sibling TXT file".into());
    }
    let before = identity(&binary, &manifest)?;
    let result = decompile_gvs_bytes(&read(&binary)?)?;
    check_identity(&before, &identity(&binary, &manifest)?)?;
    atomic_write(&source, result.c_source.as_bytes())?;
    atomic_write(&expected_log, result.log_text.as_bytes())?;
    atomic_write(
        &source.with_extension("gvs-msc.json"),
        &serde_json::to_vec(&before).map_err(|error| error.to_string())?,
    )
}

fn prepared(
    c_path: &Path,
    original_path: &Path,
) -> Result<(PathBuf, PathBuf, PathBuf, EditIdentity, Vec<u8>), String> {
    let (binary, manifest) = member(original_path)?;
    let source = source_path(&binary, c_path)?;
    let recorded: EditIdentity = serde_json::from_slice(&read(
        &source.with_extension("gvs-msc.json"),
    )?)
    .map_err(|error| format!("GVS MSC identity is missing or invalid; decompile again: {error}"))?;
    let before = identity(&binary, &manifest)?;
    check_identity(&recorded, &before)?;
    let text = fs::read_to_string(&source).map_err(|error| error.to_string())?;
    let bytes = compile_gvs_source(&text, &read(&binary)?)?;
    if fs::read_to_string(&source).map_err(|error| error.to_string())? != text {
        return Err("GVS MSC source changed during compile; retry saving".into());
    }
    check_identity(&before, &identity(&binary, &manifest)?)?;
    Ok((binary, manifest, source, before, bytes))
}

#[tauri::command]
pub fn gvs_compile_msc(
    input_path: String,
    output_path: String,
    r#type: GvsAssetType,
) -> Result<(), String> {
    let GvsAssetType::Gvs = r#type;
    let _guard = super::unit_model_modding::operation_lock()
        .lock()
        .map_err(|error| error.to_string())?;
    let (binary, manifest, source, before, bytes) =
        prepared(Path::new(&input_path), Path::new(&output_path))?;
    let original = read(&binary)?;
    let identity_path = source.with_extension("gvs-msc.json");
    let next_identity = EditIdentity {
        original_path: before.original_path.clone(),
        original_sha256: sha256_hex(&bytes),
        manifest_sha256: before.manifest_sha256.clone(),
    };
    let next_identity = serde_json::to_vec(&next_identity).map_err(|error| error.to_string())?;
    let staged_binary = staged_write(&binary, &bytes)?;
    let staged_identity = staged_write(&identity_path, &next_identity)?;
    check_identity(&before, &identity(&binary, &manifest)?)?;
    staged_binary
        .persist(&binary)
        .map_err(|error| error.to_string())?;
    if let Err(error) = staged_identity.persist(&identity_path) {
        if read(&binary)? != bytes {
            return Err(format!(
                "GVS MSC identity commit failed and the member changed before rollback: {error}"
            ));
        }
        atomic_write(&binary, &original).map_err(|rollback| {
            format!("GVS MSC identity commit failed: {error}; member rollback failed: {rollback}")
        })?;
        return Err(format!(
            "GVS MSC identity commit failed; original member restored: {error}"
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn gvs_verify_msc_roundtrip_from_c(
    c_path: String,
    original_path: String,
    r#type: GvsAssetType,
) -> Result<MscRoundtripCompareReport, String> {
    let GvsAssetType::Gvs = r#type;
    let _guard = super::unit_model_modding::operation_lock()
        .lock()
        .map_err(|error| error.to_string())?;
    let (binary, _, _, _, bytes) = prepared(Path::new(&c_path), Path::new(&original_path))?;
    Ok(compare_msc_roundtrip_bytes(&read(&binary)?, &bytes))
}
