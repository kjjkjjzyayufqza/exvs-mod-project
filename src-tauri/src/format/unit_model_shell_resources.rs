// EXVS Mod Project by kjjkjjzyayufqza: complete explicit native shell resource
// slots inside this project's candidate packages. See AGENTS.md and LICENSE.
use crate::format::fhm2d::{build_parse_tree_value, SubFileStructureEntry};
use crate::format::shl::parse_shl;
use crate::format::unit_model_models::infer_model_root_from_structure_path;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShellResourceImportProfile {
    pub target_structure_sha256: String,
    pub reference_structure_sha256: String,
    /// All native ragdoll indices referenced by the target SHLL, including existing slots.
    pub ragdoll_indices: Vec<u32>,
    /// All native dynamic-bone indices referenced by the target SHLL.
    pub dynamic_bone_indices: Vec<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedShellResource {
    pub role: String,
    pub slot: u32,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub source_file_index: i32,
    pub target_file_index: i32,
    pub sha256: String,
    pub byte_length: usize,
    /// Complete byte-preserving JSON representation, not a decoded physics schema.
    pub data_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellResourceImportReport {
    pub target_structure: PathBuf,
    pub reference_structure: PathBuf,
    pub target_structure_before_sha256: String,
    pub target_structure_after_sha256: String,
    pub reference_structure_sha256: String,
    pub copied_resources: Vec<ImportedShellResource>,
    pub previous_pool_count: usize,
    pub resulting_pool_count: usize,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn require_hash(bytes: &[u8], expected: &str, label: &str) -> Result<(), String> {
    if expected.len() != 64
        || !expected.bytes().all(|b| b.is_ascii_hexdigit())
        || !digest(bytes).eq_ignore_ascii_case(expected)
    {
        return Err(format!("{label} SHA-256 preimage differs"));
    }
    Ok(())
}

fn component(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name
            .chars()
            .any(|c| c.is_control() || "/\\:<>\"|?*".contains(c))
        || name.ends_with(' ')
        || name.ends_with('.')
    {
        return Err("Package name must be one ordinary path component".into());
    }
    Ok(())
}

fn relative_resource(url: &str) -> Result<PathBuf, String> {
    let normalized = url.replace('\\', "/");
    let relative = Path::new(&normalized);
    if relative.is_absolute()
        || relative.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
        || normalized.contains(':')
    {
        return Err(format!("Escaping resource path: {url}"));
    }
    Ok(relative.to_path_buf())
}

fn resolve_source(
    base: &Path,
    package_root: &Path,
    package_name: &str,
    url: &str,
) -> Result<PathBuf, String> {
    let relative = relative_resource(url)?;
    let without_dot: PathBuf = relative
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect();
    // Existing unit-model extracts may have moved their package directory without
    // rewriting the old Name prefix. Keep that explicit prefix scoped to the inferred root.
    let path = match without_dot.strip_prefix(package_name) {
        Ok(suffix) => package_root.join(suffix),
        Err(_) => base.join(without_dot),
    };
    let resolved = path
        .canonicalize()
        .map_err(|e| format!("Missing resource {url}: {e}"))?;
    if !resolved.starts_with(package_root) || !resolved.is_file() {
        return Err(format!("Resource is outside its package: {url}"));
    }
    Ok(resolved)
}

struct Structure {
    value: Value,
    rows: Vec<Value>,
    entries: Vec<SubFileStructureEntry>,
    children: BTreeMap<usize, Vec<Range<usize>>>,
    ends: BTreeMap<usize, usize>,
    pool: BTreeMap<i32, Value>,
    root: Vec<Range<usize>>,
    package_root: PathBuf,
    base: PathBuf,
    name: String,
}

impl Structure {
    fn load(path: &Path, bytes: &[u8], expand_reference_closes: bool) -> Result<Self, String> {
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if value["Magic"].as_i64() != Some(10) {
            return Err("Expected an OB unit-model package (Magic 10)".into());
        }
        let name = value["Name"]
            .as_str()
            .ok_or("Missing package Name")?
            .to_string();
        component(&name)?;
        let base = path
            .parent()
            .ok_or("Structure has no parent")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let package_root = infer_model_root_from_structure_path(path)?
            .canonicalize()
            .map_err(|e| format!("Missing candidate package directory: {e}"))?;
        if !package_root.starts_with(&base) || !package_root.is_dir() {
            return Err("Package directory escapes its structure parent".into());
        }
        let source_rows = value["SubFileStructure"]
            .as_array()
            .ok_or("Missing SubFileStructure")?;
        let mut rows = Vec::new();
        for row in source_rows {
            if expand_reference_closes && row["type"] == "EndMark" {
                let count = row["endMarkCount"]
                    .as_u64()
                    .filter(|n| (1..=128).contains(n))
                    .ok_or("Invalid reference EndMark count")?;
                let mut close = row.clone();
                close["endMarkCount"] = json!(1);
                rows.extend(std::iter::repeat_n(close, count as usize));
            } else {
                rows.push(row.clone());
            }
        }
        let entries: Vec<SubFileStructureEntry> =
            serde_json::from_value(json!(rows)).map_err(|e| e.to_string())?;
        if entries.len() > 131_072 {
            return Err("Structure exceeds supported entry count".into());
        }
        // Index already decoded native entries. No binary parser or tree serializer is duplicated.
        // Preserve original metadata rows; compressed closes require a different edit boundary.
        let mut stack: Vec<(usize, Vec<Range<usize>>)> = Vec::new();
        let mut children = BTreeMap::new();
        let mut ends = BTreeMap::new();
        let mut roots = Vec::new();
        for (i, entry) in entries.iter().enumerate() {
            match entry {
                SubFileStructureEntry::Folder { .. } => {
                    if stack.len() >= 128 {
                        return Err("Structure exceeds supported depth".into());
                    }
                    stack.push((i, Vec::new()));
                }
                SubFileStructureEntry::Item { .. } => {
                    stack
                        .last_mut()
                        .ok_or("Item outside package root")?
                        .1
                        .push(i..i + 1);
                }
                SubFileStructureEntry::EndMark { end_mark_count: 1 } => {
                    let (start, group) = stack.pop().ok_or("Unbalanced EndMark")?;
                    let SubFileStructureEntry::Folder { folder_count, .. } = entries[start] else {
                        unreachable!()
                    };
                    if usize::try_from(folder_count).ok() != Some(group.len()) {
                        return Err("folderCount differs from direct child count".into());
                    }
                    ends.insert(start, i);
                    children.insert(start, group);
                    if let Some(parent) = stack.last_mut() {
                        parent.1.push(start..i + 1);
                    } else {
                        roots.push(start..i + 1);
                    }
                }
                SubFileStructureEntry::EndMark { .. } => {
                    return Err("This scoped import requires single EndMark entries".into())
                }
            }
        }
        if !stack.is_empty() || roots.len() != 1 {
            return Err("Expected one closed native package root".into());
        }
        let root = children
            .get(&roots[0].start)
            .ok_or("Missing root children")?
            .clone();
        if root.len() != 9 {
            return Err("Expected the native nine-child unit model root".into());
        }
        // Validated SubFileStructure is authoritative. Older extracts can contain a
        // stale derived mirror (for example a link flag); regenerate that mirror
        // with the existing formatter when publishing the edited native entries.
        let data = value["SubFileData"]
            .as_array()
            .ok_or("Missing SubFileData")?;
        if value["Fhm2dTotalCount"].as_u64() != Some(data.len() as u64) {
            return Err("File pool count differs".into());
        }
        let mut pool = BTreeMap::new();
        for (ordinal, row) in data.iter().enumerate() {
            if row["index"].as_u64() != Some(ordinal as u64) {
                return Err("Unsupported nonsequential pool index metadata".into());
            }
            relative_resource(row["fileUrl"].as_str().ok_or("Missing pool fileUrl")?)?;
            let index = i32::try_from(row["fileIndex"].as_i64().ok_or("Missing pool fileIndex")?)
                .map_err(|e| e.to_string())?;
            if index < 0 || pool.insert(index, row.clone()).is_some() {
                return Err("Negative or duplicate fileIndex".into());
            }
        }
        Ok(Self {
            value,
            rows,
            entries,
            children,
            ends,
            pool,
            root,
            package_root,
            base,
            name,
        })
    }

    fn slots(&self, position: usize) -> Result<&[Range<usize>], String> {
        self.children
            .get(&self.root[position].start)
            .map(Vec::as_slice)
            .ok_or("Required resource group is not a Folder".into())
    }

    fn item(&self, position: usize) -> Result<(i32, &Value, PathBuf), String> {
        let SubFileStructureEntry::Item { file_index, .. } = self.entries[position] else {
            return Err("Required resource is not an Item".into());
        };
        let row = self
            .pool
            .get(&file_index)
            .ok_or("Resource Item has no file pool entry")?;
        let url = row["fileUrl"].as_str().ok_or("Missing resource fileUrl")?;
        Ok((
            file_index,
            row,
            resolve_source(&self.base, &self.package_root, &self.name, url)?,
        ))
    }
}

/// Append only missing, explicitly declared native shell companion slots to an isolated
/// candidate. This copies existing OB resources byte-for-byte; it does not convert physics,
/// alter SHLL, or assert that the chosen reference fits the target skeleton.
pub fn import_missing_shell_resources(
    target_structure_path: &Path,
    reference_structure_path: &Path,
    profile: &ShellResourceImportProfile,
) -> Result<ShellResourceImportReport, String> {
    let target_path = target_structure_path
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let reference_path = reference_structure_path
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if target_path == reference_path {
        return Err("Target and reference must differ".into());
    }
    let before = read(&target_path)?;
    let reference_bytes = read(&reference_path)?;
    require_hash(
        &before,
        &profile.target_structure_sha256,
        "Target structure",
    )?;
    require_hash(
        &reference_bytes,
        &profile.reference_structure_sha256,
        "Reference structure",
    )?;
    let target = Structure::load(&target_path, &before, false)?;
    let reference = Structure::load(&reference_path, &reference_bytes, true)?;
    if target.package_root == reference.package_root {
        return Err("Target and reference package directories must differ".into());
    }
    if target
        .package_root
        .file_name()
        .and_then(|name| name.to_str())
        != Some(target.name.as_str())
    {
        return Err("Candidate Name must match its actual package directory".into());
    }
    let (_, _, shell_path) = target.item(target.root[1].start)?;
    let shell = parse_shl(&read(&shell_path)?)?;
    let mut required_ragdolls = BTreeSet::new();
    let mut required_dynamics = BTreeSet::new();
    for (i, row) in shell.records.iter().enumerate() {
        if row.model_type > 6 {
            return Err(format!("Unsupported SHLL type {}", row.model_type));
        }
        if row.folder_index as usize >= target.slots(2)?.len()
            || matches!(row.model_type, 0 | 2 | 5 | 6)
                && row.slot_index as usize >= target.slots(5)?.len()
        {
            return Err("SHLL model/helper index is unsupported by the target package".into());
        }
        if matches!(row.model_type, 0 | 5) {
            required_ragdolls.insert(row.unk1);
        }
        if matches!(row.model_type, 0 | 1 | 2 | 3 | 5 | 6) {
            required_dynamics.insert(u32::from_le_bytes(
                shell.source_records_raw[i][20..24].try_into().unwrap(),
            ));
        }
    }
    for (declared, required) in [
        (&profile.ragdoll_indices, &required_ragdolls),
        (&profile.dynamic_bone_indices, &required_dynamics),
    ] {
        let unique: BTreeSet<_> = declared.iter().copied().collect();
        if unique.len() != declared.len() || &unique != required {
            return Err("Profile must declare exactly the target SHLL companion indices".into());
        }
    }
    let mut output = target.value.clone();
    let previous_pool_count = target.pool.len();
    let mut next_index = target
        .pool
        .keys()
        .next_back()
        .copied()
        .unwrap_or(-1)
        .checked_add(1)
        .ok_or("Pool index overflow")?;
    let mut copied_resources = Vec::new();
    let mut payloads = Vec::new();
    let mut insertions = Vec::new();
    let mut rows = target.rows.clone();
    let mut destinations = BTreeSet::new();
    for (position, role, requested) in [
        (3, "ragdoll", required_ragdolls),
        (6, "nudnbb", required_dynamics),
    ] {
        let existing = target.slots(position)?.len();
        let source_slots = reference.slots(position)?;
        let mut next_slot = existing;
        let mut additions = Vec::new();
        for slot in requested {
            if (slot as usize) < existing {
                continue;
            }
            if slot as usize != next_slot {
                return Err("Missing companion indices must append contiguously; implicit filler slots are not copied".into());
            }
            let range = source_slots
                .get(slot as usize)
                .ok_or("Reference lacks a required companion slot")?;
            let item_positions: Vec<usize> = if position == 3 {
                let pair = reference
                    .children
                    .get(&range.start)
                    .ok_or("Ragdoll slot is not a Folder")?;
                if pair.len() != 2 {
                    return Err("Ragdoll reference must contain an HKT/RGDPRM pair".into());
                }
                pair.iter().map(|r| r.start).collect()
            } else {
                vec![range.start]
            };
            let expected = if position == 3 {
                vec!["hkt", "rgdprm"]
            } else {
                vec!["nudnbb"]
            };
            let mut fragment = reference.rows[range.clone()].to_vec();
            for (item_position, extension) in item_positions.into_iter().zip(expected) {
                let (source_index, _, source_path) = reference.item(item_position)?;
                if source_path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case(extension))
                    != Some(true)
                {
                    return Err(format!("Expected .{extension} companion resource"));
                }
                let filename = format!("slot_{slot:04}.{extension}");
                let destination = target.package_root.join(role).join(&filename);
                if destination.exists() || !destinations.insert(destination.clone()) {
                    return Err("Companion destination already exists or collides".into());
                }
                let relative_destination = format!("{}/{role}/{filename}", target.name);
                if target.pool.values().any(|row| {
                    row["fileUrl"].as_str().is_some_and(|url| {
                        url.replace('\\', "/")
                            .trim_start_matches("./")
                            .eq_ignore_ascii_case(&relative_destination)
                    })
                }) {
                    return Err(
                        "Companion destination is already registered in the target pool".into(),
                    );
                }
                let parent = destination.parent().unwrap();
                if fs::symlink_metadata(parent).is_ok()
                    && !parent
                        .canonicalize()
                        .map_err(|e| e.to_string())?
                        .starts_with(&target.package_root)
                {
                    return Err("Companion directory escapes target package".into());
                }
                let bytes = read(&source_path)?;
                let data_hex = bytes.iter().map(|b| format!("{b:02x}")).collect();
                let target_index = next_index;
                next_index = next_index.checked_add(1).ok_or("Pool index overflow")?;
                let data = output["SubFileData"].as_array_mut().unwrap();
                data.push(json!({"index":data.len(),"fileType":format!(".{extension}"),"fileIndex":target_index,
                    "fileUrl":format!("./{}/{role}/{filename}",target.name),"fileBaseName":format!("slot_{slot:04}")}));
                let item = &mut fragment[item_position - range.start];
                item["fileIndex"] = json!(target_index);
                item["originalFileIndex"] = json!(target_index);
                if item.get("Name").is_some() {
                    item["Name"] = json!(format!("slot_{slot:04}"));
                }
                copied_resources.push(ImportedShellResource {
                    role: role.into(),
                    slot,
                    source: source_path,
                    destination: destination.clone(),
                    source_file_index: source_index,
                    target_file_index: target_index,
                    sha256: digest(&bytes),
                    byte_length: bytes.len(),
                    data_hex,
                });
                payloads.push((destination, bytes));
            }
            additions.extend(fragment);
            next_slot += 1;
        }
        if !additions.is_empty() {
            let parent = target.root[position].start;
            rows[parent]["folderCount"] = json!(next_slot);
            insertions.push((*target.ends.get(&parent).unwrap(), additions));
        }
    }
    if copied_resources.is_empty() {
        return Err("All declared companion slots already exist; nothing to import".into());
    }
    insertions.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
    for (index, additions) in insertions {
        rows.splice(index..index, additions);
    }
    let entries: Vec<SubFileStructureEntry> =
        serde_json::from_value(json!(rows)).map_err(|e| e.to_string())?;
    output["SubFileStructure"] = json!(rows);
    output["SubFileParseStructure"] = build_parse_tree_value(&entries)?;
    let resulting_pool_count = output["SubFileData"].as_array().unwrap().len();
    output["Fhm2dTotalCount"] = json!(resulting_pool_count);
    let mut after = serde_json::to_vec_pretty(&output).map_err(|e| e.to_string())?;
    after.push(b'\n');
    // Validate the complete plan before any write. Recheck both exact preimages at publication.
    require_hash(
        &read(&target_path)?,
        &profile.target_structure_sha256,
        "Target structure",
    )?;
    require_hash(
        &read(&reference_path)?,
        &profile.reference_structure_sha256,
        "Reference structure",
    )?;
    let mut created = Vec::new();
    let written = (|| -> Result<(), String> {
        for (path, bytes) in &payloads {
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            if !path
                .parent()
                .unwrap()
                .canonicalize()
                .map_err(|e| e.to_string())?
                .starts_with(&target.package_root)
            {
                return Err("Companion directory changed outside target".into());
            }
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            created.push(path.clone());
            file.write_all(bytes).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            if read(path)? != *bytes {
                return Err("Companion payload readback differs".into());
            }
        }
        require_hash(
            &read(&target_path)?,
            &profile.target_structure_sha256,
            "Target structure",
        )?;
        let mut temp = tempfile::NamedTempFile::new_in(&target.base).map_err(|e| e.to_string())?;
        temp.write_all(&after).map_err(|e| e.to_string())?;
        temp.as_file().sync_all().map_err(|e| e.to_string())?;
        temp.persist(&target_path).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(error) = written {
        for path in created {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    Ok(ShellResourceImportReport {
        target_structure: target_path,
        reference_structure: reference_path,
        target_structure_before_sha256: digest(&before),
        target_structure_after_sha256: digest(&after),
        reference_structure_sha256: digest(&reference_bytes),
        copied_resources,
        previous_pool_count,
        resulting_pool_count,
    })
}
