//! Source-driven stage motion repair for EXVS Mod Project, by kjjkjjzyayufqza.
//! Agents must read AGENTS.md and .cursor/rules/ai-source-notice.mdc before editing.
//! Container/skeleton reference: descatal's BoostStudio; OMO 1.0 codec evidence:
//! original MBON CUSA15006 mapped ELF, sub_F27730, sub_F27BF0, sub_F28260.
//! License: PolyForm Shield; use policy: ACCEPTABLE_USE.md. Keep author identity.
//!
//! Applies the motion of every animated MB / MBON object kind (VBN skeleton + one OMO) to its
//! static conversion. The object program of the placements decides what happens
//! (docs/mbon-gvs/stage-port.md 5.5a):
//!
//! | `pid` | MB program | Over Boost |
//! |---|---|---|
//! | 1 | wait ppm[2], play, hold the last frame ppm[1] frames, restart | clip + hold, `VDK_ANIM_LOOP TRUE`, wait ppm[2] |
//! | 4 | wait ppm[2], play once, freeze on the last frame | clip, `VDK_ANIM_LOOP FALSE`, wait ppm[2] |
//! | 5 | wait ppm[3], forward, hold ppm[1], backward, hold ppm[2], repeat | ping-pong clip, loop, wait ppm[3] |
//! | 1000 / 1001 | EXTREME block pose library, pose i = frame min(i, frames - 1) | the stage's battle-start pose baked into mesh and collision |
//! | 2 / 3 | break effects; the motion is not started before the break | static (unchanged) |
//!
//! Pose convention: each bone's motion is the world-space delta `D(t) = world(t) * B^-1` with
//! `world_0(t) = B_0 * rel(t)`, `rel(t) = Pose_0(0)^-1 * Pose_0(t)` (MB root motion relative to the
//! start frame, `0xCBF42C`), other root bones `world_0 * L_0(t)^-1 * L_i(t)` (`0xCBDD48`) and
//! children `world_parent * L_i(t)`. Frame 0 therefore draws the static conversion unchanged.
//! The source vertices are world-space (every polyset `single_bind = -1`) and lie around their
//! bone's bind pose B, which equals OMO frame 0 in 1,063 of 1,118 kinds.
//!
//! Over Boost turns the program off when an animated object also has a collision file
//! (`StageObjectDriver_Setup` 0x1405EE930), so playing objects lose their `map_hit.hkt`, as every
//! vanilla animated stage object has none. Every played bone becomes a root bone of the object's
//! `nusktb` with an identity rest pose; meshes are rigidly parented to the bone of their part.
//! Placements of one kind that ask for different holds get one clip each
//! (`<folder>_v<k>__maya__.nuanmb`); the packer keys a folder's Transform clips 1..N in file-name
//! order and each row selects its clip with `VDK_ANIM_INDEX`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use exvs_mbon::{
    stage::{ObjectDefinition, ObjectPlacement, StagePackage},
    vbn::Vbn,
};
use glam::{DMat4, DVec3, Mat4, Quat, Vec3};
use serde_json::{json, Value};
use ssbh_data::{
    mesh_data::{MeshData, VectorData},
    skel_data::{BillboardType, BoneData, SkelData},
};

use rayon::prelude::*;

use crate::collision_mesh::CollisionTriMesh;
use crate::format::ob_anim_converter::{check_converter_capacity, ConverterBudget};

use super::collision::{havok_filter_manager, mesh_to_hkt, vcl_mesh};
use super::linear_keys::{keyed_curve, reduce_within_limit};
use super::omo::Omo;

/// Over Boost plays one clip frame per game frame (`StageObject_PlayProgramAnimation`).
const CLIP_RATE: f32 = 60.0;
/// Largest residual scale a bone delta may carry before it cannot be written as R + T.
const RIGID_TOLERANCE: f32 = 1e-3;
/// Transform clips one stage model can carry (`VDK_ANIM_INDEX` 1..6).
const MAX_CLIPS: usize = 6;
/// Largest quaternion component error the key reduction may add (about 0.1 degree).
const ROTATION_KEY_TOLERANCE: f32 = 1e-3;
/// Largest translation error the key reduction may add, in stage units.
const TRANSLATION_KEY_TOLERANCE: f32 = 0.05;
/// u16-keyed raw-float curve codecs.
const QUAT_CODEC: u32 = 0x4200;
const VEC3_CODEC: u32 = 0x3200;

