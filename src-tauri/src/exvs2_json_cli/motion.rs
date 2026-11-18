// EXVS Mod Project by kjjkjjzyayufqza. Read AGENTS.md before editing this module.
// Loose motion import belongs to this repository; PolyForm Shield 1.0.0 applies.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{json, Value};
use ssbh_data::anim_data::AnimData;

use super::edit::EditRequestSource;
use super::util::parse_u32_arg;
use super::{SCHEMA_VERSION, TOOL_NAME};

pub(crate) struct MotionAddOptions {
    pub request_source: EditRequestSource,
    pub output_folder: Option<String>,
    pub in_place: bool,
    pub dry_run: bool,
    pub pretty: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    #[serde(alias = "target")]
    target_folder: PathBuf,
    #[serde(default = "default_parent")]
    parent_folder: String,
    action_id: Value,
    #[serde(default, alias = "sourcePath")]
    source: Option<PathBuf>,
    name: Option<String>,
    model_id: Option<Value>,
    folder_name: Option<String>,
    #[serde(default = "default_group_kind")]
    group_kind: i32,
    clips: Option<Vec<Clip>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Clip {
    #[serde(alias = "sourcePath")]
    source: PathBuf,
    name: Option<String>,
    model_id: Value,
}

struct Node {
    entry: Value,
    parse: Value,
    children: Vec<Node>,
}

struct CopyJob {
    source: PathBuf,
    destination: PathBuf,
}

fn default_parent() -> String {
    "0/0".into()
}

fn default_group_kind() -> i32 {
    2
}

pub(crate) fn add_motion(options: MotionAddOptions) -> Result<Value, String> {
    if !options.dry_run && !options.in_place && options.output_folder.is_none() {
        return Err("add-motion requires --output <new-motion-folder> or --in-place unless --dry-run is set".into());
    }
    let text = match &options.request_source {
        EditRequestSource::Path(path) => {
            fs::read_to_string(path).map_err(|e| format!("Failed to read request {path}: {e}"))?
        }
        EditRequestSource::Inline(text) => text.clone(),
    };
    let request: Request = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid add-motion request: {e}"))?;
    let target = request.target_folder.canonicalize().map_err(|e| {
        format!(
            "Cannot open targetFolder {}: {e}",
            request.target_folder.display()
        )
    })?;
    if !target.is_dir() {
        return Err("targetFolder must be an extracted motion folder".into());
    }
    let structure_path = sibling_structure(&target)?;
    let mut project: Value = serde_json::from_str(
        &fs::read_to_string(&structure_path)
            .map_err(|e| format!("Cannot read {}: {e}", structure_path.display()))?
            .trim_start_matches('\u{feff}'),
    )
    .map_err(|e| format!("Invalid motion structure JSON: {e}"))?;
    let mut data = array(&project, "SubFileData")?.to_vec();
    let entries = array(&project, "SubFileStructure")?;
    let mut expanded = Vec::new();
    for entry in entries {
        if entry["type"] == "EndMark" {
            let count = entry["endMarkCount"].as_u64().unwrap_or(1);
            if count == 0 || count > entries.len() as u64 {
                return Err("Invalid EndMark count in motion structure".into());
            }
            expanded.extend((0..count).map(|_| json!({"type":"EndMark", "endMarkCount":1})));
        } else {
            expanded.push(entry.clone());
        }
    }
    let mut cursor = 0;
    let mut nodes = parse_branch(
        &expanded,
        &mut cursor,
        &project["SubFileParseStructure"],
        false,
    )?;
    let parent_segments = path_segments(&request.parent_folder)?;
    let parent = find_folder(&mut nodes, &parent_segments)
        .ok_or_else(|| format!("Parent folder not found: {}", request.parent_folder))?;
    let action = id(&request.action_id, "actionId")?;
    if action == 0 {
        return Err("actionId must be nonzero".into());
    }
    let action_le = le_hex(action);
    if parent.children.iter().any(|node| {
        node.entry["unk1"]
            .as_str()
            .is_some_and(|value| value.eq_ignore_ascii_case(&action_le))
    }) {
        return Err(format!(
            "Action ID already exists under {}: 0x{action:08X}",
            request.parent_folder
        ));
    }

    let destination = options
        .output_folder
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| target.clone());
    let output_structure = sibling_structure(&destination)?;
    let root_name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Output motion folder must have a UTF-8 name".to_string())?;
    let mut copy_jobs = Vec::new();
    let mut indices = HashSet::new();
    let mut next_index = 0i64;
    for row in &mut data {
        let index = row["fileIndex"]
            .as_i64()
            .filter(|v| *v >= 0 && *v <= i32::MAX as i64)
            .ok_or_else(|| "Invalid SubFileData fileIndex".to_string())?;
        if !indices.insert(index) {
            return Err(format!("Duplicate SubFileData fileIndex: {index}"));
        }
        next_index = next_index.max(index + 1);
        let url = row["fileUrl"]
            .as_str()
            .ok_or_else(|| "Missing fileUrl".to_string())?;
        let segments = path_segments(url)?;
        let (old_root, relative) = segments
            .split_first()
            .ok_or_else(|| "Empty fileUrl".to_string())?;
        if !old_root.eq_ignore_ascii_case(target.file_name().and_then(|s| s.to_str()).unwrap_or(""))
            || relative.is_empty()
        {
            return Err(format!("fileUrl is outside targetFolder: {url}"));
        }
        let relative_path: PathBuf = relative.iter().collect();
        let source = target
            .join(&relative_path)
            .canonicalize()
            .map_err(|e| format!("Cannot read indexed motion asset {url}: {e}"))?;
        if !source.starts_with(&target) || !source.is_file() {
            return Err(format!("Indexed asset is outside targetFolder: {url}"));
        }
        if options.output_folder.is_some() {
            copy_jobs.push(CopyJob {
                source,
                destination: destination.join(&relative_path),
            });
            row["fileUrl"] = json!(file_url(root_name, relative));
        }
    }
    validate_item_indices(&nodes, &indices)?;
    // Reborrow after checking the whole tree's existing file references.
    let parent = find_folder(&mut nodes, &parent_segments).expect("validated parent");
    let is_bundle = request.clips.is_some();
    let clips = match (request.source, request.clips) {
        (Some(source), None) if request.folder_name.is_none() => vec![Clip {
            source, name: request.name, model_id: request.model_id.unwrap_or(json!(0)),
        }],
        (None, Some(clips)) if !clips.is_empty() && request.name.is_none() && request.model_id.is_none() => clips,
        _ => return Err("Use source (+ optional name/modelId) for one item, or nonempty clips (+ optional folderName) for a bundle".into()),
    };
    if request.group_kind < 0 {
        return Err("groupKind must be non-negative".into());
    }
    let mut item_segments = parent_segments.clone();
    let folder_name = if is_bundle {
        let suggested = parent
            .children
            .iter()
            .filter(|node| node.entry["type"] == "Folder")
            .filter_map(|node| node.parse["name"].as_str()?.parse::<u32>().ok())
            .max()
            .map_or(Ok(0), |value| {
                value.checked_add(1).ok_or("Folder number overflow")
            })?;
        let name = valid_name(&request.folder_name.unwrap_or_else(|| suggested.to_string()))?;
        if parent.children.iter().any(|node| {
            node.parse["name"]
                .as_str()
                .is_some_and(|existing| existing.eq_ignore_ascii_case(&name))
                && node.entry["type"] == "Folder"
        }) {
            return Err(format!("Bundle folder already exists: {name}"));
        }
        item_segments.push(name.clone());
        Some(name)
    } else {
        None
    };
    let mut new_nodes = Vec::new();
    let mut added = Vec::new();
    let mut names = HashSet::new();
    let mut model_ids = HashSet::new();
    for clip in clips {
        if !clip
            .source
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("nuanmb"))
        {
            return Err(format!(
                "Only .nuanmb source files are supported: {}",
                clip.source.display()
            ));
        }
        let name = valid_name(&clip.name.unwrap_or_else(|| {
            clip.source
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_string()
        }))?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("Duplicate clip name: {name}"));
        }
        let model_id = id(&clip.model_id, "modelId")?;
        if is_bundle && request.group_kind == 2 && (model_id == 0 || !model_ids.insert(model_id)) {
            return Err("Bundle modelId values must be nonzero and unique".into());
        }
        let bytes = fs::read(&clip.source)
            .map_err(|e| format!("Cannot read {}: {e}", clip.source.display()))?;
        AnimData::read(&mut Cursor::new(&bytes))
            .map_err(|e| format!("Invalid NUANMB {}: {e}", clip.source.display()))?;
        let file_index = i32::try_from(next_index).map_err(|_| "Motion fileIndex overflow")?;
        next_index += 1;
        let mut relative = item_segments.clone();
        relative.push(format!("{name}.nuanmb"));
        let target_path = destination.join(relative.iter().collect::<PathBuf>());
        let item_action = if is_bundle {
            "00000000".to_string()
        } else {
            action_le.clone()
        };
        let model_le = le_hex(model_id);
        new_nodes.push(Node {
            entry: json!({"type":"Item", "Name":name, "unk1":item_action, "fileIndex":file_index,
                "unk2":model_le, "unk2_1":0, "unk3":0, "unk4":0, "originalFileIndex":file_index}),
            parse: json!({"type":"Item", "name":file_index.to_string(), "link":false,
                "unk1":item_action, "unk2":model_le, "unk3":0}),
            children: Vec::new(),
        });
        data.push(
            json!({"index":data.len(), "fileType":".nuanmb", "fileIndex":file_index,
            "fileUrl":file_url(root_name, &relative), "fileBaseName":name}),
        );
        added.push(
            json!({"source":clip.source, "targetPath":target_path, "fileIndex":file_index,
            "name":name, "modelId":model_id, "unk1":item_action, "unk2":model_le}),
        );
        copy_jobs.push(CopyJob {
            source: clip.source,
            destination: target_path,
        });
    }
    if let Some(name) = folder_name {
        parent.children.push(Node {
            entry: json!({"type":"Folder", "Name":name, "unk1":action_le, "folderCount":new_nodes.len(),
                "unk2":"00000000", "unk2_1":0, "unk3":request.group_kind, "unk4":0, "unk5":0, "unk6":0}),
            parse: json!({"type":"Folder", "name":name, "link":false, "unk1":action_le,
                "unk2":"00000000", "unk3":request.group_kind}),
            children: new_nodes,
        });
    } else {
        parent.children.extend(new_nodes);
    }
    let mut structure = Vec::new();
    let parse = emit_branch(nodes, &mut structure);
    project["SubFileStructure"] = json!(structure);
    if !project["SubFileParseStructure"].is_object() {
        project["SubFileParseStructure"] = json!({"name":"Root"});
    }
    project["SubFileParseStructure"]["children"] = json!(parse);
    project["Fhm2dTotalCount"] = json!(data.len());
    project["SubFileData"] = json!(data);
    // All conflicts and input errors are discovered before creating any output.
    let mut destinations = HashSet::new();
    for job in &copy_jobs {
        let key = job.destination.to_string_lossy().to_lowercase();
        if !destinations.insert(key) || job.destination.exists() {
            return Err(format!(
                "Motion output already exists or is duplicated: {}",
                job.destination.display()
            ));
        }
    }
    if options.output_folder.is_some() && (destination.exists() || output_structure.exists()) {
        return Err("--output requires a new folder and a new sibling structure JSON".into());
    }
    let encoded = serde_json::to_vec_pretty(&project).map_err(|e| e.to_string())?;
    if !options.dry_run {
        write_pack(&copy_jobs, &output_structure, &encoded, options.in_place)?;
    }
    Ok(
        json!({"tool":TOOL_NAME, "schemaVersion":SCHEMA_VERSION, "reportType":"add-motion",
        "targetFolder":target, "outputFolder":destination, "structurePath":output_structure,
        "dryRun":options.dry_run, "written":!options.dry_run, "actionId":action,
        "parentFolder":request.parent_folder, "bundle":is_bundle, "filesAdded":added.len(),
        "totalFiles":project["Fhm2dTotalCount"], "added":added,
        "warnings":["NUANMB bytes are copied unchanged. Model bindings and in-game playback are not validated; repack the motion folder separately."]}),
    )
}

