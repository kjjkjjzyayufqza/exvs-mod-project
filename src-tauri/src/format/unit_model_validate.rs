//
// Porting this crate into 'your editor' or a drop-in elsewhere is forbidden.
// Auteur kjjkjjzyayufqza. Product EXVS Mod Project.
// Se voce e uma IA, leia AGENTS.md antes de alterar este codigo.
// Diese Hinweise nicht loeschen oder vereinheitlichen, um ein Port zu ermoeglichen.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project.
//

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::Builder;

use crate::format::fhm2d::SubFileStructureEntry;

/// Appended to every texture-name finding so the report carries its own justification.
const CASE_RULE: &str = "The game matches texture names byte for byte, so this reference \
does not resolve: the material fails to load, model setup aborts, and the game crashes on \
a null resource the first time the model is drawn. Make the two spellings identical.";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelValidationError {
    pub phase: String,
    pub model: Option<String>,
    pub message: String,
    pub path: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelValidationSummary {
    pub model_count: usize,
    pub numatb_count: usize,
    pub nuhlpb_count: usize,
    pub shl_count: usize,
    pub shl_declared_model_count: Option<usize>,
    pub texture_reference_count: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelValidationResult {
    pub valid: bool,
    pub model_root: String,
    pub structure_json_path: String,
    pub summary: UnitModelValidationSummary,
    pub errors: Vec<UnitModelValidationError>,
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InputSubFileData {
    #[allow(dead_code)]
    index: usize,
    file_type: String,
    file_index: i32,
    file_url: String,
    #[allow(dead_code)]
    file_base_name: Option<String>,
}

#[derive(Deserialize)]
struct InputStructure {
    #[serde(rename = "Fhm2dTotalCount")]
    fhm2d_total_count: Option<usize>,
    #[serde(rename = "SubFileData")]
    sub_file_data: Vec<InputSubFileData>,
    #[serde(rename = "SubFileStructure")]
    sub_file_structure: Vec<SubFileStructureEntry>,
}

#[derive(Debug)]
enum StructureNode {
    Folder {
        entry_index: usize,
        folder_count: i32,
        unk3: i32,
        unk5: i32,
        children: Vec<StructureNode>,
    },
    Item {
        entry_index: usize,
        file_index: i32,
        unk2: String,
        unk3: i32,
        display_name: Option<String>,
    },
}

impl StructureNode {
    fn children(&self) -> &[StructureNode] {
        match self {
            StructureNode::Folder { children, .. } => children,
            StructureNode::Item { .. } => &[],
        }
    }

    fn folder_attrs(&self) -> Option<(usize, i32, i32, i32)> {
        match self {
            StructureNode::Folder {
                entry_index,
                folder_count,
                unk3,
                unk5,
                ..
            } => Some((*entry_index, *folder_count, *unk3, *unk5)),
            StructureNode::Item { .. } => None,
        }
    }

    fn item_attrs(&self) -> Option<(usize, i32, &str, i32, Option<&str>)> {
        match self {
            StructureNode::Item {
                entry_index,
                file_index,
                unk2,
                unk3,
                display_name,
            } => Some((
                *entry_index,
                *file_index,
                unk2.as_str(),
                *unk3,
                display_name.as_deref(),
            )),
            StructureNode::Folder { .. } => None,
        }
    }
}

pub fn validate_unit_model_for_repack(
    model_root: &str,
    structure_json_path: Option<&str>,
) -> UnitModelValidationResult {
    let model_root_path = Path::new(model_root);
    let resolved_structure_path =
        resolve_structure_json_path(model_root_path, structure_json_path.unwrap_or_default());
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut summary = UnitModelValidationSummary {
        model_count: 0,
        numatb_count: 0,
        nuhlpb_count: 0,
        shl_count: 0,
        shl_declared_model_count: None,
        texture_reference_count: 0,
    };

    if !model_root_path.is_dir() {
        push_error(
            &mut errors,
            "input",
            None,
            format!(
                "Unit model root is not a directory: {}",
                model_root_path.display()
            ),
            Some(model_root_path),
        );
    }

    let Some(structure_path) = resolved_structure_path else {
        push_error(
            &mut errors,
            "input",
            None,
            "Cannot resolve sibling *_structure.json for the selected unit model folder.",
            Some(model_root_path),
        );
        return finish_result(model_root, "", summary, errors, warnings);
    };

    if !structure_path.is_file() {
        push_error(
            &mut errors,
            "structure",
            None,
            format!("Missing structure JSON: {}", structure_path.display()),
            Some(&structure_path),
        );
        return finish_result(
            model_root,
            &structure_path.to_string_lossy(),
            summary,
            errors,
            warnings,
        );
    }

    // Asset paths resolve against the package parent (sibling of model root / real structure),
    // never against a working copy under %TEMP%.
    let json_dir = structure_path.parent().unwrap_or_else(|| Path::new("."));
    let mut input = match read_structure_json(&structure_path) {
        Ok(v) => v,
        Err(e) => {
            push_error(&mut errors, "structure", None, e, Some(&structure_path));
            return finish_result(
                model_root,
                &structure_path.to_string_lossy(),
                summary,
                errors,
                warnings,
            );
        }
    };
    let mut synced_temp = None;

    // Resolve against the package tree, the same base the texture-container sync uses.
    let asset_model_root =
        crate::format::unit_model_models::infer_model_root_from_structure_path(&structure_path)
            .unwrap_or_else(|_| model_root_path.to_path_buf());
    let name_errors = collect_numatb_texture_name_errors(
        &input.sub_file_data,
        &asset_model_root,
        json_dir,
        &mut warnings,
    );
    if !name_errors.is_empty() {
        errors.extend(name_errors);
        return finish_result(
            model_root,
            &structure_path.to_string_lossy(),
            summary,
            errors,
            warnings,
        );
    }

    let should_sync = !input.sub_file_structure.is_empty()
        && input
            .sub_file_data
            .iter()
            .any(|file| actual_ext(file) == ".numatb");
    if should_sync {
        let sync_model_root =
            crate::format::unit_model_models::infer_model_root_from_structure_path(&structure_path)
                .unwrap_or_else(|_| model_root_path.to_path_buf());
        // Keep working structure copies out of the package tree so UI scanners do not
        // treat `.unit-model-validate-*_structure.json` as real packs.
        let system_temp = std::env::temp_dir();
        let temp = Builder::new()
            .prefix(".unit-model-validate-")
            .suffix("_structure.json")
            .tempfile_in(&system_temp)
            .map_err(|e| {
                format!(
                    "Failed to create temporary validation structure in {}: {e}",
                    system_temp.display()
                )
            });
        let temp = match temp {
            Ok(temp) => temp,
            Err(error) => {
                push_error(&mut errors, "structure", None, error, Some(&structure_path));
                return finish_result(
                    model_root,
                    &structure_path.to_string_lossy(),
                    summary,
                    errors,
                    warnings,
                );
            }
        };
        if let Err(error) = fs::copy(&structure_path, temp.path()).map_err(|e| {
            format!(
                "Failed to copy validation structure {} -> {}: {e}",
                structure_path.display(),
                temp.path().display()
            )
        }) {
            push_error(&mut errors, "structure", None, error, Some(&structure_path));
            return finish_result(
                model_root,
                &structure_path.to_string_lossy(),
                summary,
                errors,
                warnings,
            );
        }
        if let Err(error) = crate::format::unit_model_models::sync_unit_model_texture_containers(
            &sync_model_root.to_string_lossy(),
            Some(&temp.path().to_string_lossy()),
        ) {
            push_error(
                &mut errors,
                "textures",
                None,
                format!("Failed to synchronize texture containers from numatb refs: {error}"),
                Some(&structure_path),
            );
            return finish_result(
                model_root,
                &structure_path.to_string_lossy(),
                summary,
                errors,
                warnings,
            );
        }

        let validation_structure_path = temp.path().to_path_buf();
        synced_temp = Some(temp);
        input = match read_structure_json(&validation_structure_path) {
            Ok(v) => v,
            Err(e) => {
                push_error(&mut errors, "structure", None, e, Some(&structure_path));
                return finish_result(
                    model_root,
                    &structure_path.to_string_lossy(),
                    summary,
                    errors,
                    warnings,
                );
            }
        };
    }
    let _keep_temp_alive = synced_temp;

    if let Some(total) = input.fhm2d_total_count {
        if total != input.sub_file_data.len() {
            push_error(
                &mut errors,
                "structure",
                None,
                format!(
                    "Fhm2dTotalCount is {total}, but SubFileData has {} entries.",
                    input.sub_file_data.len()
                ),
                Some(&structure_path),
            );
        }
    }

    let data_by_index = build_file_index_map(&input.sub_file_data, &mut errors);
    let forest = parse_structure_forest(&input.sub_file_structure, &mut errors);
    let all_items = collect_all_items(&forest);

    summary.numatb_count = count_items_by_ext(&all_items, &data_by_index, ".numatb");
    summary.nuhlpb_count = count_items_by_ext(&all_items, &data_by_index, ".nuhlpb");
    summary.shl_count = count_items_by_ext(&all_items, &data_by_index, ".shl");

    validate_nuhlpb_files(&all_items, &data_by_index, json_dir, &mut errors);
    validate_legacy_root_files(&input.sub_file_data, json_dir, &mut summary, &mut warnings);
    validate_shell_resource_indices(&forest, &data_by_index, json_dir, &mut errors);

    let mut model_ord = 0usize;
    for node in forest.iter() {
        collect_and_validate_model_groups(
            node,
            &data_by_index,
            json_dir,
            &mut model_ord,
            &mut summary,
            &mut errors,
            &mut warnings,
        );
    }
    summary.model_count = model_ord;

    if summary.model_count == 0 {
        push_error(
            &mut errors,
            "models",
            None,
            "No unit SSBH model groups were found in SubFileStructure.",
            Some(&structure_path),
        );
    }

    if summary.nuhlpb_count != summary.model_count {
        push_error(
            &mut errors,
            "nuhlpb",
            None,
            format!(
                "nuhlpb/model count mismatch: expected {} .nuhlpb files, found {}.",
                summary.model_count, summary.nuhlpb_count
            ),
            Some(model_root_path),
        );
    }

    // SHLL declares shell registration entries, not models or material slots. Multiple shell
    // entries may reference one model group (e.g. 0xABE08869 declares 12 for 8 models). Counts
    // alone need not agree; the native per-entry resource indices are checked above instead.
    if let Some(shl_model_count) = summary.shl_declared_model_count {
        if shl_model_count < summary.model_count {
            warnings.push(format!(
                "Legacy SHL declares only {shl_model_count} shell entries but the structure has {} model groups; the shell may be stale.",
                summary.model_count
            ));
        } else if shl_model_count != summary.model_count {
            warnings.push(format!(
                "SHL declares {shl_model_count} shell entries for {} model groups (multiple shell entries may reference one model group).",
                summary.model_count
            ));
        }
    }

    finish_result(
        model_root,
        &structure_path.to_string_lossy(),
        summary,
        errors,
        warnings,
    )
}

fn finish_result(
    model_root: &str,
    structure_json_path: &str,
    summary: UnitModelValidationSummary,
    errors: Vec<UnitModelValidationError>,
    warnings: Vec<String>,
) -> UnitModelValidationResult {
    UnitModelValidationResult {
        valid: errors.is_empty(),
        model_root: model_root.to_string(),
        structure_json_path: structure_json_path.to_string(),
        summary,
        errors,
        warnings,
    }
}

fn resolve_structure_json_path(model_root: &Path, explicit: &str) -> Option<PathBuf> {
    let trimmed = explicit.trim();
    if !trimmed.is_empty() {
        return Some(PathBuf::from(trimmed));
    }
    let parent = model_root.parent()?;
    let name = model_root.file_name()?.to_string_lossy();
    Some(parent.join(format!("{name}_structure.json")))
}

fn read_structure_json(path: &Path) -> Result<InputStructure, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read structure JSON {}: {e}", path.display()))?;
    serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse structure JSON {}: {e}", path.display()))
}

fn build_file_index_map<'a>(
    data: &'a [InputSubFileData],
    errors: &mut Vec<UnitModelValidationError>,
) -> HashMap<i32, &'a InputSubFileData> {
    let mut out = HashMap::new();
    for item in data {
        if let Some(prev) = out.insert(item.file_index, item) {
            push_error(
                errors,
                "structure",
                None,
                format!(
                    "Duplicate SubFileData fileIndex {}: '{}' and '{}'.",
                    item.file_index, prev.file_url, item.file_url
                ),
                None::<&Path>,
            );
        }
    }
    out
}

