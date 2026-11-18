// AI notice: read AGENTS.md before editing. Author kjjkjjzyayufqza.
// Product EXVS Mod Project. PolyForm Shield 1.0.0.
// This example only installs models/phoenix_funnel inside the AGE-2 pack.

//! Convert phoenix_funnel.fbx into the AGE-2 character pack.
//!
//! Materials are copies of body_px numatb. Meshes whose FBX label is not in
//! that file bind to the phoenix entry. No new nutexb files are written.
//!
//! Debug only:
//!   cargo run --manifest-path src-tauri/Cargo.toml --example pack_phoenix_funnel

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use app_lib::ssbh_dae::{
    convert_import_scene_file, parse_fbx_file, DaeConvertConfig, ModlEntryConfig, UpAxisConversion,
};
use ssbh_data::hlpb_data::HlpbData;
use ssbh_data::matl_data::MatlData;
use ssbh_data::modl_data::ModlData;
use ssbh_data::prelude::SkelData;

const FBX: &str = r"D:\output\exvs2\gundam_age2\phoenix_funnel.fbx";
const PACK: &str = r"E:\XB\mod\002chara\033gndage_002gnage2_001";
const STEM: &str = "phoenix_funnel";
const BODY_PX: &str = "033gndage_002gnage2_001_body_px";

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let pack = PathBuf::from(PACK);
    let model_dir = pack.join("models").join(STEM);
    fs::create_dir_all(&model_dir).map_err(|err| err.to_string())?;
    copy_body_px_materials(&model_dir)?;
    let material_labels = material_labels(&model_dir)?;

    let scene = parse_fbx_file(Path::new(FBX)).map_err(|err| err.to_string())?;
    eprintln!(
        "fbx meshes={} bones={} up={:?}",
        scene.meshes.len(),
        scene.bones.len(),
        scene.up_axis
    );
    for bone in &scene.bones {
        eprintln!("bone {}", bone.name);
    }

    let mut modl_entries = Vec::new();
    for mesh in &scene.meshes {
        if mesh.vertices.is_empty() {
            continue;
        }
        let source = mesh
            .material_name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "(none)".to_string());
        let label = bind_material(&source, &material_labels)?;
        eprintln!("mesh {} material {source} -> {label}", mesh.name);
        modl_entries.push(ModlEntryConfig {
            mesh_object_name: mesh.name.clone(),
            mesh_object_subindex: 0,
            material_label: label,
        });
    }
    if modl_entries.is_empty() {
        return Err("FBX has no mesh geometry".to_string());
    }

    let staging = std::env::temp_dir().join("age2_phoenix_funnel_ssbh");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|err| err.to_string())?;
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
    let (files, stats) = convert_import_scene_file(scene, &config).map_err(|err| err.to_string())?;
    let skel_path = files
        .nusktb_path
        .ok_or_else(|| "converter did not write a skeleton".to_string())?;
    install_converted(&staging, &model_dir, &skel_path, stats.mesh_objects)?;
    Ok(())
}

fn copy_body_px_materials(model_dir: &Path) -> Result<(), String> {
    let source_dir = Path::new(PACK).join("models").join(BODY_PX);
    for (profile, src_name) in [
        ("maya", format!("{BODY_PX}__maya__.numatb")),
        ("nust", format!("{BODY_PX}__nust__.numatb")),
    ] {
        let from = source_dir.join(&src_name);
        let to = model_dir.join(format!("{STEM}__{profile}__.numatb"));
        fs::copy(&from, &to).map_err(|err| format!("copy {} -> {}: {err}", from.display(), to.display()))?;
        eprintln!("numatb copied {profile}");
    }
    Ok(())
}

fn material_labels(model_dir: &Path) -> Result<Vec<String>, String> {
    let path = model_dir.join(format!("{STEM}__maya__.numatb"));
    let matl = MatlData::from_file(&path).map_err(|err| err.to_string())?;
    if matl.entries.is_empty() {
        return Err("copied body_px maya numatb has no entries".to_string());
    }
    Ok(matl
        .entries
        .iter()
        .map(|entry| entry.material_label.clone())
        .collect())
}