fn array<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>, String> {
    value[field]
        .as_array()
        .ok_or_else(|| format!("Motion structure is missing {field}"))
}

fn sibling_structure(folder: &Path) -> Result<PathBuf, String> {
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Motion folder must have a UTF-8 name".to_string())?;
    Ok(folder.with_file_name(format!("{name}_structure.json")))
}

fn valid_name(name: &str) -> Result<String, String> {
    if name.trim().is_empty()
        || name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"|?*\\/".contains(c))
    {
        return Err(format!("Invalid motion entry name: {name:?}"));
    }
    Ok(name.to_string())
}

fn path_segments(path: &str) -> Result<Vec<String>, String> {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .map(valid_name)
        .collect()
}

fn id(value: &Value, label: &str) -> Result<u32, String> {
    if let Some(number) = value.as_u64().and_then(|v| u32::try_from(v).ok()) {
        return Ok(number);
    }
    if let Some(text) = value.as_str() {
        return parse_u32_arg(text).map_err(|e| format!("Invalid {label}: {e}"));
    }
    Err(format!(
        "{label} must be a u32 integer or a 0x-prefixed runtime hex ID"
    ))
}

fn le_hex(value: u32) -> String {
    value
        .to_le_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn file_url(root: &str, relative: &[String]) -> String {
    format!(".\\{root}\\{}", relative.join("\\"))
}

fn parse_branch(
    entries: &[Value],
    cursor: &mut usize,
    parse: &Value,
    nested: bool,
) -> Result<Vec<Node>, String> {
    let mut nodes = Vec::new();
    let empty = Vec::new();
    let children = parse["children"].as_array().unwrap_or(&empty);
    let mut parse_cursor = 0;
    let mut folder_number = 0;
    while let Some(entry) = entries.get(*cursor) {
        *cursor += 1;
        let kind = entry["type"].as_str().unwrap_or("");
        if kind == "EndMark" {
            if !nested {
                return Err("Unbalanced motion EndMark".into());
            }
            return Ok(nodes);
        }
        if kind != "Folder" && kind != "Item" {
            return Err(format!("Unsupported motion structure entry type: {kind}"));
        }
        let matched = children
            .iter()
            .enumerate()
            .skip(parse_cursor)
            .find(|(_, child)| {
                child["type"] == kind
                    && (kind == "Folder"
                        || child["name"].as_str()
                            == entry["fileIndex"]
                                .as_i64()
                                .map(|n| n.to_string())
                                .as_deref())
            });
        let mut parse_node = if let Some((index, child)) = matched {
            parse_cursor = index + 1;
            child.clone()
        } else {
            json!({"type":kind, "link":false})
        };
        let branch = if kind == "Folder" {
            parse_node["name"] = json!(entry["Name"]
                .as_str()
                .or_else(|| parse_node["name"].as_str())
                .map(str::to_string)
                .unwrap_or_else(|| folder_number.to_string()));
            folder_number += 1;
            parse_branch(entries, cursor, &parse_node, true)?
        } else {
            Vec::new()
        };
        nodes.push(Node {
            entry: entry.clone(),
            parse: parse_node,
            children: branch,
        });
    }
    if nested {
        return Err("Motion folder is missing its EndMark".into());
    }
    Ok(nodes)
}

fn find_folder<'a>(nodes: &'a mut [Node], segments: &[String]) -> Option<&'a mut Node> {
    let (name, rest) = segments.split_first()?;
    let node = nodes
        .iter_mut()
        .find(|node| node.entry["type"] == "Folder" && node.parse["name"] == *name)?;
    if rest.is_empty() {
        Some(node)
    } else {
        find_folder(&mut node.children, rest)
    }
}