fn require(test: bool, message: impl Into<String>) -> Result<(), String> {
    if test {
        Ok(())
    } else {
        Err(message.into())
    }
}

/// What the object program of a kind does with its motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Program {
    Loop,
    Once,
    PingPong,
    PoseLibrary,
    BreakOnly,
}

impl Program {
    fn of(pid: i32) -> Result<Self, String> {
        match pid {
            1 => Ok(Self::Loop),
            4 => Ok(Self::Once),
            5 => Ok(Self::PingPong),
            1000 | 1001 => Ok(Self::PoseLibrary),
            2 | 3 => Ok(Self::BreakOnly),
            other => Err(format!("object program {other} on an animated object is not traced")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Loop => "loop",
            Self::Once => "once",
            Self::PingPong => "ping-pong",
            Self::PoseLibrary => "pose library",
            Self::BreakOnly => "break only",
        }
    }

    fn plays(self) -> bool {
        matches!(self, Self::Loop | Self::Once | Self::PingPong)
    }

    /// Start delay of one placement in frames.
    fn wait(self, placement: &ObjectPlacement) -> Result<i32, String> {
        let slot = if self == Self::PingPong { 3 } else { 2 };
        let wait = *placement.program_params.get(slot).ok_or("placement without its ppm values")?;
        require(wait >= 0, format!("placement {} has a negative start delay {wait}", placement.name))?;
        Ok(wait)
    }

    /// The clip holds a placement asks for: ppm[1] (loop and ping-pong end), ppm[2] (ping-pong
    /// start).
    fn holds(self, placement: &ObjectPlacement) -> Result<[usize; 2], String> {
        let param = |slot: usize| -> Result<usize, String> {
            let value = *placement.program_params.get(slot).ok_or_else(|| format!("placement {} without ppm[{slot}]", placement.name))?;
            usize::try_from(value).map_err(|_| format!("placement {} has a negative ppm[{slot}] {value}", placement.name))
        };
        Ok(match self {
            Self::Loop => [param(1)?, 0],
            Self::PingPong => [param(1)?, param(2)?],
            Self::Once | Self::PoseLibrary | Self::BreakOnly => [0, 0],
        })
    }

    /// Source frame of every clip frame. `holds` are ppm[1] (loop, ping-pong end) and ppm[2]
    /// (ping-pong start), shared by every placement of the kind.
    fn frames(self, count: usize, holds: [usize; 2]) -> Vec<usize> {
        let last = count - 1;
        let mut frames: Vec<usize> = (0..count).collect();
        match self {
            Self::Loop => frames.extend(std::iter::repeat(last).take(holds[0])),
            Self::PingPong => {
                frames.extend(std::iter::repeat(last).take(holds[0]));
                frames.extend((0..last).rev());
                frames.extend(std::iter::repeat(0).take(holds[1]));
            }
            Self::Once | Self::PoseLibrary | Self::BreakOnly => {}
        }
        frames
    }
}

fn matrix(rows: &[[f32; 4]; 4]) -> Mat4 {
    // VBN matrices are row-vector rows; as columns they are the column-vector matrix.
    Mat4::from_cols_array_2d(rows)
}

/// Per-frame world-space delta of every bone (`D_i(t)` in the module notes).
struct BoneDeltas {
    /// `deltas[frame][bone]`
    deltas: Vec<Vec<Mat4>>,
}

fn bone_deltas(rig: &Vbn, omo: &Omo) -> Result<BoneDeltas, String> {
    let count = rig.bones.len();
    require(omo.node_count() == count, format!("OMO has {} nodes for {count} VBN bones", omo.node_count()))?;
    require(u32::from(omo.rig_flags) == rig.flags, "OMO / VBN identity mismatch")?;
    for (index, bone) in rig.bones.iter().enumerate() {
        if let Some(parent) = bone.parent_index(count) {
            require(parent < index, format!("VBN bone {index} comes before its parent {parent}"))?;
        }
        require(bone.scale.iter().all(|s| (s - 1.0).abs() < RIGID_TOLERANCE), format!("VBN bone {index} is scaled"))?;
    }
    let local = |frame: usize, index: usize| -> Result<Mat4, String> {
        let sample = omo.sample(frame, index)?;
        let bone = &rig.bones[index];
        let translation = sample.translation.unwrap_or(Vec3::from_array(bone.translation));
        Ok(Mat4::from_rotation_translation(sample.rotation, translation))
    };
    let start = local(0, 0)?.inverse();
    let mut deltas = Vec::with_capacity(omo.frames);
    for frame in 0..omo.frames {
        let root_local = local(frame, 0)?;
        let mut world: Vec<Mat4> = Vec::with_capacity(count);
        for (index, bone) in rig.bones.iter().enumerate() {
            let value = if index == 0 {
                matrix(&bone.inverse_bind) * start * root_local
            } else {
                match bone.parent_index(count) {
                    Some(parent) => world[parent] * local(frame, index)?,
                    None => world[0] * root_local.inverse() * local(frame, index)?,
                }
            };
            world.push(value);
        }
        deltas.push(world.iter().zip(&rig.bones).map(|(w, bone)| *w * matrix(&bone.bind)).collect());
    }
    Ok(BoneDeltas { deltas })
}

/// Rotation and translation of a rigid delta.
fn rigid(delta: &Mat4) -> Result<(Quat, Vec3), String> {
    let (scale, rotation, translation) = delta.to_scale_rotation_translation();
    require(
        scale.to_array().iter().all(|s| (s - 1.0).abs() < RIGID_TOLERANCE),
        format!("bone delta is not rigid (scale {scale:?})"),
    )?;
    Ok((rotation.normalize(), translation))
}

/// One reduced u16-keyed curve within the converter's room; a coarsened tolerance is noted.
fn keyed<const N: usize>(
    codec: u32,
    samples: &[[f32; N]],
    tolerance: f32,
    budget: &mut ConverterBudget,
    label: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    let (frames, used) = reduce_within_limit(samples, tolerance, budget.room()).map_err(|e| format!("{label}: {e}"))?;
    if used > tolerance {
        notes.push(format!("{label}: keys coarsened to tolerance {used} (from {tolerance}) to fit the Over Boost anim converter"));
    }
    let keys = frames
        .into_iter()
        .map(|frame| u16::try_from(frame).map(|frame16| (frame16, samples[frame])).map_err(|_| format!("{label}: frame {frame} past a u16 key")))
        .collect::<Result<Vec<_>, _>>()?;
    let curve = keyed_curve(codec, &keys);
    budget.push(curve.len()).map_err(|e| format!("{label}: {e}"))?;
    Ok(curve)
}

/// Native OB sub_140055E80 dispatches flags & 0xF00 == 0x200 to u16 key indices, aligned to four
/// bytes; sub_140055C20 reads raw floats when the low nibble is zero and blends the two keys
/// around the frame per component: 0x3200 (vec3) and 0x4200 (quat). One Transform track per
/// bone; rotation and translation keep the keys within [`ROTATION_KEY_TOLERANCE`] /
/// [`TRANSLATION_KEY_TOLERANCE`] (`linear_keys`) and is coarsened only where the converter's
/// buffer has no room for it (`format::ob_anim_converter`; the dense 7,000-frame clips of
/// `mbon_capital_territory` crashed it). Returns the notes of curves coarsened to fit.
fn write_clip(tracks: &[(String, Vec<(Quat, Vec3)>)], path: &Path) -> Result<Vec<String>, String> {
    use ssbh_lib::formats::anim::{Anim, Property, TrackTypeV1, TrackV1};
    use ssbh_lib::SsbhByteBuffer;
    let frames = tracks.first().map(|(_, keys)| keys.len()).ok_or("clip without tracks")?;
    require(tracks.iter().all(|(_, keys)| keys.len() == frames), "clip tracks differ in length")?;
    require((2..=usize::from(u16::MAX) + 1).contains(&frames), format!("stage clip of {frames} frames"))?;
    let clip = path.file_name().ok_or("clip path without a file name")?.to_string_lossy().into_owned();
    let constant = |magic: u32, values: &[f32]| {
        let mut b = magic.to_le_bytes().to_vec();
        for v in values {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    };
    let flag = |v: u16| {
        let mut b = 0x1013u32.to_le_bytes().to_vec();
        b.extend_from_slice(&v.to_le_bytes());
        b
    };
    let mut notes = Vec::new();
    let mut buffers = Vec::new();
    let mut track_list = Vec::new();
    let mut budget = ConverterBudget::default();
    let fixed = |buffer: Vec<u8>, budget: &mut ConverterBudget| -> Result<Vec<u8>, String> {
        budget.push(buffer.len()).map_err(|e| format!("{clip}: {e}"))?;
        Ok(buffer)
    };
    for (name, keys) in tracks {
        // Linear blending needs neighbouring quaternions on one hemisphere.
        let mut rotations: Vec<[f32; 4]> = Vec::with_capacity(frames);
        let mut previous: Option<Quat> = None;
        for (rotation, _) in keys {
            let aligned = match previous {
                Some(before) if before.dot(*rotation) < 0.0 => -*rotation,
                _ => *rotation,
            };
            rotations.push(aligned.to_array());
            previous = Some(aligned);
        }
        let translations: Vec<[f32; 3]> = keys.iter().map(|(_, translation)| translation.to_array()).collect();
        let base = buffers.len() as u64;
        // Converter order: CompensateScale, Scale, Rotate, Translate, Visibility.
        buffers.push(fixed(flag(0), &mut budget)?);
        buffers.push(fixed(constant(0x3003, &[1.0, 1.0, 1.0]), &mut budget)?);
        buffers.push(keyed(QUAT_CODEC, &rotations, ROTATION_KEY_TOLERANCE, &mut budget, &format!("{clip} {name} Rotate"), &mut notes)?);
        buffers.push(keyed(VEC3_CODEC, &translations, TRANSLATION_KEY_TOLERANCE, &mut budget, &format!("{clip} {name} Translate"), &mut notes)?);
        buffers.push(fixed(flag(0x7fff), &mut budget)?);
        track_list.push(TrackV1 {
            name: name.as_str().into(),
            track_type: TrackTypeV1::Transform,
            properties: ["CompensateScale", "Scale", "Rotate", "Translate", "Visibility"]
                .iter()
                .enumerate()
                .map(|(i, n)| Property { name: (*n).into(), buffer_index: base + i as u64 })
                .collect::<Vec<_>>()
                .into(),
        });
    }
    let end = (frames - 1) as f32;
    let animation = Anim::V12 {
        name: clip.as_str().into(),
        unk1: end / CLIP_RATE,
        final_frame_index: CLIP_RATE,
        unk2: end,
        unk3: 0.0,
        tracks: track_list.into(),
        buffers: buffers.into_iter().map(SsbhByteBuffer::from).collect::<Vec<_>>().into(),
    };
    check_converter_capacity(&animation).map_err(|e| format!("{clip}: {e}"))?;
    animation.write_to_file(path).map_err(|e| e.to_string())?;
    Ok(notes)
}

/// Part index of a mesh object written by the port (`p<part>n<nud>_...`).
fn mesh_part(name: &str) -> Result<usize, String> {
    let digits = name.strip_prefix('p').and_then(|rest| rest.split('n').next()).ok_or_else(|| format!("mesh {name} has no part prefix"))?;
    digits.parse().map_err(|_| format!("mesh {name} has no part prefix"))
}

fn transform_mesh(mesh: &mut MeshData, delta: &Mat4) -> Result<(), String> {
    for object in &mut mesh.objects {
        for attribute in &mut object.positions {
            match &mut attribute.data {
                VectorData::Vector3(values) => values.iter_mut().for_each(|v| *v = delta.transform_point3(*v)),
                _ => return Err(format!("{}: unexpected position encoding", object.name)),
            }
        }
        for attribute in object.normals.iter_mut().chain(&mut object.tangents).chain(&mut object.binormals) {
            match &mut attribute.data {
                VectorData::Vector3(values) => values.iter_mut().for_each(|v| *v = delta.transform_vector3(*v).normalize_or_zero()),
                VectorData::Vector4(values) => values.iter_mut().for_each(|v| *v = delta.transform_vector3(v.truncate()).normalize_or_zero().extend(v.w)),
                _ => return Err(format!("{}: unexpected normal / tangent encoding", object.name)),
            }
        }
    }
    Ok(())
}

/// One prepared kind: the files to write and the placement keys of its rows.
struct Prepared {
    folder: String,
    dir: std::path::PathBuf,
    mesh: MeshData,
    skeleton: Option<SkelData>,
    /// (file name, tracks) per hold variant; variant k is `VDK_ANIM_INDEX` k + 1.
    clips: Vec<(String, Vec<(String, Vec<(Quat, Vec3)>)>)>,
    variants: Vec<[usize; 2]>,
    collision: Collision,
    looping: bool,
}

enum Collision {
    Keep,
    Remove,
    /// The posed source collision; turned into HKT for every kind in parallel.
    Replace(CollisionTriMesh),
}

fn prepare(
    definition: &ObjectDefinition,
    placements: &[&ObjectPlacement],
    folder: &str,
    stage_root: &Path,
    block_pose: Option<usize>,
    kinds: &mut Vec<Value>,
) -> Result<Option<Prepared>, String> {
    let program = Program::of(placements[0].program_id)?;
    require(placements.iter().all(|p| p.program_id == placements[0].program_id), format!("{folder}: placements mix object programs"))?;
    if program == Program::BreakOnly {
        kinds.push(json!({"folder": folder, "program": program.name(), "result": "static: the motion only starts after a break"}));
        return Ok(None);
    }
    require(definition.skeletons.len() == 1 && definition.motions.len() == 1, format!("{folder}: one skeleton and one motion required"))?;
    let rig = Vbn::parse(&definition.skeletons[0]).map_err(|e| format!("{folder}: {e}"))?;
    let omo = Omo::parse(&definition.motions[0]).map_err(|e| format!("{folder}: {e}"))?;
    let deltas = bone_deltas(&rig, &omo).map_err(|e| format!("{folder}: {e}"))?;
    let mut part_bones = BTreeMap::new();
    for values in definition.text.values("bind") {
        let [part, bone] = values else { return Err(format!("{folder}: malformed bind {values:?}")) };
        let (part, bone): (usize, usize) = (part.parse().map_err(|_| format!("{folder}: bind part {part}"))?, bone.parse().map_err(|_| format!("{folder}: bind bone {bone}"))?);
        require(part < definition.parts.len() && bone < rig.bones.len(), format!("{folder}: bind {part} -> {bone} out of range"))?;
        require(part_bones.insert(part, bone).is_none(), format!("{folder}: part {part} bound twice"))?;
    }
    require(part_bones.len() == definition.parts.len(), format!("{folder}: {} binds for {} parts", part_bones.len(), definition.parts.len()))?;

    let dir = stage_root.join("0/0").join(folder).join("0");
    let mesh_path = dir.join(format!("{folder}__maya__.numshb"));
    require(!dir.join(format!("{folder}__maya__.nuanmb")).exists(), format!("{folder}: motion repair needs the static conversion; port the stage again"))?;
    let mut mesh = MeshData::from_file(&mesh_path).map_err(|e| format!("{}: {e}", mesh_path.display()))?;
    for object in &mesh.objects {
        require(object.parent_bone_name.is_empty() && object.bone_influences.is_empty(), format!("{folder}: {} is not a static conversion", object.name))?;
    }
    let collision_path = stage_root.join("0/0").join(folder).join("map_hit.hkt");

    if program == Program::PoseLibrary {
        let pose = block_pose.ok_or_else(|| format!("{folder}: object program 1000 / 1001 needs --block-pose"))?;
        let frame = pose.min(omo.frames - 1);
        require(part_bones.values().all(|bone| *bone == 0), format!("{folder}: pose library parts must use bone 0"))?;
        let delta = deltas.deltas[frame][0];
        kinds.push(json!({"folder": folder, "program": program.name(), "pose": pose, "frame": frame, "frames": omo.frames,
            "result": if delta.abs_diff_eq(Mat4::IDENTITY, 1e-6) { "static: the pose equals the conversion" } else { "pose baked into mesh and collision" }}));
        if delta.abs_diff_eq(Mat4::IDENTITY, 1e-6) {
            return Ok(None);
        }
        transform_mesh(&mut mesh, &delta).map_err(|e| format!("{folder}: {e}"))?;
        let collisions: Vec<Vec<u8>> = definition.parts.iter().flat_map(|part| part.collisions.iter().cloned()).collect();
        let collision = if collisions.is_empty() {
            Collision::Keep
        } else {
            let mut shape = vcl_mesh(&collisions).map_err(|e| format!("{folder}: {e}"))?;
            let delta64 = DMat4::from_cols_array(&delta.to_cols_array().map(f64::from));
            for point in &mut shape.vertices {
                *point = delta64.transform_point3(DVec3::from_array(*point)).to_array();
            }
            Collision::Replace(shape)
        };
        return Ok(Some(Prepared { folder: folder.into(), dir, mesh, skeleton: None, clips: Vec::new(), variants: Vec::new(), collision, looping: false }));
    }

    // A playing kind: one Over Boost root bone per bone its parts use.
    let used: BTreeSet<usize> = part_bones.values().copied().collect();
    let names: Vec<String> = used.iter().map(|&bone| rig.bones[bone].name.clone()).collect();
    require(names.iter().all(|n| !n.is_empty()) && names.iter().collect::<BTreeSet<_>>().len() == names.len(), format!("{folder}: bone names must be unique"))?;
    for object in &mut mesh.objects {
        let part = mesh_part(&object.name)?;
        let bone = *part_bones.get(&part).ok_or_else(|| format!("{folder}: mesh {} has no bound part", object.name))?;
        object.parent_bone_name = rig.bones[bone].name.clone();
    }
    // MB keeps the holds per placement, so the kind gets one clip per distinct hold, keyed 1..N
    // for `VDK_ANIM_INDEX` (the packer numbers a folder's Transform clips in file-name order).
    let variants: Vec<[usize; 2]> =
        placements.iter().map(|p| program.holds(p)).collect::<Result<BTreeSet<_>, _>>().map_err(|e| format!("{folder}: {e}"))?.into_iter().collect();
    require(variants.len() <= MAX_CLIPS, format!("{folder}: {} hold variants; a stage model takes {MAX_CLIPS} clips", variants.len()))?;
    let mut clips = Vec::with_capacity(variants.len());
    for (variant, holds) in variants.iter().enumerate() {
        let frames = program.frames(omo.frames, *holds);
        let mut tracks = Vec::with_capacity(used.len());
        for &bone in &used {
            let keys = frames.iter().map(|&frame| rigid(&deltas.deltas[frame][bone])).collect::<Result<Vec<_>, _>>().map_err(|e| format!("{folder} bone {bone}: {e}"))?;
            tracks.push((rig.bones[bone].name.clone(), keys));
        }
        let file = if variant == 0 { format!("{folder}__maya__.nuanmb") } else { format!("{folder}_v{}__maya__.nuanmb", variant + 1) };
        clips.push((file, tracks));
    }
    let skeleton = SkelData {
        major_version: 1,
        minor_version: 0,
        bones: names
            .iter()
            .map(|name| BoneData { name: name.clone(), parent_index: None, transform: Mat4::IDENTITY, billboard_type: BillboardType::Disabled })
            .collect(),
    };
    let collision = if collision_path.exists() { Collision::Remove } else { Collision::Keep };
    kinds.push(json!({"folder": folder, "program": program.name(), "frames": omo.frames,
        "clips": variants.iter().map(|holds| json!({"holds": holds, "frames": program.frames(omo.frames, *holds).len()})).collect::<Vec<_>>(),
        "bones": names, "collisionRemoved": matches!(collision, Collision::Remove),
        "waits": placements.iter().map(|p| program.wait(p)).collect::<Result<Vec<_>, _>>()?}));
    Ok(Some(Prepared { folder: folder.into(), dir, mesh, skeleton: Some(skeleton), clips, variants, collision, looping: program != Program::Once }))
}

pub fn repair(source: &Path, root: &Path, report: &Path, block_pose: Option<usize>) -> Result<Value, String> {
    let stage = StagePackage::read_path(source).map_err(|e| e.to_string())?;
    let info: Value = serde_json::from_slice(&std::fs::read(report).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let object_reports = info["objects"].as_array().ok_or("missing port object report")?;
    let mut number_to_source = BTreeMap::new();
    let mut prepared = BTreeMap::new();
    let mut kinds = Vec::new();
    let mut pose_library = false;
    for (number, row) in object_reports.iter().enumerate() {
        let index = row["mbonObject"].as_u64().ok_or("missing source object index")? as usize;
        number_to_source.insert(number, index);
        let definition = stage.objects.get(index).ok_or("source object out of range")?;
        if !definition.animated {
            continue;
        }
        let folder = row["folder"].as_str().ok_or("missing object folder")?;
        require(Path::new(folder).components().count() == 1 && !folder.contains(['/', '\\']), "invalid object folder")?;
        let placements: Vec<&ObjectPlacement> = stage.placements.objects.iter().filter(|p| p.object == index).collect();
        require(!placements.is_empty(), format!("{folder}: animated object without placements"))?;
        pose_library |= Program::of(placements[0].program_id)? == Program::PoseLibrary;
        if let Some(kind) = prepare(definition, &placements, folder, root, block_pose, &mut kinds)? {
            prepared.insert(index, (Program::of(placements[0].program_id)?, kind));
        }
    }
    require(!kinds.is_empty(), "the stage has no animated objects")?;
    require(block_pose.is_none() || pose_library, "--block-pose given, but the stage has no object program 1000 / 1001")?;

    let csv_path = root.join("0/0/info/placement.csv");
    let csv = std::fs::read_to_string(&csv_path).map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    let mut used = BTreeSet::new();
    let mut playing_rows = 0;
    for line in csv.lines() {
        let mut fields: Vec<String> = line.split(',').map(str::to_owned).collect();
        require(fields.len() % 2 == 0, "malformed target placement row")?;
        let get = |key: &str| fields.chunks_exact(2).find(|p| p[0] == key).map(|p| p[1].clone());
        if get("VDK_TYPE").as_deref() == Some("OBJECT") {
            let number: usize = get("VDK_OBJECTNUMBER").ok_or("missing object number")?.parse().map_err(|_| "invalid object number")?;
            let index = *number_to_source.get(&number).ok_or("unmapped object number")?;
            let coordinate = |key: &str| -> Result<f32, String> { get(key).ok_or("missing coordinate")?.parse().map_err(|_| "bad coordinate".into()) };
            let position = [coordinate("VDK_POSITION_X")?, coordinate("VDK_POSITION_Y")?, coordinate("VDK_POSITION_Z")?];
            let rotation = [coordinate("VDK_ROTATION_X")?, coordinate("VDK_ROTATION_Y")?, coordinate("VDK_ROTATION_Z")?];
            let (locator, placement) = stage
                .placements
                .objects
                .iter()
                .enumerate()
                .find(|(i, p)| !used.contains(i) && p.object == index && p.position == position && p.rotation == rotation)
                .ok_or("target placement does not match a source locator")?;
            used.insert(locator);
            if let Some((program, kind)) = prepared.get(&index).filter(|(program, _)| program.plays()) {
                let wait = program.wait(placement)?.to_string();
                let holds = program.holds(placement)?;
                let variant = kind.variants.iter().position(|v| *v == holds).ok_or("placement holds without a clip")?;
                let index = (variant + 1).to_string();
                let looping = if kind.looping { "TRUE" } else { "FALSE" };
                for (key, value) in [("VDK_PLACEMENT_NAME", placement.name.as_str()), ("VDK_PROGRAMID", "1"), ("VDK_ANIM_INDEX", index.as_str()),
                    ("VDK_ANIM_WAIT", wait.as_str()), ("VDK_ANIM_OFFSET", "0"), ("VDK_ANIM_LOOP", looping)]
                {
                    match fields.chunks_exact_mut(2).find(|p| p[0] == key) {
                        Some(pair) => pair[1] = value.into(),
                        None => fields.extend([key.into(), value.into()]),
                    }
                }
                playing_rows += 1;
            }
        }
        lines.push(fields.join(","));
    }
    require(used.len() == stage.placements.objects.len(), "source placement coverage incomplete")?;

    // Havok Content Tools run once per posed collision (about 0.7 s each), so in parallel.
    let posed: Vec<(&str, &CollisionTriMesh)> = prepared
        .values()
        .filter_map(|(_, kind)| match &kind.collision {
            Collision::Replace(shape) => Some((kind.folder.as_str(), shape)),
            _ => None,
        })
        .collect();
    let mut collisions = BTreeMap::new();
    if !posed.is_empty() {
        let filter_manager = havok_filter_manager()?;
        let built: Vec<(&str, Vec<u8>)> = posed
            .par_iter()
            .map(|(folder, shape)| {
                let (bytes, hit) = mesh_to_hkt(shape, &filter_manager).map_err(|e| format!("{folder}: {e}"))?;
                require(hit.source_triangles == hit.hkt_triangles, format!("{folder}: posed collision lost faces"))?;
                Ok((*folder, bytes))
            })
            .collect::<Result<_, String>>()?;
        collisions.extend(built);
    }
    let mut removed = 0;
    let mut coarsened = Vec::new();
    for (_, kind) in prepared.values() {
        kind.mesh.write_to_file(kind.dir.join(format!("{}__maya__.numshb", kind.folder))).map_err(|e| e.to_string())?;
        if let Some(skeleton) = &kind.skeleton {
            skeleton.write_to_file(kind.dir.join(format!("{}__maya__.nusktb", kind.folder))).map_err(|e| e.to_string())?;
        }
        for (file, tracks) in &kind.clips {
            coarsened.extend(write_clip(tracks, &kind.dir.join(file))?);
        }
        let collision_path = kind.dir.parent().ok_or("missing object directory")?.join("map_hit.hkt");
        match &kind.collision {
            Collision::Keep => {}
            Collision::Remove => {
                std::fs::remove_file(&collision_path).map_err(|e| format!("{}: {e}", collision_path.display()))?;
                removed += 1;
            }
            Collision::Replace(_) => std::fs::write(&collision_path, &collisions[kind.folder.as_str()]).map_err(|e| format!("{}: {e}", collision_path.display()))?,
        }
    }
    std::fs::write(&csv_path, format!("{}\r\n", lines.join("\r\n"))).map_err(|e| e.to_string())?;
    Ok(json!({"objects": kinds, "playingRows": playing_rows, "collisionsRemoved": removed, "blockPose": block_pose,
        "codec": "OMO 1.0: T2, R5 / R6 / R7", "pose": "world-space bone delta B * rel(t) * B^-1, frame 0 = static conversion",
        "coarsenedCurves": coarsened}))
}