fn bind_material(source: &str, labels: &[String]) -> Result<String, String> {
    if labels.iter().any(|label| label == source) {
        return Ok(source.to_string());
    }
    labels
        .iter()
        .find(|label| label.to_ascii_lowercase().contains("phx"))
        .cloned()
        .ok_or_else(|| {
            format!("FBX material {source} is not in the copied numatb, and that file has no phoenix entry")
        })
}

fn install_converted(
    staging: &Path,
    model_dir: &Path,
    skel_path: &Path,
    mesh_objects: usize,
) -> Result<(), String> {
    fs::copy(
        skel_path,
        model_dir.join(format!("{STEM}__maya__.nusktb")),
    )
    .map_err(|err| err.to_string())?;
    fs::copy(
        staging.join(format!("{STEM}__maya__.numshb")),
        model_dir.join(format!("{STEM}__maya__.numshb")),
    )
    .map_err(|err| err.to_string())?;

    let numdlb_src = staging.join(format!("{STEM}__maya__.numdlb"));
    let mut modl = ModlData::from_file(&numdlb_src).map_err(|err| err.to_string())?;
    modl.model_name = STEM.to_string();
    modl.skeleton_file_name = format!("{STEM}__maya__.nusktb");
    modl.mesh_file_name = format!("{STEM}__maya__.numshb");
    modl.material_file_names = vec![
        format!("{STEM}__maya__.numatb"),
        format!("{STEM}__nust__.numatb"),
    ];
    modl.write_to_file(model_dir.join(format!("{STEM}.numdlb")))
        .map_err(|err| err.to_string())?;

    write_jnttbl(model_dir, skel_path)?;
    write_nuhlpb(skel_path)?;
    println!("ok objects={mesh_objects} dir={}", model_dir.display());
    Ok(())
}

fn write_jnttbl(model_dir: &Path, skel_path: &Path) -> Result<(), String> {
    let new_skel = SkelData::from_file(skel_path).map_err(|err| err.to_string())?;
    let old_dir = Path::new(PACK)
        .join("models")
        .join("033gndage_002gnage2_001_body_normal");
    let old_skel = SkelData::from_file(
        old_dir.join("033gndage_002gnage2_001_body_normal__maya__.nusktb"),
    )
    .map_err(|err| err.to_string())?;
    let old_bytes = fs::read(old_dir.join("033gndage_002gnage2_001_body_normal.jnttbl"))
        .map_err(|err| err.to_string())?;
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
            continue;
        };
        entries.push((hash_id, *new_index));
    }
    let known: HashSet<u32> = entries.iter().map(|entry| entry.0).collect();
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
    if entries.is_empty() {
        return Err("funnel skeleton produced an empty jnttbl".to_string());
    }
    fs::write(
        model_dir.join(format!("{STEM}.jnttbl")),
        encode_jnttbl(old_flag, &entries),
    )
    .map_err(|err| err.to_string())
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

fn write_nuhlpb(skel_path: &Path) -> Result<(), String> {
    let out = Path::new(PACK).join("nuhlpb").join(format!("{STEM}.nuhlpb"));
    let skel = SkelData::from_file(skel_path).map_err(|err| err.to_string())?;
    let names: HashSet<&str> = skel.bones.iter().map(|bone| bone.name.as_str()).collect();
    let source = Path::new(PACK)
        .join("nuhlpb")
        .join("033gndage_002gnage2_001_body_normal.nuhlpb");
    let hlpb = HlpbData::from_file(&source).map_err(|err| err.to_string())?;
    let missing = helper_names(&hlpb)
        .into_iter()
        .filter(|name| !names.contains(name.as_str()))
        .collect::<Vec<_>>();
    if missing.is_empty() {
        fs::copy(&source, &out).map_err(|err| err.to_string())?;
        eprintln!("nuhlpb copied body_normal constraints");
    } else {
        eprintln!("nuhlpb empty; missing {} constraint bones", missing.len());
        HlpbData {
            major_version: 1,
            minor_version: 1,
            aim_constraints: Vec::new(),
            orient_constraints: Vec::new(),
        }
        .write_to_file(&out)
        .map_err(|err| err.to_string())?;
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
