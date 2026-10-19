//! Force-only static stage authoring with existing EXVS Mod Project Core APIs.
//! Author/product: kjjkjjzyayufqza / EXVS Mod Project. Local research driver.

use anyhow::{anyhow, bail, Context, Result};
use app_lib::collision_mesh::CollisionTriMesh;
use app_lib::format::plan_param::{write_plan_param, PlanParam};
use app_lib::mbon::stage_port::{collision, info, material, model};
use nutexb::{NutexbFile, NutexbFormat};
use serde::Deserialize;
use serde_json::json;
use ssbh_data::{mesh_data::{MeshData, VectorData}, skel_data::SkelData};
use std::{fs, io::Cursor, path::{Component, Path, PathBuf}};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    output: PathBuf,
    models: Vec<Model>,
    textures: Vec<Texture>,
    surfaces: Vec<Surface>,
    map_hit: Geometry,
    border_hit: Geometry,
    plan: PlanParam,
    graphic_param: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model { folder: String, name: String, label_prefix: String, meshes: Vec<Mesh> }

#[derive(Deserialize)]
struct Mesh {
    name: String, positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>, colors: Vec<[f32; 4]>, indices: Vec<u32>, material: Material,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Material { texture: String, surface: String, double_sided: bool, sky: bool, vertex_opacity: bool }

#[derive(Deserialize)]
struct Texture { dds: PathBuf, name: String, output: String }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Surface { name: String, output: String, rgba: PathBuf, width: u32, height: u32, depth: u32, layers: u32 }

#[derive(Deserialize)]
struct Geometry { vertices: Vec<[f64; 3]>, indices: Vec<u32> }

fn target(root: &Path, relative: &str) -> Result<PathBuf> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty() || relative.components().any(|c| !matches!(c, Component::Normal(_))) {
        bail!("Output must be a nonempty relative path: {}", relative.display());
    }
    Ok(root.join(relative))
}

fn write_file(root: &Path, relative: &str, bytes: &[u8]) -> Result<()> {
    let path = target(root, relative)?;
    fs::create_dir_all(path.parent().context("Output has no parent")?)?;
    fs::write(path, bytes)?;
    Ok(())
}

fn checked_geometry(geometry: Geometry) -> Result<CollisionTriMesh> {
    if geometry.vertices.is_empty() || geometry.indices.is_empty() || geometry.indices.len() % 3 != 0
        || geometry.vertices.iter().flatten().any(|n| !n.is_finite())
        || geometry.indices.iter().any(|&i| i as usize >= geometry.vertices.len()) {
        bail!("Invalid collision geometry");
    }
    Ok(CollisionTriMesh { vertices: geometry.vertices, indices: geometry.indices })
}

