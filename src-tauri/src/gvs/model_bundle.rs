//
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
//   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Machine readers start at AGENTS.md (Agent contract).
//

//! Tauri adapter for the GVS character model bundle. Writes stay on the
//! package the caller names; this module does not open the effect or sound
//! archive of a character-id row.

use std::path::{Component, Path, PathBuf};

use exvs_gvs::model_bundle::{self, BoundMeshPreview, ModelBundle, OtherFeature};
use serde::Serialize;
use serde_json::Value;

use super::commands::blocking;

fn extract_path(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() || path.components().any(|part| matches!(part, Component::ParentDir)) {
        return Err("Choose a non-empty extraction path without parent-directory components".into());
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(|error| error.to_string())?.join(path)
    };
    let mut ancestor = absolute.as_path();
    let mut missing = Vec::new();
    while !ancestor.exists() {
        missing.push(
            ancestor
                .file_name()
                .ok_or("Extraction path has no existing parent")?
                .to_owned(),
        );
        ancestor = ancestor.parent().ok_or("Extraction path has no existing parent")?;
    }
    let mut result = std::fs::canonicalize(ancestor).map_err(|error| format!("{}: {error}", ancestor.display()))?;
    for name in missing.into_iter().rev() {
        result.push(name);
    }
    Ok(result)
}

fn extract_path_contains(parent: &Path, child: &Path) -> bool {
    let key = |path: &Path| {
        path.to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("//?/")
            .to_lowercase()
    };
    let parent = key(parent);
    let child = key(child);
    child == parent || child.starts_with(&format!("{}/", parent.trim_end_matches('/')))
}

/// Extract a selected PS4 unit archive directly to the user's selected folder.
/// This entry needs no character table, workspace catalogue or mod-output setup.
#[tauri::command]
pub async fn gvs_extract_unit_model(
    source: String,
    output: String,
) -> Result<exvs_gvs::package::ExtractReport, String> {
    blocking(move || {
        let source_path = Path::new(&source);
        let output_path = Path::new(&output);
        let stem = source_path.file_stem().and_then(|name| name.to_str()).unwrap_or("");
        if stem.len() != 8 || !stem.chars().all(|value| value.is_ascii_hexdigit())
            || !source_path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("bin")) {
            return Err("Select the original PS4 unit archive named HASH.bin (eight hexadecimal digits)".into());
        }
        let canonical_source = extract_path(source_path)?;
        let canonical_output = extract_path(output_path)?;
        if !canonical_source.file_stem().is_some_and(|name| name.eq_ignore_ascii_case(stem)) {
            return Err("The selected source alias does not retain the original PS4 archive hash name".into());
        }
        if extract_path_contains(&canonical_output, &canonical_source) {
            return Err("Extraction cannot replace the source archive or a folder containing it".into());
        }
        let game_root = canonical_source.ancestors().skip(1).find_map(|path| {
            if path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("archives")) {
                path.parent().map(Path::to_path_buf)
            } else if path.join("eboot.bin").is_file() || path.join("sce_sys").is_dir() {
                Some(path.to_path_buf())
            } else { None }
        });
        if let Some(game_root) = game_root.as_deref() {
            if extract_path_contains(game_root, &canonical_output) || extract_path_contains(&canonical_output, game_root) {
                return Err("Choose an extraction folder outside the source game folder; game files remain read-only".into());
            }
        }
        exvs_ps4_common::workspace::validate_workspace(&canonical_output, game_root.as_deref()).map_err(String::from)?;
        let sidecar = exvs_gvs::package::structure_sidecar(output_path);
        if sidecar.exists() || output_path.exists() && (!output_path.is_dir() || std::fs::read_dir(output_path).map_err(|error| format!("{}: {error}", output_path.display()))?.next().is_some()) {
            return Err("Choose a new or empty extraction folder without an existing structure manifest; existing files are preserved".into());
        }
        let index = exvs_ps4_common::archive::ArchiveIndex::read_path(&canonical_source).map_err(String::from)?;
        if !index.canonical_issues().is_empty() {
            return Err("The selected PS4 archive has inconsistent structure metadata; extraction was not started".into());
        }
        let mut has_model = false;
        let mut has_mesh = false;
        for member in index.files.iter().filter(|member| matches!(member.type_id, 0x0E | 0x0F)) {
            let bytes = index.read_file(&canonical_source, member.index).map_err(String::from)?;
            let mut reader = std::io::Cursor::new(bytes);
            match member.type_id {
                0x0E => {
                    <ssbh_data::mesh_data::MeshData as ssbh_data::SsbhData>::read(&mut reader)
                        .map_err(|_| format!("PS4 member {} is not a supported GVS SSBH mesh; extraction was not started", member.index))?;
                    has_mesh = true;
                },
                0x0F => {
                    <ssbh_data::modl_data::ModlData as ssbh_data::SsbhData>::read(&mut reader)
                        .map_err(|_| format!("PS4 member {} is not a supported GVS SSBH model; extraction was not started", member.index))?;
                    has_model = true;
                },
                _ => unreachable!(),
            }
        }
        if !has_model || !has_mesh {
            return Err("The selected PS4 archive is not a GVS unit model pack: decoded SSBH model and mesh members are required; extraction was not started".into());
        }
        exvs_gvs::package::extract_package(source_path, output_path, false).map_err(String::from)
    }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GvsModelBundleView {
    pub bundle: ModelBundle,
    pub preview: Vec<BoundMeshPreview>,
    pub features: Vec<OtherFeature>,
}

