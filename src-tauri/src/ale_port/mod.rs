//! MB / MBON ALE effect packs → Over Boost effect-pack content.
//!
//! Design: `docs/olea-effect-research/converter-design.md`. Field rules:
//! `docs/olea-effect-research/aleo-to-efxbn.md` §5 and `report.md` §6. Resource policy:
//! `docs/olea-effect-research/common-resources.md`.
//!
//! `port` converts one pack into a staging folder (`efxbn/`, `texture/`, `model/<stem>/`,
//! `ale_port_manifest.json`); `import` appends a staging folder to an extracted OB effect pack in
//! the registration order textures → models → EFXBN, with the rows in the reference packer's
//! order; `check` gates a structure JSON before packing and a packed `.fhm2d` before delivery.
//! The in-game test is kjjkjjzyayufqza's step.

pub mod aleo;
pub mod author;
pub mod cli;
pub mod convert;
pub mod curve;
pub mod efx;
pub mod resources;
pub mod respawn;
pub mod stage;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::effect_folder::{import_effect_file, import_effect_model_folder};
use crate::format::fhm2d_pack_order::{check_packed_layout, check_structure_for_packer, PackedTypeLayout};
use aleo::Profile;
use resources::{crc, read_pack, Origin, Resolver, Role};

pub const MANIFEST_NAME: &str = "ale_port_manifest.json";
const EFXBN_DIR: &str = "efxbn";
const TEXTURE_DIR: &str = "texture";
const MODEL_DIR: &str = "model";
/// `EIDX` owner name of the MB / MBON common effect pack.
const COMMON_OWNER: &str = "common";

pub struct PortOptions {
    pub source: PathBuf,
    pub profile: Profile,
    pub role: Role,
    /// The MB common pack (required for `Role::Unit`).
    pub common: Option<PathBuf>,
    /// Effect-name dictionary: `{"<CRC hex>": {"name": "EFF_..."}}`.
    pub effect_names: Option<PathBuf>,
    /// Names known from the data itself (stage placement lines), by `EIDX` hash.
    pub extra_names: BTreeMap<u32, String>,
    /// Publish the common pack's effects, textures and models as `eff_<prefix>_<rest>` and swap
    /// no common texture for an OB one (`resources` module doc); the same prefix on the shared
    /// pack and on every unit pack that references it.
    pub shared_prefix: Option<String>,
    /// Staging folder; must not exist yet.
    pub output: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectEntry {
    /// CRC-32 of the upper-case MB effect name (the `EIDX` key).
    pub source_hash: String,
    pub source_name: Option<String>,
    pub stem: String,
    pub hash: String,
    pub file: String,
    pub blocks: usize,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEntry {
    pub stem: String,
    /// Stem of the file in the source pack (differs from `stem` for swaps and shared prefixes).
    pub source: String,
    pub hash: String,
    /// `own`: written here; `obCommon`: an OB common file; `shared`: the shared pack.
    pub origin: String,
    /// Staged path relative to the staging folder, for written resources.
    pub file: Option<String>,
    pub model: Option<resources::ModelReport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub tool: String,
    pub source: String,
    pub profile: String,
    pub role: String,
    pub owner: String,
    /// `EIDX` records the game skips, multi-texture NUTs (`resources::Pack::notes`).
    pub pack_notes: Vec<String>,
    pub effects: Vec<EffectEntry>,
    pub textures: Vec<ResourceEntry>,
    pub models: Vec<ResourceEntry>,
    /// Pack resources no converted effect references.
    pub unreferenced: Vec<String>,
}

fn hex(value: u32) -> String {
    format!("0x{value:08X}")
}

fn origin_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Own => "own",
        Origin::ObCommon => "obCommon",
        Origin::Shared => "shared",
    }
}

#[derive(Deserialize)]
struct NameEntry {
    name: String,
}

/// Effect names by `EIDX` hash; every name must hash (upper case) to its key.
fn load_names(path: &Path) -> Result<BTreeMap<u32, String>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let raw: BTreeMap<String, NameEntry> = serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    raw.into_iter()
        .map(|(key, entry)| {
            let hash = u32::from_str_radix(key.trim_start_matches("0x"), 16).map_err(|_| format!("{}: key {key} is not hex", path.display()))?;
            if crc(&entry.name.to_ascii_uppercase()) != hash {
                return Err(format!("{}: {} does not hash to {key}", path.display(), entry.name));
            }
            Ok((hash, entry.name))
        })
        .collect()
}

