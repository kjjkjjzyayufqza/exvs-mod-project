//! MB / MBON stage texture scroll (`NU_VGM_TROLL0_VAL0..3`) → Over Boost material UV animation.
//!
//! MB stage vertex programs that read `cTextureScroll0_Value0..3` (bound from the NUD material
//! properties `NU_VGM_TROLL0_VAL0..3`; e.g. shader `0x11101100`, disassembled with
//! `sce-cgcdisasm`) offset the first UV set per axis, with time `t` = `cSysGlobalValue0.x` in frames:
//!
//! ```text
//! V0 = (mode u, mode v, amplitude u, -)   mode 0 off, (0, 1] linear, > 1 cosine
//! V1 = (duration u, duration v, amplitude v, -)
//! V2 = (time offset u, time offset v, pause u, -)
//! V3 = (time step u, time step v, pause v, -)
//! n      = offset + ceil(t / step)
//! period = duration + pause
//! phase  = frac(|n / period|) * |period|, negated when n < 0
//! p      = saturate(phase / duration)
//! linear:  uv += p            cosine:  uv += amplitude * cos(2 pi p)
//! ```
//!
//! Over Boost animates stage materials through the base model's `__nust__.nuanmb` (anim v1.2,
//! UvTransform tracks on `DiffuseUVTransform.TexcoordTranslate`, two-key linear `0x2200` buffers
//! over thousands of frames in every shipped stage that scrolls, e.g. `206stage206` water). The
//! offset is sampled at every frame, unwrapped (a linear scroll keeps rising instead of jumping
//! back by 1, which the repeating sampler cannot tell apart) and reduced to the keys a linear
//! interpolation needs (`linear_keys`). A track whose keys would not fit the room the converter's
//! buffer leaves for it (stepped or fast cosine scrolls over the whole clip, MB Brussels and
//! Africa Tower) is coarsened to the smallest tolerance that fits and reported. Translate sign: the SSBH UV
//! transform samples u at `scale * (u - tu)` and v at `1 - scale * (1 - v - tv)` (ssbh_wgpu
//! `TransformUv`), so `tu = -du`, `tv = dv`.

use std::collections::HashMap;
use std::io::Cursor;

use ssbh_lib::formats::anim::{Anim, Property, TrackTypeV1, TrackV1};
use ssbh_lib::SsbhByteBuffer;

use super::linear_keys::{keyed_curve, reduce_within_limit};
use crate::format::ob_anim_converter::{check_converter_capacity, ConverterBudget};

/// Property names of the four scroll vectors on a NUD material.
const SCROLL_PROPERTIES: [&str; 4] = ["NU_VGM_TROLL0_VAL0", "NU_VGM_TROLL0_VAL1", "NU_VGM_TROLL0_VAL2", "NU_VGM_TROLL0_VAL3"];
/// Animation length: ten minutes at 60 fps, longer than any battle, so the loop seam is never
/// reached (shipped stage material animations run 3,000..8,000 frames).
pub const ANIMATION_FRAMES: u32 = 36_000;
// Key frames are u16 indices.
const _: () = assert!(ANIMATION_FRAMES <= u16::MAX as u32);
const FRAMES_PER_SECOND: f32 = 60.0;
/// Largest UV error the key reduction may introduce (1/1024 of the texture).
const KEY_TOLERANCE: f32 = 1.0 / 1024.0;
/// Track buffer codec of shipped linear material keys: u16 frame indices, Vec2 values.
const LINEAR_U16_CODEC: u32 = 0x2200;
const TRANSLATE_PROPERTY: &str = "DiffuseUVTransform.TexcoordTranslate";

/// The four scroll vectors of one material, as raw f32 bits so a material key can hash them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UvScroll {
    bits: [[u32; 4]; 4],
}