#[tauri::command]
pub async fn gvs_model_bundle(package: String) -> Result<GvsModelBundleView, String> {
    blocking(move || {
        let package = Path::new(&package);
        let bundle = model_bundle::partition(package).map_err(String::from)?;
        let preview = model_bundle::bound_previews(package, &bundle).map_err(String::from)?;
        let features = model_bundle::other_features(package, &bundle).map_err(String::from)?;
        Ok(GvsModelBundleView {
            bundle,
            preview,
            features,
        })
    })
    .await
}

#[tauri::command]
pub async fn gvs_model_bundle_replace_model(package: String, index: usize, source: String) -> Result<usize, String> {
    blocking(move || {
        let bytes = std::fs::read(&source).map_err(|error| format!("{source}: {error}"))?;
        let written = model_bundle::replace_model_member(Path::new(&package), index, &bytes).map_err(String::from)?;
        Ok(written.len())
    })
    .await
}

#[tauri::command]
pub async fn gvs_model_bundle_save_param(
    package: String,
    index: usize,
    row_id: u32,
    column: usize,
    value: Value,
) -> Result<Value, String> {
    blocking(move || {
        model_bundle::save_param_field(Path::new(&package), index, row_id, column, &value).map_err(String::from)?;
        let bundle = model_bundle::partition(Path::new(&package)).map_err(String::from)?;
        bundle
            .members
            .into_iter()
            .find(|member| member.index == index)
            .and_then(|member| member.param_field)
            .map(|field| field.value)
            .ok_or_else(|| format!("member {index} has no param field after save"))
    })
    .await
}

#[tauri::command]
pub async fn gvs_model_bundle_write_motion(package: String, index: usize, final_frame: f32) -> Result<f32, String> {
    blocking(move || {
        model_bundle::write_motion_clip(Path::new(&package), index, final_frame).map_err(String::from)?;
        Ok(final_frame)
    })
    .await
}

#[tauri::command]
pub async fn gvs_model_bundle_replace_other(package: String, index: usize, source: String) -> Result<usize, String> {
    blocking(move || {
        let bytes = std::fs::read(&source).map_err(|error| format!("{source}: {error}"))?;
        let written = model_bundle::replace_other_member(Path::new(&package), index, &bytes).map_err(String::from)?;
        Ok(written.len())
    })
    .await
}

#[tauri::command]
pub async fn gvs_validate_unit_model(
    package: String,
) -> Result<exvs_gvs::model_validation::GvsUnitModelValidation, String> {
    blocking(move || Ok(exvs_gvs::model_validation::validate_unit_model(Path::new(&package)))).await
}

#[tauri::command]
pub async fn gvs_unit_model_repack_targets(
    package: String,
    mod_root: Option<String>,
) -> Result<exvs_ps4_common::packages::RepackTargets, String> {
    blocking(move || {
        exvs_gvs::model_validation::unit_model_repack_targets(
            Path::new(&package),
            mod_root
                .as_deref()
                .filter(|path| !path.trim().is_empty())
                .map(Path::new),
        )
        .map_err(String::from)
    })
    .await
}

#[tauri::command]
pub async fn gvs_repack_unit_model(
    package: String,
    output: Option<String>,
    mod_root: Option<String>,
    source_root: Option<String>,
    protected_packages: Option<Vec<String>>,
) -> Result<exvs_gvs::package::RepackReport, String> {
    blocking(move || {
        let package = Path::new(&package);
        let output = match output.filter(|path| !path.trim().is_empty()) {
            Some(path) => std::path::PathBuf::from(path),
            None => {
                let targets = exvs_gvs::model_validation::unit_model_repack_targets(
                    package,
                    mod_root
                        .as_deref()
                        .filter(|path| !path.trim().is_empty())
                        .map(Path::new),
                )
                .map_err(String::from)?;
                std::path::PathBuf::from(targets.mod_path.unwrap_or(targets.beside))
            }
        };
        let protected_packages = protected_packages
            .unwrap_or_default()
            .into_iter()
            .filter(|path| !path.trim().is_empty())
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>();
        let mod_root_path = mod_root.as_deref().filter(|path| !path.trim().is_empty()).map(PathBuf::from);
        exvs_gvs::model_validation::repack_unit_model_with_mod(
            package,
            &output,
            source_root
                .as_deref()
                .filter(|path| !path.trim().is_empty())
                .map(Path::new),
            &protected_packages,
            mod_root_path.as_deref(),
        )
        .map_err(String::from)
    })
    .await
}