fn create_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// Convert one pack into a staging folder; returns the manifest that was written.
pub fn port(options: &PortOptions) -> Result<Manifest, String> {
    if options.output.exists() {
        return Err(format!("output {} already exists", options.output.display()));
    }
    let pack = read_pack(&options.source)?;
    let common = match (options.role, &options.common) {
        (Role::Unit, Some(path)) => read_pack(path)?,
        (Role::Unit, None) => return Err("a unit / stage pack needs --common (the MB common pack)".into()),
        (Role::Shared, None) => pack.clone(),
        (Role::Shared, Some(_)) => return Err("--common is only for unit / stage packs".into()),
    };
    if common.owner != COMMON_OWNER {
        return Err(format!("the common pack's EIDX owner is '{}', expected '{COMMON_OWNER}'", common.owner));
    }
    let mut names = match &options.effect_names {
        Some(path) => load_names(path)?,
        None => BTreeMap::new(),
    };
    for (hash, name) in &options.extra_names {
        if crc(&name.to_ascii_uppercase()) != *hash {
            return Err(format!("{name} does not hash to {}", hex(*hash)));
        }
        if let Some(known) = names.insert(*hash, name.to_ascii_uppercase()) {
            if !known.eq_ignore_ascii_case(name) {
                return Err(format!("{} is named {known} and {name}", hex(*hash)));
            }
        }
    }
    let resolver = Resolver::new(options.role, &pack, &common, options.shared_prefix.as_deref())?;
    let [efxbn_dir, texture_dir, model_dir] = [EFXBN_DIR, TEXTURE_DIR, MODEL_DIR].map(|sub| options.output.join(sub));
    for dir in [&efxbn_dir, &texture_dir, &model_dir] {
        create_dir(dir)?;
    }

    let mut effects = Vec::new();
    let mut stems = BTreeSet::new();
    // Published stem -> (id, origin, stem of the source file in the pack).
    let mut textures: BTreeMap<String, (u32, Origin, String)> = BTreeMap::new();
    let mut models: BTreeMap<String, (u32, Origin, String)> = BTreeMap::new();
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    for (source_hash, bytes) in &pack.effects {
        let source_name = names.get(source_hash).cloned();
        let base = source_name.as_deref().map_or_else(|| format!("eff_mb_{source_hash:08x}"), str::to_ascii_lowercase);
        let stem = if options.role == Role::Shared { resolver.shared_stem(&base)? } else { base };
        if !stems.insert(stem.clone()) {
            return Err(format!("two effects convert to the stem {stem}"));
        }
        let definition = aleo::parse(bytes, options.profile).map_err(|error| format!("{stem}: {error}"))?;
        let converted = convert::convert(&definition, &stem, &resolver).map_err(|error| format!("{stem}: {error}"))?;
        let file = format!("{EFXBN_DIR}/{stem}.efxbn");
        let path = options.output.join(&file);
        std::fs::write(&path, &converted.bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        for (source, binding) in &converted.textures {
            let source_stem = resources::stem(source, "nut")?;
            textures.insert(binding.stem.clone(), (binding.hash, binding.origin, source_stem.clone()));
            referenced.insert(source_stem);
        }
        for (source, (hash, origin, model_stem)) in &converted.models {
            let source_stem = resources::stem(source, "nud")?;
            models.insert(model_stem.clone(), (*hash, *origin, source_stem.clone()));
            referenced.insert(source_stem);
        }
        effects.push(EffectEntry {
            source_hash: hex(*source_hash),
            source_name,
            stem: stem.clone(),
            hash: hex(crc(&stem)),
            file,
            blocks: converted.blocks,
            notes: converted.notes,
        });
    }

    // The shared pack carries every MB common file that is not swapped for an OB texture,
    // referenced by a common effect or not: unit and stage effects reference them by hash.
    let written_origin = if options.role == Role::Shared { Origin::Shared } else { Origin::Own };
    if options.role == Role::Shared {
        for source in pack.textures.keys().filter(|stem| !resolver.is_swapped(stem)) {
            let stem = resolver.shared_stem(source)?;
            textures.entry(stem.clone()).or_insert((crc(&stem), Origin::Shared, source.clone()));
        }
        for source in pack.models.keys() {
            let stem = resolver.shared_stem(source)?;
            models.entry(stem.clone()).or_insert((crc(&stem), Origin::Shared, source.clone()));
        }
    }
    let mut texture_entries = Vec::new();
    for (stem, (hash, origin, source)) in &textures {
        let file = if *origin == written_origin {
            let bytes = pack.textures.get(source).ok_or_else(|| format!("texture {source} is not in the pack"))?;
            resources::write_texture(&texture_dir, stem, bytes)?;
            Some(format!("{TEXTURE_DIR}/{stem}.nutexb"))
        } else {
            None
        };
        texture_entries.push(ResourceEntry {
            stem: stem.clone(),
            source: source.clone(),
            hash: hex(*hash),
            origin: origin_name(*origin).into(),
            file,
            model: None,
        });
    }
    let mut model_entries = Vec::new();
    for (stem, (hash, origin, source)) in &models {
        let (file, report) = if *origin == written_origin {
            let bytes = pack.models.get(source).ok_or_else(|| format!("model {source} is not in the pack"))?;
            let report = resources::write_model(&model_dir, stem, bytes)?;
            (Some(format!("{MODEL_DIR}/{stem}")), Some(report))
        } else {
            (None, None)
        };
        model_entries.push(ResourceEntry {
            stem: stem.clone(),
            source: source.clone(),
            hash: hex(*hash),
            origin: origin_name(*origin).into(),
            file,
            model: report,
        });
    }
    let unreferenced = pack.textures.keys().chain(pack.models.keys()).filter(|stem| !referenced.contains(*stem)).cloned().collect();
    let manifest = Manifest {
        tool: "ale_port".into(),
        source: options.source.display().to_string(),
        profile: format!("{:?}", options.profile).to_ascii_lowercase(),
        role: format!("{:?}", options.role).to_ascii_lowercase(),
        owner: pack.owner,
        pack_notes: pack.notes,
        effects,
        textures: texture_entries,
        models: model_entries,
        unreferenced,
    };
    let manifest_path = options.output.join(MANIFEST_NAME);
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    std::fs::write(&manifest_path, text).map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    Ok(manifest)
}

fn read_structure(structure: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(structure).map_err(|error| format!("{}: {error}", structure.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", structure.display()))
}

/// Item hashes (`unk3`) already present in a structure JSON.
fn existing_hashes(structure: &Path) -> Result<BTreeSet<u32>, String> {
    let value = read_structure(structure)?;
    let entries = value
        .get("SubFileStructure")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("{}: no SubFileStructure", structure.display()))?;
    Ok(entries
        .iter()
        .filter(|entry| entry.get("type").and_then(serde_json::Value::as_str) == Some("Item"))
        .filter_map(|entry| entry.get("unk3").and_then(serde_json::Value::as_i64))
        .map(|value| value as i32 as u32)
        .collect())
}

/// Append a staging folder to an extracted OB effect pack: textures, then models, then EFXBN.
pub fn import(staging: &Path, effect_root: &Path, structure: &Path) -> Result<usize, String> {
    let manifest_path = staging.join(MANIFEST_NAME);
    let text = std::fs::read_to_string(&manifest_path).map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let manifest: Manifest = serde_json::from_str(&text).map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let existing = existing_hashes(structure)?;
    let parse_hash = |value: &str| u32::from_str_radix(value.trim_start_matches("0x"), 16).map_err(|_| format!("bad hash {value}"));
    let staged_textures: Vec<&ResourceEntry> = manifest.textures.iter().filter(|entry| entry.file.is_some()).collect();
    let staged_models: Vec<&ResourceEntry> = manifest.models.iter().filter(|entry| entry.file.is_some()).collect();
    for (stem, hash) in staged_textures
        .iter()
        .chain(staged_models.iter())
        .map(|entry| (&entry.stem, &entry.hash))
        .chain(manifest.effects.iter().map(|entry| (&entry.stem, &entry.hash)))
    {
        if existing.contains(&parse_hash(hash)?) {
            return Err(format!("{stem} ({hash}) is already in {}", structure.display()));
        }
    }
    let root = effect_root.to_string_lossy().to_string();
    let structure_text = structure.to_string_lossy().to_string();
    let mut added = 0;
    for entry in &staged_textures {
        let path = staging.join(entry.file.as_deref().expect("staged"));
        import_effect_file(&root, Some(&structure_text), Some(&path.to_string_lossy()), "nutexb", parse_hash(&entry.hash)? as i32, None)?;
        added += 1;
    }
    for entry in &staged_models {
        let path = staging.join(entry.file.as_deref().expect("staged"));
        import_effect_model_folder(&root, Some(&structure_text), Some(&path.to_string_lossy()), parse_hash(&entry.hash)? as i32, Some(&entry.stem))?;
        added += 1;
    }
    for entry in &manifest.effects {
        let path = staging.join(&entry.file);
        import_effect_file(&root, Some(&structure_text), Some(&path.to_string_lossy()), "efxbn", parse_hash(&entry.hash)? as i32, None)?;
        added += 1;
    }
    check_structure_for_packer(&read_structure(structure)?).map_err(|error| format!("{}: {error}", structure.display()))?;
    Ok(added)
}

/// Check a structure JSON before packing, or a packed `.fhm2d` before delivery
/// (`fhm2d_pack_order`). Returns the per-type layout of a pack, nothing for a structure.
pub fn check(path: &Path) -> Result<Option<Vec<PackedTypeLayout>>, String> {
    let extension = path.extension().map(|ext| ext.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        Some("json") => {
            check_structure_for_packer(&read_structure(path)?).map_err(|error| format!("{}: {error}", path.display()))?;
            Ok(None)
        }
        Some("fhm2d") => {
            let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
            check_packed_layout(&bytes).map(Some).map_err(|error| format!("{}: {error}", path.display()))
        }
        _ => Err(format!("{}: expected a structure .json or a packed .fhm2d", path.display())),
    }
}
