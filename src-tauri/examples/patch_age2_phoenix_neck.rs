//! Level phoenix neck bones without recompressing the rest of the clip.
//!
//! Only the Rotate buffer of MUNE2 is replaced. KUBI and ATAMA stay authored
//! so runtime head tracking can still aim them. A constant source track stays
//! 0x4003. Identity Rotate tracks on GBL_RT, BASE, and CENTER_RT stay in the
//! file, and the embedded clip name is left unchanged.
//!
//! cargo run --example patch_age2_phoenix_neck --features nuanmb-examples

use ssbh_data::anim_data::{AnimData, GroupType, TrackValues};
use ssbh_lib::formats::anim::Anim;
use std::fs;
use std::path::{Path, PathBuf};

const MOTION_DIR: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001";
const AGE2_IDLE: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001\0\0\001hito_033gndage_002gnage2_001_kamae_sht_gnd_fr.nuanmb";
const PHOENIX_IDLE: &str = r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001\0\0\phoenix_kamae_sht_air_fr.nuanmb";
const NECK_BONES: [&str; 1] = ["MUNE2"];
const AIM_BONES: [&str; 2] = ["KUBI", "ATAMA"];
const ROOT_BONES: [&str; 3] = ["GBL_RT", "BASE", "CENTER_RT"];

fn leaf(name: &str) -> &str {
    let tail = name.rsplit('|').next().unwrap_or(name);
    tail.rsplit(':').next().unwrap_or(tail)
}

fn first_rotation(anim: &AnimData, bone: &str) -> glam::Quat {
    rotations(anim, bone)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{bone} has no rotation"))
}

fn rotations(anim: &AnimData, bone: &str) -> Vec<glam::Quat> {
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
                    return values.iter().map(|value| value.rotation.normalize()).collect();
                }
            }
        }
    }
    Vec::new()
}

fn rotation_delta(target: glam::Quat, source: glam::Quat) -> glam::Quat {
    let mut delta = (target * source.inverse()).normalize();
    if delta.w < 0.0 {
        delta = -delta;
    }
    delta
}

fn apply_delta(delta: glam::Quat, samples: &[glam::Quat]) -> Vec<glam::Quat> {
    let mut written = Vec::with_capacity(samples.len());
    for sample in samples {
        let mut rotation = (delta * *sample).normalize();
        if let Some(previous) = written.last() {
            if rotation.dot(*previous) < 0.0 {
                rotation = -rotation;
            }
        } else if rotation.dot(*sample) < 0.0 {
            rotation = -rotation;
        }
        written.push(rotation);
    }
    written
}

fn encode_rotate_track(samples: &[glam::Quat]) -> Vec<u8> {
    use ssbh_data::anim_data::{GroupData, NodeData, TrackData, Transform, TransformFlags};
    let anim = AnimData {
        major_version: 1,
        minor_version: 2,
        name: None,
        final_frame_index: samples.len().saturating_sub(1) as f32,
        groups: vec![GroupData {
            group_type: GroupType::Transform,
            nodes: vec![NodeData {
                name: "Neck".to_string(),
                tracks: vec![TrackData {
                    name: "Transform".to_string(),
                    compensate_scale: false,
                    transform_flags: TransformFlags::default(),
                    values: TrackValues::Transform(
                        samples
                            .iter()
                            .map(|rotation| Transform {
                                scale: glam::Vec3::ONE,
                                rotation: *rotation,
                                translation: glam::Vec3::ZERO,
                            })
                            .collect(),
                    ),
                }],
            }],
        }],
    };
    let encoded = anim.to_anim_v12_compressed().expect("encode neck rotate");
    let Anim::V12 { tracks, buffers, .. } = encoded else {
        panic!("neck encode was not anim 1.2");
    };
    for track in tracks.elements.iter() {
        for property in track.properties.elements.iter() {
            if property.name.to_string_lossy() == "Rotate" {
                let bytes = buffers.elements[property.buffer_index as usize].elements.clone();
                let header = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                if !matches!(header, 0x4003 | 0x4409) {
                    panic!("neck encode used header {header:#06x}, expected 0x4003 or 0x4409");
                }
                return bytes;
            }
        }
    }
    panic!("neck encode produced no Rotate buffer");
}

fn rotate_bytes(anim: &Anim, bone: &str) -> Option<Vec<u8>> {
    let Anim::V12 { tracks, buffers, .. } = anim else {
        return None;
    };
    for track in tracks.elements.iter() {
        if leaf(&track.name.to_string_lossy()) != bone {
            continue;
        }
        for property in track.properties.elements.iter() {
            if property.name.to_string_lossy() != "Rotate" {
                continue;
            }
            return Some(buffers.elements[property.buffer_index as usize].elements.clone());
        }
    }
    None
}

fn rotate_header(anim: &Anim, bone: &str) -> Option<u32> {
    let bytes = rotate_bytes(anim, bone)?;
    bytes
        .get(..4)
        .and_then(|header| header.try_into().ok())
        .map(u32::from_le_bytes)
}

