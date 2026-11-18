//! Port the effects of an MB / MBON stage into an OB stage editing folder.
//!
//! An MB stage FHM holds its effect pack (an `EIDX` node) and a placement text whose `eff` lines
//! place effects: `eff,<EFFECT_ID>,x,y,z,rx,ry,rz,sx,sy,sz,<name>,dly,<delay>,int,<interval>,…`
//! (parser `sub_98E648`). The MB scheduler `sub_98AB30` starts each one `delay` frames after the
//! stage starts and, when `interval` is not 0, every `interval` frames after that.
//!
//! OB places stage effects through EFFECT rows of `info/placement.csv` and loads them from the
//! stage pack's effect folder `0/1` (`fhm2d_stage_effect_folder`). An EFFECT row plays its
//! effect once, `VDK_EFFECT_TIME_OFFSET` frames after the stage starts (`sub_1405F4770`), so a
//! line with an interval names a repeating variant of its effect (`convert::convert_repeating`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use exvs_mbon::fhm::{FhmContent, FhmDocument};
use serde::Serialize;

use super::aleo::{self, Profile};
use super::resources::{crc, read_fhm, read_pack, Origin, Resolver, Role};
use super::{convert, hex, load_names, port, EffectEntry, Manifest, PortOptions, EFXBN_DIR, MANIFEST_NAME};

const EFFECT_ROW_PREFIX: &str = "VDK_TYPE,EFFECT,";
const PLACEMENT_FILE: &str = "placement.csv";
const REPORT_NAME: &str = "stage_report.json";
/// Fields before the key / value pairs of an `eff` line: tag, id, position, rotation, scale, name.
const EFF_FIXED_FIELDS: usize = 12;

pub struct StageOptions {
    /// The MB / MBON stage FHM (raw FHM or one-file PS4 archive).
    pub source: PathBuf,
    pub profile: Profile,
    /// The MB common pack.
    pub common: PathBuf,
    pub effect_names: Option<PathBuf>,
    /// Staging folder to create (the `port` output plus the repeating variants).
    pub staging: PathBuf,
    /// The OB stage editing folder (`<stage>/0/0/info/placement.csv`, `<stage>/0/1`).
    pub stage_dir: PathBuf,
    /// Replace effects installed earlier (the effect folder and the EFFECT rows).
    pub replace: bool,
    /// The shared prefix the common pack was published under (MBON: `mbon`, the OB common pack
    /// registry of `mbon_common_effects.py`); `None` for MB, whose common files are the MB shared
    /// pack and the OB common swaps.
    pub shared_prefix: Option<String>,
}