impl UvScroll {
    /// The material's scroll, `None` when it has no scroll properties or both axes are off.
    pub fn from_properties(property: impl Fn(&str) -> Option<Vec<f32>>) -> Result<Option<Self>, String> {
        let vectors: Vec<Option<Vec<f32>>> = SCROLL_PROPERTIES.iter().map(|name| property(name)).collect();
        if vectors.iter().all(Option::is_none) {
            return Ok(None);
        }
        let mut bits = [[0u32; 4]; 4];
        for (index, vector) in vectors.into_iter().enumerate() {
            let values = vector.ok_or_else(|| format!("material has a partial texture scroll: {} is missing", SCROLL_PROPERTIES[index]))?;
            if values.len() != 4 {
                return Err(format!("{} holds {} values, 4 expected", SCROLL_PROPERTIES[index], values.len()));
            }
            for (component, value) in values.iter().enumerate() {
                bits[index][component] = value.to_bits();
            }
        }
        let scroll = Self { bits };
        Ok((scroll.axis(0).mode > 0.0 || scroll.axis(1).mode > 0.0).then_some(scroll))
    }

    fn value(&self, vector: usize, component: usize) -> f32 {
        f32::from_bits(self.bits[vector][component])
    }

    fn axis(&self, axis: usize) -> Axis {
        Axis {
            mode: self.value(0, axis),
            amplitude: if axis == 0 { self.value(0, 2) } else { self.value(1, 2) },
            duration: self.value(1, axis),
            offset: self.value(2, axis),
            step: self.value(3, axis),
            pause: if axis == 0 { self.value(2, 2) } else { self.value(3, 2) },
        }
    }

    /// `(du, dv)` the MB program adds to the UV at frame `t`.
    pub fn offset_at(&self, t: f32) -> [f32; 2] {
        [self.axis(0).offset_at(t), self.axis(1).offset_at(t)]
    }

    /// OB `TexcoordTranslate` keys `(frame, [tu, tv])` over [`ANIMATION_FRAMES`], and the key
    /// tolerance used ([`KEY_TOLERANCE`] unless the track had to be coarsened to fit `max_bytes`).
    pub fn translate_keys(&self, max_bytes: usize) -> Result<(Vec<(u16, [f32; 2])>, f32), String> {
        let axes = [self.axis(0), self.axis(1)];
        let mut unwrapped = [0.0f32; 2];
        let mut previous = [0.0f32; 2];
        let mut dense = Vec::with_capacity(ANIMATION_FRAMES as usize + 1);
        for frame in 0..=ANIMATION_FRAMES {
            let mut value = [0.0f32; 2];
            for axis in 0..2 {
                let raw = axes[axis].offset_at(frame as f32);
                if axes[axis].is_linear() && frame > 0 && raw < previous[axis] - 0.5 {
                    unwrapped[axis] += 1.0;
                }
                previous[axis] = raw;
                value[axis] = raw + unwrapped[axis];
            }
            dense.push([-value[0], value[1]]);
        }
        let (frames, tolerance) = reduce_within_limit(&dense, KEY_TOLERANCE, max_bytes)?;
        let keys = frames.into_iter().map(|frame| (frame as u16, dense[frame])).collect();
        Ok((keys, tolerance))
    }
}

#[derive(Clone, Copy, Debug)]
struct Axis {
    mode: f32,
    amplitude: f32,
    duration: f32,
    offset: f32,
    step: f32,
    pause: f32,
}

impl Axis {
    fn is_linear(&self) -> bool {
        self.mode > 0.0 && self.mode <= 1.0
    }

    /// The RSX program's arithmetic, including its IEEE edge cases: a zero step or duration
    /// gives an infinite or NaN quotient and `saturate` maps NaN to 0.
    fn offset_at(&self, t: f32) -> f32 {
        if self.mode <= 0.0 {
            return 0.0;
        }
        let steps = self.offset - (-t / self.step).floor();
        let period = self.duration + self.pause;
        let mut phase = (steps / period).abs().fract() * period.abs();
        if steps < 0.0 {
            phase = -phase;
        }
        let progress = saturate(phase / self.duration);
        if self.is_linear() {
            progress
        } else {
            self.amplitude * (std::f32::consts::TAU * progress).cos()
        }
    }
}

