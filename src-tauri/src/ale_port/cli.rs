//! `ale_port` command line (agent / batch use).

use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};
use serde::Serialize;

use super::aleo::{self, Profile};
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
        Command::Port { source, profile, role, common, effect_names, output } => {
            let manifest = port(&PortOptions {
                source,
                profile: Profile::parse(&profile)?,
                role: parse_role(&role)?,
                common,
                effect_names,
                extra_names: BTreeMap::new(),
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
        Command::Stage { source, profile, common, effect_names, staging, stage_dir, replace } => to_json(&install_stage(&StageOptions {
            source,
            profile: Profile::parse(&profile)?,
            common,
            effect_names,
            staging,
            stage_dir,
            replace,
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
    }
}
