// AI notice: read AGENTS.md before editing. Author kjjkjjzyayufqza.
// Product EXVS Mod Project. PolyForm Shield 1.0.0.
// This example only packs the AGE-2 body_px folder inside this tree.

//! Convert the exported body_px FBX into the AGE-2 character model folder.
//!
//! Debug only:
//!   cargo run --manifest-path src-tauri/Cargo.toml --example pack_body_px

use std::fs;
use std::path::{Path, PathBuf};

use app_lib::nutexb_lib::{
    card_icon_replace_from_png_with_dds_format, export_nutexb_to_png,
};
use app_lib::ssbh_dae::{
    convert_import_scene_file, parse_fbx_file, DaeConvertConfig, ImportBoneInfluence, ImportMesh,
    ImportVertexWeight, ModlEntryConfig, UpAxisConversion,
};
use ssbh_data::hlpb_data::HlpbData;
use ssbh_data::matl_data::{MatlData, MatlEntryData, ParamId, TextureParam};
use ssbh_data::modl_data::ModlData;
use ssbh_data::prelude::SkelData;

const FBX: &str = r"D:\output\exvs2\gundam_age2\033gndage_002gnage2_001_body_px.fbx";
const PACK: &str = r"E:\XB\mod\002chara\033gndage_002gnage2_001";
const STEM: &str = "033gndage_002gnage2_001_body_px";
const TEX_PNG_DIR: &str = r"E:\research\blender\phoenix\textures";
const PHOENIX_MATERIAL: &str = "PHX_hg.002";
const SHIN_BONES: &[&str] = &["ATH_S_SUNEL", "ATH_S_SUNER"];

struct PhoenixNutexb {
    stem: &'static str,
    png: &'static str,
    format: &'static str,
}

const PHOENIX_NUTEXB: &[PhoenixNutexb] = &[
    PhoenixNutexb {
        stem: "phx_hg_basecolor",
        png: "phx_hg_basecolor.png",
        format: "BC7RgbaUnormSrgb",
    },
    PhoenixNutexb {
        stem: "phx_hg_specular",
        png: "phx_hg_specular.png",
        format: "BC7RgbaUnormSrgb",
    },
    PhoenixNutexb {
        stem: "phx_hg_diffuse",
        png: "phx_hg_diffuse.png",
        format: "BC7RgbaUnormSrgb",
    },
    PhoenixNutexb {
        stem: "phx_hg_normal",
        png: "phx_hg_normal.png",
        format: "BC7RgbaUnorm",
    },
    PhoenixNutexb {
        stem: "phx_hg_metallic",
        png: "phx_hg_metallic.png",
        format: "BC7RgbaUnorm",
    },
    PhoenixNutexb {
        stem: "phx_hg_ambientocclusion",
        png: "phx_hg_ambientocclusion.png",
        format: "BC4RUnorm",
    },
    PhoenixNutexb {
        stem: "phx_hg_roughness",
        png: "phx_hg_roughness.png",
        format: "BC4RUnorm",
    },
    PhoenixNutexb {
        stem: "phx_hg_roughnessandmask",
        png: "phx_hg_roughnessandmask.png",
        format: "BC7RgbaUnorm",
    },
    PhoenixNutexb {
        stem: "phx_hg_emissive",
        png: "phx_hg_emissive.png",
        format: "BC7RgbaUnormSrgb",
    },
];

