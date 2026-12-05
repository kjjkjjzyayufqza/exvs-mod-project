//! `ale_port` command line (agent / batch use).

use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};
use serde::Serialize;

use super::aleo::{self, Profile, ELEMENT_WORDS};
use crate::format::effect_binary::parse_efxbn_bytes;
use super::resources::{read_pack, Role};
use super::stage::{install_stage, StageOptions};
use super::{check, import, port, PortOptions};

#[derive(Parser)]
#[command(
    name = "ale_port",
    about = "EXVS Mod Project (kjjkjjzyayufqza): convert MB / MBON ALE effect packs into Over Boost effect-pack content.",
    before_help = crate::cli_attribution::BANNER,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read every definition of one or more packs (raw FHM or MBON archive) and summarize them.
    Inspect {
        sources: Vec<PathBuf>,
        /// mb or mbon.
        #[arg(long)]
        profile: String,
    },
    /// Print the elements of one effect of a pack with their texture records.
    Elements {
        source: PathBuf,
        /// mb or mbon.
        #[arg(long)]
        profile: String,
        /// Effect hash in hex, or `all` for every effect of the pack keyed by hash.
        #[arg(long)]
        effect: String,
    },
    /// Convert one pack into a staging folder (efxbn/, texture/, model/, manifest).
    Port {
        source: PathBuf,
        /// mb or mbon.
        #[arg(long)]
        profile: String,
        /// unit (unit or stage pack) or shared (the MB common pack itself).
        #[arg(long)]
        role: String,
        /// The MB common pack (unit role).
        #[arg(long)]
        common: Option<PathBuf>,
        /// Effect-name dictionary `{"<CRC hex>": {"name": "EFF_..."}}`.
        #[arg(long)]
        effect_names: Option<PathBuf>,
        /// Publish the common files as `eff_<prefix>_<rest>` and swap none of them for OB
        /// textures (MBON ports: `mbon`); give the same prefix to the shared and the unit ports.
        #[arg(long)]
        shared_prefix: Option<String>,
        /// Staging folder to create.
        #[arg(long)]
        output: PathBuf,
    },
    /// Port a stage's effects into an OB stage editing folder: its `0/1` effect folder and the
    /// EFFECT rows of `0/0/info/placement.csv` (one per `eff` line of the stage).
    Stage {
        /// The MB / MBON stage FHM.
        source: PathBuf,
        /// mb or mbon.
        #[arg(long)]
        profile: String,
        /// The MB common pack.
        #[arg(long)]
        common: PathBuf,
        /// Effect-name dictionary `{"<CRC hex>": {"name": "EFF_..."}}`.
        #[arg(long)]
        effect_names: Option<PathBuf>,
        /// Staging folder to create.
        #[arg(long)]
        staging: PathBuf,
        /// The OB stage editing folder.
        #[arg(long)]
        stage_dir: PathBuf,
        /// Replace effects installed earlier.
        #[arg(long)]
        replace: bool,
        /// The prefix the common pack is published under in the OB common pack (MBON: `mbon`).
        #[arg(long)]
        shared_prefix: Option<String>,
    },
    /// Append a staging folder to an extracted OB effect pack (textures, models, then EFXBN).
    Import {
        staging: PathBuf,
        /// Extracted effect pack folder.
        #[arg(long)]
        effect_root: PathBuf,
        /// Its structure JSON.
        #[arg(long)]
        structure: PathBuf,
    },
    /// Check structure JSONs before packing (row order, model load order) and packed .fhm2d
    /// files before delivery (every file inside its type's buffer).
    Check {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Author an effect set from a JSON spec (`author.rs` module doc) into a new staging folder
    /// that `import` appends to an effect pack; every EFXBN is read back against the spec.
    Author {
        spec: PathBuf,
        /// Staging folder to create.
        output: PathBuf,
    },
    /// Print EFXBN files as JSON: every block's fields with its 18 key arrays resolved to
    /// `[percent, value]` pairs, and the texture parameters (comparison with shipped OB files).
    EfxJson {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Carry the corrected sphere / ring / box spawn fields of a fresh conversion into calibrated
    /// EFXBN files: every `<deployed>/*.efxbn` with a same-named file in `<fresh>` is merged into
    /// `<output>` (only blocks still holding the pre-2026-11-04 converter layout change).
    SpawnMerge {
        deployed: PathBuf,
        fresh: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackSummary {
    source: String,
    owner: String,
    effects: usize,
    elements: usize,
    kinds: BTreeMap<u32, usize>,
    textures: usize,
    models: usize,
    notes: Vec<String>,
}

fn parse_role(text: &str) -> Result<Role, String> {
    match text {
        "unit" => Ok(Role::Unit),
        "shared" => Ok(Role::Shared),
        other => Err(format!("unknown role '{other}' (expected unit or shared)")),
    }
}

fn to_json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}

fn texture_json(record: &aleo::TextureRecord) -> serde_json::Value {
    serde_json::json!({
        "name": record.name,
        "addressing": record.addressing,
        "flip": [record.flip_u, record.flip_v],
        "cornerU": record.corner_u,
        "cornerV": record.corner_v,
        "size": [record.width, record.height],
        "uvMode": record.uv_mode,
        "scroll": [record.scroll_speed, record.scroll_wrap as f32, record.scroll_angle as f32],
        "cells": record.cells.iter().map(|cell| [cell.hold as f32, cell.u, cell.v]).collect::<Vec<_>>(),
        "scrollKeys": record.scroll_keys.iter().map(|key| [key.frame as f32, key.value[0], key.value[1]]).collect::<Vec<_>>(),
        "offsetKeys": record.offset_keys.iter().map(|key| [key.frame as f32, key.value[0], key.value[1]]).collect::<Vec<_>>(),
    })
}

fn effect_elements(source: &std::path::Path, profile: Profile, effect: &str) -> Result<serde_json::Value, String> {
    let pack = read_pack(source)?;
    if effect == "all" {
        let mut effects = serde_json::Map::new();
        for (hash, bytes) in &pack.effects {
            let definition = aleo::parse(bytes, profile).map_err(|error| format!("{} effect 0x{hash:08X}: {error}", source.display()))?;
            effects.insert(format!("0x{hash:08X}"), definition_elements(&definition));
        }
        return Ok(serde_json::Value::Object(effects));
    }
    let hash = u32::from_str_radix(effect.trim_start_matches("0x"), 16).map_err(|error| format!("effect {effect}: {error}"))?;
    let bytes = pack.effects.iter().find(|(key, _)| *key == hash).map(|(_, bytes)| bytes);
    let bytes = bytes.ok_or_else(|| format!("{} has no effect 0x{hash:08X}", source.display()))?;
    Ok(definition_elements(&aleo::parse(bytes, profile)?))
}

fn definition_elements(definition: &aleo::Definition) -> serde_json::Value {
    let elements = definition.elements.iter().map(|element| {
        serde_json::json!({
            "index": element.index,
            "kind": element.kind(),
            "model": element.model_name,
            "blend": element.word(75),
            "renderFlags": element.render_flags(),
            "w18": element.word(18),
            "alphaTestRef": element.word(77),
            "flags": element.flags(),
            "endMode": element.end_mode(),
            "rotation": [element.float(43), element.float(44), element.float(45)],
            "rotationSpeed": [element.float(49), element.float(50), element.float(51)],
            "orbitSpeed": [element.float(55), element.float(56), element.float(57)],
            "emitterRotation": element.emitter_rotation.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "stripHistory": element.word(4),
            "stripCrossSection": element.word(5),
            "stripSplit": element.word(6),
            "velocity": element.velocity.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "life": element.word(2),
            "size": element.float(24),
            "sizeKeys": element.size_curves.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "colors": element.colors.iter().map(|key| [key.frame, key.value[0], key.value[1], key.value[2]]).collect::<Vec<_>>(),
            "alphas": element.alphas.iter().map(|key| [key.frame, key.value]).collect::<Vec<_>>(),
            "w82": element.word(82),
            "w83": element.word(83),
            "spawnCount": element.spawn_count.iter().map(|key| [key.frame as f32, key.value as f32]).collect::<Vec<_>>(),
            "spread": element.spread.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "direction": element.direction.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "shape": format!("{:?}", element.shape),
            "forces": element.forces.iter().map(|force| format!("{force:?}")).collect::<Vec<_>>(),
            "emitterOffset": element.emitter_offset.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "emitterScale": element.emitter_scale.iter().map(|keys| keys.iter().map(|key| [key.frame as f32, key.value]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "words": (0..ELEMENT_WORDS).map(|word| format!("{:08X}", element.word(word))).collect::<Vec<_>>(),
            "textures": element.textures.iter().map(texture_json).collect::<Vec<_>>(),
            "distortion": element.distortion_textures.iter().map(texture_json).collect::<Vec<_>>(),
        })
    });
    serde_json::Value::Array(elements.collect())
}

pub fn run(args: impl Iterator<Item = String>) -> Result<String, String> {
    let cli = match Cli::try_parse_from(std::iter::once("ale_port".to_string()).chain(args)) {
        Ok(cli) => cli,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand | ErrorKind::DisplayVersion
            ) =>
        {
            return Ok(crate::cli_attribution::with_banner(&error.to_string()));
        }
        Err(error) => return Err(error.to_string()),
    };
    match cli.command {
        Command::Inspect { sources, profile } => {
            let profile = Profile::parse(&profile)?;
            let mut summaries = Vec::with_capacity(sources.len());
            for source in sources {
                let pack = read_pack(&source)?;
                let mut kinds = BTreeMap::new();
                let mut elements = 0;
                for (hash, bytes) in &pack.effects {
                    let definition = aleo::parse(bytes, profile).map_err(|error| format!("{} effect 0x{hash:08X}: {error}", source.display()))?;
                    elements += definition.elements.len();
                    for element in &definition.elements {
                        *kinds.entry(element.kind()).or_insert(0) += 1;
                    }
                }
                summaries.push(PackSummary {
                    source: source.display().to_string(),
                    owner: pack.owner,
                    effects: pack.effects.len(),
                    elements,
                    kinds,
                    textures: pack.textures.len(),
                    models: pack.models.len(),
                    notes: pack.notes,
                });
            }
            to_json(&summaries)
        }
        Command::Elements { source, profile, effect } => to_json(&effect_elements(&source, Profile::parse(&profile)?, &effect)?),
        Command::Port { source, profile, role, common, effect_names, shared_prefix, output } => {
            let manifest = port(&PortOptions {
                source,
                profile: Profile::parse(&profile)?,
                role: parse_role(&role)?,
                common,
                effect_names,
                extra_names: BTreeMap::new(),
                shared_prefix,
                output,
            })?;
            to_json(&serde_json::json!({
                "owner": manifest.owner,
                "effects": manifest.effects.len(),
                "blocks": manifest.effects.iter().map(|effect| effect.blocks).sum::<usize>(),
                "notes": manifest.effects.iter().map(|effect| effect.notes.len()).sum::<usize>(),
                "texturesWritten": manifest.textures.iter().filter(|entry| entry.file.is_some()).count(),
                "texturesReferenced": manifest.textures.len(),
                "modelsWritten": manifest.models.iter().filter(|entry| entry.file.is_some()).count(),
                "modelsReferenced": manifest.models.len(),
                "unreferenced": manifest.unreferenced,
            }))
        }
        Command::Stage { source, profile, common, effect_names, staging, stage_dir, replace, shared_prefix } => to_json(&install_stage(&StageOptions {
            source,
            profile: Profile::parse(&profile)?,
            common,
            effect_names,
            staging,
            stage_dir,
            replace,
            shared_prefix,
        })?),
        Command::Import { staging, effect_root, structure } => {
            let added = import(&staging, &effect_root, &structure)?;
            to_json(&serde_json::json!({ "added": added }))
        }
        Command::Check { paths } => {
            let mut results = Vec::with_capacity(paths.len());
            for path in paths {
                let types = check(&path)?;
                results.push(serde_json::json!({ "path": path.display().to_string(), "ok": true, "types": types }));
            }
            to_json(&results)
        }
        Command::SpawnMerge { deployed, fresh, output } => to_json(&spawn_merge(&deployed, &fresh, &output)?),
        Command::Author { spec, output } => {
            let manifest = super::author::author(&spec, &output)?;
            to_json(&serde_json::json!({
                "output": output.display().to_string(),
                "effects": manifest.effects.iter().map(|entry| serde_json::json!({"stem": entry.stem, "hash": entry.hash, "blocks": entry.blocks})).collect::<Vec<_>>(),
                "textures": manifest.textures.iter().map(|entry| serde_json::json!({"stem": entry.stem, "hash": entry.hash, "origin": entry.origin})).collect::<Vec<_>>(),
            }))
        }
        Command::EfxJson { files } => {
            let mut results = Vec::with_capacity(files.len());
            for file in files {
                results.push(efx_json(&file)?);
            }
            to_json(&results)
        }
    }
}

/// One EFXBN with its key arrays resolved per block.
fn efx_json(path: &std::path::Path) -> Result<serde_json::Value, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let summary = parse_efxbn_bytes(&bytes, &path.display().to_string())?;
    let keys = &summary.control_lookup_entries;
    let mut blocks = Vec::with_capacity(summary.effects.len());
    for block in &summary.effects {
        let mut curves = serde_json::Map::new();
        for reference in &block.control_references {
            let start = reference.lookup_index as usize;
            let end = start + reference.selector as usize;
            let slice = keys.get(start..end).ok_or_else(|| {
                format!("{} block {} {}: keys {start}..{end} outside {}", path.display(), block.index, reference.name, keys.len())
            })?;
            let value = match slice {
                [single] => serde_json::json!(single.value),
                many => serde_json::json!(many.iter().map(|key| [key.key, key.value]).collect::<Vec<_>>()),
            };
            curves.insert(reference.name.clone(), value);
        }
        let mut fields = serde_json::to_value(block).map_err(|error| error.to_string())?;
        if let Some(object) = fields.as_object_mut() {
            for noisy in ["controlReferences", "reserveArea", "pad01"] {
                object.remove(noisy);
            }
            object.insert("curves".into(), serde_json::Value::Object(curves));
        }
        blocks.push(fields);
    }
    let parameters: Vec<serde_json::Value> = summary
        .texture_parameters
        .iter()
        .map(|parameter| {
            let mut value = serde_json::to_value(parameter).unwrap_or(serde_json::Value::Null);
            if let Some(object) = value.as_object_mut() {
                object.remove("reserveArea");
            }
            value
        })
        .collect();
    Ok(serde_json::json!({ "path": path.display().to_string(), "blocks": blocks, "textureParameters": parameters }))
}

/// [`super::respawn::merge_spawn_shapes`] over every EFXBN of a folder.
fn spawn_merge(deployed: &std::path::Path, fresh: &std::path::Path, output: &std::path::Path) -> Result<serde_json::Value, String> {
    let io = |path: &std::path::Path| { let path = path.display().to_string(); move |error: std::io::Error| format!("{path}: {error}") };
    std::fs::create_dir_all(output).map_err(io(output))?;
    let mut files = serde_json::Map::new();
    let mut entries: Vec<_> = std::fs::read_dir(deployed).map_err(io(deployed))?.collect::<Result<_, _>>().map_err(io(deployed))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("efxbn") {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let fresh_path = fresh.join(&name);
        if !fresh_path.is_file() {
            // Not a converter output (an OB substitute or a vanilla file): copied unchanged.
            let target = output.join(&name);
            std::fs::copy(&path, &target).map_err(io(&target))?;
            files.insert(name, serde_json::json!({ "notConverted": true }));
            continue;
        }
        let deployed_bytes = std::fs::read(&path).map_err(io(&path))?;
        let fresh_bytes = std::fs::read(&fresh_path).map_err(io(&fresh_path))?;
        let (bytes, report) = super::respawn::merge_spawn_shapes(&deployed_bytes, &fresh_bytes, &name)?;
        let target = output.join(&name);
        std::fs::write(&target, bytes).map_err(io(&target))?;
        files.insert(name, serde_json::to_value(report).map_err(|error| error.to_string())?);
    }
    Ok(serde_json::Value::Object(files))
}