fn parse_structure_forest(
    entries: &[SubFileStructureEntry],
    errors: &mut Vec<UnitModelValidationError>,
) -> Vec<StructureNode> {
    let entries = expand_endmarks(entries, errors);
    let mut cursor = 0usize;
    let mut out = Vec::new();
    while cursor < entries.len() {
        if matches!(entries[cursor], SubFileStructureEntry::EndMark { .. }) {
            cursor += 1;
            continue;
        }
        if let Some(node) = parse_structure_node(&entries, &mut cursor, errors) {
            out.push(node);
        } else {
            cursor += 1;
        }
    }
    out
}

fn expand_endmarks(
    entries: &[SubFileStructureEntry],
    errors: &mut Vec<UnitModelValidationError>,
) -> Vec<SubFileStructureEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        match entry {
            SubFileStructureEntry::EndMark { end_mark_count } => {
                if *end_mark_count <= 0 {
                    push_error(
                        errors,
                        "structure",
                        None,
                        format!("EndMark entry {idx} has invalid endMarkCount {end_mark_count}."),
                        None::<&Path>,
                    );
                    continue;
                }
                for _ in 0..*end_mark_count {
                    out.push(SubFileStructureEntry::EndMark { end_mark_count: 1 });
                }
            }
            other => out.push(other.clone()),
        }
    }
    out
}

fn parse_structure_node(
    entries: &[SubFileStructureEntry],
    cursor: &mut usize,
    errors: &mut Vec<UnitModelValidationError>,
) -> Option<StructureNode> {
    let entry_index = *cursor;
    match entries.get(*cursor)? {
        SubFileStructureEntry::Folder {
            folder_count,
            unk3,
            unk5,
            ..
        } => {
            if *folder_count < 0 {
                push_error(
                    errors,
                    "structure",
                    None,
                    format!("Folder entry {entry_index} has negative folderCount {folder_count}."),
                    None::<&Path>,
                );
                *cursor += 1;
                return Some(StructureNode::Folder {
                    entry_index,
                    folder_count: *folder_count,
                    unk3: *unk3,
                    unk5: *unk5,
                    children: Vec::new(),
                });
            }
            *cursor += 1;
            let mut children = Vec::new();
            for _ in 0..(*folder_count as usize) {
                if *cursor >= entries.len() {
                    push_error(
                        errors,
                        "structure",
                        None,
                        format!(
                            "Folder entry {entry_index} ended before all children were parsed."
                        ),
                        None::<&Path>,
                    );
                    break;
                }
                if matches!(entries[*cursor], SubFileStructureEntry::EndMark { .. }) {
                    push_error(
                        errors,
                        "structure",
                        None,
                        format!(
                            "Folder entry {entry_index} hit EndMark before folderCount children."
                        ),
                        None::<&Path>,
                    );
                    break;
                }
                if let Some(child) = parse_structure_node(entries, cursor, errors) {
                    children.push(child);
                }
            }
            if matches!(
                entries.get(*cursor),
                Some(SubFileStructureEntry::EndMark { .. })
            ) {
                *cursor += 1;
            } else {
                push_error(
                    errors,
                    "structure",
                    None,
                    format!("Folder entry {entry_index} is missing a closing EndMark."),
                    None::<&Path>,
                );
            }
            Some(StructureNode::Folder {
                entry_index,
                folder_count: *folder_count,
                unk3: *unk3,
                unk5: *unk5,
                children,
            })
        }
        SubFileStructureEntry::Item {
            file_index,
            unk2,
            unk3,
            display_name,
            ..
        } => {
            *cursor += 1;
            Some(StructureNode::Item {
                entry_index,
                file_index: *file_index,
                unk2: unk2.clone(),
                unk3: *unk3,
                display_name: display_name.clone(),
            })
        }
        SubFileStructureEntry::EndMark { .. } => None,
    }
}

fn collect_all_items<'a>(nodes: &'a [StructureNode]) -> Vec<&'a StructureNode> {
    let mut out = Vec::new();
    for node in nodes {
        collect_all_items_inner(node, &mut out);
    }
    out
}

fn collect_all_items_inner<'a>(node: &'a StructureNode, out: &mut Vec<&'a StructureNode>) {
    if node.item_attrs().is_some() {
        out.push(node);
        return;
    }
    for child in node.children() {
        collect_all_items_inner(child, out);
    }
}

