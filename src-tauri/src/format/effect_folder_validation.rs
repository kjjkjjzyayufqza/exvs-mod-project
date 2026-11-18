//! Effect-folder repack validation (read-only; never mutates pack bytes or structure JSON).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crc32fast::hash as crc32_hash;
use ssbh_data::mesh_data::MeshData;

use crate::nutexb_lib::read_nutexb_info;
use crate::format::fhm2d::SubFileStructureEntry;
use crate::format::fhm2d_pack_order::check_packed_layout;
use crate::format::fhm2d_stage_model_folder::{structure_model_folder_type_error, StageModelFile};

use super::{
    build_file_record_map, collect_common_pack, collect_items, collect_model_material_texture_ids,
    collect_models, content_aware_effect_ext, ensure_efxbn_write_target_inside_root,
    file_record_from_value, infer_root_from_structure_path, is_nonempty_required_model_ext,
    item_hash, parse_efxbn_bytes, parse_efxbn_file, parse_forest, read_structure_file,
    resolve_structure_path, validate_efxbn_summary, EFXBN_MODEL_CONTROL_INPUT_SOURCE_BOUND,
    EffectFolderCommonPack, EffectFolderFinding, EffectFolderHash, EffectFolderValidationError,
    EffectFolderValidationResult, EffectFolderValidationSummary, EfxbnSummary,
    EFFECT_FOLDER_COMMON_PACK_NAME, FileRecord, Node,
};

const TABLE_BUDGET_LIMIT: u32 = 16_384;
const EFFECT_ID_BUDGET_LIMIT: u32 = 2_048;

const STAGE_ONLY_EXTENSIONS: &[&str] = &[
    ".nurpdb",
    ".nus3bank",
    ".nushdb",
    ".nufxlb",
    ".nudnbb",
];

const EFFECT_MESH_ATTRIBUTES: &[&str] = &[
    "Position0",
    "Normal0",
    "Binormal0",
    "Tangent0",
    "TextureCoordinate0",
    "HalfFloat2_0",
];

/// Model ids from the 2026-08-15 eleven-pack census that resolve nowhere even with `000common_001`
/// indexed. Empty until an in-scope re-scan repopulates this list.
///
/// While this slice is empty, unresolved model ids (sibling present, id in neither pack) stay
/// warnings so vanilla packs are not rejected. Hard errors turn on only after a scan fills this
/// list and a hash is not listed here.
pub(crate) fn corpus_nowhere_model_ids() -> &'static [i32] {
    &[]
}

/// Same policy as [`corpus_nowhere_model_ids`] for bound colour-map ids.
pub(crate) fn corpus_nowhere_texture_ids() -> &'static [i32] {
    &[]
}

/// Animation ids recorded as census outliers; empty list keeps unresolved animations at warning.
pub(crate) fn corpus_nowhere_animation_ids() -> &'static [i32] {
    &[]
}

fn unresolved_model_is_hard_error(hash: i32) -> bool {
    let census = corpus_nowhere_model_ids();
    !census.is_empty() && !census.contains(&hash)
}

fn unresolved_texture_is_hard_error(hash: i32) -> bool {
    let census = corpus_nowhere_texture_ids();
    !census.is_empty() && !census.contains(&hash)
}

pub(crate) fn structure_should_use_effect_folder_repack(
    structure_json_path: &str,
) -> Result<bool, String> {
    let path = PathBuf::from(structure_json_path);
    let structure = read_structure_file(&path)?;
    let json_dir = path.parent().unwrap_or_else(|| Path::new("."));
    if structure_looks_like_stage_pack(&structure.sub_file_data, json_dir)? {
        return Ok(false);
    }
    Ok(structure_contains_efxbn_payload(&structure.sub_file_data, json_dir)?)
}

