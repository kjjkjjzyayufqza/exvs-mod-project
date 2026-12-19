//! Force-only static stage authoring with existing EXVS Mod Project Core APIs.
//! Author/product: kjjkjjzyayufqza / EXVS Mod Project. Local research driver.

use anyhow::{anyhow, bail, Context, Result};
use app_lib::collision_mesh::CollisionTriMesh;
use app_lib::format::plan_param::{write_plan_param, PlanParam};
use app_lib::mbon::stage_port::{collision, info, material, model, uv_scroll};
use image_dds::ddsfile::Dds;
use image_dds::{ImageFormat, Mipmaps, Quality, SurfaceRgba8};
use nutexb::{NutexbFile, NutexbFormat};
use rayon::prelude::*;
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
    /// Color textures given as PNG files (sources that ship no DDS).
    images: Vec<Image>,
    surfaces: Vec<Surface>,
    map_hit: Geometry,
    border_hit: Geometry,
    plan: PlanParam,
    /// Over Boost stage whose `info/` fog, light and post-effect files are copied.
    info_template: PathBuf,
    graphic_param: String,
    effect_files: Vec<EffectFile>,
    effect_rows: Vec<EffectPlacement>,
}

/// Info files the port writes itself; everything else in the template `info/` is copied.
const AUTHORED_INFO_FILES: [&str; 4] = ["placement.csv", "plan_param.spbin", "border_hit.hkt", "graphic_param.csv"];

/// One file of the stage's own effect package, written under `0/1/`.
#[derive(Deserialize)]
struct EffectFile { source: PathBuf, output: String }

#[derive(Deserialize)]
struct EffectPlacement { id: String, position: [f32; 3], rotation: [f32; 3], scale: [f32; 3] }

const EFFECT_FOLDER_PREFIX: &str = "0/1/";

/// `material_animation`: looping `TexcoordTranslate` keys for some of the model's materials,
/// written as `<model>__nust__.nuanmb` (absent: the model does not animate its materials).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model { folder: String, name: String, label_prefix: String, meshes: Vec<Mesh>, material_animation: Option<MaterialAnimation> }

#[derive(Deserialize)]
struct MaterialAnimation { frames: u32, tracks: Vec<MaterialTrack> }

/// One material (the same fields as a mesh material) and its keys `[frame, tu, tv]`.
#[derive(Deserialize)]
struct MaterialTrack { material: Material, keys: Vec<(u16, f32, f32)> }

#[derive(Deserialize)]
struct Mesh {
    name: String, positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>, colors: Vec<[f32; 4]>, indices: Vec<u32>, material: Material,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Material { texture: String, surface: String, double_sided: bool, sky: bool, vertex_opacity: bool }

/// `sky_gain_one`: the texture of an opaque sky dome, whose alpha OB reads as intensity.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Texture { dds: PathBuf, name: String, output: String, sky_gain_one: bool }

/// A color texture given as a PNG: BC3 sRGB with every mip generated from the base image, or,
/// for an opaque sky dome (`sky_gain_one`), RGBA8 sRGB with alpha 0 (gain one) and generated mips.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Image { png: PathBuf, name: String, output: String, sky_gain_one: bool }

/// A color texture given as raw RGBA8 (one mip), stored as sRGB like the DDS textures.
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

/// Every row must name an EFXBN of the request, by the lower-case stem the game hashes.
fn checked_effect_rows(files: &[EffectFile], rows: &[EffectPlacement]) -> Result<Vec<info::EffectRow>> {
    let mut effects = std::collections::BTreeSet::new();
    for file in files {
        if !file.output.starts_with(EFFECT_FOLDER_PREFIX) {
            bail!("Effect file must live under {EFFECT_FOLDER_PREFIX}: {}", file.output);
        }
        let path = Path::new(&file.output);
        if path.extension().is_some_and(|e| e == "efxbn") {
            let stem = path.file_stem().and_then(|s| s.to_str()).context("Effect has no UTF-8 stem")?;
            effects.insert(stem.to_ascii_lowercase());
        }
    }
    rows.iter().map(|row| {
        if row.id.is_empty() || !row.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            bail!("Invalid effect id {:?}", row.id);
        }
        if !effects.contains(&row.id.to_ascii_lowercase()) {
            bail!("Effect row {} names no EFXBN of the request", row.id);
        }
        if row.position.iter().chain(&row.rotation).chain(&row.scale).any(|n| !n.is_finite()) {
            bail!("Effect row {} has a non-finite transform", row.id);
        }
        Ok(info::EffectRow { effect_id: row.id.clone(), position: row.position, rotation: row.rotation, scale: row.scale })
    }).collect()
}