fn main() {
    let textures_only = std::env::args().any(|arg| arg == "--textures-only");
    let export_ref = std::env::args().any(|arg| arg == "--export-ref");
    let result = if export_ref {
        export_age2_reference()
    } else if textures_only {
        apply_phoenix_textures()
    } else {
        run()
    };
    if let Err(err) = result {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let pack = PathBuf::from(PACK);
    let model_dir = pack
        .join("models")
        .join(STEM);
    fs::create_dir_all(&model_dir).map_err(|e| e.to_string())?;
    let staging = std::env::temp_dir().join("age2_body_px_ssbh");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;

    let mut scene = parse_fbx_file(Path::new(FBX)).map_err(|e| e.to_string())?;
    eprintln!(
        "fbx meshes={} bones={} up={:?}",
        scene.meshes.len(),
        scene.bones.len(),
        scene.up_axis
    );
    split_phoenix_shins(&mut scene.meshes);
    let mut labels = Vec::new();
    let mut modl_entries = Vec::new();
    for mesh in &scene.meshes {
        if mesh.vertices.is_empty() {
            continue;
        }
        let label = material_label(mesh);
        if !labels.iter().any(|existing| existing == &label) {
            labels.push(label.clone());
        }
        eprintln!("mesh {} material {}", mesh.name, label);
        modl_entries.push(ModlEntryConfig {
            mesh_object_name: mesh.name.clone(),
            mesh_object_subindex: 0,
            material_label: label,
        });
    }
    if modl_entries.is_empty() {
        return Err("FBX has no mesh geometry".to_string());
    }

    let config = DaeConvertConfig {
        output_directory: staging.clone(),
        base_filename: format!("{STEM}__maya__"),
        scale_factor: 1.0,
        up_axis_conversion: UpAxisConversion::YUp,
        flip_uv: true,
        include_geometry_names: Vec::new(),
        write_numdlb: true,
        write_numshb: true,
        write_nusktb: true,
        modl_entries,
    };
    let (files, stats) =
        convert_import_scene_file(scene, &config).map_err(|e| e.to_string())?;
    let skel_path = files
        .nusktb_path
        .ok_or_else(|| "converter did not write a skeleton".to_string())?;
    let skel = SkelData::from_file(&skel_path).map_err(|e| e.to_string())?;
    if !skel.bones.iter().any(|bone| bone.name == "MUNE1") {
        return Err("Converted skeleton has no MUNE1. Refusing to install.".to_string());
    }
    install_converted(&staging, &model_dir, &skel_path, &labels, stats.mesh_objects)?;
    Ok(())
}

fn material_label(mesh: &ImportMesh) -> String {
    mesh.material_name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "pbr1Mtl".to_string())
}

fn uses_phoenix_atlas(label: &str) -> bool {
    label.to_ascii_lowercase().contains("phx")
}

fn split_phoenix_shins(meshes: &mut Vec<ImportMesh>) {
    let mut extra = Vec::new();
    for mesh in meshes.iter_mut() {
        if material_label(mesh) != "pbr1Mtl" {
            continue;
        }
        let Some(split) = take_shin_triangles(mesh) else {
            continue;
        };
        eprintln!(
            "split {} shin triangles into {} ({} verts)",
            split.indices.len() / 3,
            split.name,
            split.vertices.len()
        );
        extra.push(split);
    }
    meshes.extend(extra);
}

fn take_shin_triangles(mesh: &mut ImportMesh) -> Option<ImportMesh> {
    let dominant = dominant_bones(mesh);
    let mut shin_indices = Vec::new();
    let mut body_indices = Vec::new();
    for triangle in mesh.indices.chunks_exact(3) {
        let phoenix = triangle.iter().all(|index| {
            dominant
                .get(*index as usize)
                .and_then(|name| name.as_deref())
                .is_some_and(|name| SHIN_BONES.contains(&name))
        });
        if phoenix {
            shin_indices.extend_from_slice(triangle);
        } else {
            body_indices.extend_from_slice(triangle);
        }
    }
    if shin_indices.is_empty() {
        return None;
    }
    let shin = compact_mesh(mesh, &shin_indices, "body_px_phx_shin", PHOENIX_MATERIAL);
    *mesh = compact_mesh(mesh, &body_indices, &mesh.name, "pbr1Mtl");
    Some(shin)
}

fn dominant_bones(mesh: &ImportMesh) -> Vec<Option<String>> {
    let mut best = vec![(0.0f32, None); mesh.vertices.len()];
    for influence in &mesh.bone_influences {
        for weight in &influence.vertex_weights {
            let index = weight.vertex_index as usize;
            if index < best.len() && weight.weight > best[index].0 {
                best[index] = (weight.weight, Some(influence.bone_name.clone()));
            }
        }
    }
    best.into_iter().map(|(_, name)| name).collect()
}

fn compact_mesh(
    source: &ImportMesh,
    indices: &[u32],
    name: &str,
    material: &str,
) -> ImportMesh {
    let mut remap = vec![None; source.vertices.len()];
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut new_indices = Vec::with_capacity(indices.len());
    for index in indices {
        let old = *index as usize;
        let new = *remap[old].get_or_insert_with(|| {
            let assigned = vertices.len() as u32;
            vertices.push(source.vertices[old]);
            if old < source.normals.len() {
                normals.push(source.normals[old]);
            }
            if old < source.uvs.len() {
                uvs.push(source.uvs[old]);
            }
            assigned
        });
        new_indices.push(new);
    }
    let mut bone_influences = Vec::new();
    for influence in &source.bone_influences {
        let vertex_weights: Vec<ImportVertexWeight> = influence
            .vertex_weights
            .iter()
            .filter_map(|weight| {
                remap
                    .get(weight.vertex_index as usize)
                    .and_then(|mapped| *mapped)
                    .map(|vertex_index| ImportVertexWeight {
                        vertex_index,
                        weight: weight.weight,
                    })
            })
            .collect();
        if !vertex_weights.is_empty() {
            bone_influences.push(ImportBoneInfluence {
                bone_name: influence.bone_name.clone(),
                vertex_weights,
            });
        }
    }
    ImportMesh {
        name: name.to_string(),
        vertices,
        normals,
        uvs,
        indices: new_indices,
        material_name: Some(material.to_string()),
        bone_influences,
    }
}

