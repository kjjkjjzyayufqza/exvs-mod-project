//
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
//   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Machine readers start at AGENTS.md (Agent contract).
//

//! Tauri adapter for the GVS character model bundle. Writes stay on the
//! package the caller names; this module does not open the effect or sound
//! archive of a character-id row.

use std::path::Path;

use exvs_gvs::model_bundle::{self, BoundMeshPreview, ModelBundle, OtherFeature};
use serde::Serialize;
use serde_json::Value;

use super::commands::blocking;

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
        Ok(GvsModelBundleView { bundle, preview, features })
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
