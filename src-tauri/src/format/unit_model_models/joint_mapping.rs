use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::jnttbl_format::{parse_jnttbl_bytes, serialize_jnttbl, JnttblDocument, JnttblEntry};

use super::read_skel_bone_names;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelJointAssignment {
    pub bone_name: String,
    pub hash_id: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelJointMappingRow {
    pub bone_name: String,
    pub hash_id: u32,
    pub inherited: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModelJointMappingPlan {
    pub rows: Vec<UnitModelJointMappingRow>,
    pub reserved_ids: Vec<u32>,
}

pub struct UnitModelJointMappingTemplate {
    original: JnttblDocument,
    original_names: Vec<String>,
}

impl UnitModelJointMappingTemplate {
    pub(super) fn new(
        original: JnttblDocument,
        original_names: Vec<String>,
    ) -> Result<Self, String> {
        let original_indices = bone_indices(&original_names, "original")?;
        for row in &original.entries {
            if row.bone_index as usize >= original_indices.len() {
                return Err(format!(
                    "Original JNTT ID {:#010X} points to invalid bone index {}.",
                    row.hash_id, row.bone_index
                ));
            }
        }
        Ok(Self {
            original,
            original_names,
        })
    }

    pub fn plan(&self, incoming_names: &[String]) -> Result<UnitModelJointMappingPlan, String> {
        let incoming = bone_indices(incoming_names, "FBX")?;
        let inherited = self.inherited_rows(&incoming);
        let matched_names: HashSet<_> = inherited.iter().map(|(name, _)| *name).collect();
        let reserved = self.reserved_ids();
        let mut reserved_ids: Vec<_> = reserved.iter().copied().collect();
        reserved_ids.sort_unstable();
        let mut rows: Vec<_> = inherited
            .into_iter()
            .map(|(name, row)| UnitModelJointMappingRow {
                bone_name: name.to_string(),
                hash_id: row.hash_id,
                inherited: true,
            })
            .collect();
        let mut free_ids = (1..=u32::MAX).filter(|id| !reserved.contains(id));
        for name in incoming_names {
            if !matched_names.contains(name.as_str()) {
                rows.push(UnitModelJointMappingRow {
                    bone_name: name.clone(),
                    hash_id: free_ids.next().ok_or("No unused JNTT IDs remain.")?,
                    inherited: false,
                });
            }
        }
        Ok(UnitModelJointMappingPlan { rows, reserved_ids })
    }

    pub fn write_staged(
        &self,
        skeleton_path: &Path,
        output_path: &Path,
        submitted: &[UnitModelJointAssignment],
    ) -> Result<(), String> {
        let names = read_skel_bone_names(skeleton_path)?;
        let document = self.apply(&names, submitted)?;
        fs::write(output_path, serialize_jnttbl(&document)?)
            .map_err(|err| format!("Failed to write JNTT {}: {err}", output_path.display()))
    }

    pub(super) fn validate_staged(
        &self,
        skeleton_path: &Path,
        jnttbl_path: &Path,
    ) -> Result<Vec<u8>, String> {
        let names = read_skel_bone_names(skeleton_path)?;
        let bytes = fs::read(jnttbl_path).map_err(|err| {
            format!(
                "Failed to read staged JNTT {}: {err}",
                jnttbl_path.display()
            )
        })?;
        let staged = parse_jnttbl_bytes(&bytes)?;
        let submitted: Vec<_> = staged
            .entries
            .iter()
            .map(|row| {
                let name = names.get(row.bone_index as usize).ok_or_else(|| {
                    format!(
                        "Staged JNTT points to invalid bone index {}.",
                        row.bone_index
                    )
                })?;
                Ok::<_, String>(UnitModelJointAssignment {
                    bone_name: name.clone(),
                    hash_id: row.hash_id,
                })
            })
            .collect::<Result<_, _>>()?;
        if staged != self.apply(&names, &submitted)? {
            return Err("Staged JNTT no longer matches the original mapping template.".into());
        }
        Ok(bytes)
    }

    fn apply(
        &self,
        incoming_names: &[String],
        submitted: &[UnitModelJointAssignment],
    ) -> Result<JnttblDocument, String> {
        let incoming_indices = bone_indices(incoming_names, "generated")?;
        let inherited = self.inherited_rows(&incoming_indices);
        let mut matched_names = HashSet::new();
        let mut remaining_legacy = HashMap::new();
        let mut entries = Vec::with_capacity(submitted.len());
        for (name, row) in inherited {
            matched_names.insert(name);
            *remaining_legacy
                .entry((name, row.hash_id))
                .or_insert(0_usize) += 1;
            entries.push(JnttblEntry {
                hash_id: row.hash_id,
                bone_index: incoming_indices[name],
            });
        }

        let mut used_ids = self.reserved_ids();
        let mut new_entries = HashMap::new();
        for row in submitted {
            let name = row.bone_name.as_str();
            if !incoming_indices.contains_key(name) {
                return Err(format!(
                    "Bone '{name}' is missing from the generated skeleton."
                ));
            }
            if matched_names.contains(name) {
                let remaining = remaining_legacy.entry((name, row.hash_id)).or_default();
                *remaining = remaining.checked_sub(1).ok_or_else(|| {
                    format!("The original JNTT mapping for bone '{name}' must be retained.")
                })?;
            } else {
                if row.hash_id == 0 || !used_ids.insert(row.hash_id) {
                    return Err(format!(
                        "Bone '{name}' has an unavailable JNTT ID {:#010X}.",
                        row.hash_id
                    ));
                }
                if new_entries.insert(name, row.hash_id).is_some() {
                    return Err(format!(
                        "Bone '{name}' has more than one new JNTT assignment."
                    ));
                }
            }
        }

        if remaining_legacy.values().any(|remaining| *remaining != 0) {
            return Err("A retained JNTT mapping is missing from the submitted rows.".into());
        }
        for name in incoming_names {
            if !matched_names.contains(name.as_str()) {
                let hash_id = new_entries.get(name.as_str()).ok_or_else(|| {
                    format!("Generated bone '{name}' is missing a JNTT assignment. Reopen the FBX to refresh the mapping.")
                })?;
                entries.push(JnttblEntry {
                    hash_id: *hash_id,
                    bone_index: incoming_indices[name.as_str()],
                });
            }
        }
        Ok(JnttblDocument {
            version: self.original.version,
            flag: self.original.flag,
            bone_count: u32::try_from(incoming_names.len())
                .map_err(|_| "Generated skeleton has too many bones for JNTT.")?,
            entries,
        })
    }

    fn inherited_rows(&self, incoming: &HashMap<&str, u32>) -> Vec<(&str, &JnttblEntry)> {
        self.original
            .entries
            .iter()
            .filter_map(|row| {
                let name = self.original_names[row.bone_index as usize].as_str();
                incoming.contains_key(name).then_some((name, row))
            })
            .collect()
    }

    fn reserved_ids(&self) -> HashSet<u32> {
        self.original
            .entries
            .iter()
            .map(|row| row.hash_id)
            .collect()
    }
}

fn bone_indices<'a>(names: &'a [String], skeleton: &str) -> Result<HashMap<&'a str, u32>, String> {
    let mut indices = HashMap::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let position = u32::try_from(index).map_err(|_| "Skeleton has too many bones for JNTT.")?;
        if indices.insert(name.as_str(), position).is_some() {
            return Err(format!(
                "The {skeleton} skeleton contains duplicate bone name '{name}'."
            ));
        }
    }
    Ok(indices)
}