fn read_dds(path: &Path) -> Result<Dds> {
    Dds::read(&mut Cursor::new(fs::read(path)?)).with_context(|| format!("DDS {}", path.display()))
}

/// Every authored mip of a 2D texture as RGBA8 with alpha 0. OB sky domes multiply RGB by
/// `(1 + 2 * alpha)^3`; alpha 0 shows the texture at gain one.
fn sky_gain_one_rgba(dds: &Dds) -> Result<Vec<u8>> {
    if dds.get_depth() != 1 || dds.get_num_array_layers() != 1 {
        bail!("Sky texture must be a single 2D image");
    }
    let mut rgba = Vec::new();
    for mip in 0..dds.get_num_mipmap_levels() {
        let image = image_dds::image_from_dds(dds, mip)?;
        rgba.extend(image.into_raw().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 0]));
    }
    Ok(rgba)
}

fn texture_nutexb(texture: &Texture) -> Result<NutexbFile> {
    let dds = read_dds(&texture.dds)?;
    if !texture.sky_gain_one {
        return Ok(NutexbFile::from_dds(&dds, texture.name.clone())?);
    }
    Ok(NutexbFile::from_surface(nutexb::Surface { width: dds.get_width(), height: dds.get_height(), depth: 1,
        layer_count: 1, mipmap_count: dds.get_num_mipmap_levels(), image_data: sky_gain_one_rgba(&dds)?,
        image_format: NutexbFormat::R8G8B8A8Srgb }, texture.name.clone())?)
}

/// Template `info/` files the port copies, as paths relative to the info folder.
fn template_info_files(template: &info::TemplateStage) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(root, &path, files)?;
            } else if !AUTHORED_INFO_FILES.iter().any(|name| path.file_name().is_some_and(|f| f.eq_ignore_ascii_case(name))) {
                files.push(path.strip_prefix(root)?.to_path_buf());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(&template.info_dir(), &template.info_dir(), &mut files)?;
    if files.is_empty() { bail!("Template {} has no environment files", template.root.display()); }
    files.sort();
    Ok(files)
}

fn checked_mesh(mesh: Mesh) -> Result<model::BuiltMesh> {
    let count = mesh.positions.len();
    if count == 0 || mesh.normals.len() != count || mesh.uvs.len() != count || mesh.colors.len() != count
        || mesh.indices.len() % 3 != 0 || mesh.indices.iter().any(|&i| i as usize >= count)
        || mesh.positions.iter().flatten().chain(mesh.normals.iter().flatten())
            .chain(mesh.uvs.iter().flatten()).chain(mesh.colors.iter().flatten()).any(|n| !n.is_finite()) {
        bail!("Invalid mesh {}", mesh.name);
    }
    let material = material_key(&mesh.material)?;
    Ok(model::BuiltMesh { name: mesh.name, positions: mesh.positions, normals: mesh.normals,
        uvs: mesh.uvs, colors: mesh.colors, indices: mesh.indices, material: Some(material) })
}

fn material_key(request: &Material) -> Result<material::MaterialKey> {
    let surface = match request.surface.as_str() {
        "opaque" => material::Surface::Opaque, "cutout" => material::Surface::Cutout,
        "blend" => material::Surface::Blend, "additive" => material::Surface::Additive,
        other => bail!("Unknown target surface {other}"),
    };
    Ok(material::MaterialKey { texture: request.texture.clone(), surface, double_sided: request.double_sided,
        sky: request.sky, vertex_opacity: request.vertex_opacity, scroll: None })
}