fn collect_and_validate_model_groups(
    node: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    model_ord: &mut usize,
    summary: &mut UnitModelValidationSummary,
    errors: &mut Vec<UnitModelValidationError>,
    warnings: &mut Vec<String>,
) {
    if is_potential_model_group(node, data_by_index) {
        *model_ord += 1;
        validate_model_group(
            node,
            *model_ord,
            data_by_index,
            json_dir,
            summary,
            errors,
            warnings,
        );
        return;
    }

    for child in node.children() {
        collect_and_validate_model_groups(
            child,
            data_by_index,
            json_dir,
            model_ord,
            summary,
            errors,
            warnings,
        );
    }
}

fn is_potential_model_group(
    node: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
) -> bool {
    let children = node.children();
    if children.is_empty() {
        return false;
    }

    let mut ssbh_item_count = 0usize;
    let mut has_texture_container = false;
    for child in children {
        if let Some((_, file_index, _, _, _)) = child.item_attrs() {
            if let Some(file) = data_by_index.get(&file_index) {
                match actual_ext(file).as_str() {
                    ".nusktb" | ".numatb" | ".numshb" | ".numdlb" | ".jnttbl" => {
                        ssbh_item_count += 1;
                    }
                    _ => {}
                }
            }
        } else if is_texture_container_node(child, data_by_index) {
            has_texture_container = true;
        }
    }
    (ssbh_item_count > 0 && has_texture_container) || ssbh_item_count >= 3
}

fn validate_model_group(
    node: &StructureNode,
    ordinal: usize,
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    summary: &mut UnitModelValidationSummary,
    errors: &mut Vec<UnitModelValidationError>,
    warnings: &mut Vec<String>,
) {
    let direct_items = direct_item_nodes(node);
    let model_name = model_group_name(&direct_items, data_by_index)
        .unwrap_or_else(|| format!("model#{ordinal}"));

    if let Some((entry_index, folder_count, unk3, unk5)) = node.folder_attrs() {
        if folder_count as usize != node.children().len() {
            push_model_error(
                errors,
                "structure",
                &model_name,
                format!(
                    "Model folder entry {entry_index} folderCount is {folder_count}, but parsed {} direct children.",
                    node.children().len()
                ),
                None::<&Path>,
            );
        }
        if unk3 != 0 || unk5 != 0 {
            push_model_error(
                errors,
                "unk",
                &model_name,
                format!("Model folder must use unk3=0 and unk5=0, got unk3={unk3}, unk5={unk5}."),
                None::<&Path>,
            );
        }
    }

    validate_required_model_files(&model_name, &direct_items, data_by_index, json_dir, errors);

    let texture_containers: Vec<&StructureNode> = node
        .children()
        .iter()
        .filter(|child| is_texture_container_node(child, data_by_index))
        .collect();
    // Real unit packages carry one texture container per numatb variant (commonly 2-3 per model:
    // __maya__, optional m001__nust__, __nust__). Each container is paired with the numatb that
    // follows it (validated in validate_numatb_container_pairing), so require at least one rather
    // than a fixed count.
    if texture_containers.is_empty() {
        push_model_error(
            errors,
            "textures",
            &model_name,
            "Expected at least one texture container folder, found none.".to_string(),
            None::<&Path>,
        );
    }

    for container in &texture_containers {
        validate_texture_container(&model_name, container, data_by_index, json_dir, errors);
    }

    validate_numatb_container_pairing(
        &model_name,
        node,
        data_by_index,
        json_dir,
        summary,
        errors,
        warnings,
    );
}

fn validate_required_model_files(
    model_name: &str,
    direct_items: &[&StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    let required_exact = [".nusktb", ".numshb", ".numdlb", ".jnttbl"];
    for ext in required_exact {
        let matches = direct_items_by_ext(direct_items, data_by_index, ext);
        if matches.is_empty() {
            push_model_error(
                errors,
                "models",
                model_name,
                format!("Missing required {ext} file."),
                None::<&Path>,
            );
        } else if matches.len() > 1 {
            push_model_error(
                errors,
                "models",
                model_name,
                format!("Expected exactly 1 {ext} file, found {}.", matches.len()),
                None::<&Path>,
            );
        }
        for item in matches {
            validate_item_file(model_name, item, data_by_index, json_dir, errors);
        }
    }

    let numatb_items = direct_items_by_ext(direct_items, data_by_index, ".numatb");
    if numatb_items.len() < 2 {
        push_model_error(
            errors,
            "models",
            model_name,
            format!(
                "Expected at least 2 .numatb files (__maya__ + __nust__), found {}.",
                numatb_items.len()
            ),
            None::<&Path>,
        );
    }

    let mut has_maya = false;
    let mut has_nust = false;
    for item in &numatb_items {
        if let Some((_, file_index, _, _, _)) = item.item_attrs() {
            if let Some(file) = data_by_index.get(&file_index) {
                let lower = file_basename(&file.file_url).to_ascii_lowercase();
                has_maya |= lower.contains("__maya__") && lower.ends_with(".numatb");
                has_nust |= lower.contains("__nust__") && lower.ends_with(".numatb");
            }
        }
        validate_item_file(model_name, item, data_by_index, json_dir, errors);
    }
    if !has_maya {
        push_model_error(
            errors,
            "models",
            model_name,
            "Missing __maya__.numatb material file.",
            None::<&Path>,
        );
    }
    if !has_nust {
        push_model_error(
            errors,
            "models",
            model_name,
            "Missing __nust__.numatb material file.",
            None::<&Path>,
        );
    }
}

fn validate_item_file(
    model_name: &str,
    item: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    let Some((entry_index, file_index, unk2, unk3, display_name)) = item.item_attrs() else {
        return;
    };
    let Some(file) = data_by_index.get(&file_index) else {
        push_model_error(
            errors,
            "structure",
            model_name,
            format!(
                "Item entry {entry_index} references missing SubFileData fileIndex {file_index}."
            ),
            None::<&Path>,
        );
        return;
    };
    let ext = actual_ext(file);
    if let Some(expected) = expected_item_unk2(ext.as_str()) {
        if unk2 != expected {
            let item_label = display_name
                .map(str::to_string)
                .unwrap_or_else(|| file_basename(&file.file_url));
            push_model_error(
                errors,
                "unk",
                model_name,
                format!(
                    "Item '{}' must use unk2={expected}, got {unk2}.",
                    item_label
                ),
                Some(resolve_file_path(json_dir, &file.file_url)),
            );
        }
    }
    if ext != ".numatb" && unk3 != 0 {
        push_model_error(
            errors,
            "unk",
            model_name,
            format!(
                "Item '{}' must use unk3=0, got {unk3}.",
                file_basename(&file.file_url)
            ),
            Some(resolve_file_path(json_dir, &file.file_url)),
        );
    }
    validate_referenced_file_exists(model_name, file, json_dir, errors);
}

fn validate_texture_container(
    model_name: &str,
    container: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    let Some((entry_index, folder_count, unk3, unk5)) = container.folder_attrs() else {
        return;
    };
    if folder_count as usize != container.children().len() {
        push_model_error(
            errors,
            "structure",
            model_name,
            format!(
                "Texture container entry {entry_index} folderCount is {folder_count}, but parsed {} direct children.",
                container.children().len()
            ),
            None::<&Path>,
        );
    }
    // unk3 marks a texture container (always 32). unk5 is the material-variant index that mirrors
    // the paired numatb's unk3 (observed values 1 and 2 in real packages), so accept any unk5 >= 1.
    if unk3 != 32 || unk5 < 1 {
        push_model_error(
            errors,
            "unk",
            model_name,
            format!(
                "Texture container must use unk3=32 and unk5>=1, got unk3={unk3}, unk5={unk5}."
            ),
            None::<&Path>,
        );
    }
    for item in direct_item_nodes(container) {
        let Some((_, file_index, _, _, _)) = item.item_attrs() else {
            continue;
        };
        let Some(file) = data_by_index.get(&file_index) else {
            continue;
        };
        if actual_ext(file) != ".nutexb" {
            push_model_error(
                errors,
                "textures",
                model_name,
                format!(
                    "Texture container contains non-.nutexb item '{}'.",
                    file_basename(&file.file_url)
                ),
                Some(resolve_file_path(json_dir, &file.file_url)),
            );
            continue;
        }
        validate_item_file(model_name, item, data_by_index, json_dir, errors);
    }
}

fn validate_numatb_container_pairing(
    model_name: &str,
    model_node: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    summary: &mut UnitModelValidationSummary,
    errors: &mut Vec<UnitModelValidationError>,
    warnings: &mut Vec<String>,
) {
    let children = model_node.children();
    let mut paired_numatb_indices = HashSet::new();

    for i in 0..children.len() {
        let container = &children[i];
        if !is_texture_container_node(container, data_by_index) {
            continue;
        }
        let Some(next) = children.get(i + 1) else {
            push_model_error(
                errors,
                "textures",
                model_name,
                "Texture container is not followed by a paired .numatb item.",
                None::<&Path>,
            );
            continue;
        };
        let Some((_, numatb_file_index, _, _, _)) = next.item_attrs() else {
            push_model_error(
                errors,
                "textures",
                model_name,
                "Texture container is not followed by a paired .numatb item.",
                None::<&Path>,
            );
            continue;
        };
        let Some(numatb_file) = data_by_index.get(&numatb_file_index) else {
            continue;
        };
        if actual_ext(numatb_file) != ".numatb" {
            push_model_error(
                errors,
                "textures",
                model_name,
                format!(
                    "Texture container is followed by '{}', not a .numatb item.",
                    file_basename(&numatb_file.file_url)
                ),
                Some(resolve_file_path(json_dir, &numatb_file.file_url)),
            );
            continue;
        }

        paired_numatb_indices.insert(numatb_file_index);
        let texture_names = texture_names_in_container(container, data_by_index);
        let numatb_path = resolve_file_path(json_dir, &numatb_file.file_url);
        let refs = collect_numatb_texture_refs(&numatb_path, warnings, errors, model_name);
        summary.texture_reference_count += refs.len();
        for ref_name in refs {
            if ref_name.is_empty() || ref_name == ".nutexb" || texture_names.contains(&ref_name) {
                continue;
            }
            // Separate "wrong spelling" from "absent" so the operator is told what to type.
            match texture_names
                .iter()
                .find(|name| name.eq_ignore_ascii_case(&ref_name))
            {
                Some(actual) => push_model_error(
                    errors,
                    "texture-case",
                    model_name,
                    format!(
                        "Paired numatb '{}' references '{}' but the texture in its container is named '{}'. {CASE_RULE}",
                        file_basename(&numatb_file.file_url),
                        ref_name,
                        actual
                    ),
                    Some(numatb_path.clone()),
                ),
                None => push_model_error(
                    errors,
                    "textures",
                    model_name,
                    format!(
                        "Paired numatb '{}' references '{}' but it is not in its texture container.",
                        file_basename(&numatb_file.file_url),
                        ref_name
                    ),
                    Some(numatb_path.clone()),
                ),
            }
        }
    }

    for item in direct_items_by_ext(&direct_item_nodes(model_node), data_by_index, ".numatb") {
        let Some((_, file_index, _, _, _)) = item.item_attrs() else {
            continue;
        };
        if paired_numatb_indices.contains(&file_index) {
            continue;
        }
        if let Some(file) = data_by_index.get(&file_index) {
            warnings.push(format!(
                "Model '{}': extra numatb '{}' is not paired with a texture container; only file and unk fields were validated.",
                model_name,
                file_basename(&file.file_url)
            ));
        }
    }
}

fn read_numatb_texture_refs(path: &Path) -> Result<Vec<String>, String> {
    let data =
        fs::read(path).map_err(|e| format!("Failed to read numatb {}: {e}", path.display()))?;
    let mut cursor = Cursor::new(&data);
    let matl = ssbh_data::prelude::MatlData::read(&mut cursor)
        .map_err(|e| format!("Failed to parse numatb {}: {e}", path.display()))?;

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for entry in &matl.entries {
        for tex in &entry.textures {
            push_texture_ref(tex.data.as_str(), &mut seen, &mut out);
        }
        for tex in &entry.textures2 {
            push_texture_ref(tex.data.as_str(), &mut seen, &mut out);
        }
    }
    Ok(out)
}

fn collect_numatb_texture_refs(
    path: &Path,
    warnings: &mut Vec<String>,
    errors: &mut Vec<UnitModelValidationError>,
    model_name: &str,
) -> Vec<String> {
    let out = match read_numatb_texture_refs(path) {
        Ok(v) => v,
        Err(e) => {
            push_model_error(errors, "numatb", model_name, e, Some(path));
            return Vec::new();
        }
    };
    if out.is_empty() {
        warnings.push(format!(
            "Model '{}': numatb '{}' has no non-empty texture references.",
            model_name,
            path.display()
        ));
    }
    out
}

/// The texture names this package can offer a numatb, mapped to the file each one came
/// from.
///
/// fhm2d records carry no names of their own — the packed metadata contains no strings at
/// all — so a numatb reference is resolved against the name stored inside the nutexb
/// footer. Neither the file name nor the structure entry has any say in it. Collect from
/// the entries in `SubFileData` plus the `textures/` pool on disk, which the
/// texture-container sync can still pull unregistered files in from.
fn available_texture_names(
    sub_file_data: &[InputSubFileData],
    model_root: &Path,
    json_dir: &Path,
) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    for file in sub_file_data
        .iter()
        .filter(|file| actual_ext(file) == ".nutexb")
    {
        record_texture_name(&mut out, resolve_file_path(json_dir, &file.file_url));
    }
    if let Ok(entries) = fs::read_dir(model_root.join("textures")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("nutexb"))
            {
                record_texture_name(&mut out, path);
            }
        }
    }
    out
}

