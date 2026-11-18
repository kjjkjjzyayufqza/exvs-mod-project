//! Force OMO1.0 data adapter using EXVS Mod Project's existing VS2 motion writer.
//!
//! The decoding layout follows the existing MBON `omo_calibrate.decode_omo`
//! implementation. Runtime action IDs and part ownership remain caller inputs.

use std::path::Path;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ssbh_data::anim_data::{AnimData, GroupType, Transform};

use super::force_container::{ForceArchive, ForceFhmFolder};
use super::force_model::{parse_force_vbn, ForceVbn};
use crate::ssbh_motion_interchange::{
    write_motion_clip_as_nuanmb_with_options, ChannelLayout, MotionBone, MotionClip, MotionFrame,
    MotionSkeleton, NuanmbWriteOptions, EXVS2_SAMPLE_RATE_HZ, MAX_MOTION_FRAME_COUNT,
};

const MAX_OMO_BYTES: usize = 64 * 1024 * 1024;
const MAX_OMO_NODES: usize = 1024;
const MAX_OMO_SAMPLES: usize = 1_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceOmoSample {
    pub translation: Option<[f32; 3]>,
    pub rotation: Option<[f32; 4]>,
    pub scale: Option<[f32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceOmo {
    pub rig_flags: u16,
    pub node_count: usize,
    pub frame_count: usize,
    pub key_stride: usize,
    pub node_flags: Vec<u32>,
    pub frames: Vec<Vec<ForceOmoSample>>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceMotionOwner {
    HostBody,
    Part,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceMotionWriteOptions {
    pub owner: ForceMotionOwner,
    /// Caller establishes directional/additive ownership from the bank layout.
    pub additive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceMotionExportReport {
    pub output_path: String,
    pub source_omo_sha256: String,
    pub source_vbn_sha256: String,
    pub output_sha256: String,
    pub output_bytes: usize,
    pub rig_flags: u16,
    pub frame_count: usize,
    pub source_animated_nodes: usize,
    pub written_bone_names: Vec<String>,
    pub omitted_helper_names: Vec<String>,
    pub owner: ForceMotionOwner,
    pub additive: bool,
    pub game_runtime_verified: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceMotionSegmentReport {
    /// Inclusive source-frame bounds. Adjacent segments share one boundary key.
    pub source_frame_start: usize,
    pub source_frame_end: usize,
    pub source_frame_count: usize,
    /// Multiple files require explicit action sequencing; they are not one slot.
    pub requires_sequence: bool,
    pub export: ForceMotionExportReport,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceMotionBankLeaf {
    pub source_path: Vec<usize>,
    /// None is the action owner; Some retains an additional raw source ID.
    pub additional_source_model_id: Option<u32>,
    pub rig_flags: u16,
    pub frame_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceMotionBankEntry {
    pub source_action_id: u32,
    pub source_path: Vec<usize>,
    pub additional_source_model_ids: Vec<u32>,
    pub leaves: Vec<ForceMotionBankLeaf>,
}

fn fail(message: impl AsRef<str>) -> String {
    format!("Force motion: {}", message.as_ref())
}

fn span(data: &[u8], offset: usize, size: usize, end: usize) -> Result<&[u8], String> {
    let stop = offset
        .checked_add(size)
        .ok_or_else(|| fail("range overflow"))?;
    if end > data.len() || stop > end {
        return Err(fail("read exceeds its source section"));
    }
    data.get(offset..stop)
        .ok_or_else(|| fail("invalid byte range"))
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_be_bytes(
        span(data, offset, 2, data.len())?.try_into().unwrap(),
    ))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_be_bytes(
        span(data, offset, 4, data.len())?.try_into().unwrap(),
    ))
}

fn floats<const N: usize>(data: &[u8], offset: usize, end: usize) -> Result<[f64; N], String> {
    let bytes = span(data, offset, N * 4, end)?;
    let mut result = [0.0; N];
    for (index, value) in result.iter_mut().enumerate() {
        *value = f32::from_bits(u32::from_be_bytes(
            bytes[index * 4..index * 4 + 4].try_into().unwrap(),
        )) as f64;
        if !value.is_finite() {
            return Err(fail("nonfinite OMO parameter"));
        }
    }
    Ok(result)
}

fn finite_f32(value: f64) -> Result<f32, String> {
    let value = value as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(fail("decoded value exceeds finite binary32"))
    }
}

fn quaternion(xyz: [f64; 3]) -> Result<[f32; 4], String> {
    let [x, y, z] = xyz;
    let w = (1.0 - (x * x + y * y + z * z)).max(0.0).sqrt();
    Ok([
        finite_f32(x)?,
        finite_f32(y)?,
        finite_f32(z)?,
        finite_f32(w)?,
    ])
}

#[derive(Clone, Copy)]
enum Rotation {
    Interpolated([f64; 3], [f64; 3], usize),
    Axis([f64; 3], f64, usize),
    Constant([f64; 3]),
}

#[derive(Clone)]
struct Channel {
    key_offset: usize,
    translation: Option<([f64; 3], [f64; 3], usize)>,
    rotation: Option<Rotation>,
    scale: Option<([f64; 3], [f64; 3], usize)>,
}

/// Decode the same observed OMO1.0 layouts as the existing MBON data adapter.
/// Missing TRS channels remain None; no rest/helper animation is invented here.
pub fn parse_force_omo(data: &[u8]) -> Result<ForceOmo, String> {
    if data.len() > MAX_OMO_BYTES
        || data.get(..4) != Some(b"OMO\0")
        || u16_at(data, 4)? != 1
        || u16_at(data, 6)? != 0
    {
        return Err(fail("unsupported OMO1.0 header"));
    }
    let rig_flags = u16_at(data, 12)?;
    let node_count = usize::from(u16_at(data, 14)?);
    let frame_count = usize::from(u16_at(data, 16)?);
    let key_stride = usize::from(u16_at(data, 18)?);
    let node_at = u32_at(data, 20)? as usize;
    let parameter_at = u32_at(data, 24)? as usize;
    let key_at = u32_at(data, 28)? as usize;
    if node_count == 0
        || node_count > MAX_OMO_NODES
        || frame_count == 0
        || frame_count > MAX_MOTION_FRAME_COUNT
        || node_count
            .checked_mul(frame_count)
            .filter(|n| *n <= MAX_OMO_SAMPLES)
            .is_none()
        || node_at < 32
        || parameter_at < node_at
        || key_at < parameter_at
    {
        return Err(fail("invalid counts or section order"));
    }
    span(data, node_at, node_count * 12, parameter_at)?;
    span(data, key_at, frame_count * key_stride, data.len())?;
    let mut channels = Vec::with_capacity(node_count);
    let mut node_flags = Vec::with_capacity(node_count);
    for index in 0..node_count {
        let at = node_at + 12 * index;
        let flags = u32_at(data, at)?;
        let present = flags >> 24;
        if present & !7 != 0 {
            return Err(fail("unobserved OMO channel-presence bits"));
        }
        let mut p = parameter_at
            .checked_add(u32_at(data, at + 4)? as usize)
            .ok_or_else(|| fail("parameter offset overflow"))?;
        let key_offset = u32_at(data, at + 8)? as usize;
        let mut consumed = 0;
        let mut channel = Channel {
            key_offset,
            translation: None,
            rotation: None,
            scale: None,
        };
        if present & 1 != 0 {
            if (flags >> 16) as u8 != 8 {
                return Err(fail("unsupported OMO translation encoding"));
            }
            channel.translation = Some((
                floats(data, p, key_at)?,
                floats(data, p + 12, key_at)?,
                consumed,
            ));
            p += 24;
            consumed += 6;
        }
        if present & 2 != 0 {
            channel.rotation = Some(match ((flags >> 8) as u8) & 0xF0 {
                0x50 => {
                    let value = Rotation::Interpolated(
                        floats(data, p, key_at)?,
                        floats(data, p + 12, key_at)?,
                        consumed,
                    );
                    p += 24;
                    consumed += 6;
                    value
                }
                0x60 => {
                    let values = floats::<4>(data, p, key_at)?;
                    p += 16;
                    let value = Rotation::Axis(
                        [values[0], values[1], values[2]],
                        values[3] * (1.0 / 65535.0),
                        consumed,
                    );
                    consumed += 2;
                    value
                }
                0x70 => {
                    let value = Rotation::Constant(floats(data, p, key_at)?);
                    p += 12;
                    value
                }
                _ => return Err(fail("unsupported OMO rotation encoding")),
            });
        }
        if present & 4 != 0 {
            if flags as u8 & 0xF0 != 0x80 {
                return Err(fail("unsupported OMO scale encoding"));
            }
            channel.scale = Some((
                floats(data, p, key_at)?,
                floats(data, p + 12, key_at)?,
                consumed,
            ));
            consumed += 6;
        }
        if consumed > 0
            && key_offset
                .checked_add(consumed)
                .filter(|n| *n <= key_stride)
                .is_none()
        {
            return Err(fail("node keys exceed a frame stride"));
        }
        node_flags.push(flags);
        channels.push(channel);
    }
    let mut frames = Vec::with_capacity(frame_count);
    for frame in 0..frame_count {
        let base = key_at + frame * key_stride;
        let mut samples = Vec::with_capacity(node_count);
        for channel in &channels {
            let keys = base
                .checked_add(channel.key_offset)
                .ok_or_else(|| fail("key offset overflow"))?;
            let vector =
                |lo: [f64; 3], range: [f64; 3], offset: usize| -> Result<[f32; 3], String> {
                    let mut value = [0.0; 3];
                    for axis in 0..3 {
                        value[axis] = finite_f32(
                            lo[axis]
                                + range[axis]
                                    * (1.0 / 65535.0)
                                    * f64::from(u16_at(data, keys + offset + axis * 2)?),
                        )?;
                    }
                    Ok(value)
                };
            let translation = channel
                .translation
                .map(|(lo, range, offset)| vector(lo, range, offset))
                .transpose()?;
            let scale = channel
                .scale
                .map(|(lo, range, offset)| vector(lo, range, offset))
                .transpose()?;
            let rotation = match channel.rotation {
                Some(Rotation::Interpolated(lo, range, offset)) => {
                    let mut xyz = [0.0; 3];
                    for axis in 0..3 {
                        xyz[axis] = lo[axis]
                            + range[axis]
                                * (1.0 / 65535.0)
                                * f64::from(u16_at(data, keys + offset + axis * 2)?);
                    }
                    Some(quaternion(xyz)?)
                }
                Some(Rotation::Axis(mut lo, range, offset)) => {
                    lo[2] += range * f64::from(u16_at(data, keys + offset)?);
                    Some(quaternion(lo)?)
                }
                Some(Rotation::Constant(xyz)) => Some(quaternion(xyz)?),
                None => None,
            };
            samples.push(ForceOmoSample {
                translation,
                rotation,
                scale,
            });
        }
        frames.push(samples);
    }
    Ok(ForceOmo {
        rig_flags,
        node_count,
        frame_count,
        key_stride,
        node_flags,
        frames,
    })
}

/// Bind OMO node i to VBN animated bone i. Only the source animated subset is
/// emitted; attachment/rest-only bones stay in the target skeleton without keys.
pub fn force_omo_to_motion_clip(
    omo: &ForceOmo,
    skeleton: &ForceVbn,
    name: &str,
    additive: bool,
) -> Result<MotionClip, String> {
    if omo.node_count == 0
        || omo.frame_count == 0
        || omo.frame_count > MAX_MOTION_FRAME_COUNT
        || omo.frames.len() != omo.frame_count
        || omo.frames.iter().any(|frame| frame.len() != omo.node_count)
        || u32::from(omo.rig_flags) != skeleton.rig_flags
        || omo.node_count > skeleton.animation_bone_count as usize
        || omo.node_count > skeleton.bones.len()
    {
        return Err(fail("OMO rig/node count does not match the paired VBN"));
    }
    let mut bones = Vec::with_capacity(omo.node_count);
    for bone in &skeleton.bones[..omo.node_count] {
        if bone.bone_type != 0
            || bone
                .parent_index
                .is_some_and(|parent| parent >= omo.node_count)
        {
            return Err(fail(
                "animated VBN prefix/type/parent does not match OMO node ownership",
            ));
        }
        let [x, y, z] = bone.rotation;
        let rotation =
            (Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x))
                .normalize();
        bones.push(MotionBone {
            name: bone.name.clone(),
            parent_index: bone.parent_index,
            rest_local: Transform {
                translation: Vec3::from_array(bone.translation),
                rotation,
                scale: Vec3::from_array(bone.scale),
            },
        });
    }
    let mut frames = Vec::with_capacity(omo.frame_count);
    for frame in &omo.frames {
        let local_transforms = frame
            .iter()
            .zip(&bones)
            .map(|(sample, bone)| {
                let base = if additive {
                    Transform {
                        translation: Vec3::ZERO,
                        rotation: Quat::IDENTITY,
                        scale: Vec3::ONE,
                    }
                } else {
                    bone.rest_local
                };
                Transform {
                    translation: sample
                        .translation
                        .map(Vec3::from_array)
                        .unwrap_or(base.translation),
                    rotation: sample
                        .rotation
                        .map(Quat::from_array)
                        .unwrap_or(base.rotation),
                    scale: sample.scale.map(Vec3::from_array).unwrap_or(base.scale),
                }
            })
            .collect();
        frames.push(MotionFrame { local_transforms });
    }
    let clip = MotionClip {
        name: name.to_string(),
        sample_rate_hz: EXVS2_SAMPLE_RATE_HZ,
        skeleton: MotionSkeleton { bones },
        frames,
    };
    clip.validate().map_err(|e| fail(e.to_string()))?;
    Ok(clip)
}

/// Convert an existing clip's length units without changing its bone ownership.
///
/// Apply the same uniform factor to the paired model's vertices and skeleton
/// export. Scaling both rest and animated local translations gives
/// `G_scaled = S * G * inverse(S)`, preserving animated bind-space points in
/// the new units. Rotations, local scales, sampling and the animated prefix are
/// unchanged. This is not an arbitrary root-bone scale modifier: scaling root
/// translation also changes units, while a root-local scale leaves it alone.
/// The existing writer still decides whether host ATH nodes are omitted.
/// Invalid input or translation overflow leaves the clip unchanged.
pub fn scale_force_motion_clip_units(clip: &mut MotionClip, scale: f32) -> Result<(), String> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(fail("motion unit scale must be finite and positive"));
    }
    clip.validate().map_err(|error| fail(error.to_string()))?;
    if scale == 1.0 {
        return Ok(());
    }
    for bone in &clip.skeleton.bones {
        if !(bone.rest_local.translation * scale).is_finite() {
            return Err(fail(format!(
                "motion unit scale overflows rest translation for bone '{}'",
                bone.name
            )));
        }
    }
    for (frame_index, frame) in clip.frames.iter().enumerate() {
        for (bone_index, transform) in frame.local_transforms.iter().enumerate() {
            if !(transform.translation * scale).is_finite() {
                return Err(fail(format!(
                    "motion unit scale overflows translation for bone '{}' at frame {frame_index}",
                    clip.skeleton.bones[bone_index].name
                )));
            }
        }
    }
    for bone in &mut clip.skeleton.bones {
        bone.rest_local.translation *= scale;
    }
    for frame in &mut clip.frames {
        for transform in &mut frame.local_transforms {
            transform.translation *= scale;
        }
    }
    Ok(())
}

/// Write through the existing VS2 indexed-rotation/CompScale/Visibility writer.
/// The output must be a fresh candidate path. This does not register an action.
pub fn write_force_omo_as_nuanmb(
    data: &[u8],
    vbn_data: &[u8],
    output: &Path,
    options: ForceMotionWriteOptions,
) -> Result<ForceMotionExportReport, String> {
    if output.exists() {
        return Err(fail("output already exists"));
    }
    let name = output
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| fail("invalid output name"))?;
    let omo = parse_force_omo(data)?;
    let skeleton = parse_force_vbn(vbn_data)?;
    let clip = force_omo_to_motion_clip(&omo, &skeleton, name, options.additive)?;
    write_bound_clip(data, vbn_data, &omo, &clip, output, options)
}

/// Preserve every source frame using the existing <=256-key indexed writer.
/// No frame-rate conversion occurs. Long clips require caller-owned action
/// sequencing; this function does not invent motion/action IDs or an MSC bridge.
pub fn write_force_omo_segments(
    data: &[u8],
    vbn_data: &[u8],
    output_directory: &Path,
    stem: &str,
    options: ForceMotionWriteOptions,
) -> Result<Vec<ForceMotionSegmentReport>, String> {
    if stem.is_empty()
        || stem == "."
        || stem == ".."
        || stem
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return Err(fail("invalid output stem"));
    }
    let omo = parse_force_omo(data)?;
    let skeleton = parse_force_vbn(vbn_data)?;
    let clip = force_omo_to_motion_clip(&omo, &skeleton, stem, options.additive)?;
    let mut ranges = Vec::new();
    let mut start = 0;
    loop {
        let end = (start + 255).min(omo.frame_count - 1);
        ranges.push((start, end));
        if end == omo.frame_count - 1 {
            break;
        }
        start = end;
    }
    let requires_sequence = ranges.len() > 1;
    let outputs: Vec<_> = ranges
        .iter()
        .enumerate()
        .map(|(index, _)| {
            output_directory.join(if requires_sequence {
                format!("{stem}_segment_{index:03}.nuanmb")
            } else {
                format!("{stem}.nuanmb")
            })
        })
        .collect();
    if outputs.iter().any(|path| path.exists()) {
        return Err(fail("segment output already exists"));
    }
    ranges
        .into_iter()
        .zip(outputs)
        .map(|((start, end), output)| {
            let mut segment = clip.clone();
            segment.frames = clip.frames[start..=end].to_vec();
            let export = write_bound_clip(data, vbn_data, &omo, &segment, &output, options)?;
            Ok(ForceMotionSegmentReport {
                source_frame_start: start,
                source_frame_end: end,
                source_frame_count: omo.frame_count,
                requires_sequence,
                export,
            })
        })
        .collect()
}