/// `<model>__nust__.nuanmb` of the requested tracks, each bound to the one written material
/// label whose key equals its material.
fn material_animation_bytes(model_name: &str, animation: &MaterialAnimation,
    labels: &[(String, material::MaterialKey)]) -> Result<Vec<u8>> {
    let mut tracks = Vec::with_capacity(animation.tracks.len());
    for track in &animation.tracks {
        let key = material_key(&track.material)?;
        if !material::recipe_has_uv_transform(&key) {
            bail!("{model_name}: material {} ({}) has no DiffuseUvTransform to animate", key.texture, track.material.surface);
        }
        let matching: Vec<&String> = labels.iter().filter(|(_, written)| *written == key).map(|(label, _)| label).collect();
        if matching.len() != 1 {
            bail!("{model_name}: animated material {} ({}) matches {} written materials", key.texture, track.material.surface, matching.len());
        }
        if tracks.iter().any(|(label, _): &(String, Vec<(u16, [f32; 2])>)| label == matching[0]) {
            bail!("{model_name}: material {} is animated twice", matching[0]);
        }
        tracks.push((matching[0].clone(), track.keys.iter().map(|&(frame, u, v)| (frame, [u, v])).collect()));
    }
    uv_scroll::keyed_material_animation(model_name, animation.frames, &tracks).map_err(anyhow::Error::msg)
}

fn write_request_model(root: &Path, model: Model) -> Result<serde_json::Value> {
    if model.name.is_empty() || model.name.contains(['/', '\\']) { bail!("Invalid model name"); }
    let meshes = model.meshes.into_iter().map(checked_mesh).collect::<Result<Vec<_>>>()?;
    let directory = target(root, &model.folder)?;
    fs::create_dir_all(&directory)?;
    let written = model::write_model(&directory, &model.name, &model.label_prefix, &meshes)
        .map_err(anyhow::Error::msg)?;
    let animated = match &model.material_animation {
        Some(animation) => {
            let path = directory.join(format!("{}__nust__.nuanmb", model.name));
            if path.exists() { bail!("{} already has a material animation", model.name); }
            fs::write(&path, material_animation_bytes(&model.name, animation, &written.materials)?)?;
            animation.tracks.len()
        }
        None => 0,
    };
    Ok(json!({"name": model.name, "folder": model.folder, "meshes": meshes.len(),
        "vertices": meshes.iter().map(|m|m.positions.len()).sum::<usize>(),
        "triangles": meshes.iter().map(|m|m.indices.len()/3).sum::<usize>(), "writtenMeshes": written.meshes,
        "animatedMaterials": animated}))
}

fn image_nutexb(image: &Image) -> Result<NutexbFile> {
    let mut rgba = image_dds::image::open(&image.png).with_context(|| format!("PNG {}", image.png.display()))?.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width % 4 != 0 || height % 4 != 0 {
        bail!("{}: {width}x{height} is not a multiple of 4", image.png.display());
    }
    let (format, nutexb_format) = if image.sky_gain_one {
        rgba.pixels_mut().for_each(|pixel| pixel[3] = 0);
        (ImageFormat::Rgba8UnormSrgb, NutexbFormat::R8G8B8A8Srgb)
    } else {
        (ImageFormat::BC3RgbaUnormSrgb, NutexbFormat::BC3Srgb)
    };
    let encoded = SurfaceRgba8 { width, height, depth: 1, layers: 1, mipmaps: 1, data: rgba.as_raw().as_slice() }
        .encode(format, Quality::Normal, Mipmaps::GeneratedAutomatic)
        .with_context(|| format!("encode {}", image.png.display()))?;
    Ok(NutexbFile::from_surface(nutexb::Surface { width, height, depth: 1, layer_count: 1,
        mipmap_count: encoded.mipmaps, image_data: encoded.data, image_format: nutexb_format }, image.name.clone())?)
}