pub fn build(request_path: &Path, result_path: &Path) -> Result<()> {
    let request: Request = serde_json::from_slice(&fs::read(request_path)?)?;
    if request.output.exists() { bail!("Preserving existing stage {}", request.output.display()); }
    fs::create_dir_all(&request.output)?;
    let mut model_results = Vec::new();
    for model in request.models {
        if model.name.is_empty() || model.name.contains(['/', '\\']) { bail!("Invalid model name"); }
        let mut meshes = Vec::new();
        for mesh in model.meshes {
            let count = mesh.positions.len();
            if count == 0 || mesh.normals.len() != count || mesh.uvs.len() != count || mesh.colors.len() != count
                || mesh.indices.len() % 3 != 0 || mesh.indices.iter().any(|&i| i as usize >= count)
                || mesh.positions.iter().flatten().chain(mesh.normals.iter().flatten())
                    .chain(mesh.uvs.iter().flatten()).chain(mesh.colors.iter().flatten()).any(|n| !n.is_finite()) {
                bail!("Invalid mesh {}", mesh.name);
            }
            let surface = match mesh.material.surface.as_str() {
                "opaque" => material::Surface::Opaque, "cutout" => material::Surface::Cutout,
                "blend" => material::Surface::Blend, "additive" => material::Surface::Additive,
                other => bail!("Unknown target surface {other}"),
            };
            meshes.push(model::BuiltMesh { name: mesh.name, positions: mesh.positions, normals: mesh.normals,
                uvs: mesh.uvs, colors: mesh.colors, indices: mesh.indices,
                material: Some(material::MaterialKey { texture: mesh.material.texture, surface,
                    double_sided: mesh.material.double_sided, sky: mesh.material.sky,
                    vertex_opacity: mesh.material.vertex_opacity }) });
        }
        let directory = target(&request.output, &model.folder)?;
        fs::create_dir_all(&directory)?;
        let written_meshes = model::write_model(&directory, &model.name, &model.label_prefix, &meshes)
            .map_err(anyhow::Error::msg)?;
        model_results.push(json!({"name": model.name, "folder": model.folder, "meshes": meshes.len(),
            "vertices": meshes.iter().map(|m|m.positions.len()).sum::<usize>(),
            "triangles": meshes.iter().map(|m|m.indices.len()/3).sum::<usize>(), "writtenMeshes": written_meshes}));
    }
    let mut texture_results = Vec::new();
    for texture in request.textures {
        let dds = image_dds::ddsfile::Dds::read(&mut Cursor::new(fs::read(&texture.dds)?))?;
        let converted = NutexbFile::from_dds(&dds, texture.name.clone())?;
        let output = target(&request.output, &texture.output)?;
        fs::create_dir_all(output.parent().context("Texture has no parent")?)?;
        converted.write_to_file(&output)?;
        texture_results.push(json!({"name":texture.name,"output":texture.output,"bytes":fs::metadata(output)?.len()}));
    }
    let mut surface_results = Vec::new();
    for surface in request.surfaces {
        let rgba = fs::read(&surface.rgba)?;
        let expected = u64::from(surface.width) * u64::from(surface.height) * u64::from(surface.depth) * u64::from(surface.layers) * 4;
        if rgba.len() as u64 != expected { bail!("RGBA surface byte count mismatch: {}",surface.name); }
        let converted = NutexbFile::from_surface(nutexb::Surface { width:surface.width, height:surface.height,
            depth:surface.depth, layer_count:surface.layers, mipmap_count:1, image_data:rgba,
            image_format:NutexbFormat::R8G8B8A8Unorm }, surface.name.clone())?;
        let output = target(&request.output, &surface.output)?;
        fs::create_dir_all(output.parent().context("Surface has no parent")?)?;
        converted.write_to_file(output)?;
        surface_results.push(json!({"name":surface.name,"output":surface.output,"dimensions":[surface.width,surface.height,surface.depth],"layers":surface.layers}));
    }
    let manager = collision::havok_filter_manager().map_err(anyhow::Error::msg)?;
    let (map_bytes,map_report) = collision::mesh_to_hkt(&checked_geometry(request.map_hit)?, &manager).map_err(anyhow::Error::msg)?;
    let (border_bytes,border_report) = collision::mesh_to_hkt(&checked_geometry(request.border_hit)?, &manager).map_err(anyhow::Error::msg)?;
    if map_report.source_triangles != map_report.hkt_triangles || border_report.source_triangles != border_report.hkt_triangles {
        bail!("Collision authoring lost source triangles");
    }
    write_file(&request.output,"0/0/base/map_hit.hkt", &map_bytes)?;
    write_file(&request.output,"0/0/info/border_hit.hkt", &border_bytes)?;
    write_file(&request.output,"0/0/info/plan_param.spbin", &write_plan_param(&request.plan))?;
    write_file(&request.output,"0/0/info/placement.csv", info::placement_csv(0,&[]).as_bytes())?;
    write_file(&request.output,"0/0/info/graphic_param.csv", request.graphic_param.as_bytes())?;
    let report = json!({"output":request.output,"models":model_results,"textures":texture_results,
        "surfaces":surface_results,"mapHit":map_report,"borderHit":border_report,"havokFilterManager":manager,
        "plan":request.plan,"placementObjects":0,"donorAssetsRead":false,"runtimeTested":false});
    fs::write(result_path, serde_json::to_vec_pretty(&report)?)?;
    println!("{}",serde_json::to_string(&json!({"mapHit":map_report,"borderHit":border_report,"models":model_results,"runtimeTested":false}))?);
    Ok(())
}

