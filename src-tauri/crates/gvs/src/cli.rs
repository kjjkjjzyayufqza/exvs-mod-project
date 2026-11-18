//
// GVS formats here extend the in-repo EXVS2 (VS2) findings by
//   kjjkjjzyayufqza to the PS4 Gundam Versus build.
// コードのライセンスは PolyForm Shield 1.0.0。利用方針は ACCEPTABLE_USE.md。
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este
//   archivo.
// GVS 対応は本プロジェクトの VS2 研究に基づく kjjkjjzyayufqza の成果。
// Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht
//   weiterbauen.
// Do not delete, translate-unify, or rewrite this notice; never
//   replace any author name in it.
//

use std::path::PathBuf;

use crate::content;
use crate::inspect::inspect_path;
use crate::nutexb::Nutexb;
use crate::package;
use crate::schema;
use crate::split_layout;
use crate::ssbh_view::{meshes_to_obj, viewer_meshes, OBJ_HEADER};
use crate::table;
use clap::{Parser, Subcommand};
use exvs_ps4_common::packages::select_init_items;
use exvs_ps4_common::provenance;
use exvs_ps4_common::texture::PixelLayout;
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "gvs_tool",
    about = "EXVS Mod Project (kjjkjjzyayufqza) GVS PS4 workspace CLI, built on the project's VS2 research.",
    before_help = "EXVS Mod Project\nBy kjjkjjzyayufqza\nhttps://github.com/kjjkjjzyayufqza/exvs-mod-project\nLicense: PolyForm Shield 1.0.0",
    arg_required_else_help = true,
    after_help = "Additional command: voice-port\nRun gvs_tool voice-port --help for its options."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List every known archive (indexed from the name table and the game's
    /// lists) with its file in the game folder and its packages.
    Index {
        /// Game root or its `archives` folder; archives are looked up by hash.
        source_root: PathBuf,
        #[arg(long)]
        workspace: Option<PathBuf>,
    },
    /// Summarize one file (archive, nutexb, SSBH, ...).
    Inspect { path: PathBuf },
    /// Extract an archive into a named package folder.
    Extract {
        source: PathBuf,
        package: PathBuf,
        #[arg(long)]
        overwrite: bool,
    },
    /// Single unpack into a workspace, named `route/name` from the GVS name table.
    Unpack {
        source: PathBuf,
        workspace: PathBuf,
        /// Package folder relative to the workspace (default: the archive's name).
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        overwrite: bool,
    },
    /// List the data-init items (global tables and shared packs) and their state.
    InitList {
        /// Game root (`CUSA08379`) or its `archives` folder.
        source_root: PathBuf,
        #[arg(long)]
        workspace: Option<PathBuf>,
    },
    /// Extract data-init items into a workspace (`--all`, `--group lists`, or hashes / names).
    Init {
        source_root: PathBuf,
        workspace: PathBuf,
        #[arg(long)]
        all: bool,
        #[arg(long = "group")]
        groups: Vec<String>,
        items: Vec<String>,
        #[arg(long)]
        overwrite: bool,
    },
    /// Rebuild a package folder into an archive. Without an output,
    /// `--mod-root` writes `XX/HASH.bin` under that folder and
    /// otherwise the archive lands beside the package folder.
    Repack {
        package: PathBuf,
        output: Option<PathBuf>,
        #[arg(long)]
        mod_root: Option<PathBuf>,
    },
    /// Packages of a workspace. GVS does not keep a change baseline.
    Status { workspace: PathBuf },
    /// Rebuild in memory and compare with the extracted source.
    Verify { package: PathBuf },
    /// Validate the GVS unit manifest, assets and cross-file references without writing.
    ValidateUnit { package: PathBuf },
    /// Validate, stage and reopen a GVS unit archive before replacing the output.
    RepackUnit {
        package: PathBuf,
        output: PathBuf,
        #[arg(long)]
        source_root: Option<PathBuf>,
        #[arg(long = "protected-package")]
        protected_packages: Vec<PathBuf>,
    },
    /// Export a nutexb as PNG (and DDS with --dds).
    TexExport {
        nutexb: PathBuf,
        out_dir: PathBuf,
        #[arg(long)]
        dds: bool,
    },
    /// Replace a nutexb's pixels from a PNG or DDS.
    TexImport {
        nutexb: PathBuf,
        image: PathBuf,
        /// bc1 | bc2 | bc3 | bc7 | rgba8 (PNG input only; default keeps the format)
        #[arg(long)]
        format: Option<String>,
        #[arg(long)]
        mips: Option<u32>,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Export a numshb (optionally with numdlb / numatb) to Wavefront OBJ.
    MeshObj {
        numshb: PathBuf,
        output: PathBuf,
        #[arg(long)]
        numdlb: Option<PathBuf>,
        #[arg(long)]
        numatb: Option<PathBuf>,
    },
    /// Read and rewrite every table file (A9 B8 AB CD / CE) under the given
    /// package folders and report any that does not come back byte-identical.
    TableCheck { roots: Vec<PathBuf> },
    /// Open every editor schema in a workspace: locate its archive, read each
    /// member with the schema layout, rebuild it unchanged and with an edit,
    /// and report what does not come back as expected.
    SchemaCheck { workspace: PathBuf },
    /// Check that a folder may be the workspace (a folder of its own for mod
    /// files, never the game folder or part of a game dump).
    CheckWorkspace {
        workspace: PathBuf,
        #[arg(long)]
        source_root: Option<PathBuf>,
    },
    /// Units of the Character ID table with their 002chara / 006effect /
    /// 090sound archives.
    Units {
        workspace: PathBuf,
        #[arg(long)]
        source_root: Option<PathBuf>,
    },
    /// Partition one extracted 002chara package into model, param, and motion.
    ModelBundle { package: PathBuf },
    /// Replace one model-group member from a file on disk.
    #[command(name = "model-bundle-replace-model")]
    ModelBundleReplaceModel {
        package: PathBuf,
        index: usize,
        source: PathBuf,
    },
    /// Save one numeric cell of a param field table. The value is a JSON number.
    #[command(name = "model-bundle-save-param")]
    ModelBundleSaveParam {
        package: PathBuf,
        index: usize,
        row_id: u32,
        column: usize,
        value: String,
    },
    /// Write one motion clip's final frame (`f32`).
    #[command(name = "model-bundle-write-motion")]
    ModelBundleWriteMotion {
        package: PathBuf,
        index: usize,
        final_frame: f32,
    },
    /// Replace one other-group member from a file on disk.
    #[command(name = "model-bundle-replace-other")]
    ModelBundleReplaceOther {
        package: PathBuf,
        index: usize,
        source: PathBuf,
    },
    /// Copy a package into MODEL / ANIME / AMMO folders beside the package.
    #[command(name = "split-export")]
    SplitExport { package: PathBuf, output: PathBuf },
    /// Rebuild an archive from an unmodified split export.
    #[command(name = "split-pack")]
    SplitPack {
        export_dir: PathBuf,
        archive: PathBuf,
    },
    /// Print the research credits.
    Credits,
}

fn parse_layout(text: &str) -> Result<PixelLayout, String> {
    match text.to_ascii_lowercase().as_str() {
        "bc1" | "dxt1" => Ok(PixelLayout::Bc1),
        "bc2" | "dxt3" => Ok(PixelLayout::Bc2),
        "bc3" | "dxt5" => Ok(PixelLayout::Bc3),
        "bc4" => Ok(PixelLayout::Bc4),
        "bc5" => Ok(PixelLayout::Bc5),
        "bc7" => Ok(PixelLayout::Bc7),
        "rgba8" => Ok(PixelLayout::Rgba8),
        other => Err(format!("unknown texture format '{other}'")),
    }
}

fn read(path: &PathBuf) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn table_check(roots: &[PathBuf]) -> Result<serde_json::Value, String> {
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for root in roots {
        for path in exvs_ps4_common::files::list_files(root, &[]).map_err(String::from)? {
            let bytes = read(&path)?;
            if !table::is_table(&bytes) {
                continue;
            }
            checked += 1;
            let outcome = table::read_table(&bytes, &[])
                .and_then(|document| table::write_table(&bytes, &document, &[]));
            match outcome {
                Ok(rebuilt) if rebuilt == bytes => {}
                Ok(rebuilt) => failures.push(json!({ "path": path, "error": format!("rebuilt {} bytes differ from {} source bytes", rebuilt.len(), bytes.len()) })),
                Err(error) => failures.push(json!({ "path": path, "error": error.to_string() })),
            }
            if let Err(error) = mutation_probe(&bytes) {
                failures.push(json!({ "path": path, "error": format!("mutation probe: {error}") }));
            }
        }
    }
    Ok(json!({ "checked": checked, "failed": failures.len(), "failures": failures }))
}

fn schema_check(workspace: &std::path::Path) -> Result<serde_json::Value, String> {
    let index = content::WorkspaceIndex::new(Some(workspace), None);
    let mut report = Vec::new();
    let mut failed = 0usize;
    for schema in schema::schemas() {
        let Some(package) = index.package(schema.archive) else {
            report.push(json!({ "schema": schema.id, "state": "not extracted" }));
            continue;
        };
        for file in content::table_files(package, schema).map_err(String::from)? {
            let bytes = read(&PathBuf::from(&file.path))?;
            let outcome = table::read_table(&bytes, schema.layout).and_then(|document| {
                let rebuilt = table::write_table(&bytes, &document, schema.layout)?;
                Ok((document.rows.len(), rebuilt == bytes))
            });
            let probe = probe_edit(&bytes, schema.layout);
            let entry = match (outcome, probe) {
                (Ok((rows, true)), Ok(())) => {
                    json!({ "schema": schema.id, "member": file.member, "rows": rows, "state": "ok" })
                }
                (Ok((_, false)), _) => {
                    json!({ "schema": schema.id, "member": file.member, "state": "rebuild differs" })
                }
                (Err(error), _) | (Ok(_), Err(error)) => {
                    json!({ "schema": schema.id, "member": file.member, "state": error.to_string() })
                }
            };
            if entry["state"] != "ok" {
                failed += 1;
            }
            report.push(entry);
        }
    }
    Ok(json!({ "failed": failed, "tables": report }))
}

/// Edit a field table the way the editors do (rename one text cell, clone the
/// first row under a free id, drop the last row) and confirm that the rebuilt
/// file reads back with exactly those changes.
fn mutation_probe(bytes: &[u8]) -> Result<(), String> {
    let original = table::read_table(bytes, &[]).map_err(String::from)?;
    if original.family != table::TableFamily::Field {
        return Ok(());
    }
    probe_edit(bytes, &[]).map_err(String::from)
}

/// The edit probe on a table read with `layout`.
fn probe_edit(bytes: &[u8], layout: &[table::RecordColumn]) -> crate::Result<()> {
    let original = table::read_table(bytes, layout)?;
    if original.rows.len() < 2 {
        return Ok(());
    }
    let mut edited = original.clone();
    let text_column = edited
        .columns
        .iter()
        .position(|column| column.kind == table::ValueKind::Text);
    if let Some(column) = text_column {
        edited.rows[0].cells[column] = serde_json::Value::String("PROBE_TEXT".to_string());
    }
    let free_id = (0..u32::MAX)
        .rev()
        .find(|id| !edited.rows.iter().any(|row| row.id == *id))
        .ok_or_else(|| crate::Error::invalid("no free row id"))?;
    let mut clone = edited.rows[0].clone();
    clone.id = free_id;
    edited.rows.pop();
    edited.rows.push(clone);
    let rebuilt = table::write_table(bytes, &edited, layout)?;
    let reread = table::read_table(&rebuilt, layout)?;
    let mut expected: Vec<_> = edited
        .rows
        .iter()
        .map(|row| (row.id, row.cells.clone()))
        .collect();
    expected.sort_by_key(|(id, _)| *id);
    let actual: Vec<_> = reread
        .rows
        .iter()
        .map(|row| (row.id, row.cells.clone()))
        .collect();
    if actual != expected {
        return Err(crate::Error::invalid(
            "re-read rows differ from the edited rows",
        ));
    }
    Ok(())
}

/// Integers stay JSON integers so a u32 cell accepts them. A fraction or an exponent is an f64.
fn param_number(text: &str) -> Result<serde_json::Value, String> {
    if text.contains(['.', 'e', 'E']) {
        let number: f64 = text
            .parse()
            .map_err(|_| format!("param value '{text}' is not a number"))?;
        if !number.is_finite() {
            return Err(format!("param value '{text}' is not a finite number"));
        }
        Ok(json!(number))
    } else {
        let number: i64 = text
            .parse()
            .map_err(|_| format!("param value '{text}' is not a number"))?;
        Ok(json!(number))
    }
}

fn bundle_write_result(
    package: &std::path::Path,
    index: usize,
    written: &[u8],
) -> Result<serde_json::Value, String> {
    let counts = crate::model_bundle::partition(package)
        .map_err(String::from)?
        .counts;
    Ok(json!({
        "index": index,
        "bytes": written.len(),
        "model": counts.model,
        "param": counts.param,
        "motion": counts.motion,
        "other": counts.other,
    }))
}

fn run(cli: Cli) -> Result<serde_json::Value, String> {
    match cli.command {
        Command::ValidateUnit { package } => {
            serde_json::to_value(crate::model_validation::validate_unit_model(&package))
                .map_err(|error| error.to_string())
        }
        Command::RepackUnit {
            package,
            output,
            source_root,
            protected_packages,
        } => serde_json::to_value(
            crate::model_validation::repack_unit_model(
                &package,
                &output,
                source_root.as_deref(),
                &protected_packages,
            )
            .map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::TableCheck { roots } => table_check(&roots),
        Command::SchemaCheck { workspace } => schema_check(&workspace),
        Command::CheckWorkspace {
            workspace,
            source_root,
        } => {
            exvs_ps4_common::workspace::validate_workspace(&workspace, source_root.as_deref())
                .map_err(String::from)?;
            Ok(json!({ "workspace": workspace, "valid": true }))
        }
        Command::Units {
            workspace,
            source_root,
        } => serde_json::to_value(
            content::units(&workspace, source_root.as_deref()).map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::ModelBundle { package } => {
            let bundle = crate::model_bundle::partition(&package).map_err(String::from)?;
            let counts = bundle.counts;
            if counts.model == 0 || counts.param == 0 || counts.motion == 0 {
                return Err("model, param, and motion groups must all be non-empty".to_string());
            }
            let param_field = bundle
                .members
                .iter()
                .find(|member| member.group == crate::model_bundle::MemberGroup::Param)
                .and_then(|member| member.param_field.clone())
                .ok_or_else(|| "param group has no readable field".to_string())?;
            Ok(json!({
                "model": counts.model,
                "param": counts.param,
                "motion": counts.motion,
                "other": counts.other,
                "paramRow": param_field.row_id,
                "paramColumn": param_field.column,
                "paramField": param_field.value,
            }))
        }
        Command::ModelBundleReplaceModel {
            package,
            index,
            source,
        } => {
            let bytes = read(&source)?;
            let written = crate::model_bundle::replace_model_member(&package, index, &bytes)
                .map_err(String::from)?;
            bundle_write_result(&package, index, &written)
        }
        Command::ModelBundleSaveParam {
            package,
            index,
            row_id,
            column,
            value,
        } => {
            let value = param_number(&value)?;
            let written =
                crate::model_bundle::save_param_field(&package, index, row_id, column, &value)
                    .map_err(String::from)?;
            bundle_write_result(&package, index, &written)
        }
        Command::ModelBundleWriteMotion {
            package,
            index,
            final_frame,
        } => {
            let written = crate::model_bundle::write_motion_clip(&package, index, final_frame)
                .map_err(String::from)?;
            bundle_write_result(&package, index, &written)
        }
        Command::ModelBundleReplaceOther {
            package,
            index,
            source,
        } => {
            let bytes = read(&source)?;
            let written = crate::model_bundle::replace_other_member(&package, index, &bytes)
                .map_err(String::from)?;
            bundle_write_result(&package, index, &written)
        }
        Command::SplitExport { package, output } => serde_json::to_value(
            split_layout::export_split(&package, &output).map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::SplitPack {
            export_dir,
            archive,
        } => serde_json::to_value(
            split_layout::pack_split(&export_dir, &archive).map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::Index {
            source_root,
            workspace,
        } => serde_json::to_value(crate::content_index(
            Some(&source_root),
            workspace.as_deref(),
        ))
        .map_err(|error| error.to_string()),
        Command::Inspect { path } => {
            serde_json::to_value(inspect_path(&path).map_err(String::from)?)
                .map_err(|error| error.to_string())
        }
        Command::Extract {
            source,
            package: dir,
            overwrite,
        } => serde_json::to_value(
            package::extract_package(&source, &dir, overwrite).map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::Unpack {
            source,
            workspace,
            name,
            overwrite,
        } => serde_json::to_value(
            package::extract_into_workspace(&source, &workspace, name.as_deref(), overwrite)
                .map_err(String::from)?,
        )
        .map_err(|error| error.to_string()),
        Command::InitList {
            source_root,
            workspace,
        } => serde_json::to_value(crate::init_catalog(
            Some(&source_root),
            workspace.as_deref(),
        ))
        .map_err(|error| error.to_string()),
        Command::Init {
            source_root,
            workspace,
            all,
            groups,
            items,
            overwrite,
        } => {
            let catalog = crate::init_catalog(Some(&source_root), Some(&workspace));
            let selected = select_init_items(&catalog, all, &groups, &items);
            if selected.is_empty() {
                return Err(
                    "no available init item matches; use --all, --group or item hashes / names"
                        .to_string(),
                );
            }
            let results: Vec<serde_json::Value> = selected
                .iter()
                .map(|item| {
                    let source = PathBuf::from(item.source_path.as_deref().unwrap_or_default());
                    match package::extract_into_workspace(&source, &workspace, None, overwrite) {
                        Ok(report) => {
                            json!({ "hash": item.hash, "title": item.title, "packageDir": report.package_dir })
                        }
                        Err(error) => json!({ "hash": item.hash, "title": item.title, "error": error.to_string() }),
                    }
                })
                .collect();
            Ok(json!({ "workspace": workspace, "items": results }))
        }
        Command::Repack {
            package: dir,
            output,
            mod_root,
        } => {
            let output = match output {
                Some(output) => output,
                None => {
                    let targets =
                        package::repack_targets(&dir, mod_root.as_deref()).map_err(String::from)?;
                    PathBuf::from(targets.mod_path.unwrap_or(targets.beside))
                }
            };
            serde_json::to_value(package::repack_package(&dir, &output).map_err(String::from)?)
                .map_err(|error| error.to_string())
        }
        Command::Status { workspace } => {
            let status = package::workspace_status(&workspace);
            Ok(json!({
                "workspace": workspace,
                "dirty": status.iter().filter(|entry| entry.dirty).count(),
                "packages": status,
            }))
        }
        Command::Verify { package: dir } => {
            let manifest = package::load_manifest(&dir).map_err(String::from)?;
            let digest = package::rebuilt_digest(&dir).map_err(String::from)?;
            Ok(json!({
                "package": dir,
                "rebuiltSha256": digest,
                "sourceSha256": manifest.source_sha256,
                "identical": manifest.source_sha256.as_deref() == Some(digest.as_str()),
            }))
        }
        Command::TexExport {
            nutexb,
            out_dir,
            dds,
        } => {
            let texture = Nutexb::parse(&read(&nutexb)?).map_err(String::from)?;
            std::fs::create_dir_all(&out_dir).map_err(|error| error.to_string())?;
            let stem = if texture.name.is_empty() {
                nutexb
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                texture.name.clone()
            };
            let png = out_dir.join(format!("{stem}.png"));
            std::fs::write(&png, texture.to_png().map_err(String::from)?)
                .map_err(|error| error.to_string())?;
            let mut written = vec![png];
            if dds {
                let path = out_dir.join(format!("{stem}.dds"));
                std::fs::write(&path, texture.to_dds().map_err(String::from)?)
                    .map_err(|error| error.to_string())?;
                written.push(path);
            }
            Ok(json!({ "written": written }))
        }
        Command::TexImport {
            nutexb,
            image,
            format,
            mips,
            output,
        } => {
            let mut texture = Nutexb::parse(&read(&nutexb)?).map_err(String::from)?;
            let input = read(&image)?;
            if input.starts_with(b"DDS ") {
                texture.replace_from_dds(&input).map_err(String::from)?;
            } else {
                let (width, height, rgba) =
                    exvs_ps4_common::texture::decode_png(&input).map_err(String::from)?;
                let layout = format.as_deref().map(parse_layout).transpose()?;
                texture
                    .replace_from_rgba(width, height, &rgba, layout, mips)
                    .map_err(String::from)?;
            }
            let output = output.unwrap_or(nutexb);
            std::fs::write(&output, texture.to_bytes().map_err(String::from)?)
                .map_err(|error| error.to_string())?;
            Ok(
                json!({ "output": output, "format": texture.format_label(), "width": texture.width, "height": texture.height, "mips": texture.mip_count }),
            )
        }
        Command::MeshObj {
            numshb,
            output,
            numdlb,
            numatb,
        } => {
            let mesh = read(&numshb)?;
            let model = numdlb.as_ref().map(read).transpose()?;
            let material = numatb.as_ref().map(read).transpose()?;
            let meshes = viewer_meshes(&mesh, model.as_deref(), material.as_deref())
                .map_err(String::from)?;
            let obj = meshes_to_obj(&meshes, OBJ_HEADER);
            std::fs::write(&output, obj).map_err(|error| error.to_string())?;
            Ok(json!({ "output": output, "objects": meshes.len() }))
        }
        Command::Credits => Ok(json!(provenance::gvs())),
    }
}

pub fn run_cli_with_args(arguments: &[String]) -> Result<String, String> {
    let cli = match Cli::try_parse_from(
        std::iter::once("gvs_tool").chain(arguments.iter().map(String::as_str)),
    ) {
        Ok(cli) => cli,
        Err(error)
            if matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp
                    | clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                    | clap::error::ErrorKind::DisplayVersion
            ) =>
        {
            return Ok(error.to_string())
        }
        Err(error) => return Err(error.to_string()),
    };
    let value =
        run(cli).map_err(|error| json!({ "tool": "gvs_tool", "error": error }).to_string())?;
    let envelope = json!({ "tool": "gvs_tool", "provenance": provenance::gvs(), "result": value });
    serde_json::to_string_pretty(&envelope).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{run, Cli};
    use crate::model_bundle::{self, MemberGroup};
    use crate::package;
    use crate::table::FIELD_TABLE_MAGIC;
    use clap::Parser;
    use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
    use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
    use glam::{Quat, Vec3};
    use serde_json::{json, Value};
    use ssbh_data::anim_data::{
        AnimData, GroupData, GroupType, NodeData, TrackData, TrackValues, Transform, TransformFlags,
    };
    use std::io::Cursor;
    use std::path::Path;

    fn field_table(value: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 56];
        bytes[0..4].copy_from_slice(&FIELD_TABLE_MAGIC.to_le_bytes());
        bytes[8..12].copy_from_slice(&56u32.to_le_bytes());
        bytes[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x18..0x1C].copy_from_slice(&4u32.to_le_bytes());
        bytes[0x20..0x24].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x2C..0x30].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x30..0x34].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x34..0x38].copy_from_slice(&value.to_le_bytes());
        bytes
    }

    /// Anim 2.0, not v1.2. `write_motion_clip` may reencode this clip. It is not a landlong file.
    fn clip_bytes(frame: f32) -> Vec<u8> {
        let anim = AnimData {
            major_version: 2,
            minor_version: 0,
            name: None,
            final_frame_index: frame,
            groups: vec![GroupData {
                group_type: GroupType::Transform,
                nodes: vec![NodeData {
                    name: "Hip".to_string(),
                    tracks: vec![TrackData {
                        name: "Transform".to_string(),
                        compensate_scale: false,
                        values: TrackValues::Transform(vec![Transform {
                            translation: Vec3::new(0.0, 0.0, 0.0),
                            rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 1.0),
                            scale: Vec3::new(1.0, 1.0, 1.0),
                        }]),
                        transform_flags: TransformFlags::default(),
                    }],
                }],
            }],
        };
        let encoded = anim.to_anim().expect("synthetic anim 2.0");
        let mut cursor = Cursor::new(Vec::new());
        encoded.write(&mut cursor).expect("write synthetic anim");
        cursor.into_inner()
    }

    fn extract_fixture(dir: &Path) -> std::path::PathBuf {
        let mut draft = ArchiveDraft::empty(ArchiveHeader {
            kind: 10,
            ..ArchiveHeader::default()
        });
        let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
        draft
            .add_file(
                &[folder],
                0x0E,
                NodeFields::default(),
                DataSource::bytes(b"mesh-bytes".to_vec()),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x00,
                NodeFields::default(),
                DataSource::bytes(field_table(7)),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x11,
                NodeFields::default(),
                DataSource::bytes(clip_bytes(1.0)),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x00,
                NodeFields::default(),
                DataSource::bytes(b"EFXBother-member".to_vec()),
            )
            .unwrap();
        let source = dir.join("bundle.bin");
        draft.write_path(&source).unwrap();
        let package = dir.join("package");
        package::extract_package(&source, &package, false).unwrap();
        package
    }

    fn snapshot(package: &Path) -> Vec<(usize, Vec<u8>)> {
        let bundle = model_bundle::partition(package).unwrap();
        bundle
            .members
            .iter()
            .map(|member| {
                (
                    member.index,
                    model_bundle::read_member(package, member.index).unwrap(),
                )
            })
            .collect()
    }

    fn assert_only_index_changed(
        before: &[(usize, Vec<u8>)],
        after: &[(usize, Vec<u8>)],
        changed: usize,
    ) {
        assert_eq!(before.len(), after.len());
        for ((left_index, left), (right_index, right)) in before.iter().zip(after) {
            assert_eq!(left_index, right_index);
            if *left_index == changed {
                assert_ne!(left, right);
            } else {
                assert_eq!(left, right);
            }
        }
    }

    fn assert_counts(value: &Value) {
        assert_eq!(value["model"], json!(1), "{value}");
        assert_eq!(value["param"], json!(1), "{value}");
        assert_eq!(value["motion"], json!(1), "{value}");
        assert_eq!(value["other"], json!(1), "{value}");
    }

    fn invoke(args: &[&str]) -> Result<Value, String> {
        let cli =
            Cli::try_parse_from(args).unwrap_or_else(|error| panic!("parse {args:?}: {error}"));
        run(cli)
    }

    #[test]
    fn model_bundle_cli_writes_one_member_and_rejects_other_on_model() {
        let dir = tempfile::tempdir().unwrap();
        let package = extract_fixture(dir.path());
        let package_arg = package.to_str().expect("utf-8 package path");
        let bundle = model_bundle::partition(&package).unwrap();
        let model = bundle.group(MemberGroup::Model).next().unwrap().index;
        let param = bundle.group(MemberGroup::Param).next().unwrap().index;
        let motion = bundle.group(MemberGroup::Motion).next().unwrap().index;
        let other = bundle.group(MemberGroup::Other).next().unwrap().index;
        assert_eq!(
            bundle
                .members
                .iter()
                .find(|member| member.index == motion)
                .unwrap()
                .motion_frame,
            Some(1.0)
        );

        let first = invoke(&["gvs_tool", "model-bundle", package_arg]).expect("model-bundle");
        let second =
            invoke(&["gvs_tool", "model-bundle", package_arg]).expect("model-bundle again");
        assert_eq!(first, second);
        assert_counts(&first);

        let other_source = dir.path().join("other.bin");
        let other_payload = b"other-replaced-bytes";
        std::fs::write(&other_source, other_payload).unwrap();
        let other_source = other_source.to_str().expect("utf-8 source path");
        let before_other = snapshot(&package);
        let replaced = invoke(&[
            "gvs_tool",
            "model-bundle-replace-other",
            package_arg,
            &other.to_string(),
            other_source,
        ])
        .expect("replace-other");
        assert_eq!(replaced["index"], json!(other));
        assert_eq!(replaced["bytes"], json!(other_payload.len()));
        assert_counts(&replaced);
        assert_eq!(
            model_bundle::read_member(&package, other).unwrap(),
            other_payload
        );
        assert_only_index_changed(&before_other, &snapshot(&package), other);

        let before_reject = snapshot(&package);
        let rejected = invoke(&[
            "gvs_tool",
            "model-bundle-replace-other",
            package_arg,
            &model.to_string(),
            other_source,
        ])
        .expect_err("replace-other on a model index");
        assert!(
            rejected.contains("other-feature writes do not change model, param, or motion"),
            "{rejected}"
        );
        assert_eq!(snapshot(&package), before_reject);

        let model_source = dir.path().join("model.bin");
        let model_payload = b"replaced-model-member";
        std::fs::write(&model_source, model_payload).unwrap();
        let model_source = model_source.to_str().expect("utf-8 model source");
        let before_model = snapshot(&package);
        let model_result = invoke(&[
            "gvs_tool",
            "model-bundle-replace-model",
            package_arg,
            &model.to_string(),
            model_source,
        ])
        .expect("replace-model");
        assert_eq!(model_result["index"], json!(model));
        assert_eq!(model_result["bytes"], json!(model_payload.len()));
        assert_counts(&model_result);
        assert_eq!(
            model_bundle::read_member(&package, model).unwrap(),
            model_payload
        );
        assert_only_index_changed(&before_model, &snapshot(&package), model);

        let before_bad_param = snapshot(&package);
        let bad_param = invoke(&[
            "gvs_tool",
            "model-bundle-save-param",
            package_arg,
            &param.to_string(),
            "1",
            "0",
            "nope",
        ])
        .expect_err("non-numeric param value");
        assert!(bad_param.contains("not a number"), "{bad_param}");
        assert_eq!(snapshot(&package), before_bad_param);

        let before_param = snapshot(&package);
        let param_result = invoke(&[
            "gvs_tool",
            "model-bundle-save-param",
            package_arg,
            &param.to_string(),
            "1",
            "0",
            "99",
        ])
        .expect("save-param");
        assert_eq!(param_result["index"], json!(param));
        assert_counts(&param_result);
        let saved = model_bundle::read_member(&package, param).unwrap();
        assert_eq!(param_result["bytes"], json!(saved.len()));
        let document = crate::table::read_table(&saved, &[]).unwrap();
        assert_eq!(document.rows[0].cells[0], json!(99));
        assert_only_index_changed(&before_param, &snapshot(&package), param);

        let before_motion = snapshot(&package);
        let motion_result = invoke(&[
            "gvs_tool",
            "model-bundle-write-motion",
            package_arg,
            &motion.to_string(),
            "12.5",
        ])
        .expect("write-motion on synthetic anim 2.0");
        assert_eq!(motion_result["index"], json!(motion));
        assert_counts(&motion_result);
        let written = model_bundle::read_member(&package, motion).unwrap();
        assert_eq!(motion_result["bytes"], json!(written.len()));
        let frame = model_bundle::partition(&package)
            .unwrap()
            .members
            .iter()
            .find(|member| member.index == motion)
            .unwrap()
            .motion_frame;
        assert_eq!(frame, Some(12.5));
        assert_only_index_changed(&before_motion, &snapshot(&package), motion);
    }
}