fn write_image(root: &Path, image: &Image) -> Result<serde_json::Value> {
    let converted = image_nutexb(image)?;
    let output = target(root, &image.output)?;
    fs::create_dir_all(output.parent().context("Image has no parent")?)?;
    converted.write_to_file(&output)?;
    Ok(json!({"name": image.name, "output": image.output, "skyGainOne": image.sky_gain_one,
        "mips": converted.footer.mipmap_count, "bytes": fs::metadata(output)?.len()}))
}

fn write_texture(root: &Path, texture: &Texture) -> Result<serde_json::Value> {
    let converted = texture_nutexb(texture)?;
    let output = target(root, &texture.output)?;
    fs::create_dir_all(output.parent().context("Texture has no parent")?)?;
    converted.write_to_file(&output)?;
    Ok(json!({"name":texture.name,"output":texture.output,"skyGainOne":texture.sky_gain_one,
        "bytes":fs::metadata(output)?.len()}))
}

fn write_surface(root: &Path, surface: Surface) -> Result<serde_json::Value> {
    let rgba = fs::read(&surface.rgba)?;
    let expected = u64::from(surface.width) * u64::from(surface.height) * u64::from(surface.depth) * u64::from(surface.layers) * 4;
    if rgba.len() as u64 != expected { bail!("RGBA surface byte count mismatch: {}",surface.name); }
    let converted = NutexbFile::from_surface(nutexb::Surface { width:surface.width, height:surface.height,
        depth:surface.depth, layer_count:surface.layers, mipmap_count:1, image_data:rgba,
        image_format:NutexbFormat::R8G8B8A8Srgb }, surface.name.clone())?;
    let output = target(root, &surface.output)?;
    fs::create_dir_all(output.parent().context("Surface has no parent")?)?;
    converted.write_to_file(output)?;
    Ok(json!({"name":surface.name,"output":surface.output,"dimensions":[surface.width,surface.height,surface.depth],"layers":surface.layers}))
}