fn write_bound_clip(
    data: &[u8],
    vbn_data: &[u8],
    omo: &ForceOmo,
    clip: &MotionClip,
    output: &Path,
    options: ForceMotionWriteOptions,
) -> Result<ForceMotionExportReport, String> {
    if output.exists() {
        return Err(fail("output already exists"));
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| fail(e.to_string()))?;
        }
    }
    write_motion_clip_as_nuanmb_with_options(
        &clip,
        None,
        output,
        NuanmbWriteOptions {
            omit_ath_helper_bones: matches!(options.owner, ForceMotionOwner::HostBody),
            channel_layout: if options.additive {
                ChannelLayout::Stock { additive: true }
            } else {
                ChannelLayout::Dense
            },
        },
    )
    .map_err(|e| fail(e.to_string()))?;
    let reopened = AnimData::from_file(output).map_err(|e| fail(e.to_string()))?;
    let names: Vec<String> = reopened
        .groups
        .iter()
        .filter(|g| g.group_type == GroupType::Transform)
        .flat_map(|g| g.nodes.iter().map(|node| node.name.clone()))
        .collect();
    if reopened.major_version != 1
        || reopened.minor_version != 2
        || reopened.final_frame_index != (clip.frames.len() - 1) as f32
        || names.is_empty()
    {
        return Err(fail("NUANMB write/reopen changed clip identity"));
    }
    let omitted_helper_names = clip
        .skeleton
        .bones
        .iter()
        .filter(|bone| !names.contains(&bone.name))
        .map(|bone| bone.name.clone())
        .collect();
    let bytes = std::fs::read(output).map_err(|e| fail(e.to_string()))?;
    Ok(ForceMotionExportReport {
        output_path: output.to_string_lossy().into_owned(),
        source_omo_sha256: format!("{:x}", Sha256::digest(data)),
        source_vbn_sha256: format!("{:x}", Sha256::digest(vbn_data)),
        output_sha256: format!("{:x}", Sha256::digest(&bytes)),
        output_bytes: bytes.len(),
        rig_flags: omo.rig_flags,
        frame_count: clip.frames.len(),
        source_animated_nodes: omo.node_count,
        written_bone_names: names,
        omitted_helper_names,
        owner: options.owner,
        additive: options.additive,
        game_runtime_verified: false,
    })
}