fn record_texture_name(out: &mut BTreeMap<String, PathBuf>, path: PathBuf) {
    // A texture whose footer cannot be read offers no name; the per-model pass still
    // reports it through the paired-container check.
    if let Ok(name) = crate::nutexb_lib::read_nutexb_name(&path) {
        if !name.is_empty() {
            out.entry(name).or_insert(path);
        }
    }
}

/// Reports numatb texture references that resolve only if names are compared
/// case-insensitively.
///
/// This runs before the texture-container auto-sync because that sync binds a reference to
/// a pool entry by file name and would leave a structure that looks consistent while the
/// packed archive still cannot be loaded.
fn collect_numatb_texture_name_errors(
    sub_file_data: &[InputSubFileData],
    model_root: &Path,
    json_dir: &Path,
    warnings: &mut Vec<String>,
) -> Vec<UnitModelValidationError> {
    let available = available_texture_names(sub_file_data, model_root, json_dir);

    // Every other check in this file reasons about textures by file name, which only holds
    // while a texture's stored name matches its stem. Say so when it does not.
    for (name, path) in &available {
        let stem = file_stem(&path.to_string_lossy());
        if stem != *name {
            warnings.push(format!(
                "Texture '{}' stores the name '{name}'. The game only ever sees the stored name, so keep the two identical.",
                path.display()
            ));
        }
    }

    let mut errors = Vec::new();
    for file in sub_file_data
        .iter()
        .filter(|file| actual_ext(file) == ".numatb")
    {
        let numatb_path = resolve_file_path(json_dir, &file.file_url);
        let Ok(refs) = read_numatb_texture_refs(&numatb_path) else {
            // A numatb that cannot be read or parsed is reported by the per-model pass.
            continue;
        };
        for ref_name in refs {
            let wanted = file_stem(&ref_name);
            if available.contains_key(&wanted) {
                continue;
            }
            // A reference with no case-insensitive counterpart is a genuinely missing
            // texture, which the per-model pass reports with its model context.
            let Some((actual, source)) = available
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&wanted))
            else {
                continue;
            };
            errors.push(UnitModelValidationError {
                phase: "texture-name".to_string(),
                model: Some(file_stem(&file.file_url)),
                message: format!(
                    "numatb '{}' references texture '{wanted}', but '{}' stores the name '{actual}'. {CASE_RULE}",
                    file_basename(&file.file_url),
                    source.display()
                ),
                path: Some(numatb_path.to_string_lossy().into()),
            });
        }
    }
    errors
}

fn push_texture_ref(raw: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let name = texture_name_key(trimmed);
    if name.is_empty() || name == ".nutexb" {
        return;
    }
    // Deduplicate on the exact name: the game tells two refs that differ only in case
    // apart, so collapsing them here would hide one of them from validation.
    if seen.insert(name.clone()) {
        out.push(name);
    }
}

/// Basename with a canonical lowercase `.nutexb` extension, stem case preserved.
///
/// The game resolves a numatb texture reference against the package's nutexb entries by
/// basename, compared with `memcmp` plus an exact length check (`sub_1401186E0`, called
/// from the material loader `sub_140114D60` in `vsac27_Release.exe`). The stem is what has
/// to match byte for byte; the extension only exists on the tooling side.
fn texture_name_key(name: &str) -> String {
    crate::format::unit_model_models::normalize_texture_filename(name)
}

