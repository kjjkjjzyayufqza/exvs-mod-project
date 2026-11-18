// EXVS Mod Project by kjjkjjzyayufqza: scoped edits of existing motion group
// registrations. In-repository format work only; see AGENTS.md and LICENSE.
use crate::format::fhm2d::{build_parse_tree_value, SubFileStructureEntry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionChannelRemoval {
    pub action_id: u32,
    pub model_id: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedMotionChannel {
    pub action_id: u32,
    pub model_id: u32,
    pub removed_file_index: i32,
    pub retained_file_indices: Vec<i32>,
    pub previous_channel_count: usize,
}

fn le_hex(value: u32) -> String {
    value.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

/// Remove one explicitly selected model channel from each existing leaf group.
/// Keeps the group, action key, surviving records, file pool and payloads intact.
/// This is metadata editing, not motion conversion or a runtime acceptance gate.
pub fn remove_motion_group_channels(
    source: &Value,
    requests: &[MotionChannelRemoval],
) -> Result<(Value, Vec<RemovedMotionChannel>), String> {
    if requests.is_empty() || requests.len() > 4096 {
        return Err("Expected 1..4096 explicit motion-channel removals".into());
    }
    let raw = source.get("SubFileStructure").and_then(Value::as_array)
        .ok_or("Missing SubFileStructure array")?;
    if raw.len() > 131_072 { return Err("Motion structure exceeds entry limit".into()); }
    let entries: Vec<SubFileStructureEntry> = serde_json::from_value(json!(raw))
        .map_err(|e| format!("Invalid native structure entries: {e}"))?;
    // Bound the existing recursive parse-tree builder without introducing another
    // structure parser. EndMark compression is retained in the output entries.
    let mut depth = 0usize;
    for entry in &entries {
        match entry {
            SubFileStructureEntry::Folder { .. } => {
                depth += 1;
                if depth > 128 { return Err("Motion structure exceeds depth limit".into()); }
            }
            SubFileStructureEntry::EndMark { end_mark_count } => {
                let count = usize::try_from(*end_mark_count)
                    .map_err(|_| "Negative EndMark count")?;
                if count == 0 || count > depth { return Err("Unbalanced EndMark count".into()); }
                depth -= count;
            }
            _ => {}
        }
    }
    if depth != 0 { return Err("Unclosed motion folders".into()); }
    if build_parse_tree_value(&entries)? != source["SubFileParseStructure"] {
        return Err("SubFileParseStructure differs from the native entry mirror".into());
    }
    let mut seen = BTreeSet::new();
    let mut plans = Vec::new();
    let mut report = Vec::new();
    for request in requests {
        if request.action_id == 0 || request.model_id == 0 || !seen.insert(request.action_id) {
            return Err("Action/model IDs must be nonzero; only one removal per action is allowed".into());
        }
        let action = le_hex(request.action_id);
        let candidates: Vec<_> = entries.iter().enumerate().filter_map(|(i, entry)| {
            match entry {
                SubFileStructureEntry::Folder { unk1, .. } if unk1.eq_ignore_ascii_case(&action) => Some(i),
                _ => None,
            }
        }).collect();
        if candidates.len() != 1 {
            return Err(format!("Action {:08X} must identify exactly one Folder", request.action_id));
        }
        let folder = candidates[0];
        let SubFileStructureEntry::Folder { folder_count, unk3, .. } = &entries[folder] else { unreachable!() };
        let count = usize::try_from(*folder_count).map_err(|_| "Negative folderCount")?;
        if *unk3 != 2 || count < 2 {
            return Err("Removal requires a multi-model leaf group with at least two channels".into());
        }
        let end = folder.checked_add(1).and_then(|i| i.checked_add(count)).ok_or("Group extent overflow")?;
        if !matches!(entries.get(end), Some(SubFileStructureEntry::EndMark { .. })) {
            return Err("Group channel count does not end at its EndMark".into());
        }
        let model = le_hex(request.model_id);
        let mut removed = Vec::new();
        let mut retained = Vec::new();
        for (offset, entry) in entries[folder + 1..end].iter().enumerate() {
            let SubFileStructureEntry::Item { unk2, file_index, .. } = entry else {
                return Err("Only direct Item channels may be removed; nested groups are unsupported".into());
            };
            if unk2.eq_ignore_ascii_case(&model) {
                removed.push((folder + 1 + offset, *file_index));
            } else {
                retained.push(*file_index);
            }
        }
        if removed.len() != 1 {
            return Err(format!("Action {:08X} must contain exactly one model {:08X}", request.action_id, request.model_id));
        }
        plans.push((folder, removed[0].0, count - 1));
        report.push(RemovedMotionChannel {
            action_id: request.action_id,
            model_id: request.model_id,
            removed_file_index: removed[0].1,
            retained_file_indices: retained,
            previous_channel_count: count,
        });
    }
    let mut output = source.clone();
    let rows = output["SubFileStructure"].as_array_mut().expect("validated array");
    for &(folder, _, count) in &plans { rows[folder]["folderCount"] = json!(count); }
    let mut removed_indices: Vec<_> = plans.iter().map(|p| p.1).collect();
    removed_indices.sort_unstable_by(|a, b| b.cmp(a));
    for index in removed_indices { rows.remove(index); }
    let result_entries: Vec<SubFileStructureEntry> = serde_json::from_value(json!(rows))
        .map_err(|e| format!("Edited structure cannot be decoded: {e}"))?;
    output["SubFileParseStructure"] = build_parse_tree_value(&result_entries)?;
    Ok((output, report))
}