fn structure_looks_like_stage_pack(
    sub_file_data: &[serde_json::Value],
    json_dir: &Path,
) -> Result<bool, String> {
    for entry in sub_file_data {
        let record = file_record_from_value(entry, json_dir)?;
        if STAGE_ONLY_EXTENSIONS.contains(&record.actual_ext.as_str()) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn structure_contains_efxbn_payload(
    sub_file_data: &[serde_json::Value],
    json_dir: &Path,
) -> Result<bool, String> {
    for entry in sub_file_data {
        let record = file_record_from_value(entry, json_dir)?;
        if record.actual_ext == ".efxbn" {
            return Ok(true);
        }
        if record.path.is_file() && file_starts_with_efxb(&record.path) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn file_starts_with_efxb(path: &Path) -> bool {
    let mut prefix = [0u8; 4];
    fs::File::open(path)
        .ok()
        .and_then(|mut file| file.read_exact(&mut prefix).ok())
        .is_some_and(|_| prefix == *b"EFXB")
}

pub(crate) fn validate_effect_folder_for_repack_impl(
    effect_root: &str,
    structure_json_path: Option<&str>,
) -> EffectFolderValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let root_path = PathBuf::from(effect_root);
    let structure_path =
        resolve_structure_path(&root_path, structure_json_path).unwrap_or_else(|_| {
            root_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("_structure.json")
        });

    if !root_path.is_dir() {
        push_error(
            &mut errors,
            "input",
            None,
            "input",
            format!("Effect root is not a directory: {}", root_path.display()),
            Some(&root_path),
        );
        return validation_result(effect_root, &structure_path, errors, warnings, None);
    }

    let structure = match read_structure_file(&structure_path) {
        Ok(value) => value,
        Err(error) => {
            push_error(&mut errors, "structure", None, "structure", error, Some(&structure_path));
            return validation_result(effect_root, &structure_path, errors, warnings, None);
        }
    };
    let json_dir = structure_path.parent().unwrap_or_else(|| Path::new("."));

    if let Some(expected) = structure
        .value
        .get("Fhm2dTotalCount")
        .and_then(serde_json::Value::as_u64)
        .map(|v| v as usize)
    {
        if expected != structure.sub_file_data.len() {
            push_error(
                &mut errors,
                "structure",
                None,
                "structure-count",
                format!(
                    "Fhm2dTotalCount is {expected}, but SubFileData has {} entries.",
                    structure.sub_file_data.len()
                ),
                Some(&structure_path),
            );
        }
    }

    match structure_model_folder_type_error(&structure.sub_file_structure) {
        Ok(Some(message)) => push_error(
            &mut errors,
            "models",
            None,
            "structure-model-folder-type",
            message,
            Some(&structure_path),
        ),
        Ok(None) => {}
        Err(error) => push_error(
            &mut errors,
            "models",
            None,
            "structure",
            error,
            Some(&structure_path),
        ),
    }

    let data_by_index = match build_file_record_map(&structure.sub_file_data, json_dir) {
        Ok(map) => map,
        Err(error) => {
            push_error(&mut errors, "structure", None, "structure", error, Some(&structure_path));
            HashMap::new()
        }
    };

    let forest = match parse_forest(&structure.sub_file_structure) {
        Ok(nodes) => nodes,
        Err(error) => {
            push_error(&mut errors, "structure", None, "structure", error, Some(&structure_path));
            Vec::new()
        }
    };

    validate_missing_files_and_payloads(
        &data_by_index,
        &forest,
        &mut errors,
        &mut warnings,
        &structure_path,
    );

    let mut models = Vec::new();
    collect_models(&forest, &data_by_index, &mut models);
    for model in &models {
        if !model.missing_required_exts.is_empty() {
            push_error(
                &mut errors,
                "models",
                Some(&model.name),
                "model-missing-ext",
                format!(
                    "Model folder is missing required file type(s): {}.",
                    model.missing_required_exts.join(", ")
                ),
                None::<&Path>,
            );
        }
        for file in &model.files {
            if file.actual_ext == ".numshb" && Path::new(&file.path).is_file() {
                if let Err(message) = validate_effect_model_numshb(Path::new(&file.path)) {
                    push_error(
                        &mut errors,
                        "models",
                        Some(&file.file_url),
                        "effect-mesh-attributes",
                        message,
                        Some(Path::new(&file.path)),
                    );
                }
            }
        }
    }

    validate_kind_tags_and_stem_hashes(&forest, &data_by_index, &mut errors);
    validate_in_pack_duplicate_hashes(&forest, &data_by_index, &mut errors, &mut warnings);
    validate_registration_order(&forest, &data_by_index, &mut errors);

    let model_hashes: HashSet<i32> = models.iter().map(|m| m.hash.signed).collect();
    let texture_hashes = texture_hashes_from_forest(&forest, &data_by_index);
    let animation_hashes = animation_hashes_from_forest(&forest, &data_by_index);
    let effect_hashes = effect_hashes_from_forest(&forest, &data_by_index);

    let common_pack_present;
    let common_model_hashes;
    let common_texture_hashes;
    let common_effect_hashes;
    let shared_pack_absent;

    match collect_common_pack(&root_path, &mut warnings) {
        Ok(Some(pack)) => {
            common_pack_present = true;
            shared_pack_absent = false;
            common_model_hashes = pack
                .models
                .iter()
                .map(|model| model.hash.signed)
                .collect();
            common_texture_hashes = pack
                .textures
                .iter()
                .filter_map(|texture| texture.hash.as_ref().map(|hash| hash.signed))
                .collect();
            common_effect_hashes = collect_common_effect_hashes(&pack);
        }
        Ok(None) => {
            common_pack_present = false;
            shared_pack_absent = common_pack_root_missing(&root_path);
            common_model_hashes = HashSet::new();
            common_texture_hashes = HashSet::new();
            common_effect_hashes = HashSet::new();
        }
        Err(error) => {
            push_error(&mut errors, "structure", None, "shared-pack", error, Some(&structure_path));
            common_pack_present = false;
            shared_pack_absent = false;
            common_model_hashes = HashSet::new();
            common_texture_hashes = HashSet::new();
            common_effect_hashes = HashSet::new();
        }
    }

    let mut efxbn_count = 0usize;
    let mut texture_count = 0usize;
    let mut unresolved_models = BTreeSet::new();
    let mut from_common_models = BTreeSet::new();

    for item in collect_items(&forest) {
        let Some(file_index) = item.file_index() else {
            continue;
        };
        let Some(record) = data_by_index.get(&file_index) else {
            push_error(
                &mut errors,
                "structure",
                None,
                "structure",
                format!(
                    "SubFileStructure item references missing fileIndex {}.",
                    file_index
                ),
                Some(&structure_path),
            );
            continue;
        };

        if record.actual_ext == ".nutexb" {
            texture_count += 1;
            continue;
        }

        if record.actual_ext != ".efxbn" {
            continue;
        }
        efxbn_count += 1;

        match parse_efxbn_file(record.path.to_string_lossy().as_ref()) {
            Ok(summary) => {
                if summary.effects.is_empty() {
                    push_warning(
                        &mut warnings,
                        "efxbn-empty",
                        format!(
                            "EFXBN {} declares zero effect blocks.",
                            record.file_url
                        ),
                    );
                }
                for problem in validate_efxbn_summary(&summary) {
                    push_error(
                        &mut errors,
                        "efxbn",
                        Some(&record.file_url),
                        "efxbn-structure",
                        problem,
                        Some(&record.path),
                    );
                }
                validate_efxbn_header_budget(&summary, &record.file_url, &mut errors, &mut warnings);

                for hash in &summary.model_ids {
                    resolve_model_reference(
                        hash.signed,
                        &model_hashes,
                        &common_model_hashes,
                        common_pack_present,
                        shared_pack_absent,
                        &mut from_common_models,
                        &mut unresolved_models,
                        &mut errors,
                        &mut warnings,
                        &record.file_url,
                    );
                }

                resolve_texture_references(
                    &summary,
                    &texture_hashes,
                    &common_texture_hashes,
                    common_pack_present,
                    shared_pack_absent,
                    &mut errors,
                    &mut warnings,
                    &record.file_url,
                );

                for hash in &summary.animation_ids {
                    resolve_animation_reference(
                        hash.signed,
                        &animation_hashes,
                        &record.file_url,
                        &mut warnings,
                    );
                }

                for hash in collect_delete_effect_ids(&summary) {
                    resolve_delete_effect_reference(
                        hash,
                        &effect_hashes,
                        &common_effect_hashes,
                        common_pack_present,
                        shared_pack_absent,
                        &record.file_url,
                        &mut warnings,
                    );
                }
            }
            Err(error) => {
                push_error(
                    &mut errors,
                    "efxbn",
                    Some(&record.file_url),
                    "efxbn-parse",
                    error,
                    Some(&record.path),
                );
            }
        }
    }

    for model in &models {
        if let Ok(ids) = collect_model_material_texture_ids(&model.files) {
            for hash in ids {
                if hash.signed == 0 {
                    continue;
                }
                if !texture_hashes.contains(&hash.signed)
                    && !common_texture_hashes.contains(&hash.signed)
                {
                    push_warning(
                        &mut warnings,
                        "unresolved-material-texture",
                        format!(
                            "Model {} material references texture stem hash {} not found in this pack or {EFFECT_FOLDER_COMMON_PACK_NAME}.",
                            model.name,
                            hash.hex
                        ),
                    );
                }
            }
        }
    }

    if !from_common_models.is_empty() {
        push_warning(
            &mut warnings,
            "shared-pack-hit",
            format!(
                "Resolved {} model reference(s) from the shared pack {EFFECT_FOLDER_COMMON_PACK_NAME}.",
                from_common_models.len()
            ),
        );
    }
    for hash in &unresolved_models {
        if shared_pack_absent {
            push_warning(
                &mut warnings,
                "shared-pack-absent",
                format!(
                    "EFXBN references modelId {} while {EFFECT_FOLDER_COMMON_PACK_NAME} is not next to this pack.",
                    EffectFolderHash::from_i32(*hash).hex
                ),
            );
        }
    }

    validation_result(
        effect_root,
        &structure_path,
        errors,
        warnings,
        Some(EffectFolderValidationSummary {
            total_files: structure.sub_file_data.len(),
            efxbn_count,
            model_count: models.len(),
            texture_count,
            unresolved_model_id_count: unresolved_models.len(),
        }),
    )
}

pub(crate) fn repack_effect_folder_from_structure_impl(
    structure_json_path: &str,
    output_path: &str,
    atomic_write: bool,
    progress_callback: Option<&dyn Fn(crate::format::fhm2d_pack::RepackProgress)>,
) -> Result<crate::format::fhm2d_pack::RepackResult, String> {
    let structure = PathBuf::from(structure_json_path);
    let effect_root = infer_root_from_structure_path(&structure)?;
    let validation = validate_effect_folder_for_repack_impl(
        &effect_root.to_string_lossy(),
        Some(structure_json_path),
    );
    if !validation.valid {
        let messages = validation
            .errors
            .iter()
            .map(|e| e.message.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("Effect folder validation failed: {messages}"));
    }
    let result = crate::format::fhm2d_pack::repack_fhm2d_from_structure(
        structure_json_path,
        output_path,
        atomic_write,
        progress_callback,
    )?;
    let bytes = fs::read(output_path)
        .map_err(|error| format!("Failed to read packed output {}: {error}", output_path))?;
    commit_effect_pack_output(output_path, &bytes)?;
    Ok(result)
}

/// Persists packed `.fhm2d` bytes and refuses outputs whose type table disagrees with the file table.
pub(crate) fn commit_effect_pack_output(output_path: &str, bytes: &[u8]) -> Result<(), String> {
    fs::write(output_path, bytes).map_err(|error| {
        format!("Failed to write packed output {output_path}: {error}")
    })?;
    if let Err(layout_error) = check_packed_layout(bytes) {
        let _ = fs::remove_file(output_path);
        return Err(format!("Packed layout check failed: {layout_error}"));
    }
    Ok(())
}

pub(crate) fn write_efxbn_file_impl(
    effect_root: &str,
    path: &str,
    summary: &EfxbnSummary,
) -> Result<super::EfxbnFileWriteResult, String> {
    let target = Path::new(path);
    if !target.is_file() {
        return Err(format!("EFXBN target is not an existing file: {path}"));
    }
    if !target
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("efxbn"))
    {
        return Err(format!("EFXBN target is not a .efxbn file: {path}"));
    }
    ensure_efxbn_write_target_inside_root(Path::new(effect_root), target)?;

    let original = fs::read(target)
        .map_err(|error| format!("Failed to read existing efxbn {path}: {error}"))?;
    if let Ok(parsed) = parse_efxbn_bytes(&original, path) {
        let trailing = parsed.trailing_offset as usize;
        if original.len() > trailing {
            let tail = &original[trailing..];
            if tail.iter().any(|byte| *byte != 0) {
                return Err(format!(
                    "Refusing to write {path}: file has {extra} trailing byte(s) after the model-control region; save would drop them.",
                    extra = tail.len()
                ));
            }
        }
    }

    for problem in validate_efxbn_summary(summary) {
        return Err(format!("EFXBN validation failed: {problem}"));
    }

    let bytes = super::build_efxbn_bytes(summary)?;
    let parent = target
        .parent()
        .ok_or_else(|| format!("EFXBN target has no parent directory: {path}"))?;
    let temp = parent.join(format!(
        "{}.efxbn-write-tmp",
        target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("effect")
    ));
    fs::write(&temp, &bytes)
        .map_err(|e| format!("Failed to stage efxbn write {}: {e}", temp.display()))?;
    if let Err(error) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Failed to replace efxbn {path}: {error}"));
    }

    let rewritten = parse_efxbn_bytes(&bytes, path)?;
    Ok(super::EfxbnFileWriteResult {
        path: path.to_string(),
        byte_len: bytes.len(),
        summary: rewritten,
    })
}

fn validate_missing_files_and_payloads(
    data_by_index: &HashMap<i32, FileRecord>,
    _forest: &[Node],
    errors: &mut Vec<EffectFolderValidationError>,
    _warnings: &mut Vec<EffectFolderFinding>,
    _structure_path: &Path,
) {
    for record in data_by_index.values() {
        if !record.path.is_file() {
            push_error(
                errors,
                "files",
                Some(&record.file_url),
                "missing-file",
                format!("Missing file: {}", record.file_url),
                Some(&record.path),
            );
            continue;
        }
        if record.actual_ext == ".nutexb" {
            if let Err(message) = read_nutexb_info(record.path.to_string_lossy().as_ref()) {
                push_error(
                    errors,
                    "textures",
                    Some(&record.file_url),
                    "nutexb-unreadable",
                    message,
                    Some(&record.path),
                );
            }
            continue;
        }
        if is_nonempty_required_model_ext(&record.actual_ext) {
            match fs::metadata(&record.path) {
                Ok(meta) if meta.len() == 0 => push_error(
                    errors,
                    "models",
                    Some(&record.file_url),
                    "empty-model-payload",
                    "Required model file is empty placeholder.",
                    Some(&record.path),
                ),
                Ok(_) => {}
                Err(error) => push_error(
                    errors,
                    "files",
                    Some(&record.file_url),
                    "file-stat",
                    format!("Failed to stat file: {error}"),
                    Some(&record.path),
                ),
            }
        }
    }
}

fn validate_effect_model_numshb(path: &Path) -> Result<(), String> {
    let mesh = MeshData::from_file(path).map_err(|error| error.to_string())?;
    if !mesh.is_vs2 || (mesh.major_version, mesh.minor_version) != (1, 8) {
        return Err(format!(
            "Effect model mesh {} must be VS2/OB v1.8, got {}.{}.{}",
            path.display(),
            if mesh.is_vs2 { "VS2" } else { "other" },
            mesh.major_version,
            mesh.minor_version
        ));
    }
    for object in &mesh.objects {
        let mut names = HashSet::new();
        for attribute in object
            .positions
            .iter()
            .chain(&object.normals)
            .chain(&object.binormals)
            .chain(&object.tangents)
            .chain(&object.texture_coordinates)
            .chain(&object.color_sets)
        {
            names.insert(attribute.name.as_str());
        }
        for required in EFFECT_MESH_ATTRIBUTES {
            if !names.contains(required) {
                return Err(format!(
                    "Effect model mesh {} object {} is missing required attribute {required}.",
                    path.display(),
                    object.name
                ));
            }
        }
    }
    Ok(())
}

fn validate_kind_tags_and_stem_hashes(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
    errors: &mut Vec<EffectFolderValidationError>,
) {
    let mut pending: Vec<_> = forest.iter().rev().map(|node| (node, false)).collect();
    while let Some((item, inside_model)) = pending.pop() {
        if let Node::Folder {
            entry, children, ..
        } = item
        {
            let inside_model =
                inside_model || matches!(entry, SubFileStructureEntry::Folder { unk3: 2, .. });
            pending.extend(children.iter().rev().map(|child| (child, inside_model)));
            continue;
        }
        let Some(file_index) = item.file_index() else {
            continue;
        };
        let Some(record) = data_by_index.get(&file_index) else {
            continue;
        };
        let entry = item.item_entry();
        let unk2 = entry.and_then(|e| match e {
            SubFileStructureEntry::Item { unk2, .. } => Some(unk2.as_str()),
            _ => None,
        });
        if record.actual_ext == ".efxbn" {
            if unk2 != Some("00000000") {
                push_error(
                    errors,
                    "structure",
                    Some(&record.file_url),
                    "kind-tag",
                    format!(
                        "EFXBN fileIndex {file_index} must use item tag 00000000, not {unk2:?}."
                    ),
                    Some(&record.path),
                );
            }
        } else if record.actual_ext == ".nutexb" {
            if unk2 != Some("01000000") {
                push_error(
                    errors,
                    "structure",
                    Some(&record.file_url),
                    "kind-tag",
                    format!(
                        "Texture fileIndex {file_index} must use item tag 01000000, not {unk2:?}."
                    ),
                    Some(&record.path),
                );
            }
        }
        // SetupNewFormat consumes these typed model payloads positionally. Their
        // unk3 is role/profile metadata, not a separate resource-registry hash.
        // Keep the enclosing kind-2 folder's resource hash check below.
        let model_payload = match record.actual_ext.as_str() {
            ".nusktb" => Some(StageModelFile::Skeleton),
            ".numatb" => Some(StageModelFile::Material),
            ".numshb" => Some(StageModelFile::Mesh),
            ".numdlb" => Some(StageModelFile::Model),
            ".jnttbl" | ".bin" => Some(StageModelFile::JointTable),
            _ => None,
        };
        if inside_model && model_payload.is_some_and(|role| unk2 == Some(role.unk2())) {
            continue;
        }
        if let Some(entry) = item.item_entry() {
            if let SubFileStructureEntry::Item { .. } = entry {
                if let Some(hash) = item_hash(entry) {
                    if let Err(message) = verify_named_stem_hash(&record.file_base_name, hash) {
                        push_error(
                            errors,
                            "structure",
                            Some(&record.file_url),
                            "stem-hash-mismatch",
                            message,
                            Some(&record.path),
                        );
                    }
                }
            }
        }
    }
    let mut model_nodes = Vec::new();
    collect_models(forest, data_by_index, &mut model_nodes);
    for model in model_nodes {
        if let Err(message) = verify_named_stem_hash(&model.name, model.hash.signed) {
            push_error(
                errors,
                "models",
                Some(&model.name),
                "stem-hash-mismatch",
                message,
                None::<&Path>,
            );
        }
    }
}

fn verify_named_stem_hash(stem: &str, stored: i32) -> Result<(), String> {
    if stem.is_empty() || stem.chars().all(|c| c.is_ascii_digit()) {
        return Ok(());
    }
    let expected = crc32_hash(stem.to_ascii_lowercase().as_bytes()) as i32;
    if expected != stored {
        return Err(format!(
            "Name stem `{stem}` implies hash {expected:#x}, but structure stores {stored:#x}."
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum RegistryKind {
    Effect,
    Texture,
    Model,
    Animation,
}

fn validate_in_pack_duplicate_hashes(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
    errors: &mut Vec<EffectFolderValidationError>,
    _warnings: &mut Vec<EffectFolderFinding>,
) {
    let mut seen: HashMap<RegistryKind, HashMap<i32, String>> = HashMap::new();
    for item in collect_items(forest) {
        let Some(file_index) = item.file_index() else {
            continue;
        };
        let Some(record) = data_by_index.get(&file_index) else {
            continue;
        };
        let hash = item
            .item_entry()
            .and_then(|entry| item_hash(entry));
        let kind = match record.actual_ext.as_str() {
            ".efxbn" if file_starts_with_efxb(&record.path) || record.actual_ext == ".efxbn" => {
                Some(RegistryKind::Effect)
            }
            ".nutexb" => Some(RegistryKind::Texture),
            ".nuanmb" if content_aware_effect_ext(&record.path, record.file_type.clone()) == ".nuanmb" => {
                Some(RegistryKind::Animation)
            }
            _ => None,
        };
        if let (Some(kind), Some(hash)) = (kind, hash) {
            let label = record.file_url.clone();
            let table = seen.entry(kind).or_default();
            if let Some(previous) = table.get(&hash) {
                push_error(
                    errors,
                    "structure",
                    Some(&label),
                    "duplicate-hash",
                    format!(
                        "Duplicate {} hash {} (also used by {}).",
                        registry_kind_name(kind),
                        EffectFolderHash::from_i32(hash).hex,
                        previous
                    ),
                    Some(&record.path),
                );
            } else {
                table.insert(hash, label);
            }
        }
    }
    let mut model_nodes = Vec::new();
    collect_models(forest, data_by_index, &mut model_nodes);
    for model in model_nodes {
        let table = seen.entry(RegistryKind::Model).or_default();
        if let Some(previous) = table.get(&model.hash.signed) {
            push_error(
                errors,
                "models",
                Some(&model.name),
                "duplicate-hash",
                format!(
                    "Duplicate model hash {} (also used by {}).",
                    model.hash.hex,
                    previous
                ),
                None::<&Path>,
            );
        } else {
            table.insert(model.hash.signed, model.name.clone());
        }
    }
}

fn registry_kind_name(kind: RegistryKind) -> &'static str {
    match kind {
        RegistryKind::Effect => "effect",
        RegistryKind::Texture => "texture",
        RegistryKind::Model => "model",
        RegistryKind::Animation => "animation",
    }
}

struct FlatEntry {
    position: usize,
    file_index: i32,
    is_efxbn: bool,
    texture_hash: Option<i32>,
}

fn validate_registration_order(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
    errors: &mut Vec<EffectFolderValidationError>,
) {
    let flat = flatten_registration_walk(forest, data_by_index);
    let texture_positions: BTreeMap<i32, usize> = flat
        .iter()
        .filter_map(|entry| {
            entry
                .texture_hash
                .map(|hash| (hash, entry.position))
        })
        .collect();

    for entry in &flat {
        if !entry.is_efxbn {
            continue;
        }
        let Some(record) = data_by_index.get(&entry.file_index) else {
            continue;
        };
        let Ok(summary) = parse_efxbn_file(record.path.to_string_lossy().as_ref()) else {
            continue;
        };
        for texture_id in sampled_color_map_ids(&summary) {
            if let Some(&texture_pos) = texture_positions.get(&texture_id) {
                if texture_pos > entry.position {
                    push_error(
                        errors,
                        "efxbn",
                        Some(&record.file_url),
                        "registration-order",
                        format!(
                            "Texture {} is registered after EFXBN {} but is sampled by it.",
                            EffectFolderHash::from_i32(texture_id).hex,
                            record.file_url
                        ),
                        Some(&record.path),
                    );
                }
            }
        }
    }
}

fn flatten_registration_walk(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
) -> Vec<FlatEntry> {
    let mut out = Vec::new();
    walk_registration_nodes(forest, data_by_index, &mut out);
    out
}

fn walk_registration_nodes(
    nodes: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
    out: &mut Vec<FlatEntry>,
) {
    for node in nodes {
        match node {
            Node::Item { file_index, entry, .. } => {
                let Some(record) = data_by_index.get(file_index) else {
                    continue;
                };
                let position = out.len();
                let is_efxbn = record.actual_ext == ".efxbn";
                let texture_hash = if record.actual_ext == ".nutexb"
                    && matches!(
                        entry,
                        SubFileStructureEntry::Item { unk2, .. } if unk2 == "01000000"
                    )
                {
                    item_hash(entry)
                } else {
                    None
                };
                out.push(FlatEntry {
                    position,
                    file_index: *file_index,
                    is_efxbn,
                    texture_hash,
                });
            }
            Node::Folder { children, .. } => walk_registration_nodes(children, data_by_index, out),
        }
    }
}

fn sampled_color_map_ids(summary: &EfxbnSummary) -> BTreeSet<i32> {
    let controls = &summary.model_controls;
    let bound = |slot: i32| {
        usize::try_from(slot).ok().is_some_and(|index| {
            controls.get(index).is_some_and(|control| {
                control.input_source_type == EFXBN_MODEL_CONTROL_INPUT_SOURCE_BOUND
            })
        })
    };
    let mut ids = BTreeSet::new();
    for effect in &summary.effects {
        for slot in effect.color_texture_parameter_index {
            if slot >= 0 && bound(slot) {
                if let Some(control) = controls.get(slot as usize) {
                    if control.color_map_id != 0 {
                        ids.insert(control.color_map_id);
                    }
                }
            }
        }
        if effect.effect_type == 3 {
            let slot = effect.color_texture_parameter_index[1];
            if slot >= 0 && bound(slot) {
                if let Some(control) = controls.get(slot as usize) {
                    if control.color_map_id != 0 {
                        ids.insert(control.color_map_id);
                    }
                }
            }
        }
    }
    ids
}

fn texture_hashes_from_forest(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
) -> HashSet<i32> {
    collect_items(forest)
        .into_iter()
        .filter_map(|item| {
            let file_index = item.file_index()?;
            let record = data_by_index.get(&file_index)?;
            if record.actual_ext != ".nutexb" {
                return None;
            }
            item.item_entry().and_then(|entry| item_hash(entry))
        })
        .collect()
}

fn animation_hashes_from_forest(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
) -> HashSet<i32> {
    collect_items(forest)
        .into_iter()
        .filter_map(|item| {
            let file_index = item.file_index()?;
            let record = data_by_index.get(&file_index)?;
            if content_aware_effect_ext(&record.path, record.file_type.clone()) != ".nuanmb" {
                return None;
            }
            item.item_entry().and_then(|entry| item_hash(entry))
        })
        .collect()
}

fn effect_hashes_from_forest(
    forest: &[Node],
    data_by_index: &HashMap<i32, FileRecord>,
) -> HashSet<i32> {
    collect_items(forest)
        .into_iter()
        .filter_map(|item| {
            let file_index = item.file_index()?;
            let record = data_by_index.get(&file_index)?;
            if record.actual_ext != ".efxbn" {
                return None;
            }
            item.item_entry().and_then(|entry| item_hash(entry))
        })
        .collect()
}

fn collect_common_effect_hashes(pack: &EffectFolderCommonPack) -> HashSet<i32> {
    let structure_path = PathBuf::from(&pack.structure_json_path);
    let structure = read_structure_file(&structure_path).unwrap_or_else(|_| {
        super::StructureFile {
            value: serde_json::Value::Null,
            sub_file_data: Vec::new(),
            sub_file_structure: Vec::new(),
        }
    });
    let json_dir = structure_path.parent().unwrap_or_else(|| Path::new("."));
    let data_by_index = build_file_record_map(&structure.sub_file_data, json_dir)
        .unwrap_or_default();
    effect_hashes_from_forest(
        &parse_forest(&structure.sub_file_structure).unwrap_or_default(),
        &data_by_index,
    )
}

fn collect_delete_effect_ids(summary: &EfxbnSummary) -> BTreeSet<i32> {
    summary
        .effects
        .iter()
        .map(|effect| effect.delete_effect_id as i32)
        .filter(|id| *id != 0)
        .collect()
}

fn resolve_model_reference(
    hash: i32,
    own: &HashSet<i32>,
    common: &HashSet<i32>,
    common_pack_present: bool,
    shared_pack_absent: bool,
    from_common: &mut BTreeSet<i32>,
    unresolved: &mut BTreeSet<i32>,
    errors: &mut Vec<EffectFolderValidationError>,
    warnings: &mut Vec<EffectFolderFinding>,
    item: &str,
) {
    if hash == 0 || own.contains(&hash) {
        return;
    }
    if common.contains(&hash) {
        from_common.insert(hash);
        return;
    }
    unresolved.insert(hash);
    if shared_pack_absent {
        return;
    }
    if corpus_nowhere_model_ids().contains(&hash) {
        push_warning(
            warnings,
            "unresolved-model",
            format!(
                "EFXBN references modelId {} that exists in neither this pack nor {EFFECT_FOLDER_COMMON_PACK_NAME} (known vanilla census outlier).",
                EffectFolderHash::from_i32(hash).hex
            ),
        );
        return;
    }
    if common_pack_present {
        let message = format!(
            "EFXBN references modelId {} that exists in neither this pack nor {EFFECT_FOLDER_COMMON_PACK_NAME}.",
            EffectFolderHash::from_i32(hash).hex
        );
        if unresolved_model_is_hard_error(hash) {
            push_error(
                errors,
                "efxbn",
                Some(item),
                "unresolved-model",
                message,
                None::<&Path>,
            );
        } else {
            push_warning(warnings, "unresolved-model", message);
        }
    }
}

fn resolve_texture_references(
    summary: &EfxbnSummary,
    own: &HashSet<i32>,
    common: &HashSet<i32>,
    common_pack_present: bool,
    shared_pack_absent: bool,
    errors: &mut Vec<EffectFolderValidationError>,
    warnings: &mut Vec<EffectFolderFinding>,
    item: &str,
) {
    for texture_id in sampled_color_map_ids(summary) {
        if own.contains(&texture_id) || common.contains(&texture_id) {
            continue;
        }
        if shared_pack_absent {
            push_warning(
                warnings,
                "shared-pack-absent",
                format!(
                    "EFXBN references bound textureId {} while {EFFECT_FOLDER_COMMON_PACK_NAME} is not next to this pack.",
                    EffectFolderHash::from_i32(texture_id).hex
                ),
            );
            continue;
        }
        if corpus_nowhere_texture_ids().contains(&texture_id) {
            push_warning(
                warnings,
                "unresolved-texture",
                format!(
                    "EFXBN references textureId {} that exists in neither this pack nor {EFFECT_FOLDER_COMMON_PACK_NAME} (known vanilla census outlier).",
                    EffectFolderHash::from_i32(texture_id).hex
                ),
            );
            continue;
        }
        if common_pack_present {
            let message = format!(
                "EFXBN references bound textureId {} that exists in neither this pack nor {EFFECT_FOLDER_COMMON_PACK_NAME}.",
                EffectFolderHash::from_i32(texture_id).hex
            );
            if unresolved_texture_is_hard_error(texture_id) {
                push_error(
                    errors,
                    "efxbn",
                    Some(item),
                    "unresolved-texture",
                    message,
                    None::<&Path>,
                );
            } else {
                push_warning(warnings, "unresolved-texture", message);
            }
        }
    }
}

fn resolve_animation_reference(
    hash: i32,
    own: &HashSet<i32>,
    item: &str,
    warnings: &mut Vec<EffectFolderFinding>,
) {
    if hash == 0 || own.contains(&hash) {
        return;
    }
    if corpus_nowhere_animation_ids().contains(&hash) {
        push_warning(
            warnings,
            "unresolved-animation",
            format!(
                "EFXBN references animationHash {} not present in this pack (known vanilla census outlier).",
                EffectFolderHash::from_i32(hash).hex
            ),
        );
        return;
    }
    push_warning(
        warnings,
        "unresolved-animation",
        format!(
            "EFXBN in {} references animationHash {} not present in this pack.",
            item,
            EffectFolderHash::from_i32(hash).hex
        ),
    );
}

fn resolve_delete_effect_reference(
    hash: i32,
    own: &HashSet<i32>,
    common: &HashSet<i32>,
    _common_pack_present: bool,
    shared_pack_absent: bool,
    item: &str,
    warnings: &mut Vec<EffectFolderFinding>,
) {
    if hash == 0 || own.contains(&hash) || common.contains(&hash) {
        return;
    }
    if shared_pack_absent {
        push_warning(
            warnings,
            "shared-pack-absent",
            format!(
                "EFXBN references deleteEffectId {} while {EFFECT_FOLDER_COMMON_PACK_NAME} is not next to this pack.",
                EffectFolderHash::from_i32(hash).hex
            ),
        );
        return;
    }
    push_warning(
        warnings,
        "unresolved-delete-effect",
        format!(
            "EFXBN in {} references deleteEffectId {} that is not registered in this pack or {EFFECT_FOLDER_COMMON_PACK_NAME}.",
            item,
            EffectFolderHash::from_i32(hash).hex
        ),
    );
}

fn validate_efxbn_header_budget(
    summary: &EfxbnSummary,
    item: &str,
    errors: &mut Vec<EffectFolderValidationError>,
    warnings: &mut Vec<EffectFolderFinding>,
) {
    if summary.effect_count > TABLE_BUDGET_LIMIT {
        push_error(
            errors,
            "efxbn",
            Some(item),
            "table-budget",
            format!(
                "EFXBN declares {count} effect blocks; this pack alone may not exceed {TABLE_BUDGET_LIMIT}. (Boot package totals are much larger; do not add packs together.)",
                count = summary.effect_count
            ),
            None::<&Path>,
        );
    }
    if summary.model_control_config_count > TABLE_BUDGET_LIMIT {
        push_error(
            errors,
            "efxbn",
            Some(item),
            "table-budget",
            format!(
                "EFXBN declares {count} texture parameters; this pack alone may not exceed {TABLE_BUDGET_LIMIT}.",
                count = summary.model_control_config_count
            ),
            None::<&Path>,
        );
    }
    let multi_key_curves = summary
        .effects
        .iter()
        .flat_map(|effect| effect.control_references.iter())
        .filter(|reference| reference.selector > 1)
        .count();
    if multi_key_curves as u32 > TABLE_BUDGET_LIMIT {
        push_error(
            errors,
            "efxbn",
            Some(item),
            "table-budget",
            format!(
                "EFXBN uses {multi_key_curves} multi-key curves; this pack alone may not exceed {TABLE_BUDGET_LIMIT} curve registrations."
            ),
            None::<&Path>,
        );
    }
    if summary.effect_count > EFFECT_ID_BUDGET_LIMIT {
        push_warning(
            warnings,
            "table-budget",
            format!(
                "EFXBN declares {count} effect blocks; the game effect-id table holds {EFFECT_ID_BUDGET_LIMIT} entries per manager.",
                count = summary.effect_count
            ),
        );
    }
}

fn common_pack_root_missing(root: &Path) -> bool {
    super::common_pack_root(root)
        .ok()
        .flatten()
        .is_some_and(|common| !common.is_dir())
}

fn push_error(
    errors: &mut Vec<EffectFolderValidationError>,
    phase: &str,
    item: Option<&str>,
    code: &str,
    message: impl Into<String>,
    path: Option<impl AsRef<Path>>,
) {
    errors.push(EffectFolderValidationError {
        phase: phase.to_string(),
        item: item.map(str::to_string),
        code: code.to_string(),
        message: message.into(),
        path: path.map(|p| p.as_ref().to_string_lossy().to_string()),
    });
}

fn push_warning(warnings: &mut Vec<EffectFolderFinding>, code: &str, message: impl Into<String>) {
    warnings.push(EffectFolderFinding {
        code: code.to_string(),
        message: message.into(),
    });
}

fn validation_result(
    effect_root: &str,
    structure_path: &Path,
    errors: Vec<EffectFolderValidationError>,
    warnings: Vec<EffectFolderFinding>,
    summary: Option<EffectFolderValidationSummary>,
) -> EffectFolderValidationResult {
    let summary = summary.unwrap_or(EffectFolderValidationSummary {
        total_files: 0,
        efxbn_count: 0,
        model_count: 0,
        texture_count: 0,
        unresolved_model_id_count: 0,
    });
    EffectFolderValidationResult {
        valid: errors.is_empty(),
        effect_root: effect_root.to_string(),
        structure_json_path: structure_path.to_string_lossy().to_string(),
        summary,
        errors,
        warnings,
    }
}
