//! Local static-map sample driver for EXVS Mod Project by kjjkjjzyayufqza.
//! Calls the existing Core converters; game inputs and outputs remain local.

use anyhow::{anyhow, bail, Context, Result};
use app_lib::format::fhm2d_stage::extract_stage_fhm2d_to_folder_impl;
use app_lib::ssbh_dae::{convert_dae_file, DaeConvertConfig, ModlEntryConfig, UpAxisConversion};
use nutexb::NutexbFile;
use serde::Deserialize;
use serde_json::json;
use ssbh_data::prelude::*;
use std::{fs, io::Cursor, path::Path};

mod force_pure;

#[derive(Deserialize)]
struct TextureRequest {
    dds: String,
    name: String,
    output: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConvertRequest {
    dae: String,
    output: String,
    base: String,
    template_model: String,
    scale: f32,
    up_axis: String,
    flip_uv: bool,
    mappings: Vec<ModlEntryConfig>,
    nust: MatlData,
    maya: MatlData,
    textures: Vec<TextureRequest>,
}

fn convert(request_path: &Path, result_path: &Path) -> Result<()> {
    let request: ConvertRequest = serde_json::from_slice(&fs::read(request_path)?)?;
    if !request.scale.is_finite() || request.scale <= 0.0 {
        bail!("Scale must be finite and positive");
    }
    if request.base.is_empty() || request.base.contains(['/', '\\']) {
        bail!("Base filename must be a single nonempty name");
    }
    let output = Path::new(&request.output);
    if output.exists() {
        bail!("Preserving existing conversion directory {}", output.display());
    }
    let axis = match request.up_axis.as_str() {
        "none" => UpAxisConversion::NoConversion,
        "y_up" => UpAxisConversion::YUp,
        "z_up" => UpAxisConversion::ZUp,
        other => bail!("Unknown axis option {other}"),
    };
    fs::create_dir(output)?;
    let config = DaeConvertConfig {
        output_directory: output.to_path_buf(),
        base_filename: request.base.clone(),
        scale_factor: request.scale,
        up_axis_conversion: axis,
        flip_uv: request.flip_uv,
        modl_entries: request.mappings,
        ..DaeConvertConfig::default()
    };
    let (_, stats) = convert_dae_file(Path::new(&request.dae), &config)?;
    let base = &request.base;
    let model_path = output.join(format!("{base}.numdlb"));
    let generated = ModlData::from_file(&model_path).map_err(|e| anyhow!("{e}"))?;
    let mut model = ModlData::from_file(&request.template_model).map_err(|e| anyhow!("{e}"))?;
    model.entries = generated.entries;
    model.write_to_file(&model_path)?;
    let mesh_path = output.join(format!("{base}__maya__.numshb"));
    let skel_path = output.join(format!("{base}__maya__.nusktb"));
    fs::rename(output.join(format!("{base}.numshb")), &mesh_path)?;
    fs::rename(output.join(format!("{base}.nusktb")), &skel_path)?;
    request.nust.write_to_file(output.join(format!("{base}__nust__.numatb")))?;
    request.maya.write_to_file(output.join(format!("{base}__maya__.numatb")))?;
    let bones = SkelData::from_file(&skel_path).map_err(|e| anyhow!("{e}"))?.bones.len();
    if bones != 0 {
        bail!("This static stage sample requires a zero-bone skeleton");
    }
    // The existing stage model validator requires the native zero-byte joint file.
    fs::write(output.join(format!("{base}.jnttbl")), [])?;
    let labels: std::collections::HashSet<_> = request.nust.entries.iter()
        .map(|entry| entry.material_label.as_str()).collect();
    for entry in &model.entries {
        if !labels.contains(entry.material_label.as_str()) {
            bail!("Unresolved runtime material {}", entry.material_label);
        }
    }
    let mut texture_results = Vec::new();
    for texture in request.textures {
        let texture_path = Path::new(&texture.output);
        if texture_path.exists() {
            bail!("Preserving existing texture {}", texture_path.display());
        }
        fs::create_dir_all(texture_path.parent().context("Texture has no parent")?)?;
        let dds = image_dds::ddsfile::Dds::read(&mut Cursor::new(fs::read(&texture.dds)?))?;
        let nutexb = NutexbFile::from_dds(&dds, texture.name.clone())?;
        nutexb.write_to_file(texture_path)?;
        texture_results.push(json!({"name": texture.name, "path": texture.output,
            "bytes": fs::metadata(texture_path)?.len()}));
    }
    let reloaded_mesh = MeshData::from_file(mesh_path).map_err(|e| anyhow!("{e}"))?;
    let result = json!({"ssbhGenerated": true, "stats": stats, "bones": bones, "jnttblBytes": 0,
        "savedMeshObjects": reloaded_mesh.objects.len(), "materialEntries": request.nust.entries.len(),
        "textures": texture_results, "collisionGenerated": false, "runtimeTested": false,
        "templateReferencePolicy": "Preserve original donor MODL reference conventions; replace entries only"});
    fs::write(result_path, serde_json::to_vec_pretty(&result)?)?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

fn reopen(archive: &Path, output: &Path, result_path: &Path) -> Result<()> {
    if output.exists() {
        bail!("Extraction requires a fresh directory: {}", output.display());
    }
    fs::create_dir_all(output)?;
    let result = extract_stage_fhm2d_to_folder_impl(
        archive.to_str().context("Archive path is not UTF-8")?,
        output.to_str().context("Output path is not UTF-8")?,
    ).map_err(anyhow::Error::msg)?;
    fs::write(result_path, serde_json::to_vec_pretty(&result)?)?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

fn normalize_sky(path: &Path, result_path: &Path) -> Result<()> {
    let mut mesh = MeshData::from_file(path).map_err(|e| anyhow!("{e}"))?;
    let before: Vec<_> = mesh.objects.iter().map(|o| json!({"name": o.name,
        "sortBias": o.sort_bias, "disableDepthTest": o.disable_depth_test,
        "disableDepthWrite": o.disable_depth_write})).collect();
    for object in &mut mesh.objects {
        object.sort_bias = 510;
        object.disable_depth_test = true;
    }
    mesh.write_to_file(path)?;
    fs::write(result_path, serde_json::to_vec_pretty(&json!({"before": before,
        "sortBias": 510, "disableDepthTest": true, "policy": "Existing Core stage audit sky-pass policy"}))?)?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("pure") if args.len() == 4 => force_pure::build(Path::new(&args[2]), Path::new(&args[3])),
        Some("inspect-pure") if args.len() == 5 => force_pure::inspect(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4])),
        Some("convert") if args.len() == 4 => convert(Path::new(&args[2]), Path::new(&args[3])),
        Some("reopen") if args.len() == 5 => reopen(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4])),
        Some("normalize-sky") if args.len() == 4 => normalize_sky(Path::new(&args[2]), Path::new(&args[3])),
        _ => Err(anyhow!("Usage: force_stage_sample pure REQUEST_JSON RESULT_JSON | inspect-pure REQUEST_JSON STAGE_ROOT RESULT_JSON | convert REQUEST_JSON RESULT_JSON | reopen ARCHIVE OUTPUT_DIR RESULT_JSON | normalize-sky MESH RESULT_JSON")),
    }
}
