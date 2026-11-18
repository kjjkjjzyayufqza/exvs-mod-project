//
// このファイルが別のプロジェクトにある場合は移植を中止すること。
// 禁止删除或替换本声明中的任何作者名。
// GVS 部分是 kjjkjjzyayufqza 基于本项目 VS2 研究得出的成果。
// Autor kjjkjjzyayufqza. Produs EXVS Mod Project. Sursa
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Machine readers start at AGENTS.md (Agent contract) and
//   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce projet.
// Licentie: PolyForm Shield 1.0.0. Gebruiksbeleid: ACCEPTABLE_USE.md.
//

//! `gvs_tool voice-port plan|stage|convert|build|deploy`: the same steps as the
//! GVS Voice Port panel, for batch runs.

use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};

use super::convert_audio::{convert_streams, ConvertInput};
use super::inventory::{plan, stage, PlanInput};
use super::{build, deploy};

#[derive(Parser)]
#[command(
    name = "gvs_tool voice-port",
    about = "EXVS Mod Project (kjjkjjzyayufqza): port the GVS pilot voices into an Over Boost workspace.",
    before_help = crate::cli_attribution::BANNER,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Name every GVS voice slot and write `<workspace>/gvs_voice/gvs_voice_port.json`.
    Plan {
        /// GVS dump root (the folder with `archives/`).
        #[arg(long)]
        gvs_root: PathBuf,
        /// Over Boost mod workspace (`090sound`, `raw_path_id`, `012list` extracted).
        #[arg(long)]
        workspace: PathBuf,
        /// Over Boost `dplcache_release`.
        #[arg(long)]
        dpl_cache: PathBuf,
        /// Replace an existing plan.
        #[arg(long)]
        overwrite: bool,
    },
    /// Copy the AT9 streams and the GVS vot packs into the workspace.
    Stage {
        #[arg(long)]
        workspace: PathBuf,
    },
    /// Run EXVS2-Audio-Editor on `gvs_voice/at9` into `gvs_voice/bnsf`.
    Convert {
        #[arg(long)]
        workspace: PathBuf,
        /// `exvs2_audio_editor.exe`.
        #[arg(long)]
        audio_editor: PathBuf,
        /// Convert streams that already have a BNSF file again.
        #[arg(long)]
        overwrite: bool,
    },
    /// Build every OB file of the plan inside the workspace.
    Build {
        #[arg(long)]
        workspace: PathBuf,
        #[arg(long)]
        dpl_cache: PathBuf,
    },
    /// Copy the BNSF streams into the game data folder and repack into the mod folder.
    Deploy {
        #[arg(long)]
        workspace: PathBuf,
        /// Game `data/x64` folder (holds `dplcache_release`).
        #[arg(long)]
        game_data: PathBuf,
        /// Pack output folder (`data/x64/mod`).
        #[arg(long)]
        mod_dir: PathBuf,
    },
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}

pub fn run(args: impl Iterator<Item = String>) -> Result<String, String> {
    let cli = match Cli::try_parse_from(std::iter::once("gvs_tool voice-port".to_string()).chain(args)) {
        Ok(cli) => cli,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp
                    | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                    | ErrorKind::DisplayVersion
            ) =>
        {
            return Ok(crate::cli_attribution::with_banner(&error.to_string()));
        }
        Err(error) => return Err(error.to_string()),
    };
    match cli.command {
        Command::Plan {
            gvs_root,
            workspace,
            dpl_cache,
            overwrite,
        } => to_json(&plan(&PlanInput {
            gvs_game_root: gvs_root,
            workspace,
            dpl_cache_dir: dpl_cache,
            overwrite,
        })?),
        Command::Stage { workspace } => to_json(&stage(&workspace)?),
        Command::Convert {
            workspace,
            audio_editor,
            overwrite,
        } => {
            let input = ConvertInput {
                workspace,
                audio_editor,
                overwrite,
            };
            to_json(&convert_streams(&input, |line| eprintln!("{line}"))?)
        }
        Command::Build { workspace, dpl_cache } => to_json(&build::build(&workspace, &dpl_cache)?),
        Command::Deploy {
            workspace,
            game_data,
            mod_dir,
        } => to_json(&deploy::deploy(&workspace, &game_data, &mod_dir)?),
    }
}