/// Read the *reopened archive's* native binaries and compare them to the request.
pub fn inspect(request_path: &Path, root: &Path, result_path: &Path) -> Result<()> {
    let request: Request = serde_json::from_slice(&fs::read(request_path)?)?;
    let mut files = Vec::new();
    fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() { collect(&path,files)?; } else { files.push(path); }
        }
        Ok(())
    }
    collect(root,&mut files)?;
    let find = |name: &str| -> Result<PathBuf> {
        let matches: Vec<_> = files.iter().filter(|p| p.file_name().is_some_and(|f| f == name)).collect();
        if matches.len() != 1 { bail!("Expected one {name}, found {}",matches.len()); }
        Ok(matches[0].clone())
    };
    let mut summaries = Vec::new();
    for model in &request.models {
        let mesh = MeshData::from_file(find(&format!("{}__maya__.numshb",model.name))?).map_err(|e|anyhow!("{e}"))?;
        if mesh.objects.len() != model.meshes.len() { bail!("Mesh object count changed"); }
        let mut max_error = 0.0f32;
        let mut count = 0;
        for (actual,expected) in mesh.objects.iter().zip(&model.meshes) {
            if actual.name != expected.name || actual.vertex_indices != expected.indices { bail!("Mesh name/topology changed: {}",expected.name); }
            let Some(attribute) = actual.positions.first() else { bail!("Missing positions"); };
            let VectorData::Vector3(positions) = &attribute.data else { bail!("Expected three-component positions"); };
            if positions.len() != expected.positions.len() { bail!("Vertex count changed"); }
            for (a,b) in positions.iter().zip(&expected.positions) {
                for (a,b) in a.to_array().iter().zip(b) { max_error = max_error.max((a-b).abs()); }
            }
            count += positions.len();
        }
        if max_error > 0.005 { bail!("Saved model positions changed by {max_error}"); }
        let skel = SkelData::from_file(find(&format!("{}__maya__.nusktb",model.name))?).map_err(|e|anyhow!("{e}"))?;
        if !skel.bones.is_empty() || fs::metadata(find(&format!("{}.jnttbl",model.name))?)?.len() != 0 { bail!("Static model is not zero-bone"); }
        summaries.push(json!({"name":model.name,"meshes":mesh.objects.len(),"vertices":count,"maxPositionError":max_error,"indicesEqual":true}));
    }
    for texture in &request.textures {
        let actual = NutexbFile::read_from_file(find(&format!("{}.nutexb",texture.name))?)?;
        let source = image_dds::ddsfile::Dds::read(&mut Cursor::new(fs::read(&texture.dds)?))?;
        // The Core's custom VS2 writer stores linear image.data verbatim.
        // deswizzled_data() is the upstream Tegra path and would corrupt this comparison.
        let data = &actual.data;
        if data != &source.data {
            bail!("Texture pixel/mip bytes changed: {}, actual bytes {}, expected bytes {}, first difference {:?}, dimensions {}x{}x{}, format {:?}",
                texture.name,data.len(),source.data.len(),data.iter().zip(&source.data).position(|(a,b)|a!=b),
                actual.footer.width,actual.footer.height,actual.footer.depth,actual.footer.image_format);
        }
    }
    for surface in &request.surfaces {
        let actual = NutexbFile::read_from_file(find(&format!("{}.nutexb",surface.name))?)?;
        if actual.data != fs::read(&surface.rgba)?
            || actual.footer.width != surface.width || actual.footer.height != surface.height
            || actual.footer.depth != surface.depth || actual.footer.layer_count != surface.layers {
            bail!("Generated environment surface changed: {}",surface.name);
        }
    }
    let plan = app_lib::format::plan_param::parse_plan_param(&fs::read(find("plan_param.spbin")?)?).map_err(anyhow::Error::msg)?;
    if plan != request.plan { bail!("Spawn plan changed in archive"); }
    if fs::read(find("placement.csv")?)? != info::placement_csv(0,&[]).as_bytes() { bail!("Foreign placement rows found"); }
    let result = json!({"valid":true,"models":summaries,"sourceTexturePayloadsEqual":request.textures.len(),
        "generatedSurfacesEqual":request.surfaces.len(),"spawnPlanEqual":true,"foreignPlacementRows":0});
    fs::write(result_path,serde_json::to_vec_pretty(&result)?)?;
    println!("{}",serde_json::to_string(&result)?);
    Ok(())
}