/// One `eff` line, numbers kept as written.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectPlacement {
    pub effect: String,
    pub position: [String; 3],
    pub rotation: [String; 3],
    pub scale: [String; 3],
    pub name: String,
    pub delay: u32,
    pub interval: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedRow {
    pub name: String,
    pub effect_id: String,
    pub time_offset: u32,
    pub interval: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageReport {
    pub source: String,
    pub stage_dir: String,
    pub owner: String,
    pub effects_installed: usize,
    pub textures_installed: usize,
    pub models_installed: usize,
    pub variants: Vec<String>,
    pub rows: Vec<PlacedRow>,
}

/// Parse the `eff` lines of an MB placement text.
pub fn parse_effect_placements(text: &str) -> Result<Vec<EffectPlacement>, String> {
    let mut placements = Vec::new();
    for (number, line) in text.split('\n').enumerate() {
        let line = line.trim_end_matches('\r');
        if !line.starts_with("eff,") {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() < EFF_FIXED_FIELDS {
            return Err(format!("placement line {}: {} fields, an eff line has at least {EFF_FIXED_FIELDS}", number + 1, fields.len()));
        }
        let number_at = |index: usize| -> Result<String, String> {
            let text = fields[index].trim();
            text.parse::<f32>().map_err(|_| format!("placement line {}: field {index} '{text}' is not a number", number + 1))?;
            Ok(text.to_string())
        };
        let triple = |start: usize| -> Result<[String; 3], String> { Ok([number_at(start)?, number_at(start + 1)?, number_at(start + 2)?]) };
        let effect = fields[1].trim();
        if effect.is_empty() {
            return Err(format!("placement line {}: no effect id", number + 1));
        }
        let mut delay = 0;
        let mut interval = 0;
        let mut rest = fields[EFF_FIXED_FIELDS..].iter();
        while let Some(key) = rest.next() {
            let target = match key.trim() {
                "dly" => &mut delay,
                "int" => &mut interval,
                _ => continue,
            };
            let value = rest.next().ok_or_else(|| format!("placement line {}: '{key}' has no value", number + 1))?;
            *target = value.trim().parse::<u32>().map_err(|_| format!("placement line {}: {key} '{value}' is not a frame count", number + 1))?;
        }
        placements.push(EffectPlacement {
            effect: effect.to_string(),
            position: triple(2)?,
            rotation: triple(5)?,
            scale: triple(8)?,
            name: fields[11].trim().to_string(),
            delay,
            interval,
        });
    }
    Ok(placements)
}

/// The placement text of a stage FHM: the one root entry that starts with an `obj` or `eff` line.
fn placement_text(source: &Path) -> Result<String, String> {
    let bytes = read_fhm(source)?;
    let document = FhmDocument::parse(&bytes).map_err(|error| format!("{}: {error}", source.display()))?;
    let texts: Vec<&[u8]> = document
        .root
        .entries
        .iter()
        .filter_map(|entry| match &entry.content {
            FhmContent::Blob { blob } => Some(document.blobs[*blob].as_slice()),
            FhmContent::Nested { .. } => None,
        })
        .filter(|blob| blob.starts_with(b"obj,") || blob.starts_with(b"eff,"))
        .collect();
    match texts.as_slice() {
        [text] => String::from_utf8(text.to_vec()).map_err(|_| format!("{}: the placement text is not ASCII", source.display())),
        [] => Err(format!("{}: no placement text at the FHM root", source.display())),
        many => Err(format!("{}: {} placement texts at the FHM root", source.display(), many.len())),
    }
}

fn variant_stem(effect: &str, interval: u32) -> String {
    format!("{}_r{interval}", effect.to_ascii_lowercase())
}

fn effect_row(placement: &EffectPlacement, effect_id: &str) -> String {
    let [x, y, z] = &placement.position;
    let [rx, ry, rz] = &placement.rotation;
    let [sx, sy, sz] = &placement.scale;
    format!(
        "{EFFECT_ROW_PREFIX}VDK_INITIAL_SPAWN,TRUE,VDK_POSITION_X,{x},VDK_POSITION_Y,{y},VDK_POSITION_Z,{z},\
         VDK_ROTATION_X,{rx},VDK_ROTATION_Y,{ry},VDK_ROTATION_Z,{rz},VDK_PLACEMENT_NAME,,VDK_PROGRAMID,0,\
         VDK_EFFECT_ID,{effect_id},VDK_EFFECT_TIME_OFFSET,{},VDK_SCALE_X,{sx},VDK_SCALE_Y,{sy},VDK_SCALE_Z,{sz},\
         VDK_SE_ID,__NULL__,VDK_SE_TIME_OFFSET,0",
        placement.delay
    )
}

fn io_error(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

/// Copy a staged file or model folder into the effect folder.
fn copy_into(source: &Path, target_dir: &Path) -> Result<(), String> {
    let name = source.file_name().ok_or_else(|| format!("{}: no file name", source.display()))?;
    let target = target_dir.join(name);
    if source.is_dir() {
        std::fs::create_dir(&target).map_err(io_error(&target))?;
        for entry in std::fs::read_dir(source).map_err(io_error(source))? {
            let entry = entry.map_err(io_error(source))?;
            copy_into(&entry.path(), &target)?;
        }
        Ok(())
    } else {
        std::fs::copy(source, &target).map(|_| ()).map_err(io_error(&target))
    }
}

/// Empty the effect folder, or require it to be empty.
fn prepare_effect_folder(folder: &Path, replace: bool) -> Result<(), String> {
    if !folder.exists() {
        return std::fs::create_dir_all(folder).map_err(io_error(folder));
    }
    let entries: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(io_error(folder))?
        .map(|entry| entry.map(|entry| entry.path()).map_err(io_error(folder)))
        .collect::<Result<_, _>>()?;
    if entries.is_empty() {
        return Ok(());
    }
    if !replace {
        return Err(format!("{} already holds effects; pass --replace to replace them", folder.display()));
    }
    for entry in entries {
        let removed = if entry.is_dir() { std::fs::remove_dir_all(&entry) } else { std::fs::remove_file(&entry) };
        removed.map_err(io_error(&entry))?;
    }
    Ok(())
}

/// The placement rows without EFFECT rows, or an error when there are some and `replace` is off.
fn placement_rows_without_effects(path: &Path, replace: bool) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(io_error(path))?;
    let rows: Vec<String> = text.split("\r\n").filter(|row| !row.is_empty()).map(str::to_string).collect();
    if let Some(row) = rows.iter().find(|row| row.contains('\n')) {
        return Err(format!("{}: row '{row}' is not CRLF-terminated", path.display()));
    }
    let effect_rows = rows.iter().filter(|row| row.starts_with(EFFECT_ROW_PREFIX)).count();
    if effect_rows > 0 && !replace {
        return Err(format!("{} already has {effect_rows} EFFECT rows; pass --replace to replace them", path.display()));
    }
    Ok(rows.into_iter().filter(|row| !row.starts_with(EFFECT_ROW_PREFIX)).collect())
}

/// Convert the stage's effects, install them into the stage editing folder and place them.
pub fn install_stage(options: &StageOptions) -> Result<StageReport, String> {
    let placement_path = options.stage_dir.join("0").join("0").join("info").join(PLACEMENT_FILE);
    let effect_dir = options.stage_dir.join("0").join("1");
    // Check the destination before anything is written.
    let kept_rows = placement_rows_without_effects(&placement_path, options.replace)?;

    let placements = parse_effect_placements(&placement_text(&options.source)?)?;
    let pack = read_pack(&options.source)?;
    let common = read_pack(&options.common)?;
    let pack_effects: BTreeMap<u32, &Vec<u8>> = pack.effects.iter().map(|(hash, bytes)| (*hash, bytes)).collect();
    let common_effects: BTreeMap<u32, &Vec<u8>> = common.effects.iter().map(|(hash, bytes)| (*hash, bytes)).collect();
    let names = match &options.effect_names {
        Some(path) => load_names(path)?,
        None => BTreeMap::new(),
    };
    let mut extra_names = BTreeMap::new();
    // Effect id of each placed effect: its own stem, or the stem the shared pack publishes it under.
    let mut placed_ids: BTreeMap<u32, String> = BTreeMap::new();
    let resolver = Resolver::new(Role::Unit, &pack, &common, options.shared_prefix.as_deref())?;
    for placement in &placements {
        let upper = placement.effect.to_ascii_uppercase();
        let hash = crc(&upper);
        if pack_effects.contains_key(&hash) {
            extra_names.insert(hash, upper.clone());
            placed_ids.insert(hash, upper);
        } else if common_effects.contains_key(&hash) {
            // The shared pack was converted with the dictionary; its stem must be this name.
            if !names.get(&hash).is_some_and(|name| name.eq_ignore_ascii_case(&placement.effect)) {
                return Err(format!(
                    "placement {} names the common effect {}, which --effect-names does not name; the shared pack holds it as eff_mb_{hash:08x}",
                    placement.name, placement.effect
                ));
            }
            placed_ids.insert(hash, resolver.shared_stem(&upper.to_ascii_lowercase())?.to_ascii_uppercase());
        } else {
            return Err(format!("placement {} names {}, which neither the stage pack nor the common pack holds", placement.name, placement.effect));
        }
    }

    let mut manifest = port(&PortOptions {
        source: options.source.clone(),
        profile: options.profile,
        role: Role::Unit,
        common: Some(options.common.clone()),
        effect_names: options.effect_names.clone(),
        extra_names,
        shared_prefix: options.shared_prefix.clone(),
        output: options.staging.clone(),
    })?;
    let staged_textures: BTreeSet<&str> =
        manifest.textures.iter().filter(|entry| entry.file.is_some()).map(|entry| entry.stem.as_str()).collect();
    let staged_models: BTreeSet<&str> = manifest.models.iter().filter(|entry| entry.file.is_some()).map(|entry| entry.stem.as_str()).collect();

    let mut variants = Vec::new();
    let pairs: BTreeSet<(String, u32)> =
        placements.iter().filter(|placement| placement.interval > 0).map(|placement| (placement.effect.to_ascii_uppercase(), placement.interval)).collect();
    for (effect, interval) in &pairs {
        let hash = crc(effect);
        let bytes = pack_effects.get(&hash).or_else(|| common_effects.get(&hash)).expect("placements were checked");
        let stem = variant_stem(effect, *interval);
        let definition = aleo::parse(bytes, options.profile).map_err(|error| format!("{stem}: {error}"))?;
        let converted = convert::convert_repeating(&definition, &stem, &resolver, *interval)?;
        for binding in converted.textures.values() {
            if binding.origin == Origin::Own && !staged_textures.contains(binding.stem.as_str()) {
                return Err(format!("{stem}: texture {} is not staged", binding.stem));
            }
        }
        for (_, origin, model) in converted.models.values() {
            if *origin == Origin::Own && !staged_models.contains(model.as_str()) {
                return Err(format!("{stem}: model {model} is not staged"));
            }
        }
        let file = format!("{EFXBN_DIR}/{stem}.efxbn");
        let path = options.staging.join(&file);
        std::fs::write(&path, &converted.bytes).map_err(io_error(&path))?;
        variants.push(stem.clone());
        manifest.effects.push(EffectEntry {
            source_hash: hex(hash),
            source_name: Some(effect.clone()),
            stem: stem.clone(),
            hash: hex(crc(&stem)),
            file,
            blocks: converted.blocks,
            notes: converted.notes,
        });
    }
    write_json(&options.staging.join(MANIFEST_NAME), &manifest)?;

    prepare_effect_folder(&effect_dir, options.replace)?;
    let (textures_installed, models_installed) = install_staged(&options.staging, &manifest, &effect_dir)?;

    let mut rows = kept_rows;
    let mut placed = Vec::with_capacity(placements.len());
    for placement in &placements {
        let effect_id = if placement.interval > 0 {
            variant_stem(&placement.effect, placement.interval).to_ascii_uppercase()
        } else {
            placed_ids[&crc(&placement.effect.to_ascii_uppercase())].clone()
        };
        rows.push(effect_row(placement, &effect_id));
        placed.push(PlacedRow { name: placement.name.clone(), effect_id, time_offset: placement.delay, interval: placement.interval });
    }
    let text: String = rows.iter().map(|row| format!("{row}\r\n")).collect();
    std::fs::write(&placement_path, text).map_err(io_error(&placement_path))?;

    let report = StageReport {
        source: options.source.display().to_string(),
        stage_dir: options.stage_dir.display().to_string(),
        owner: manifest.owner.clone(),
        effects_installed: manifest.effects.len(),
        textures_installed,
        models_installed,
        variants,
        rows: placed,
    };
    write_json(&options.staging.join(REPORT_NAME), &report)?;
    Ok(report)
}

/// Copy the staged textures, models and EFXBN into the effect folder.
fn install_staged(staging: &Path, manifest: &Manifest, effect_dir: &Path) -> Result<(usize, usize), String> {
    let mut textures = 0;
    let mut models = 0;
    for entry in &manifest.textures {
        if let Some(file) = &entry.file {
            copy_into(&staging.join(file), effect_dir)?;
            textures += 1;
        }
    }
    for entry in &manifest.models {
        if let Some(file) = &entry.file {
            copy_into(&staging.join(file), effect_dir)?;
            models += 1;
        }
    }
    for entry in &manifest.effects {
        copy_into(&staging.join(&entry.file), effect_dir)?;
    }
    Ok((textures, models))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(io_error(path))
}