/// Inspect a counted action bank and its raw additional-model ID lists. IDs are
/// preserved, not replaced by guessed target channels or source filename CRCs.
pub fn inspect_force_motion_bank(
    archive: &ForceArchive,
    bank_path: &[usize],
) -> Result<Vec<ForceMotionBankEntry>, String> {
    let folder = archive
        .member(bank_path)?
        .folder
        .as_ref()
        .ok_or_else(|| fail("motion bank is not FHM"))?;
    let mut path = bank_path.to_vec();
    path.push(0);
    let hashes = archive.member_bytes(&path)?;
    let count = u32_at(hashes, 0)? as usize;
    if count > 4096 || hashes.len() != 4 + count * 4 || folder.members.len() != count + 1 {
        return Err(fail("action count/hash list does not match bank members"));
    }
    let mut result = Vec::with_capacity(count);
    for index in 0..count {
        let mut entry_path = bank_path.to_vec();
        entry_path.push(index + 1);
        let member = archive.member(&entry_path)?;
        let mut entry = ForceMotionBankEntry {
            source_action_id: u32_at(hashes, 4 + index * 4)?,
            source_path: entry_path.clone(),
            additional_source_model_ids: Vec::new(),
            leaves: Vec::new(),
        };
        if let Some(nested) = &member.folder {
            if nested.members.len() < 2 {
                return Err(fail("empty action bundle"));
            }
            let mut ids_path = entry_path.clone();
            ids_path.push(0);
            let ids = archive.member_bytes(&ids_path)?;
            if ids.len() != (nested.members.len() - 2) * 4 {
                return Err(fail("additional-model list does not match bundle children"));
            }
            for child in 1..nested.members.len() {
                let source_id = if child == 1 {
                    None
                } else {
                    Some(u32_at(ids, (child - 2) * 4)?)
                };
                if let Some(id) = source_id {
                    entry.additional_source_model_ids.push(id);
                }
                let mut leaf_path = entry_path.clone();
                leaf_path.push(child);
                let data = archive.member_bytes(&leaf_path)?;
                if !data.starts_with(b"OMO\0") {
                    return Err(fail("action bundle contains an unsupported non-OMO child"));
                }
                entry.leaves.push(ForceMotionBankLeaf {
                    source_path: leaf_path,
                    additional_source_model_id: source_id,
                    rig_flags: u16_at(data, 12)?,
                    frame_count: usize::from(u16_at(data, 16)?),
                });
            }
        } else {
            let data = archive.member_bytes(&entry_path)?;
            if !data.starts_with(b"OMO\0") {
                return Err(fail("action bank member is not OMO or FHM"));
            }
            entry.leaves.push(ForceMotionBankLeaf {
                source_path: entry_path,
                additional_source_model_id: None,
                rig_flags: u16_at(data, 12)?,
                frame_count: usize::from(u16_at(data, 16)?),
            });
        }
        result.push(entry);
    }
    Ok(result)
}

/// Collect leaf paths dynamically, including automata banks outside the main bank.
pub fn collect_force_omo_leaves(archive: &ForceArchive) -> Result<Vec<Vec<usize>>, String> {
    fn walk(
        archive: &ForceArchive,
        folder: &ForceFhmFolder,
        path: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
    ) -> Result<(), String> {
        for member in &folder.members {
            path.push(member.index);
            if let Some(nested) = &member.folder {
                walk(archive, nested, path, out)?;
            } else if member.payload_offset.is_some()
                && archive.member_bytes(path)?.starts_with(b"OMO\0")
            {
                out.push(path.clone());
            }
            path.pop();
        }
        Ok(())
    }
    let mut result = Vec::new();
    walk(archive, &archive.root, &mut Vec::new(), &mut result)?;
    Ok(result)
}