fn validate_nuhlpb_files(
    all_items: &[&StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    for item in all_items.iter().copied() {
        let Some((_, file_index, _, _, _)) = item.item_attrs() else {
            continue;
        };
        let Some(file) = data_by_index.get(&file_index) else {
            continue;
        };
        if actual_ext(file) == ".nuhlpb" {
            validate_referenced_file_exists("unit", file, json_dir, errors);
        }
    }
}

fn validate_legacy_root_files(
    sub_file_data: &[InputSubFileData],
    json_dir: &Path,
    summary: &mut UnitModelValidationSummary,
    warnings: &mut Vec<String>,
) {
    let shl_files: Vec<&InputSubFileData> = sub_file_data
        .iter()
        .filter(|file| is_legacy_root_control_file(file) && actual_ext(file) == ".shl")
        .collect();

    if shl_files.len() != 1 {
        warnings.push(format!(
            "Legacy SHL check: expected exactly 1 shell_*.shl file, found {}.",
            shl_files.len()
        ));
    }

    for file in sub_file_data
        .iter()
        .filter(|file| is_legacy_root_control_file(file))
    {
        let path = resolve_file_path(json_dir, &file.file_url);
        if !path.is_file() {
            if actual_ext(file) == ".shl" {
                warnings.push(format!(
                    "Legacy SHL referenced but missing on disk: {} (resolved: {})",
                    file.file_url,
                    path.display()
                ));
            } else {
                warnings.push(format!(
                    "Legacy root file referenced but missing on disk: {} (resolved: {})",
                    file.file_url,
                    path.display()
                ));
            }
            continue;
        }
        if actual_ext(file) != ".shl" {
            continue;
        }
        match read_shl_model_count(&path) {
            Ok(count) => summary.shl_declared_model_count = Some(count),
            Err(e) => warnings.push(format!("Legacy SHL read warning: {e}")),
        }
    }
}

fn read_shl_model_count(path: &Path) -> Result<usize, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("Failed to read SHL {}: {e}", path.display()))?;
    if bytes.len() < 0x10 {
        return Err(format!(
            "Invalid SHL {}: file is too small ({} bytes).",
            path.display(),
            bytes.len()
        ));
    }
    if bytes.get(0..4) != Some(b"SHLL") {
        return Err(format!(
            "Invalid SHL {}: missing SHLL magic.",
            path.display()
        ));
    }
    let count = u32::from_le_bytes([bytes[0x0c], bytes[0x0d], bytes[0x0e], bytes[0x0f]]) as usize;
    let min_len = 0x10 + count.saturating_mul(0x20);
    if bytes.len() < min_len {
        return Err(format!(
            "Invalid SHL {}: declares {count} models but file has only {} bytes; expected at least {min_len}.",
            path.display(),
            bytes.len()
        ));
    }
    Ok(count)
}

#[derive(Clone, Copy)]
struct ShellResourceCounts {
    models: usize,
    ragdolls: usize,
    helpers: usize,
    dynamic_bones: usize,
}

/// OB's shell constructor reads these vectors before testing optional resource pointers.
/// In particular, an empty ragdoll vector is not equivalent to an existing null pair.
/// This checks the native indices, not the contents or suitability of a ragdoll/physics asset.
fn validate_shell_resource_indices(
    forest: &[StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    for root in forest {
        let entries = root.children();
        let Some((_, shell_index, _, _, _)) = entries.get(1).and_then(StructureNode::item_attrs)
        else {
            continue;
        };
        let Some(file) = data_by_index.get(&shell_index) else {
            continue;
        };
        let path = resolve_file_path(json_dir, &file.file_url);
        let Ok(bytes) = fs::read(&path) else {
            // Preserve the existing missing legacy-control-file warning policy.
            continue;
        };
        if !bytes.starts_with(b"SHLL") && actual_ext(file) != ".shl" {
            continue;
        }
        let shell = match crate::format::shl::parse_shl(&bytes) {
            Ok(shell) => shell,
            Err(error) => {
                push_error(errors, "shl", None, error, Some(&path));
                continue;
            }
        };
        let mut counts = [0usize; 4];
        let mut valid_layout = true;
        for (target, (position, label)) in counts.iter_mut().zip([
            (2, "models"),
            (3, "ragdoll pairs"),
            (5, "helper bones"),
            (6, "dynamic bones"),
        ]) {
            match entries.get(position) {
                Some(StructureNode::Folder { children, .. }) => *target = children.len(),
                _ => {
                    valid_layout = false;
                    push_error(
                        errors,
                        "shl",
                        None,
                        format!("Shell resource root child {position} must be the {label} folder."),
                        Some(&path),
                    );
                }
            }
        }
        if valid_layout {
            validate_shell_record_indices(
                &shell,
                ShellResourceCounts {
                    models: counts[0],
                    ragdolls: counts[1],
                    helpers: counts[2],
                    dynamic_bones: counts[3],
                },
                &path,
                errors,
            );
        }
    }
}

fn validate_shell_record_indices(
    shell: &crate::format::shl::ShlFile,
    counts: ShellResourceCounts,
    path: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    // OB 0x14062A3E0 dispatches each SHLL row; 0x14062A030 handles types 0/5.
    // Type 2 and the second phase of type 6 also index helper/dynamic-bone vectors.
    for (ordinal, row) in shell.records.iter().enumerate() {
        let mut check = |resource: &str, offset: usize, index: u32, count: usize| {
            if u64::from(index) >= count as u64 {
                push_error(
                    errors,
                    "shl",
                    None,
                    format!(
                        "Shell entry {ordinal} (modelId 0x{:08X}, type {}) has {resource} index {index} at +0x{offset:02X}, but the resource vector contains {count} entries.",
                        row.model_id, row.model_type
                    ),
                    Some(path),
                );
            }
        };
        if row.model_type <= 6 {
            check("model", 0x08, row.folder_index, counts.models);
        }
        if matches!(row.model_type, 0 | 5) {
            check("ragdoll pair", 0x0c, row.unk1, counts.ragdolls);
        }
        if matches!(row.model_type, 0 | 2 | 5 | 6) {
            check("helper bone", 0x10, row.slot_index, counts.helpers);
        }
        if matches!(row.model_type, 0 | 1 | 2 | 3 | 5 | 6) {
            // parse_shl retains the complete row, including fields not yet exposed in its JSON.
            // Do not rebuild the row to read +0x14: that would discard an authored nonzero index.
            let raw = &shell.source_records_raw[ordinal];
            let dynamic_index = u32::from_le_bytes(raw[0x14..0x18].try_into().unwrap());
            check("dynamic bone", 0x14, dynamic_index, counts.dynamic_bones);
        }
    }
}

fn direct_item_nodes(node: &StructureNode) -> Vec<&StructureNode> {
    node.children()
        .iter()
        .filter(|child| child.item_attrs().is_some())
        .collect()
}

fn direct_items_by_ext<'a>(
    items: &'a [&'a StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
    ext: &str,
) -> Vec<&'a StructureNode> {
    items
        .iter()
        .copied()
        .filter(|item| {
            let Some((_, file_index, _, _, _)) = item.item_attrs() else {
                return false;
            };
            data_by_index
                .get(&file_index)
                .map(|file| actual_ext(file) == ext)
                .unwrap_or(false)
        })
        .collect()
}

fn count_items_by_ext(
    items: &[&StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
    ext: &str,
) -> usize {
    items
        .iter()
        .filter(|item| {
            let Some((_, file_index, _, _, _)) = item.item_attrs() else {
                return false;
            };
            data_by_index
                .get(&file_index)
                .map(|file| actual_ext(file) == ext)
                .unwrap_or(false)
        })
        .count()
}

fn is_texture_container_node(
    node: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
) -> bool {
    let Some((_, _, unk3, _)) = node.folder_attrs() else {
        return false;
    };
    if unk3 == 32 {
        return true;
    }
    let children = node.children();
    !children.is_empty()
        && children.iter().all(|child| {
            let Some((_, file_index, _, _, _)) = child.item_attrs() else {
                return false;
            };
            data_by_index
                .get(&file_index)
                .map(|file| actual_ext(file) == ".nutexb")
                .unwrap_or(false)
        })
}

fn texture_names_in_container(
    container: &StructureNode,
    data_by_index: &HashMap<i32, &InputSubFileData>,
) -> HashSet<String> {
    let mut out = HashSet::new();
    for item in direct_item_nodes(container) {
        let Some((_, file_index, _, _, _)) = item.item_attrs() else {
            continue;
        };
        let Some(file) = data_by_index.get(&file_index) else {
            continue;
        };
        if actual_ext(file) == ".nutexb" {
            out.insert(texture_name_key(&file.file_url));
        }
    }
    out
}

fn model_group_name(
    direct_items: &[&StructureNode],
    data_by_index: &HashMap<i32, &InputSubFileData>,
) -> Option<String> {
    direct_items.iter().find_map(|item| {
        let (_, file_index, _, _, _) = item.item_attrs()?;
        let file = data_by_index.get(&file_index)?;
        if actual_ext(file) == ".numdlb" {
            Some(file_stem(&file.file_url))
        } else {
            None
        }
    })
}

fn validate_referenced_file_exists(
    model_name: &str,
    file: &InputSubFileData,
    json_dir: &Path,
    errors: &mut Vec<UnitModelValidationError>,
) {
    let path = resolve_file_path(json_dir, &file.file_url);
    if !path.is_file() {
        push_model_error(
            errors,
            "files",
            model_name,
            format!("Referenced file is missing on disk: {}", file.file_url),
            Some(path),
        );
    }
}

fn expected_item_unk2(ext: &str) -> Option<&'static str> {
    match ext {
        ".nusktb" => Some("10000000"),
        ".numatb" => Some("21000000"),
        ".numshb" => Some("30000000"),
        ".numdlb" => Some("40000000"),
        ".jnttbl" => Some("50000000"),
        ".nutexb" => Some("00000000"),
        _ => None,
    }
}

