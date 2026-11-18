//! Remove the two phoenix shoulder meshes and level the copied hover neck.
//!
//! Shoulder shells are already skipped in phoenix MSC. The remaining shoulder
//! shapes are mesh objects inside body_px. The downward head comes from a
//! constant MUNE2 / KUBI / ATAMA offset in the copied hover clips. This example
//! deletes those two mesh objects and left-multiplies each phoenix clip's
//! neck bones by the delta from phoenix idle to the AGE-2 ground idle.
//!
//! cargo run --example fix_age2_phoenix_shoulders_neck --features nuanmb-examples

use ssbh_data::anim_data::{AnimData, GroupType, TrackValues};
use ssbh_data::mesh_data::MeshData;
use ssbh_data::modl_data::ModlData;
use std::fs;
use std::path::{Path, PathBuf};

const MODEL_DIR: &str = r"E:\XB\mod\002chara\033gndage_002gnage2_001\models\033gndage_002gnage2_001_body_px";
const MOTION_DIR: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001";
const AGE2_IDLE: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001\0\0\001hito_033gndage_002gnage2_001_kamae_sht_gnd_fr.nuanmb";
const PHOENIX_IDLE: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001\0\0\phoenix_kamae_sht_air_fr.nuanmb";
const NECK_BONES: [&str; 3] = ["MUNE2", "KUBI", "ATAMA"];
const SHOULDER_MESHES: [&str; 2] = ["PHX_arm_shoulder_L", "PHX_arm_shoulder_R"];

fn leaf(name: &str) -> &str {
    let tail = name.rsplit('|').next().unwrap_or(name);
    tail.rsplit(':').next().unwrap_or(tail)
}

fn first_rotation(anim: &AnimData, bone: &str) -> glam::Quat {
    for group in &anim.groups {
        if !matches!(group.group_type, GroupType::Transform) {
            continue;
        }
        for node in &group.nodes {
            if leaf(&node.name) != bone {
                continue;
            }
            for track in &node.tracks {
                if let TrackValues::Transform(values) = &track.values {
                    let rotation = values
                        .first()
                        .unwrap_or_else(|| panic!("{bone} has no transform values"))
                        .rotation;
                    return rotation.normalize();
                }
            }
        }
    }
    panic!("missing transform bone {bone}");
}

fn rotation_delta(target: glam::Quat, source: glam::Quat) -> glam::Quat {
    let mut delta = (target * source.inverse()).normalize();
    if delta.w < 0.0 {
        delta = -delta;
    }
    delta
}

fn apply_delta(anim: &mut AnimData, bone: &str, delta: glam::Quat) -> usize {
    let mut frames = 0usize;
    for group in &mut anim.groups {
        if !matches!(group.group_type, GroupType::Transform) {
            continue;
        }
        for node in &mut group.nodes {
            if leaf(&node.name) != bone {
                continue;
            }
            for track in &mut node.tracks {
                if let TrackValues::Transform(values) = &mut track.values {
                    for value in values.iter_mut() {
                        let mut rotation = (delta * value.rotation).normalize();
                        if rotation.dot(value.rotation) < 0.0 {
                            rotation = -rotation;
                        }
                        value.rotation = rotation;
                        frames += 1;
                    }
                }
            }
        }
    }
    frames
}

fn collect_phoenix_clips(root: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(root).unwrap_or_else(|error| panic!("read {}: {error}", root.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_phoenix_clips(&path, out);
            continue;
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if name.starts_with("phoenix_") && name.ends_with(".nuanmb") {
            out.push(path);
        }
    }
}

fn remove_shoulder_meshes() {
    let mesh_path = Path::new(MODEL_DIR).join("033gndage_002gnage2_001_body_px__maya__.numshb");
    let modl_path = Path::new(MODEL_DIR).join("033gndage_002gnage2_001_body_px.numdlb");
    let mut mesh = MeshData::from_file(&mesh_path).expect("read numshb");
    let mut modl = ModlData::from_file(&modl_path).expect("read numdlb");
    let before_objects = mesh.objects.len();
    let before_entries = modl.entries.len();
    mesh.objects
        .retain(|object| !SHOULDER_MESHES.contains(&object.name.as_str()));
    modl.entries
        .retain(|entry| !SHOULDER_MESHES.contains(&entry.mesh_object_name.as_str()));
    let removed_objects = before_objects - mesh.objects.len();
    let removed_entries = before_entries - modl.entries.len();
    if removed_objects != 2 || removed_entries != 2 {
        panic!(
            "expected to remove 2 mesh objects and 2 model entries, removed {removed_objects} objects and {removed_entries} entries"
        );
    }
    mesh.write_to_file(&mesh_path).expect("write numshb");
    modl.write_to_file(&modl_path).expect("write numdlb");
    println!(
        "removed shoulder meshes; objects {before_objects} -> {}, entries {before_entries} -> {}",
        mesh.objects.len(),
        modl.entries.len()
    );
}

fn level_neck_clips() {
    let age2_idle = AnimData::from_file(AGE2_IDLE).expect("age2 idle");
    let phoenix_idle = AnimData::from_file(PHOENIX_IDLE).expect("phoenix idle");
    let deltas: Vec<(&str, glam::Quat)> = NECK_BONES
        .iter()
        .map(|bone| {
            let delta = rotation_delta(first_rotation(&age2_idle, bone), first_rotation(&phoenix_idle, bone));
            let degrees = delta.w.clamp(-1.0, 1.0).acos().to_degrees() * 2.0;
            println!("{bone} idle delta {degrees:.2} deg");
            (*bone, delta)
        })
        .collect();

    let mut clips = Vec::new();
    collect_phoenix_clips(Path::new(MOTION_DIR), &mut clips);
    clips.sort();
    let mut changed = 0usize;
    for path in &clips {
        let mut anim = AnimData::from_file(path).expect("read clip");
        let mut frames = 0usize;
        for (bone, delta) in &deltas {
            frames += apply_delta(&mut anim, bone, *delta);
        }
        if frames == 0 {
            println!("skip {}", path.display());
            continue;
        }
        anim.name = ssbh_data::anim_data::disk_anim_name_from_path(path);
        let encoded = anim
            .to_anim_v12_compressed()
            .unwrap_or_else(|error| panic!("compress {}: {error}", path.display()));
        encoded
            .write_to_file(path)
            .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
        changed += 1;
        println!("leveled {} frames={frames}", path.file_name().unwrap_or_default().to_string_lossy());
    }

    let checked = AnimData::from_file(PHOENIX_IDLE).expect("reload phoenix idle");
    for bone in NECK_BONES {
        let got = first_rotation(&checked, bone);
        let want = first_rotation(&age2_idle, bone);
        let degrees = got.dot(want).abs().clamp(0.0, 1.0).acos().to_degrees() * 2.0;
        if degrees > 0.05 {
            panic!("{bone} still differs from AGE-2 idle by {degrees:.3} deg");
        }
        println!("{bone} matches AGE-2 idle within {degrees:.4} deg");
    }
    println!("clips changed {changed} of {}", clips.len());
}

fn main() {
    // Recompressing these 1.2 clips with to_anim_v12_compressed turned
    // GBL_RT / BASE / CENTER_RT override flags on and replaced the embedded
    // Harute clip name. The game then played the body from those tracks and
    // the motion felt slow. Restore the backup clips instead of running this.
    let _ = (remove_shoulder_meshes as fn(), level_neck_clips as fn());
    panic!(
        "retired: v1.2 recompress corrupts root transform flags. Restore phoenix_*.nuanmb from tmp/exvs2-json/age2-shoulder-neck/backup/motion"
    );
}