fn install_converted(
    staging: &Path,
    model_dir: &Path,
    skel_path: &Path,
    labels: &[String],
    mesh_objects: usize,
) -> Result<(), String> {
    let maya_skel = model_dir.join(format!("{STEM}__maya__.nusktb"));
    let maya_mesh = model_dir.join(format!("{STEM}__maya__.numshb"));
    let numdlb_src = staging.join(format!("{STEM}__maya__.numdlb"));
    let numdlb_dst = model_dir.join(format!("{STEM}.numdlb"));
    fs::copy(skel_path, &maya_skel).map_err(|e| e.to_string())?;
    fs::copy(
        staging.join(format!("{STEM}__maya__.numshb")),
        &maya_mesh,
    )
    .map_err(|e| e.to_string())?;

    let mut modl = ModlData::from_file(&numdlb_src).map_err(|e| e.to_string())?;
    modl.model_name = STEM.to_string();
    modl.skeleton_file_name = format!("{STEM}__maya__.nusktb");
    modl.mesh_file_name = format!("{STEM}__maya__.numshb");
    modl.material_file_names = vec![
        format!("{STEM}__maya__.numatb"),
        format!("{STEM}__nust__.numatb"),
    ];
    modl.write_to_file(&numdlb_dst).map_err(|e| e.to_string())?;

    write_materials(model_dir, labels)?;
    write_phoenix_textures()?;
    write_jnttbl(model_dir, skel_path)?;
    write_nuhlpb(model_dir, skel_path)?;
    println!(
        "ok objects={mesh_objects} dir={}",
        model_dir.display()
    );
    Ok(())
}