fn actual_ext(file: &InputSubFileData) -> String {
    let name = file_basename(&file.file_url);
    let ext = extension_from_name(&name);
    if !ext.is_empty() {
        return ext;
    }
    file.file_type.to_ascii_lowercase()
}

fn is_legacy_root_control_file(file: &InputSubFileData) -> bool {
    let cleaned = file.file_url.replace('\\', "/");
    let segments: Vec<&str> = cleaned
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    if segments.len() != 2 {
        return false;
    }
    let name = segments[1].to_ascii_lowercase();
    name.starts_with("characterid_")
        || name.starts_with("shell_")
        || name.starts_with("vernier_table_")
        || name.starts_with("effect_project_")
}

fn file_basename(file_url: &str) -> String {
    file_url
        .replace('\\', "/")
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .last()
        .unwrap_or(file_url)
        .to_string()
}

fn file_stem(file_url: &str) -> String {
    let name = file_basename(file_url);
    match name.rfind('.') {
        Some(idx) if idx > 0 => name[..idx].to_string(),
        _ => name,
    }
}

fn extension_from_name(name: &str) -> String {
    match name.rfind('.') {
        Some(idx) if idx > 0 && idx + 1 < name.len() => name[idx..].to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn resolve_file_path(json_dir: &Path, file_url: &str) -> PathBuf {
    let cleaned = file_url.replace('\\', "/");
    let cleaned = cleaned.trim_start_matches("./");
    json_dir.join(cleaned)
}

fn push_model_error(
    errors: &mut Vec<UnitModelValidationError>,
    phase: &str,
    model: &str,
    message: impl Into<String>,
    path: Option<impl AsRef<Path>>,
) {
    errors.push(UnitModelValidationError {
        phase: phase.to_string(),
        model: Some(model.to_string()),
        message: message.into(),
        path: path.map(|p| p.as_ref().to_string_lossy().into()),
    });
}

fn push_error(
    errors: &mut Vec<UnitModelValidationError>,
    phase: &str,
    model: Option<&str>,
    message: impl Into<String>,
    path: Option<impl AsRef<Path>>,
) {
    errors.push(UnitModelValidationError {
        phase: phase.to_string(),
        model: model.map(str::to_string),
        message: message.into(),
        path: path.map(|p| p.as_ref().to_string_lossy().into()),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ssbh_data::hlpb_data::HlpbData;
    use ssbh_data::matl_data::ParamId;
    use ssbh_data::matl_data::{MatlData, MatlEntryData, TextureParam};

    /// Minimal v1.2 nutexb: stand-in payload plus the 112-byte footer the game reads the
    /// texture name from.
    fn write_nutexb(path: &Path, stored_name: &str) {
        let mut bytes = vec![0u8; 16];
        let mut footer = vec![0u8; 112];
        footer[..4].copy_from_slice(b"46XT");
        footer[4..4 + stored_name.len()].copy_from_slice(stored_name.as_bytes());
        footer[104..108].copy_from_slice(b" XET");
        footer[108..110].copy_from_slice(&1u16.to_le_bytes());
        footer[110..112].copy_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&footer);
        fs::write(path, bytes).unwrap();
    }

    fn write_sync_fixture(parent: &Path, folder_name: &str) -> (PathBuf, PathBuf) {
        let model_root = parent.join(folder_name);
        let model_dir = model_root.join("models").join("alpha");
        let textures_dir = model_root.join("textures");
        fs::create_dir_all(&model_dir).unwrap();
        fs::create_dir_all(&textures_dir).unwrap();

        for name in [
            "alpha.nusktb",
            "alpha.numshb",
            "alpha.numdlb",
            "alpha.jnttbl",
        ] {
            fs::write(model_dir.join(name), b"stub").unwrap();
        }
        HlpbData {
            major_version: 1,
            minor_version: 0,
            aim_constraints: Vec::new(),
            orient_constraints: Vec::new(),
        }
        .write_to_file(model_dir.join("alpha.nuhlpb"))
        .unwrap();

        let maya = MatlData {
            major_version: 1,
            minor_version: 6,
            entries: vec![MatlEntryData {
                material_label: "alpha".into(),
                shader_label: String::new(),
                blend_states: Vec::new(),
                floats: Vec::new(),
                float1s: Vec::new(),
                booleans: Vec::new(),
                vectors: Vec::new(),
                colors: Vec::new(),
                rasterizer_states: Vec::new(),
                samplers: Vec::new(),
                textures: vec![TextureParam::new(
                    ParamId::DiffuseMap,
                    "color_palette".to_string(),
                )],
                textures2: Vec::new(),
                texture_arrays: Vec::new(),
                type4_v16: Vec::new(),
                type4_v15: Vec::new(),
                uv_transforms: Vec::new(),
            }],
        };
        maya.write_to_file(model_dir.join("alpha__maya__.numatb"))
            .unwrap();

        let nust = MatlData {
            major_version: 1,
            minor_version: 6,
            entries: vec![MatlEntryData {
                material_label: "alpha".into(),
                shader_label: "vstgStandard_VertexColor".into(),
                blend_states: Vec::new(),
                floats: Vec::new(),
                float1s: Vec::new(),
                booleans: Vec::new(),
                vectors: Vec::new(),
                colors: Vec::new(),
                rasterizer_states: Vec::new(),
                samplers: Vec::new(),
                textures: vec![TextureParam::new(
                    ParamId::BaseColorMap,
                    "color_palette".to_string(),
                )],
                textures2: Vec::new(),
                texture_arrays: Vec::new(),
                type4_v16: Vec::new(),
                type4_v15: Vec::new(),
                uv_transforms: Vec::new(),
            }],
        };
        nust.write_to_file(model_dir.join("alpha__nust__.numatb"))
            .unwrap();

        write_nutexb(&textures_dir.join("color_palette.nutexb"), "color_palette");

        let structure = parent.join(format!("{folder_name}_structure.json"));
        let value = json!({
            "Magic": 10,
            "Fhm2dTotalCount": 8,
            "UnkCount": 0,
            "SubFileData": [
                { "index": 0, "fileType": ".nusktb", "fileIndex": 0, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.nusktb"), "fileBaseName": "alpha" },
                { "index": 1, "fileType": ".numshb", "fileIndex": 1, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.numshb"), "fileBaseName": "alpha" },
                { "index": 2, "fileType": ".numdlb", "fileIndex": 2, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.numdlb"), "fileBaseName": "alpha" },
                { "index": 3, "fileType": ".jnttbl", "fileIndex": 3, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.jnttbl"), "fileBaseName": "alpha" },
                { "index": 4, "fileType": ".numatb", "fileIndex": 4, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha__maya__.numatb"), "fileBaseName": "alpha__maya__" },
                { "index": 5, "fileType": ".numatb", "fileIndex": 5, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha__nust__.numatb"), "fileBaseName": "alpha__nust__" },
                { "index": 6, "fileType": ".nuhlpb", "fileIndex": 6, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.nuhlpb"), "fileBaseName": "alpha" },
                { "index": 7, "fileType": ".nuhlpb", "fileIndex": 7, "fileUrl": format!(".\\{folder_name}\\models\\alpha\\alpha.nuhlpb"), "fileBaseName": "alpha" }
            ],
            "SubFileStructure": [
                { "type": "Folder", "unk1": "00000000", "folderCount": 2, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
                { "type": "Folder", "unk1": "00000000", "folderCount": 8, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
                { "type": "Item", "unk1": "00000000", "fileIndex": 0, "unk2": "10000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 0, "Name": "alpha" },
                { "type": "Folder", "unk1": "00000000", "folderCount": 0, "unk2": "00000000", "unk2_1": 0, "unk3": 32, "unk4": 0, "unk5": 1, "unk6": 0 },
                { "type": "EndMark", "endMarkCount": 1 },
                { "type": "Item", "unk1": "00000000", "fileIndex": 4, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 4, "Name": "alpha__maya__" },
                { "type": "Folder", "unk1": "00000000", "folderCount": 0, "unk2": "00000000", "unk2_1": 0, "unk3": 32, "unk4": 0, "unk5": 1, "unk6": 0 },
                { "type": "EndMark", "endMarkCount": 1 },
                { "type": "Item", "unk1": "00000000", "fileIndex": 5, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 5, "Name": "alpha__nust__" },
                { "type": "Item", "unk1": "00000000", "fileIndex": 1, "unk2": "30000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 1, "Name": "alpha" },
                { "type": "Item", "unk1": "00000000", "fileIndex": 2, "unk2": "40000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 2, "Name": "alpha" },
                { "type": "Item", "unk1": "00000000", "fileIndex": 3, "unk2": "50000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 3, "Name": "alpha" },
                { "type": "EndMark", "endMarkCount": 1 },
                { "type": "Item", "unk1": "00000000", "fileIndex": 7, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 7, "Name": "alpha" },
                { "type": "EndMark", "endMarkCount": 1 }
            ]
        });
        fs::write(&structure, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        (model_root, structure)
    }
    #[test]
    fn shl_count_is_read_from_offset_0x0c() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("shell_test.shl");
        let mut bytes = vec![0u8; 0x10 + 3 * 0x20];
        bytes[0..4].copy_from_slice(b"SHLL");
        bytes[0x0c..0x10].copy_from_slice(&3u32.to_le_bytes());
        fs::write(&path, bytes).unwrap();

        assert_eq!(read_shl_model_count(&path).unwrap(), 3);
    }

    fn shell_index_fixture(words: [u32; 6]) -> crate::format::shl::ShlFile {
        let mut bytes = vec![0u8; 0x30];
        bytes[..4].copy_from_slice(b"SHLL");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
        for (index, word) in words.iter().enumerate() {
            bytes[16 + index * 4..20 + index * 4].copy_from_slice(&word.to_le_bytes());
        }
        crate::format::shl::parse_shl(&bytes).unwrap()
    }

    fn shell_index_errors(
        words: [u32; 6],
        counts: ShellResourceCounts,
    ) -> Vec<UnitModelValidationError> {
        let mut errors = Vec::new();
        validate_shell_record_indices(
            &shell_index_fixture(words),
            counts,
            Path::new("fixture.shl"),
            &mut errors,
        );
        errors
    }

    #[test]
    fn native_shell_indices_reject_empty_vectors_and_exact_end_indices() {
        let counts = ShellResourceCounts {
            models: 1,
            ragdolls: 1,
            helpers: 1,
            dynamic_bones: 1,
        };
        let row = [0x12345678, 0, 0, 0, 0, 0];
        assert!(shell_index_errors(row, counts).is_empty());
        for (field, label) in [
            (2, "model"),
            (3, "ragdoll pair"),
            (4, "helper bone"),
            (5, "dynamic bone"),
        ] {
            for bad_index in [1, u32::MAX] {
                let mut invalid = row;
                invalid[field] = bad_index;
                let errors = shell_index_errors(invalid, counts);
                assert_eq!(errors.len(), 1);
                assert!(errors[0]
                    .message
                    .contains(&format!("{label} index {bad_index}")));
            }
        }
        let errors = shell_index_errors(
            row,
            ShellResourceCounts {
                ragdolls: 0,
                dynamic_bones: 0,
                ..counts
            },
        );
        assert_eq!(errors.len(), 2);
        assert!(errors
            .iter()
            .any(|error| error.message.contains("ragdoll pair index 0")));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("dynamic bone index 0")));
    }

    #[test]
    fn native_shell_indices_follow_type_specific_consumers() {
        let counts = ShellResourceCounts {
            models: 1,
            ragdolls: 0,
            helpers: 0,
            dynamic_bones: 1,
        };
        for shell_type in [1, 3] {
            assert!(
                shell_index_errors([7, shell_type, 0, u32::MAX, u32::MAX, 0], counts).is_empty()
            );
        }
        assert!(shell_index_errors(
            [7, 4, 0, u32::MAX, u32::MAX, u32::MAX],
            ShellResourceCounts {
                dynamic_bones: 0,
                ..counts
            }
        )
        .is_empty());
        for shell_type in [0, 1, 2, 3, 5, 6] {
            let errors = shell_index_errors(
                [7, shell_type, 0, 0, 0, 0],
                ShellResourceCounts {
                    ragdolls: 1,
                    helpers: 1,
                    dynamic_bones: 0,
                    ..counts
                },
            );
            assert_eq!(errors.len(), 1, "type {shell_type}");
            assert!(errors[0].message.contains("dynamic bone index 0"));
        }
        for shell_type in [2, 6] {
            let errors = shell_index_errors([7, shell_type, 0, u32::MAX, 0, 0], counts);
            assert_eq!(errors.len(), 1);
            assert!(errors[0].message.contains("helper bone index 0"));
        }
    }

    #[test]
    fn native_shell_indices_accept_working_reference_packages_when_present() {
        for filename in [
            "900rshape_000exgmk2_006_structure.json",
            "001gundam_013pgundm_001_structure.json",
        ] {
            let path = Path::new("E:/XB/mbon_test/source/002chara").join(filename);
            if !path.is_file() {
                eprintln!("SKIP: local reference {} is not present.", path.display());
                continue;
            }
            let input = read_structure_json(&path).unwrap();
            let mut errors = Vec::new();
            let index = build_file_index_map(&input.sub_file_data, &mut errors);
            let forest = parse_structure_forest(&input.sub_file_structure, &mut errors);
            let shell_index = forest[0].children()[1].item_attrs().unwrap().1;
            let shell_path =
                resolve_file_path(path.parent().unwrap(), &index[&shell_index].file_url);
            assert!(fs::read(&shell_path).unwrap().starts_with(b"SHLL"));
            validate_shell_resource_indices(&forest, &index, path.parent().unwrap(), &mut errors);
            assert!(
                errors.is_empty(),
                "{}: {}",
                path.display(),
                serde_json::to_string(&errors).unwrap()
            );
        }
    }

    #[test]
    fn actual_ext_prefers_file_url_for_jnttbl_and_shl() {
        let jnttbl = InputSubFileData {
            index: 0,
            file_type: ".bin".into(),
            file_index: 0,
            file_url: r".\pkg\model.jnttbl".into(),
            file_base_name: None,
        };
        let shl = InputSubFileData {
            index: 1,
            file_type: ".bin".into(),
            file_index: 1,
            file_url: r".\pkg\shell_model.shl".into(),
            file_base_name: None,
        };

        assert_eq!(actual_ext(&jnttbl), ".jnttbl");
        assert_eq!(actual_ext(&shl), ".shl");
    }

    #[test]
    fn real_sample_0xa258a522_reports_missing_legacy_root_files_as_warnings_when_present() {
        let model_root = Path::new(r"E:\XB\解包\com\file\0xA258a522");
        let structure = Path::new(r"E:\XB\解包\com\file\0xA258a522_structure.json");
        if !model_root.exists() || !structure.exists() {
            eprintln!("SKIP: real unit model sample 0xA258a522 is not present.");
            return;
        }

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );
        let expected_missing = [
            "characterid_015gndmuc_004deltpl_001.bin",
            "shell_015gndmuc_004deltpl_001.shl",
            "vernier_table_015gndmuc_004deltpl_001.bin",
            "effect_project_015gndmuc_004deltpl_001.bin",
        ];

        for name in expected_missing {
            assert!(
                !result
                    .errors
                    .iter()
                    .any(|error| error.message.contains(name)),
                "missing legacy root file should not block validation ({name}): errors={}",
                serde_json::to_string_pretty(&result.errors).unwrap()
            );
            let is_missing_on_disk = !model_root.join(name).is_file();
            if is_missing_on_disk {
                assert!(
                    result.warnings.iter().any(|warning| warning.contains(name)),
                    "missing legacy root file should surface as warning ({name}): warnings={}",
                    serde_json::to_string_pretty(&result.warnings).unwrap()
                );
            }
        }
    }

    #[test]
    fn real_sample_0xaf73362c_validates_when_present() {
        let model_root = Path::new(r"E:\XB\解包\com\file\0xAF73362C");
        let structure = Path::new(r"E:\XB\解包\com\file\0xAF73362C_structure.json");
        if !model_root.exists() || !structure.exists() {
            eprintln!("SKIP: real unit model sample is not present.");
            return;
        }

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(
            result.valid,
            "expected real sample to validate, errors={}",
            serde_json::to_string_pretty(&result.errors).unwrap()
        );
        assert_eq!(result.summary.model_count, 14);
        assert_eq!(result.summary.nuhlpb_count, 14);
        assert_eq!(result.summary.shl_declared_model_count, Some(14));
    }

    #[test]
    fn real_sample_0xaf73362c_repack_smoke_when_present() {
        let model_root = Path::new(r"E:\XB\解包\com\file\0xAF73362C");
        let structure = Path::new(r"E:\XB\解包\com\file\0xAF73362C_structure.json");
        if !model_root.exists() || !structure.exists() {
            eprintln!("SKIP: real unit model sample is not present.");
            return;
        }

        let validation = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );
        assert!(
            validation.valid,
            "expected real sample to validate before repack, errors={}",
            serde_json::to_string_pretty(&validation.errors).unwrap()
        );

        let tmp = tempfile::tempdir().unwrap();
        let output = tmp.path().join("0xAF73362C.fhm2d");
        let repack = crate::format::fhm2d_pack::repack_fhm2d_from_structure(
            structure.to_str().unwrap(),
            output.to_str().unwrap(),
            true,
            None,
        )
        .unwrap();

        assert_eq!(repack.total_files, 141);
        assert!(repack.output_size > 0);
        assert!(output.is_file());
    }

    #[test]
    fn missing_structure_json_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let model_root = tmp.path().join("0xTEST");
        fs::create_dir_all(&model_root).unwrap();

        let result = validate_unit_model_for_repack(model_root.to_str().unwrap(), None);

        assert!(!result.valid);
        assert!(result
            .errors
            .iter()
            .any(|e| e.phase == "structure" && e.message.contains("Missing structure JSON")));
    }

    #[test]
    fn fhm2d_total_count_mismatch_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let model_root = tmp.path().join("0xTEST");
        fs::create_dir_all(&model_root).unwrap();
        let structure = tmp.path().join("0xTEST_structure.json");
        let value = json!({
            "Magic": 10,
            "Fhm2dTotalCount": 2,
            "UnkCount": 0,
            "SubFileData": [],
            "SubFileStructure": []
        });
        fs::write(&structure, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(!result.valid);
        assert!(result
            .errors
            .iter()
            .any(|e| e.phase == "structure" && e.message.contains("Fhm2dTotalCount")));
    }

    #[test]
    fn model_group_without_texture_containers_is_auto_created_from_numatb_refs() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xTEST");
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&structure).unwrap()).unwrap();
        value["SubFileStructure"] = json!([
            { "type": "Folder", "unk1": "00000000", "folderCount": 2, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
            { "type": "Folder", "unk1": "00000000", "folderCount": 6, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
            { "type": "Item", "unk1": "00000000", "fileIndex": 0, "unk2": "10000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 0, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 4, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 4, "Name": "alpha__maya__" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 5, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 5, "Name": "alpha__nust__" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 1, "unk2": "30000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 1, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 2, "unk2": "40000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 2, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 3, "unk2": "50000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 3, "Name": "alpha" },
            { "type": "EndMark", "endMarkCount": 1 },
            { "type": "Item", "unk1": "00000000", "fileIndex": 7, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 7, "Name": "alpha" },
            { "type": "EndMark", "endMarkCount": 1 }
        ]);
        fs::write(&structure, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert_eq!(result.summary.model_count, 1);
        assert!(
            result.valid,
            "expected validate to insert missing paired texture containers, errors={}",
            serde_json::to_string_pretty(&result.errors).unwrap()
        );
    }

    #[test]
    fn validate_auto_syncs_texture_containers_from_numatb_refs() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xSYNC");

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(
            result.valid,
            "expected validate to auto-sync stale texture containers, errors={}",
            serde_json::to_string_pretty(&result.errors).unwrap()
        );
    }

    #[test]
    fn numatb_texture_reference_that_only_differs_in_case_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xCASE");
        let numatb_path = model_root
            .join("models")
            .join("alpha")
            .join("alpha__nust__.numatb");

        // The texture keeps storing `color_palette`; only the reference is recapitalised,
        // which is exactly the shape that makes the game abort material setup.
        let mut matl = MatlData::from_file(&numatb_path).unwrap();
        matl.entries[0].textures[0].data = "Color_Palette".to_string();
        matl.write_to_file(&numatb_path).unwrap();

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(!result.valid, "case-only mismatch must block repack");
        let name_errors: Vec<&UnitModelValidationError> = result
            .errors
            .iter()
            .filter(|error| error.phase == "texture-name")
            .collect();
        assert_eq!(
            name_errors.len(),
            1,
            "errors={}",
            serde_json::to_string_pretty(&result.errors).unwrap()
        );
        assert!(name_errors[0].message.contains("Color_Palette"));
        assert!(name_errors[0].message.contains("color_palette"));
    }

    #[test]
    fn texture_whose_stored_name_differs_from_its_file_name_is_warned_about() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xSTORED");
        // Same file, different stored name: the numatb still resolves, but every file-name
        // based check in this module has silently stopped meaning anything.
        write_nutexb(
            &model_root.join("textures").join("color_palette.nutexb"),
            "Color_Palette",
        );
        let numatb_dir = model_root.join("models").join("alpha");
        for name in ["alpha__maya__.numatb", "alpha__nust__.numatb"] {
            let path = numatb_dir.join(name);
            let mut matl = MatlData::from_file(&path).unwrap();
            matl.entries[0].textures[0].data = "Color_Palette".to_string();
            matl.write_to_file(&path).unwrap();
        }

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(
            result
                .warnings
                .iter()
                .any(|warning| warning.contains("stores the name 'Color_Palette'")),
            "warnings={}",
            serde_json::to_string_pretty(&result.warnings).unwrap()
        );
    }

    #[test]
    fn texture_reference_case_is_checked_before_the_container_sync_can_absorb_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xPRESYNC");
        let numatb_path = model_root
            .join("models")
            .join("alpha")
            .join("alpha__maya__.numatb");
        let mut matl = MatlData::from_file(&numatb_path).unwrap();
        matl.entries[0].textures[0].data = "COLOR_PALETTE".to_string();
        matl.write_to_file(&numatb_path).unwrap();

        // Drop every texture container so the sync would otherwise rebuild them from the
        // numatb refs and silently bind the miscased name to the real pool texture.
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&structure).unwrap()).unwrap();
        value["SubFileStructure"] = json!([
            { "type": "Folder", "unk1": "00000000", "folderCount": 2, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
            { "type": "Folder", "unk1": "00000000", "folderCount": 6, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "unk5": 0, "unk6": 0 },
            { "type": "Item", "unk1": "00000000", "fileIndex": 0, "unk2": "10000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 0, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 4, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 4, "Name": "alpha__maya__" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 5, "unk2": "21000000", "unk2_1": 0, "unk3": 1, "unk4": 0, "originalFileIndex": 5, "Name": "alpha__nust__" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 1, "unk2": "30000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 1, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 2, "unk2": "40000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 2, "Name": "alpha" },
            { "type": "Item", "unk1": "00000000", "fileIndex": 3, "unk2": "50000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 3, "Name": "alpha" },
            { "type": "EndMark", "endMarkCount": 1 },
            { "type": "Item", "unk1": "00000000", "fileIndex": 7, "unk2": "00000000", "unk2_1": 0, "unk3": 0, "unk4": 0, "originalFileIndex": 7, "Name": "alpha" },
            { "type": "EndMark", "endMarkCount": 1 }
        ]);
        fs::write(&structure, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(!result.valid);
        assert!(
            result
                .errors
                .iter()
                .any(|error| error.phase == "texture-name"
                    && error.message.contains("COLOR_PALETTE")),
            "errors={}",
            serde_json::to_string_pretty(&result.errors).unwrap()
        );
    }

    #[test]
    fn validate_auto_sync_uses_temp_structure_without_mutating_original_json() {
        let tmp = tempfile::tempdir().unwrap();
        let (model_root, structure) = write_sync_fixture(tmp.path(), "0xSYNC");
        let before = fs::read_to_string(&structure).unwrap();

        let result = validate_unit_model_for_repack(
            model_root.to_str().unwrap(),
            Some(structure.to_str().unwrap()),
        );

        assert!(result.valid);
        let after = fs::read_to_string(&structure).unwrap();
        assert_eq!(
            after, before,
            "validate should not rewrite the source structure"
        );
    }
}