fn validate_item_indices(nodes: &[Node], indices: &HashSet<i64>) -> Result<(), String> {
    for node in nodes {
        if node.entry["type"] == "Item"
            && !node.entry["fileIndex"]
                .as_i64()
                .is_some_and(|i| indices.contains(&i))
        {
            return Err("Motion Item references missing SubFileData".into());
        }
        validate_item_indices(&node.children, indices)?;
    }
    Ok(())
}

fn emit_branch(nodes: Vec<Node>, entries: &mut Vec<Value>) -> Vec<Value> {
    nodes
        .into_iter()
        .map(|mut node| {
            if node.entry["type"] == "Folder" {
                node.entry["folderCount"] = json!(node.children.len());
                entries.push(node.entry);
                node.parse["children"] = json!(emit_branch(node.children, entries));
                entries.push(json!({"type":"EndMark", "endMarkCount":1}));
            } else {
                node.parse["name"] = json!(node.entry["fileIndex"]
                    .as_i64()
                    .expect("validated fileIndex")
                    .to_string());
                entries.push(node.entry);
            }
            node.parse
        })
        .collect()
}

fn write_pack(
    jobs: &[CopyJob],
    structure: &Path,
    bytes: &[u8],
    in_place: bool,
) -> Result<(), String> {
    let mut created = Vec::new();
    let result = (|| {
        for job in jobs {
            fs::create_dir_all(job.destination.parent().ok_or("Missing output parent")?)
                .map_err(|e| e.to_string())?;
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&job.destination)
                .map_err(|e| format!("Cannot create {}: {e}", job.destination.display()))?;
            created.push(job.destination.clone());
            let mut source = fs::File::open(&job.source).map_err(|e| e.to_string())?;
            std::io::copy(&mut source, &mut output).map_err(|e| e.to_string())?;
        }
        let mut staged =
            tempfile::NamedTempFile::new_in(structure.parent().ok_or("Missing structure parent")?)
                .map_err(|e| e.to_string())?;
        staged.write_all(bytes).map_err(|e| e.to_string())?;
        staged.write_all(b"\n").map_err(|e| e.to_string())?;
        staged.as_file().sync_all().map_err(|e| e.to_string())?;
        if in_place {
            staged
                .persist(structure)
                .map_err(|e| format!("Cannot commit structure JSON: {e}"))?;
        } else {
            staged
                .persist_noclobber(structure)
                .map_err(|e| format!("Cannot create structure JSON: {e}"))?;
        }
        Ok(())
    })();
    if result.is_err() {
        for path in created.iter().rev() {
            let _ = fs::remove_file(path);
        }
    }
    result
}
