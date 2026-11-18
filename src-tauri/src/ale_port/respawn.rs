//! Carry the corrected spawn shapes into an already calibrated EFXBN.
//!
//! Converter runs before 2026-11-04 wrote sphere and ring emitters with the radius in the two
//! azimuth key arrays and `spawnFormLength` zero, and boxes at half their extent; the EFX spawn
//! shader (`efxSpawnParticleCommon3rd`) reads the radius / height / extent from
//! `spawnFormLength` and an azimuth range from `spawnFormKeyArrayInfo[0..1]`, so every such
//! emitter spawned at its centre (boxes at half size). Unit packs carry hand calibrations on top
//! of the converter output, so they are not re-converted: [`merge_spawn_shapes`] copies the spawn
//! fields of a fresh conversion into the blocks whose spawn fields are still the old converter's,
//! and leaves every other byte as it is.

use serde::Serialize;

use crate::format::effect_binary::{build_efxbn_bytes, parse_efxbn_bytes, EfxbnControlLookupEntry, EfxbnEffectSummary, EfxbnSummary};

/// Spawn forms whose layout changed: sphere, ring, box and their directed versions.
const SPHERE_FORMS: [u32; 2] = [2, 7];
const RING_FORM: u32 = 3;
const BOX_FORMS: [u32; 2] = [4, 8];
/// Control reference slots copied with the shape: the two azimuth arrays and the two spreads.
const SHAPE_SLOTS: [usize; 4] = [0, 1, 4, 5];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeReport {
    pub blocks: usize,
    pub patched: Vec<usize>,
    /// Blocks with a changed shape form whose spawn fields were edited after conversion.
    pub kept_calibrated: Vec<usize>,
}

fn curve(summary: &EfxbnSummary, block: &EfxbnEffectSummary, slot: usize) -> Result<Vec<(f32, f32)>, String> {
    let reference = &block.control_references[slot];
    let start = reference.lookup_index as usize;
    let end = start + reference.selector as usize;
    summary
        .control_lookup_entries
        .get(start..end)
        .map(|keys| keys.iter().map(|key| (key.key, key.value)).collect())
        .ok_or_else(|| format!("block {} slot {slot}: keys {start}..{end} past {}", block.index, summary.control_lookup_entries.len()))
}

/// Whether the deployed block still holds what the old converter wrote for this shape.
fn is_old_layout(form: u32, deployed: &EfxbnEffectSummary, fresh: &EfxbnEffectSummary) -> bool {
    if SPHERE_FORMS.contains(&form) || form == RING_FORM {
        deployed.spawn_form_length == [0.0; 4] && deployed.emit_area_type == 0
    } else if BOX_FORMS.contains(&form) {
        (0..3).all(|axis| (deployed.spawn_form_length[axis] * 2.0 - fresh.spawn_form_length[axis]).abs() <= 1e-4 * fresh.spawn_form_length[axis].abs().max(1.0))
    } else {
        false
    }
}

/// Merge the spawn shapes of `fresh` (a conversion of the same definition) into `deployed`.
pub fn merge_spawn_shapes(deployed_bytes: &[u8], fresh_bytes: &[u8], name: &str) -> Result<(Vec<u8>, MergeReport), String> {
    let mut deployed = parse_efxbn_bytes(deployed_bytes, name)?;
    let fresh = parse_efxbn_bytes(fresh_bytes, name)?;
    if deployed.effects.len() != fresh.effects.len() {
        return Err(format!("{name}: {} deployed blocks, {} in the fresh conversion", deployed.effects.len(), fresh.effects.len()));
    }
    let mut report = MergeReport { blocks: deployed.effects.len(), patched: Vec::new(), kept_calibrated: Vec::new() };
    for index in 0..deployed.effects.len() {
        let (old, new) = (&deployed.effects[index], &fresh.effects[index]);
        if old.effect_type != new.effect_type || old.spawn_form_type != new.spawn_form_type {
            return Err(format!("{name} block {index}: type / form {}/{} deployed, {}/{} fresh", old.effect_type, old.spawn_form_type, new.effect_type, new.spawn_form_type));
        }
        let form = old.spawn_form_type;
        let changed_form = SPHERE_FORMS.contains(&form) || form == RING_FORM || BOX_FORMS.contains(&form);
        if !changed_form || old.spawn_form_length == new.spawn_form_length && old.emit_area_type == new.emit_area_type {
            continue;
        }
        if !is_old_layout(form, old, new) {
            report.kept_calibrated.push(index);
            continue;
        }
        let curves: Vec<(usize, Vec<(f32, f32)>)> =
            SHAPE_SLOTS.iter().map(|&slot| Ok((slot, curve(&fresh, new, slot)?))).collect::<Result<_, String>>()?;
        let (length, area) = (new.spawn_form_length, new.emit_area_type);
        for (slot, keys) in curves {
            let first = deployed.control_lookup_entries.len() as u32;
            for (key, value) in &keys {
                let entry_index = deployed.control_lookup_entries.len();
                deployed.control_lookup_entries.push(EfxbnControlLookupEntry {
                    index: entry_index,
                    key_f32_bits: key.to_bits(),
                    key: *key,
                    value_f32_bits: value.to_bits(),
                    value: *value,
                });
            }
            let reference = &mut deployed.effects[index].control_references[slot];
            reference.lookup_index = first;
            reference.selector = keys.len() as u32;
        }
        let block = &mut deployed.effects[index];
        block.spawn_form_length = length;
        block.emit_area_type = area;
        report.patched.push(index);
    }
    if report.patched.is_empty() {
        return Ok((deployed_bytes.to_vec(), report));
    }
    compact_keys(&mut deployed)?;
    let bytes = build_efxbn_bytes(&deployed)?;
    if build_efxbn_bytes(&parse_efxbn_bytes(&bytes, name)?)? != bytes {
        return Err(format!("{name}: merged EFXBN does not survive a parse / rebuild round trip"));
    }
    Ok((bytes, report))
}

/// Rewrite the key table in reference order (block by block, slot by slot), dropping the keys no
/// reference names any more, the order the converter writes.
fn compact_keys(summary: &mut EfxbnSummary) -> Result<(), String> {
    let mut entries = Vec::with_capacity(summary.control_lookup_entries.len());
    for block in 0..summary.effects.len() {
        for slot in 0..summary.effects[block].control_references.len() {
            let keys = curve(summary, &summary.effects[block], slot)?;
            let first = entries.len() as u32;
            for (key, value) in keys {
                let index = entries.len();
                entries.push(EfxbnControlLookupEntry { index, key_f32_bits: key.to_bits(), key, value_f32_bits: value.to_bits(), value });
            }
            summary.effects[block].control_references[slot].lookup_index = first;
        }
    }
    summary.control_lookup_entries = entries;
    summary.curve_key_count = summary.control_lookup_entries.len() as u32;
    Ok(())
}