fn saturate(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// One `0x2200` track buffer: codec, key count, scale, u16 frames (4-byte aligned), Vec2 values.
pub fn track_buffer(keys: &[(u16, [f32; 2])]) -> Vec<u8> {
    keyed_curve(LINEAR_U16_CODEC, keys)
}

/// The `<model>__nust__.nuanmb` of one stage model: one UvTransform track per scrolling material.
/// Returns the file and one note per material whose keys were coarsened to fit the converter.
pub fn material_animation(model_name: &str, materials: &[(String, UvScroll)]) -> Result<(Vec<u8>, Vec<String>), String> {
    if materials.is_empty() {
        return Err(format!("{model_name}: no scrolling material to animate"));
    }
    let mut tracks = Vec::with_capacity(materials.len());
    let mut buffers = Vec::with_capacity(materials.len());
    let mut notes = Vec::new();
    let mut budget = ConverterBudget::default();
    // Materials sharing the same scroll still get separate buffers and their original indices;
    // a shared buffer is rebuilt where the converter has less room left for it.
    let mut cached_buffers: HashMap<UvScroll, (Vec<u8>, f32)> = HashMap::new();
    for (index, (label, scroll)) in materials.iter().enumerate() {
        let (buffer, tolerance) = match cached_buffers.get(scroll).filter(|(buffer, _)| buffer.len() <= budget.room()) {
            Some(cached) => cached.clone(),
            None => {
                let (keys, tolerance) =
                    scroll.translate_keys(budget.room()).map_err(|error| format!("{model_name} {label}: {error}"))?;
                let built = (track_buffer(&keys), tolerance);
                cached_buffers.insert(*scroll, built.clone());
                built
            }
        };
        budget.push(buffer.len()).map_err(|error| format!("{model_name} {label}: {error}"))?;
        if tolerance > KEY_TOLERANCE {
            notes.push(format!(
                "{model_name} {label}: scroll keys coarsened to {tolerance} UV (from {KEY_TOLERANCE}) to fit the Over Boost anim converter"
            ));
        }
        tracks.push(translate_track(label, index));
        buffers.push(SsbhByteBuffer::from_vec(buffer));
    }
    Ok((encode_material_animation(model_name, ANIMATION_FRAMES, tracks, buffers)?, notes))
}

fn translate_track(label: &str, buffer_index: usize) -> TrackV1 {
    TrackV1 {
        name: label.into(),
        track_type: TrackTypeV1::UvTransform,
        properties: vec![Property { name: TRANSLATE_PROPERTY.into(), buffer_index: buffer_index as u64 }].into(),
    }
}

/// The anim v1.2 file of one stage model's material animation, `frames` long.
fn encode_material_animation(model_name: &str, frames: u32, tracks: Vec<TrackV1>, buffers: Vec<SsbhByteBuffer>) -> Result<Vec<u8>, String> {
    let frames = frames as f32;
    let anim = Anim::V12 {
        name: format!("{model_name}__nust__.nuanmx.scaled").as_str().into(),
        unk1: frames / FRAMES_PER_SECOND,
        final_frame_index: FRAMES_PER_SECOND,
        unk2: frames,
        unk3: 0.0,
        tracks: tracks.into(),
        buffers: buffers.into(),
    };
    check_converter_capacity(&anim).map_err(|error| format!("{model_name}: material animation: {error}"))?;
    let mut cursor = Cursor::new(Vec::new());
    anim.write(&mut cursor).map_err(|error| format!("{model_name}: material animation: {error}"))?;
    Ok(cursor.into_inner())
}

/// A looping material animation from explicit `TexcoordTranslate` keys `(frame, [tu, tv])`, one
/// track per material label, `frames` long. Shipped stages loop their material animations (the
/// 300-frame `206stage206` sailing ship scroll), so every track must end on its loop value: its
/// keys start at frame 0, rise strictly and end exactly at `frames`, and the last value differs
/// from the first by whole texture repeats.
pub fn keyed_material_animation(model_name: &str, frames: u32, tracks: &[(String, Vec<(u16, [f32; 2])>)]) -> Result<Vec<u8>, String> {
    if tracks.is_empty() {
        return Err(format!("{model_name}: no material track to animate"));
    }
    if frames < 1 || frames > u32::from(u16::MAX) {
        return Err(format!("{model_name}: material animation length {frames} is outside 1..{}", u16::MAX));
    }
    let mut anim_tracks = Vec::with_capacity(tracks.len());
    let mut buffers = Vec::with_capacity(tracks.len());
    for (index, (label, keys)) in tracks.iter().enumerate() {
        let frame_list: Vec<u16> = keys.iter().map(|(frame, _)| *frame).collect();
        if keys.len() < 2 || frame_list[0] != 0 || frame_list.windows(2).any(|pair| pair[1] <= pair[0]) || u32::from(frame_list[keys.len() - 1]) != frames {
            return Err(format!("{model_name} {label}: keys must rise strictly from frame 0 to frame {frames}"));
        }
        if keys.iter().flat_map(|(_, value)| value).any(|value| !value.is_finite()) {
            return Err(format!("{model_name} {label}: a key value is not finite"));
        }
        let (first, last) = (keys[0].1, keys[keys.len() - 1].1);
        if (0..2).any(|axis| ((last[axis] - first[axis]) - (last[axis] - first[axis]).round()).abs() > 1e-4) {
            return Err(format!("{model_name} {label}: the loop does not close on whole texture repeats ({first:?} -> {last:?})"));
        }
        anim_tracks.push(translate_track(label, index));
        buffers.push(SsbhByteBuffer::from_vec(track_buffer(keys)));
    }
    encode_material_animation(model_name, frames, anim_tracks, buffers)
}

/// Check a stage material animation the way the converter writes it (and shipped stages hold
/// them): anim v1.2, UvTransform tracks only, every buffer a well-formed `0x2200` translate track
/// whose keys start at 0, rise strictly and stay inside the clip, all within the Over Boost
/// converter's buffer. Returns (tracks, keys, converter headroom in bytes).
pub fn validate_material_animation(bytes: &[u8]) -> Result<(usize, usize, usize), String> {
    let anim = Anim::read(&mut Cursor::new(bytes)).map_err(|error| format!("material animation: {error}"))?;
    let headroom = check_converter_capacity(&anim).map_err(|error| format!("material animation: {error}"))?;
    let Anim::V12 { unk2: end_frame, tracks, buffers, .. } = &anim else {
        return Err("material animation is not anim v1.2".into());
    };
    let mut keys_total = 0;
    for track in &tracks.elements {
        if track.track_type != TrackTypeV1::UvTransform {
            return Err(format!("track {:?} is not a UvTransform track", track.name.to_str()));
        }
        for property in &track.properties.elements {
            let data = &buffers
                .elements
                .get(property.buffer_index as usize)
                .ok_or_else(|| format!("property {:?} names buffer {}, past {}", property.name.to_str(), property.buffer_index, buffers.elements.len()))?
                .elements;
            keys_total += check_track_buffer(data, *end_frame).map_err(|error| format!("{:?}: {error}", track.name.to_str()))?;
        }
    }
    Ok((tracks.elements.len(), keys_total, headroom))
}

fn check_track_buffer(data: &[u8], end_frame: f32) -> Result<usize, String> {
    let word = |at: usize| -> Result<u32, String> {
        data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(|| "track buffer is truncated".to_string())
    };
    if word(0)? != LINEAR_U16_CODEC {
        return Err(format!("track codec 0x{:X} is not 0x{LINEAR_U16_CODEC:X}", word(0)?));
    }
    let count = word(4)? as usize;
    let frames_end = 12 + count * 2;
    let values_at = (frames_end + 3) & !3;
    if count < 2 || data.len() != values_at + count * 8 {
        return Err(format!("track of {count} keys holds {} bytes", data.len()));
    }
    let frames: Vec<u16> = (0..count).map(|key| u16::from_le_bytes([data[12 + key * 2], data[13 + key * 2]])).collect();
    if frames[0] != 0 || frames.windows(2).any(|pair| pair[1] <= pair[0]) || f32::from(frames[count - 1]) > end_frame {
        return Err(format!("key frames {}..{} do not rise from 0 inside {end_frame}", frames[0], frames[count - 1]));
    }
    Ok(count)
}