pub fn build(request_path: &Path, result_path: &Path) -> Result<()> {
    let request: Request = serde_json::from_slice(&fs::read(request_path)?)?;
    if request.output.exists() { bail!("Preserving existing stage {}", request.output.display()); }
    let effect_rows = checked_effect_rows(&request.effect_files, &request.effect_rows)?;
    fs::create_dir_all(&request.output)?;
    let manager = collision::havok_filter_manager().map_err(anyhow::Error::msg)?;
    let (map_hit, border_hit) = (checked_geometry(request.map_hit)?, checked_geometry(request.border_hit)?);
    let root = request.output.as_path();
    // Models, textures, images, surfaces and both collisions are independent files: write them in parallel.
    let (model_results, ((texture_results, image_results), (surface_results, (map, border)))) = rayon::join(
        || request.models.into_par_iter().map(|model| write_request_model(root, model)).collect::<Result<Vec<_>>>(),
        || rayon::join(
            || rayon::join(
                || request.textures.par_iter().map(|texture| write_texture(root, texture)).collect::<Result<Vec<_>>>(),
                || request.images.par_iter().map(|image| write_image(root, image)).collect::<Result<Vec<_>>>(),
            ),
            || rayon::join(
                || request.surfaces.into_par_iter().map(|surface| write_surface(root, surface)).collect::<Result<Vec<_>>>(),
                || rayon::join(|| collision::mesh_to_hkt(&map_hit, &manager), || collision::mesh_to_hkt(&border_hit, &manager)),
            ),
        ),
    );
    let (model_results, texture_results, image_results, surface_results) =
        (model_results?, texture_results?, image_results?, surface_results?);
    let (map_bytes, map_report) = map.map_err(anyhow::Error::msg)?;
    let (border_bytes, border_report) = border.map_err(anyhow::Error::msg)?;
    if map_report.source_triangles != map_report.hkt_triangles || border_report.source_triangles != border_report.hkt_triangles {
        bail!("Collision authoring lost source triangles");
    }
    write_file(&request.output,"0/0/base/map_hit.hkt", &map_bytes)?;
    write_file(&request.output,"0/0/info/border_hit.hkt", &border_bytes)?;
    write_file(&request.output,"0/0/info/plan_param.spbin", &write_plan_param(&request.plan))?;
    write_file(&request.output,"0/0/info/placement.csv", info::placement_csv_with_effects(0,&[],&effect_rows).as_bytes())?;
    write_file(&request.output,"0/0/info/graphic_param.csv", request.graphic_param.as_bytes())?;
    let template = info::TemplateStage::new(&request.info_template).map_err(anyhow::Error::msg)?;
    let template_files = template_info_files(&template)?;
    for relative in &template_files {
        let output = target(&request.output, "0/0/info")?.join(relative);
        fs::create_dir_all(output.parent().context("Info file has no parent")?)?;
        fs::copy(template.info_dir().join(relative), &output)?;
    }
    for file in &request.effect_files {
        write_file(&request.output, &file.output, &fs::read(&file.source).with_context(|| format!("Effect source {}", file.source.display()))?)?;
    }
    let report = json!({"output":request.output,"models":model_results,"textures":texture_results,
        "images":image_results,"surfaces":surface_results,"mapHit":map_report,"borderHit":border_report,"havokFilterManager":manager,
        "plan":request.plan,"placementObjects":0,"effectFiles":request.effect_files.len(),
        "effectRows":effect_rows.len(),"infoTemplate":request.info_template,"templateInfoFiles":template_files,
        "runtimeTested":false});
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
        // The extractor names the joint table and the material animation of a stage model by
        // item index (`<n>.bin`), as in shipped stages (203stage203 base: 437.bin, 446.bin).
        let folder = find(&format!("{}__maya__.numshb",model.name))?.parent().context("Model has no folder")?.to_path_buf();
        let animation_name = format!("{}__nust__.nuanmb", model.name);
        let jnttbl_name = format!("{}.jnttbl", model.name);
        let unnamed: Vec<&PathBuf> = files.iter().filter(|p| p.parent() == Some(folder.as_path())
            && (p.extension().is_some_and(|e| e == "bin") || p.file_name().is_some_and(|f| f == jnttbl_name.as_str() || f == animation_name.as_str())))
            .collect();
        let sizes = unnamed.iter().map(|p| Ok((*p, fs::metadata(p)?.len()))).collect::<Result<Vec<_>>>()?;
        let joint_tables = sizes.iter().filter(|(_, size)| *size == 0).count();
        let animations: Vec<&PathBuf> = sizes.iter().filter(|(_, size)| *size != 0).map(|(path, _)| *path).collect();
        if !skel.bones.is_empty() || joint_tables != 1 { bail!("Static model {} is not zero-bone with one empty joint table", model.name); }
        let animated = match &model.material_animation {
            Some(animation) => {
                if animations.len() != 1 { bail!("{} holds {} material animations", model.name, animations.len()); }
                let packed = fs::read(animations[0])?;
                let built = fs::read(target(&request.output, &model.folder)?.join(&animation_name))?;
                if packed != built { bail!("Material animation of {} changed in archive", model.name); }
                let (tracks, _, _) = uv_scroll::validate_material_animation(&packed).map_err(anyhow::Error::msg)?;
                if tracks != animation.tracks.len() { bail!("{} animates {tracks} materials, not {}", model.name, animation.tracks.len()); }
                tracks
            }
            None => {
                if !animations.is_empty() { bail!("{} holds an unrequested material animation", model.name); }
                0
            }
        };
        summaries.push(json!({"name":model.name,"meshes":mesh.objects.len(),"vertices":count,"maxPositionError":max_error,
            "indicesEqual":true,"animatedMaterials":animated}));
    }
    for image in &request.images {
        let actual = NutexbFile::read_from_file(find(&format!("{}.nutexb", image.name))?)?;
        let expected = image_nutexb(image)?;
        if actual.data != expected.data || actual.footer.image_format != expected.footer.image_format
            || actual.footer.mipmap_count != expected.footer.mipmap_count {
            bail!("PNG texture changed in archive: {}", image.name);
        }
    }
    for texture in &request.textures {
        let actual = NutexbFile::read_from_file(find(&format!("{}.nutexb",texture.name))?)?;
        let source = read_dds(&texture.dds)?;
        let expected = if texture.sky_gain_one { sky_gain_one_rgba(&source)? } else { source.data };
        // The Core's custom VS2 writer stores linear image.data verbatim.
        // deswizzled_data() is the upstream Tegra path and would corrupt this comparison.
        let data = &actual.data;
        if data != &expected {
            bail!("Texture pixel/mip bytes changed: {}, actual bytes {}, expected bytes {}, first difference {:?}, dimensions {}x{}x{}, format {:?}",
                texture.name,data.len(),expected.len(),data.iter().zip(&expected).position(|(a,b)|a!=b),
                actual.footer.width,actual.footer.height,actual.footer.depth,actual.footer.image_format);
        }
    }
    if fs::read(find("graphic_param.csv")?)? != request.graphic_param.as_bytes() {
        bail!("graphic_param.csv differs from the request");
    }
    let template = info::TemplateStage::new(&request.info_template).map_err(anyhow::Error::msg)?;
    let template_files = template_info_files(&template)?;
    for relative in &template_files {
        let name = relative.file_name().and_then(|n| n.to_str()).context("Template file has no UTF-8 name")?;
        if fs::read(find(name)?)? != fs::read(template.info_dir().join(relative))? {
            bail!("Template info file changed in archive: {}", relative.display());
        }
    }
    for surface in &request.surfaces {
        let actual = NutexbFile::read_from_file(find(&format!("{}.nutexb",surface.name))?)?;
        if actual.data != fs::read(&surface.rgba)?
            || actual.footer.width != surface.width || actual.footer.height != surface.height
            || actual.footer.depth != surface.depth || actual.footer.layer_count != surface.layers {
            bail!("RGBA surface texture changed: {}",surface.name);
        }
    }
    let plan = app_lib::format::plan_param::parse_plan_param(&fs::read(find("plan_param.spbin")?)?).map_err(anyhow::Error::msg)?;
    if plan != request.plan { bail!("Spawn plan changed in archive"); }
    let effect_rows = checked_effect_rows(&request.effect_files, &request.effect_rows)?;
    if fs::read(find("placement.csv")?)? != info::placement_csv_with_effects(0,&[],&effect_rows).as_bytes() {
        bail!("Placement rows differ from the request");
    }
    // Reopened effect files carry index names, so they are matched by content.
    let effect_root = root.join("0").join("1");
    let mut effect_payloads = files.iter().filter(|p| p.starts_with(&effect_root))
        .map(fs::read).collect::<std::io::Result<Vec<_>>>()?;
    for file in &request.effect_files {
        let expected = fs::read(&file.source)?;
        let Some(position) = effect_payloads.iter().position(|bytes| *bytes == expected) else {
            bail!("Effect file missing or changed in archive: {}", file.output);
        };
        effect_payloads.swap_remove(position);
    }
    let result = json!({"valid":true,"models":summaries,"sourceTexturePayloadsEqual":request.textures.len(),"pngTexturesEqual":request.images.len(),
        "generatedSurfacesEqual":request.surfaces.len(),"templateInfoFilesEqual":template_files.len(),
        "graphicParamEqual":true,"spawnPlanEqual":true,"foreignPlacementRows":0,
        "effectFilesEqual":request.effect_files.len(),"effectRowsEqual":effect_rows.len()});
    fs::write(result_path,serde_json::to_vec_pretty(&result)?)?;
    println!("{}",serde_json::to_string(&result)?);
    Ok(())
}