fn write_materials(model_dir: &Path, labels: &[String]) -> Result<(), String> {
    let normal = Path::new(PACK)
        .join("models")
        .join("033gndage_002gnage2_001_body_normal");
    for (profile, src_name) in [
        ("maya", "033gndage_002gnage2_001_body_normal__maya__.numatb"),
        ("nust", "033gndage_002gnage2_001_body_normal__nust__.numatb"),
    ] {
        let mut matl = MatlData::from_file(normal.join(src_name)).map_err(|e| e.to_string())?;
        if matl.entries.is_empty() {
            return Err(format!("{src_name} has no material entries"));
        }
        let template = matl.entries[0].clone();
        let mut entries = Vec::with_capacity(labels.len());
        for label in labels {
            let mut entry = template.clone();
            entry.material_label = label.clone();
            if uses_phoenix_atlas(label) {
                assign_phoenix_entry(&mut entry, profile)?;
            }
            entries.push(entry);
        }
        matl.entries = entries;
        let out = model_dir.join(format!("{STEM}__{profile}__.numatb"));
        matl.write_to_file(out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn export_age2_reference() -> Result<(), String> {
    let out_dir = std::env::temp_dir().join("age2_pbr1_ref_png");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let textures = Path::new(PACK).join("textures");
    for stem in [
        "033gndage_002gnage2_001_pbr1_basecolor",
        "033gndage_002gnage2_001_pbr1_diffuse",
        "033gndage_002gnage2_001_pbr1_normal",
        "033gndage_002gnage2_001_pbr1_specular",
        "033gndage_002gnage2_001_pbr1_metallic",
        "033gndage_002gnage2_001_pbr1_roughness",
        "033gndage_002gnage2_001_pbr1_roughnessandmask",
        "033gndage_002gnage2_001_pbr1_ambientocclusion",
    ] {
        let src = textures.join(format!("{stem}.nutexb"));
        let dst = out_dir.join(format!("{stem}.png"));
        export_nutexb_to_png(
            src.to_str().ok_or("nutexb path is not utf-8")?,
            dst.to_str().ok_or("png path is not utf-8")?,
        )?;
        eprintln!("png {}", dst.display());
    }
    println!("ok ref {}", out_dir.display());
    Ok(())
}

fn apply_phoenix_textures() -> Result<(), String> {
    write_phoenix_textures()?;
    let model_dir = Path::new(PACK).join("models").join(STEM);
    for profile in ["maya", "nust"] {
        let path = model_dir.join(format!("{STEM}__{profile}__.numatb"));
        let mut matl = MatlData::from_file(&path).map_err(|e| e.to_string())?;
        let mut phoenix = 0usize;
        for entry in &mut matl.entries {
            if uses_phoenix_atlas(&entry.material_label) {
                assign_phoenix_entry(entry, profile)?;
                phoenix += 1;
            }
        }
        if phoenix == 0 {
            return Err(format!("{profile} numatb has no phoenix material"));
        }
        matl.write_to_file(&path).map_err(|e| e.to_string())?;
        eprintln!("numatb {profile} phoenix entries={phoenix}");
    }
    println!("ok textures dir={}", model_dir.display());
    Ok(())
}

fn assign_phoenix_entry(entry: &mut MatlEntryData, profile: &str) -> Result<(), String> {
    for texture in &mut entry.textures {
        let path = texture.data.to_string();
        if path.to_ascii_lowercase().contains("cubemap")
            || path.to_ascii_lowercase().contains("barispecular")
        {
            continue;
        }
        let stem = phoenix_stem(profile, texture.param_id).ok_or_else(|| {
            format!(
                "no phoenix map for {profile} {:?}",
                texture.param_id
            )
        })?;
        texture.data = format!("../../textures/{stem}");
    }
    if profile == "nust" {
        let emissive = "../../textures/phx_hg_emissive".to_string();
        if let Some(texture) = entry
            .textures
            .iter_mut()
            .find(|texture| texture.param_id == ParamId::EmissiveMap)
        {
            texture.data = emissive;
        } else {
            entry
                .textures
                .push(TextureParam::new(ParamId::EmissiveMap, emissive));
        }
        let mut found_flag = false;
        for flag in &mut entry.booleans {
            if flag.param_id == ParamId::UseEmissiveMap {
                flag.data = true;
                found_flag = true;
            }
        }
        if !found_flag {
            return Err("phoenix nust material has no UseEmissiveMap flag".to_string());
        }
    }
    Ok(())
}

fn phoenix_stem(profile: &str, param: ParamId) -> Option<&'static str> {
    match (profile, param) {
        ("nust", ParamId::DiffuseMap) => Some("phx_hg_diffuse"),
        ("nust", ParamId::SpecularMap) => Some("phx_hg_specular"),
        ("maya", ParamId::DiffuseMap) | (_, ParamId::BaseColorMap) => Some("phx_hg_basecolor"),
        (_, ParamId::NormalMap) => Some("phx_hg_normal"),
        ("maya", ParamId::SpecularMap) | (_, ParamId::MetallicMap) => Some("phx_hg_metallic"),
        (_, ParamId::AmbientOcclusionMap) => Some("phx_hg_ambientocclusion"),
        (_, ParamId::RoughnessMap) => Some("phx_hg_roughness"),
        (_, ParamId::Texture1) => Some("phx_hg_roughnessandmask"),
        (_, ParamId::EmissiveMap) => Some("phx_hg_emissive"),
        _ => None,
    }
}

fn write_phoenix_textures() -> Result<(), String> {
    let textures = Path::new(PACK).join("textures");
    fs::create_dir_all(&textures).map_err(|e| e.to_string())?;
    let preview = std::env::temp_dir().join("age2_body_px_nutexb_preview");
    fs::create_dir_all(&preview).map_err(|e| e.to_string())?;
    let preview_str = preview.to_str().ok_or("preview path is not utf-8")?;
    for map in PHOENIX_NUTEXB {
        let png = Path::new(TEX_PNG_DIR).join(map.png);
        let out = textures.join(format!("{}.nutexb", map.stem));
        if out.exists() {
            fs::remove_file(&out).map_err(|e| e.to_string())?;
        }
        card_icon_replace_from_png_with_dds_format(
            out.to_str().ok_or("texture path is not utf-8")?,
            preview_str,
            png.to_str().ok_or("png path is not utf-8")?,
            map.format,
        )?;
        eprintln!("nutexb {} format {}", map.stem, map.format);
    }
    Ok(())
}

fn write_jnttbl(model_dir: &Path, skel_path: &Path) -> Result<(), String> {
    let new_skel = SkelData::from_file(skel_path).map_err(|e| e.to_string())?;
    let old_dir = Path::new(PACK)
        .join("models")
        .join("033gndage_002gnage2_001_body_normal");
    let old_skel = SkelData::from_file(
        old_dir.join("033gndage_002gnage2_001_body_normal__maya__.nusktb"),
    )
    .map_err(|e| e.to_string())?;
    let old_bytes = fs::read(old_dir.join("033gndage_002gnage2_001_body_normal.jnttbl"))
        .map_err(|e| e.to_string())?;
    let old_entries = read_jnttbl_entries(&old_bytes)?;
    let old_flag = i32::from_le_bytes(old_bytes[12..16].try_into().unwrap());
    let mut index_of = std::collections::HashMap::<String, u32>::new();
    for (index, bone) in new_skel.bones.iter().enumerate() {
        index_of.insert(bone.name.clone(), index as u32);
    }
    let mut entries = Vec::new();
    for (hash_id, bone_index) in old_entries {
        let Some(name) = old_skel.bones.get(bone_index as usize) else {
            continue;
        };
        let Some(new_index) = index_of.get(&name.name) else {
            eprintln!("jnttbl drop missing bone {}", name.name);
            continue;
        };
        entries.push((hash_id, *new_index));
    }
    let known: std::collections::HashSet<u32> = entries.iter().map(|entry| entry.0).collect();
    for (index, bone) in new_skel.bones.iter().enumerate() {
        if old_skel.bones.iter().any(|old| old.name == bone.name) {
            continue;
        }
        let hash_id = 0xF000_0000 | (index as u32);
        if known.contains(&hash_id) {
            return Err(format!("extra bone hash collision for {}", bone.name));
        }
        entries.push((hash_id, index as u32));
        eprintln!("jnttbl extra {} -> {hash_id:#x} index {index}", bone.name);
    }
    fs::write(
        model_dir.join(format!("{STEM}.jnttbl")),
        encode_jnttbl(old_flag, &entries),
    )
    .map_err(|e| e.to_string())
}

fn read_jnttbl_entries(bytes: &[u8]) -> Result<Vec<(u32, u32)>, String> {
    if bytes.len() < 16 || &bytes[0..4] != b"JNTT" {
        return Err("body_normal jnttbl is not JNTT".to_string());
    }
    let mut entries = Vec::new();
    for chunk in bytes[16..].chunks_exact(8) {
        let hash_id = u32::from_le_bytes(chunk[0..4].try_into().unwrap());
        let bone_index = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
        entries.push((hash_id, bone_index));
    }
    Ok(entries)
}

fn encode_jnttbl(flag: i32, entries: &[(u32, u32)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + entries.len() * 8);
    out.extend_from_slice(b"JNTT");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&flag.to_le_bytes());
    for (hash_id, bone_index) in entries {
        out.extend_from_slice(&hash_id.to_le_bytes());
        out.extend_from_slice(&bone_index.to_le_bytes());
    }
    out
}

fn write_nuhlpb(_model_dir: &Path, skel_path: &Path) -> Result<(), String> {
    let out = Path::new(PACK)
        .join("nuhlpb")
        .join(format!("{STEM}.nuhlpb"));
    let skel = SkelData::from_file(skel_path).map_err(|e| e.to_string())?;
    let names: std::collections::HashSet<&str> =
        skel.bones.iter().map(|bone| bone.name.as_str()).collect();
    let source = Path::new(PACK)
        .join("nuhlpb")
        .join("033gndage_002gnage2_001_body_normal.nuhlpb");
    let hlpb = HlpbData::from_file(&source).map_err(|e| e.to_string())?;
    let missing = helper_names(&hlpb)
        .into_iter()
        .filter(|name| !names.contains(name.as_str()))
        .collect::<Vec<_>>();
    if missing.is_empty() {
        fs::copy(&source, &out).map_err(|e| e.to_string())?;
        eprintln!("nuhlpb copied body_normal constraints");
    } else {
        eprintln!("nuhlpb empty; missing bones {}", missing.join(", "));
        HlpbData {
            major_version: 1,
            minor_version: 1,
            aim_constraints: Vec::new(),
            orient_constraints: Vec::new(),
        }
        .write_to_file(&out)
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn helper_names(hlpb: &HlpbData) -> Vec<String> {
    let mut names = Vec::new();
    for aim in &hlpb.aim_constraints {
        names.extend([
            aim.aim_bone_name1.clone(),
            aim.aim_bone_name2.clone(),
            aim.target_bone_name1.clone(),
            aim.target_bone_name2.clone(),
        ]);
    }
    for orient in &hlpb.orient_constraints {
        names.extend([
            orient.parent_bone_name1.clone(),
            orient.parent_bone_name2.clone(),
            orient.source_bone_name.clone(),
            orient.target_bone_name.clone(),
        ]);
    }
    names.retain(|name| !name.is_empty() && !name.starts_with("nuHelper"));
    names
}