fn replace_rotate_buffer(anim: &mut Anim, bone: &str, samples: &[glam::Quat]) -> bool {
    let Anim::V12 { tracks, buffers, .. } = anim else {
        return false;
    };
    for track in tracks.elements.iter() {
        if leaf(&track.name.to_string_lossy()) != bone {
            continue;
        }
        for property in track.properties.elements.iter() {
            if property.name.to_string_lossy() != "Rotate" {
                continue;
            }
            let index = property.buffer_index as usize;
            buffers.elements[index].elements = encode_rotate_track(samples);
            return true;
        }
    }
    false
}

fn anim_name(anim: &Anim) -> String {
    match anim {
        Anim::V12 { name, .. } | Anim::V20 { name, .. } | Anim::V21 { name, .. } => {
            name.to_string_lossy()
        }
    }
}

fn collect_phoenix_clips(root: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).unwrap_or_else(|error| panic!("read {}: {error}", root.display())) {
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

fn angle_degrees(a: glam::Quat, b: glam::Quat) -> f32 {
    a.dot(b).abs().clamp(0.0, 1.0).acos().to_degrees() * 2.0
}

fn main() {
    let age2_idle = AnimData::from_file(AGE2_IDLE).expect("age2 idle");
    let phoenix_idle = AnimData::from_file(PHOENIX_IDLE).expect("phoenix idle");
    let deltas: Vec<(&str, glam::Quat)> = NECK_BONES
        .iter()
        .map(|bone| {
            let delta = rotation_delta(first_rotation(&age2_idle, bone), first_rotation(&phoenix_idle, bone));
            println!("{bone} delta {:.2} deg", angle_degrees(delta, glam::Quat::IDENTITY));
            (*bone, delta)
        })
        .collect();

    let mut clips = Vec::new();
    collect_phoenix_clips(Path::new(MOTION_DIR), &mut clips);
    clips.sort();
    let mut changed = 0usize;
    for path in &clips {
        let decoded = AnimData::from_file(path).expect("decode");
        let mut anim = Anim::from_file(path).expect("raw");
        let name_before = anim_name(&anim);
        let unchanged_before: Vec<(&str, Vec<u8>)> = ROOT_BONES
            .iter()
            .chain(AIM_BONES.iter())
            .map(|bone| (*bone, rotate_bytes(&anim, bone).unwrap_or_default()))
            .collect();
        let mut patched = 0usize;
        for (bone, delta) in &deltas {
            let samples = rotations(&decoded, bone);
            if samples.is_empty() {
                continue;
            }
            let adjusted = apply_delta(*delta, &samples);
            let to_write = if rotate_header(&anim, bone) == Some(0x4003) {
                vec![adjusted[0]]
            } else {
                adjusted
            };
            if replace_rotate_buffer(&mut anim, bone, &to_write) {
                patched += 1;
            }
        }
        if patched == 0 {
            println!("skip {}", path.file_name().unwrap_or_default().to_string_lossy());
            continue;
        }
        anim.write_to_file(path).unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
        let written = Anim::from_file(path).expect("reload raw");
        if anim_name(&written) != name_before {
            panic!("{} renamed {:?} -> {:?}", path.display(), name_before, anim_name(&written));
        }
        for (bone, before) in &unchanged_before {
            let after = rotate_bytes(&written, bone).unwrap_or_default();
            if after != *before {
                panic!("{} changed {bone} rotate buffer", path.display());
            }
        }
        changed += 1;
        println!("patched {} bones={patched}", path.file_name().unwrap_or_default().to_string_lossy());
    }

    let checked = AnimData::from_file(PHOENIX_IDLE).expect("reload idle");
    let idle_raw = Anim::from_file(PHOENIX_IDLE).expect("reload idle raw");
    if rotate_header(&idle_raw, "MUNE2") != Some(0x4003) {
        panic!("idle MUNE2 was expanded beyond a constant 0x4003 track");
    }
    let degrees = angle_degrees(first_rotation(&checked, "MUNE2"), first_rotation(&age2_idle, "MUNE2"));
    if degrees > 0.05 {
        panic!("MUNE2 still differs by {degrees:.3} deg");
    }
    println!("MUNE2 idle matches within {degrees:.4} deg and stays 0x4003");
    let run = Path::new(MOTION_DIR).join(r"0\0\phoenix_runloop_sht_gnd_fr.nuanmb");
    let original_run = Path::new(r"E:\TAURI_PROJECT\tmp\exvs2-json\age2-shoulder-neck\backup\motion\phoenix_runloop_sht_gnd_fr.nuanmb");
    let patched_run = AnimData::from_file(&run).expect("patched run");
    let source_run = AnimData::from_file(original_run).expect("backup run");
    for (bone, delta) in &deltas {
        let got = first_rotation(&patched_run, bone);
        let expected = (*delta * first_rotation(&source_run, bone)).normalize();
        let degrees = angle_degrees(got, expected);
        if degrees > 5.0 {
            panic!("runloop {bone} is {degrees:.2} deg away from the leveled source");
        }
        println!("runloop {bone} within {degrees:.2} deg of leveled source");
    }
    println!("clips patched {changed} of {}", clips.len());
}
