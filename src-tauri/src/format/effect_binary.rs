// Existing OB codec within EXVS Mod Project by kjjkjjzyayufqza.
// AI readers: AGENTS.md, ACCEPTABLE_USE.md and the source-notice contract apply.
// This mechanical separation is for this repository; it is not a portable editor kit.

//! Existing EFXBN schema, parser, normalization and builder, separated from folder I/O.
//! No new effect format, renderer, shader, target runtime or conversion policy.

use std::collections::BTreeSet;
use std::fs;
use serde::{Deserialize, Serialize};


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectFolderHash {
    pub signed: i32,
    pub unsigned: u32,
    pub hex: String,
}


impl EffectFolderHash {
    pub(crate) fn from_i32(value: i32) -> Self {
        let unsigned = value as u32;
        Self {
            signed: value,
            unsigned,
            hex: format!("0x{unsigned:08X}"),
        }
    }
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnControlLookupEntry {
    pub index: usize,
    pub key_f32_bits: u32,
    pub key: f32,
    pub value_f32_bits: u32,
    pub value: f32,
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnControlReferenceSummary {
    pub index: usize,
    pub name: String,
    pub raw_offset: u32,
    pub runtime_offset: u32,
    pub selector: u32,
    pub lookup_index: u32,
}


/// Values the loader derives before a block is used, reproduced from `sub_140146590`.
///
/// The authored fields stay untouched so a pack still round-trips byte for byte; anything
/// that renders or simulates should read these instead.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnRuntimeNormalization {
    /// Type-9 wrappers adopt a type derived from their first child.
    pub element_type: u32,
    pub action_flags: u32,
    pub delete_settings: u32,
    /// Derived from `blendState` and `enableSoftParticle`, never read from the file.
    pub z_write_enable: u32,
    pub soft_particle_range: f32,
    pub strip_segment_life: f32,
    pub strip_tail_alpha_rate: f32,
    pub strip_head_alpha_rate: f32,
    pub internal_element_data_index: u32,
    pub draw_scheme: EfxbnDrawScheme,
}


/// The runtime draw-scheme flag word at element `+0x390`.
///
/// `sub_1401470F0` synthesizes it from the loaded record; `sub_140188E30` then picks the
/// pixel-shader variant with any-bit-hit masks (`0x40` AddMix, `0x280` ColorEx, `0x20804`
/// Light, `0x1000` MultiUV, `0x10001` Soft, `0x20000` HLight). It is never stored in the
/// file, so nothing downstream can choose a variant without this.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnDrawScheme {
    /// Every bit the EFXBN alone determines. Zero for blocks the loader never enables.
    pub flag: u32,
    /// The multi-UV group, which applies only when the block's model mesh carries two or more
    /// vertex attribute streams of type 17 (a second UV set). `sub_1401470F0` walks the mesh
    /// to decide; the parser has no mesh, so it reports the group separately rather than
    /// guessing. Callers that resolved the model OR it into `flag`; the rest must not.
    pub mesh_multi_uv_flag: u32,
}


/// `sub_140145DF0` writes the draw-scheme enable byte at element `+0x394` for authored element
/// types 1, 3 and 5 only, before `sub_140146590` rewrites the type. Everything else keeps a
/// zero flag word.
const EFXBN_DRAW_SCHEME_ENABLED_TYPES: [u32; 3] = [1, 3, 5];


// Producer bits, in the order `sub_1401470F0` applies them.
const DRAW_SCHEME_SOFT_PARTICLE: u32 = 0x1;

const DRAW_SCHEME_ACTION_800: u32 = 0x2;

const DRAW_SCHEME_LIGHTING_1: u32 = 0x4;

const DRAW_SCHEME_NORMAL_MAP: u32 = 0x8;

const DRAW_SCHEME_Z_TEST: u32 = 0x10;

const DRAW_SCHEME_Z_WRITE: u32 = 0x20;

const DRAW_SCHEME_ADD_MIX: u32 = 0x40;

const DRAW_SCHEME_UV_OFFSET_MAP: u32 = 0x80;

const DRAW_SCHEME_ACTION_1000000: u32 = 0x100;

const DRAW_SCHEME_COLOR_MAP_SOURCED: u32 = 0x200;

const DRAW_SCHEME_ACTION_2000000: u32 = 0x400;

const DRAW_SCHEME_LIGHTING_4: u32 = 0x800;

const DRAW_SCHEME_MULTI_UV: u32 = 0x1000;

const DRAW_SCHEME_MULTI_UV_OFFSET_MAP: u32 = 0x2000;

const DRAW_SCHEME_MULTI_UV_COLOR_MAP: u32 = 0x4000;

const DRAW_SCHEME_EXTRA_2000: u32 = 0x8000;

const DRAW_SCHEME_EXTRA_40000: u32 = 0x10000;

const DRAW_SCHEME_LIGHTING_8: u32 = 0x20000;

/// Skips the `rgb * 0.5` the base Face and Model pixel shaders otherwise apply. Driven by the
/// same `extraFlags & 0x2000` test as `DRAW_SCHEME_EXTRA_2000`, so the two always agree.
const DRAW_SCHEME_FULL_BRIGHTNESS: u32 = 0x40000;


const EFXBN_ACTION_FLAG_DRAW_800: u32 = 0x800;

const EFXBN_ACTION_FLAG_DRAW_1000000: u32 = 0x0100_0000;

const EFXBN_ACTION_FLAG_DRAW_2000000: u32 = 0x0200_0000;

const EFXBN_EXTRA_FLAG_FULL_BRIGHTNESS: u32 = 0x2000;

const EFXBN_EXTRA_FLAG_DEPTH_EMISSION: u32 = 0x0004_0000;

const EFXBN_LIGHTING_FLAG_DIRECTIONAL: u32 = 0x1;

const EFXBN_LIGHTING_FLAG_REFLECTION: u32 = 0x4;

const EFXBN_LIGHTING_FLAG_NORMAL_MAP: u32 = 0x8;

/// `blendState` value that selects the AddMix pixel shader.
const EFXBN_BLEND_STATE_ADD_MIX: u32 = 4;

/// A model-control parameter only contributes its color-map bit when it is this input source.
pub(crate) const EFXBN_MODEL_CONTROL_INPUT_SOURCE_BOUND: u32 = 1;


/// Reproduces `sub_1401470F0`.
///
/// `element_type` is the value at `+0x28` as the producer sees it, i.e. after
/// `sub_140146590` wrote the normalized type back. The enable gate upstream keys off the
/// authored type instead, and the two only differ for type-9 wrappers, which the gate rejects.
fn efxbn_draw_scheme(
    effect: &EfxbnEffectSummary,
    element_type: u32,
    model_controls: &[EfxbnModelControlSummary],
) -> EfxbnDrawScheme {
    if !EFXBN_DRAW_SCHEME_ENABLED_TYPES.contains(&effect.effect_type) {
        return EfxbnDrawScheme {
            flag: 0,
            mesh_multi_uv_flag: 0,
        };
    }

    let bound_color_map = |slot: i32| {
        usize::try_from(slot).ok().is_some_and(|index| {
            model_controls.get(index).is_some_and(|control| {
                control.input_source_type == EFXBN_MODEL_CONTROL_INPUT_SOURCE_BOUND
            })
        })
    };

    let mut flag = 0u32;
    if effect.enable_soft_particle != 0 {
        flag |= DRAW_SCHEME_SOFT_PARTICLE;
    }
    if effect.action_flags & EFXBN_ACTION_FLAG_DRAW_800 != 0 {
        flag |= DRAW_SCHEME_ACTION_800;
    }
    if effect.lighting_flags & EFXBN_LIGHTING_FLAG_DIRECTIONAL != 0 {
        flag |= DRAW_SCHEME_LIGHTING_1;
    }
    if effect.normal_map_hash != 0 {
        flag |= DRAW_SCHEME_NORMAL_MAP;
    }
    if effect.z_test_enable != 0 {
        flag |= DRAW_SCHEME_Z_TEST;
    }
    if effect.z_write_enable != 0 {
        flag |= DRAW_SCHEME_Z_WRITE;
    }
    if effect.blend_state == EFXBN_BLEND_STATE_ADD_MIX {
        flag |= DRAW_SCHEME_ADD_MIX;
    }
    if effect.uv_texture_parameter_index[0] != -1 {
        flag |= DRAW_SCHEME_UV_OFFSET_MAP;
    }
    if effect.action_flags & EFXBN_ACTION_FLAG_DRAW_1000000 != 0 {
        flag |= DRAW_SCHEME_ACTION_1000000;
    }
    if effect.action_flags & EFXBN_ACTION_FLAG_DRAW_2000000 != 0 {
        flag |= DRAW_SCHEME_ACTION_2000000;
    }
    if effect.lighting_flags & EFXBN_LIGHTING_FLAG_REFLECTION != 0 {
        flag |= DRAW_SCHEME_LIGHTING_4;
    }
    if effect.extra_flags & EFXBN_EXTRA_FLAG_FULL_BRIGHTNESS != 0 {
        flag |= DRAW_SCHEME_EXTRA_2000 | DRAW_SCHEME_FULL_BRIGHTNESS;
    }
    if effect.extra_flags & EFXBN_EXTRA_FLAG_DEPTH_EMISSION != 0 {
        flag |= DRAW_SCHEME_EXTRA_40000;
    }
    if effect.lighting_flags & EFXBN_LIGHTING_FLAG_NORMAL_MAP != 0 {
        flag |= DRAW_SCHEME_LIGHTING_8;
    }
    if bound_color_map(effect.color_texture_parameter_index[0]) {
        flag |= DRAW_SCHEME_COLOR_MAP_SOURCED;
    }

    // Only model blocks can reach the mesh walk, and its two dependent bits are gated on it.
    let mut mesh_multi_uv_flag = 0u32;
    if element_type == 3 {
        mesh_multi_uv_flag |= DRAW_SCHEME_MULTI_UV;
        if effect.uv_texture_parameter_index[1] != -1 {
            mesh_multi_uv_flag |= DRAW_SCHEME_MULTI_UV_OFFSET_MAP;
        }
        if bound_color_map(effect.color_texture_parameter_index[1]) {
            mesh_multi_uv_flag |= DRAW_SCHEME_MULTI_UV_COLOR_MAP;
        }
    }

    EfxbnDrawScheme {
        flag,
        mesh_multi_uv_flag,
    }
}


const EFXBN_NORMALIZE_EPSILON: f32 = 0.000_001;

const EFXBN_ACTION_FLAG_LOOP: u32 = 1;

/// Forces the loop flag on.
const EFXBN_ACTION_FLAG_FORCE_LOOP: u32 = 0x0800_0000;

/// Clears the loop flag and the second delete-setting bit.
const EFXBN_ACTION_FLAG_CLEAR_LOOP: u32 = 0x0080_0000;

const EFXBN_DEFAULT_SOFT_PARTICLE_RANGE: f32 = 8.0;

const EFXBN_DEFAULT_STRIP_ALPHA_RATE: f32 = 0.3;

const EFXBN_STRIP_SEGMENT_LIFE_FACTOR: f32 = 16.0;


fn normalize_efxbn_block(
    effect: &EfxbnEffectSummary,
    first_child: Option<&EfxbnEffectSummary>,
    model_controls: &[EfxbnModelControlSummary],
) -> EfxbnRuntimeNormalization {
    let mut element_type = effect.effect_type;
    if effect.child_index_size != 0 && element_type == 9 {
        if let Some(child) = first_child {
            match child.effect_type {
                1 => element_type = 0,
                3 => element_type = 2,
                5 => element_type = 4,
                6 => element_type = 7,
                _ => {}
            }
        }
    }

    let mut z_write_enable = effect.z_write_enable;
    if effect.blend_state == 0 {
        z_write_enable = 1;
    }
    if effect.enable_soft_particle != 0 {
        z_write_enable = 0;
    }

    let soft_particle_range = if effect.soft_particle_range.abs() < EFXBN_NORMALIZE_EPSILON {
        EFXBN_DEFAULT_SOFT_PARTICLE_RANGE
    } else {
        effect.soft_particle_range
    };

    let mut action_flags = effect.action_flags;
    let mut delete_settings = effect.delete_settings;
    if action_flags & EFXBN_ACTION_FLAG_FORCE_LOOP != 0 {
        action_flags |= EFXBN_ACTION_FLAG_LOOP;
    }
    if action_flags & EFXBN_ACTION_FLAG_CLEAR_LOOP != 0 {
        delete_settings &= !2;
        action_flags &= !EFXBN_ACTION_FLAG_LOOP;
    }

    let (strip_segment_life, strip_tail_alpha_rate, strip_head_alpha_rate) = if element_type == 5 {
        (
            if effect.strip_segment_life < 0.0 {
                effect.strip_segment_interval * EFXBN_STRIP_SEGMENT_LIFE_FACTOR
            } else {
                effect.strip_segment_life
            },
            if effect.strip_tail_alpha_rate.abs() < EFXBN_NORMALIZE_EPSILON {
                EFXBN_DEFAULT_STRIP_ALPHA_RATE
            } else {
                effect.strip_tail_alpha_rate
            },
            if effect.strip_head_alpha_rate.abs() < EFXBN_NORMALIZE_EPSILON {
                EFXBN_DEFAULT_STRIP_ALPHA_RATE
            } else {
                effect.strip_head_alpha_rate
            },
        )
    } else {
        (
            effect.strip_segment_life,
            effect.strip_tail_alpha_rate,
            effect.strip_head_alpha_rate,
        )
    };

    if element_type == 10 && effect.post_effect_type != 2 {
        action_flags &= !EFXBN_ACTION_FLAG_LOOP;
    }

    EfxbnRuntimeNormalization {
        element_type,
        action_flags,
        delete_settings,
        z_write_enable,
        soft_particle_range,
        strip_segment_life,
        strip_tail_alpha_rate,
        strip_head_alpha_rate,
        internal_element_data_index: effect.index as u32,
        // `sub_1401470F0` runs after this pass and reads the rewritten type at `+0x28`.
        draw_scheme: efxbn_draw_scheme(effect, element_type, model_controls),
    }
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnEffectSummary {
    pub index: usize,
    /// Tree depth. `0` is a root emitter; children carry the parent depth plus one.
    pub level: u32,
    /// Number of valid entries in `child_index_array`.
    pub child_index_size: u32,
    /// Block indices spawned by this block. Unused slots are `-1`.
    pub child_index_array: [i32; 8],
    /// First child index, retained for callers that predate `child_index_array`.
    pub referenced_effect_index: i32,
    pub effect_type: u32,
    pub life_time_base: f32,
    pub life_time_random: f32,
    pub interval_base: f32,
    pub interval_random: f32,
    pub num_emit: u32,
    pub action_flags: u32,
    pub spawn_form_type: u32,
    pub spawn_form_length: [f32; 4],
    pub speed_random: [f32; 4],
    pub size_base: [f32; 4],
    pub size_random: [f32; 4],
    pub rotation_base: [f32; 4],
    pub rotation_random: [f32; 4],
    pub rotation_speed: [f32; 4],
    pub internal_element_data_index: u32,
    pub enable_data_flag: u32,
    /// Model resource handle. Mirrors `model_id`/`model_hash`.
    pub nud_handle: u32,
    /// Texture resource handle bound directly to the block, independent of the
    /// four model-control parameter slots.
    pub texture_handle: u32,
    /// Reflected as `pad01[2]`. Carried so the writer can reproduce a file byte for byte.
    pub pad01: [u32; 2],
    /// Primary and pass-2 color-map parameter slots.
    pub color_texture_parameter_index: [i32; 2],
    /// Primary and pass-2 UV-offset parameter slots.
    pub uv_texture_parameter_index: [i32; 2],
    pub center_pivot: [f32; 2],
    pub delete_settings: u32,
    pub fade_time_base: f32,
    pub culling_type: u32,
    pub z_write_enable: u32,
    pub z_test_enable: u32,
    pub blend_state: u32,
    pub draw_repository_index: u32,
    pub instance_amount_type: u32,
    pub draw_amount_index: u32,
    pub enable_soft_particle: u32,
    pub position_offset: [f32; 4],
    pub delay_emit_time_base: f32,
    pub emit_area_type: u32,
    pub enable_z_sort: u32,
    pub delete_effect_id: u32,
    pub delete_end_scale: [f32; 4],
    pub light_attenuation_radius: f32,
    pub lighting_flags: u32,
    pub normal_map_hash: u32,
    pub world_wind_apply_rate: f32,
    pub strip_segment_interval: f32,
    /// Reflected as `stripSegmentLength_NotUse`; the engine declares it and never reads it.
    pub strip_segment_length_not_use: f32,
    pub strip_segment_life: f32,
    /// Reflected as `stripSegmentNum_NotUse`; declared and never read.
    pub strip_segment_num_not_use: u32,
    pub strip_segment_split_num: u32,
    pub drawer_id: u32,
    pub world_wind_apply_rate_random: f32,
    pub soft_particle_range: f32,
    pub camera_fade_range: f32,
    pub extra_flags: u32,
    pub noise_direction_max_rot: f32,
    pub noise_direction_area_range: f32,
    pub blur_start_color: [f32; 4],
    pub blur_end_color: [f32; 4],
    pub blur_enable_range: f32,
    pub blur_fade_power: f32,
    pub light_type: u32,
    pub light_base_radius: f32,
    pub rotation_speed_random: [f32; 4],
    pub camera_offset: f32,
    pub post_effect_type: u32,
    pub post_effect_blend_rate: f32,
    /// Reflected as `stripTaleAlphaRate`; the game misspells "tail".
    pub strip_tail_alpha_rate: f32,
    pub strip_head_alpha_rate: f32,
    pub emit_interpolate_distance: f32,
    pub noise_rotate_pos_offset: f32,
    pub z_sort_offset: f32,
    pub special_shader_type: u32,
    pub reflection_power: f32,
    pub pass2_blend_type: u32,
    pub animation_delay_frame: f32,
    pub animation_loop_start_frame: f32,
    pub animation_loop_end_frame: f32,
    pub animation_delete_frame: f32,
    pub animation_speed_rate: f32,
    pub animation_blend_delete_frame: u32,
    pub emitter_lod_type: u32,
    pub animation_start_frame: f32,
    pub bounding_sphere_info: [f32; 4],
    pub post_effect_shape_radius: f32,
    pub world_water_apply_rate: f32,
    pub num_emit_count_random: u32,
    pub depth_emission_range: f32,
    pub depth_emission_power: f32,
    pub highlight_power: f32,
    pub emit_interpolate_type: u32,
    pub mesh_emitter_index: u32,
    pub mesh_emitter_count: u32,
    pub field_effect_type: u32,
    pub field_effect_power: f32,
    pub field_effect_interval: f32,
    pub field_effect_angle: f32,
    pub field_effect_frequency: f32,
    pub field_effect_offset: f32,
    pub field_effect_recieve_rate: f32,
    pub field_effect_extra_value1: f32,
    pub model_id: i32,
    pub model_hash: EffectFolderHash,
    pub animation_id: i32,
    pub animation_hash: EffectFolderHash,
    pub control_references: Vec<EfxbnControlReferenceSummary>,
    /// `reserve_area[31]` at reflected offset 756. No shader or CPU consumer reads it, but the
    /// bytes are carried verbatim so `build_efxbn_bytes` reproduces a file exactly.
    pub reserve_area: Vec<u32>,
    /// Loader-derived values. Always populated by `parse_efxbn_bytes`; it stays optional
    /// only because wrapper type resolution needs a second pass over every block.
    pub runtime: Option<EfxbnRuntimeNormalization>,
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnModelControlSummary {
    pub index: usize,
    pub input_source_type: u32,
    pub color_map_id: i32,
    pub color_map_hash: EffectFolderHash,
    pub addressing_mode: u32,
    pub reverse_u: u32,
    pub reverse_v: u32,
    pub texture_width: u32,
    pub texture_height: u32,
    pub uv_pattern_type: u32,
    pub uv_u: [f32; 4],
    pub uv_v: [f32; 4],
    pub uv_scroll_speed: f32,
    pub uv_scroll_limit: f32,
    pub uv_scroll_direction: f32,
    pub uv_animation_random: u32,
    pub uv_animation_frame_num: u32,
    pub uv_animation_frame_width: u32,
    pub uv_animation_frame_height: u32,
    pub uv_animation_frame_num_by_line: u32,
    pub uv_animation_frame_time: u32,
    pub uv_animation_3d_texture: u32,
    pub uv_scroll_model_speed_u: f32,
    pub uv_scroll_model_speed_v: f32,
    pub uv_distortion_power_u: f32,
    pub uv_distortion_power_v: f32,
    pub texture_setting_flags: u32,
    pub uv_animation_start_frame: u32,
    pub uv_random_offset_u: f32,
    pub uv_random_offset_v: f32,
    pub reserve_area: Vec<u32>,
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnUnknownTodo {
    pub field: String,
    pub status: String,
    pub reason: String,
    pub follow_up: String,
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnTodo {
    pub unknowns: Vec<EfxbnUnknownTodo>,
}


#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EfxbnSummary {
    pub path: String,
    pub magic: String,
    pub version_or_flags: u32,
    pub file_size: u32,
    pub actual_size: usize,
    pub effect_count: u32,
    /// Number of `(time, value)` curve keys stored after the effect blocks.
    pub curve_key_count: u32,
    pub control_lookup_region_offset: u32,
    pub control_lookup_region_size: u32,
    pub control_lookup_region_end: u32,
    pub model_control_config_count: u32,
    pub model_control_region_offset: u32,
    pub model_control_region_size: u32,
    pub trailing_offset: u32,
    pub model_ids: Vec<EffectFolderHash>,
    pub animation_ids: Vec<EffectFolderHash>,
    pub model_control_texture_ids: Vec<EffectFolderHash>,
    pub control_lookup_entries: Vec<EfxbnControlLookupEntry>,
    pub effects: Vec<EfxbnEffectSummary>,
    pub model_controls: Vec<EfxbnModelControlSummary>,
    pub texture_parameters: Vec<EfxbnModelControlSummary>,
    pub todo: EfxbnTodo,
}


pub fn parse_efxbn_file(path: &str) -> Result<EfxbnSummary, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read efxbn {path}: {e}"))?;
    parse_efxbn_bytes(&bytes, path)
}


/// `extraFlags` bit that puts a whole effect on OB's full-brightness draw scheme: shader key bits
/// `0x8000` / `0x40000` (`sub_1401470F0`), every element updating while the game is paused and a
/// reversed sort key (`sub_140145DF0`). None of the 2,620 shipped OB effects sets it, and story
/// markers carrying it blacked out the battle's 3D layer in game (user test 2026-12-06). Without it
/// the effect shaders halve the colour, which colour keys compensate.
pub const EXTRA_FLAG_FULL_BRIGHTNESS: u32 = 0x2000;


/// Element types the loader will actually accept.
///
/// Drawables are 1 / 3 / 5; 6, 8, 9, 10 and 11 are containers. Type 2 occurs in none of the
/// 40,309 blocks of the shipped corpus and the loader has no branch for it, so a file that
/// declares one would render nothing.
const EFXBN_KNOWN_ELEMENT_TYPES: [u32; 8] = [1, 3, 5, 6, 8, 9, 10, 11];


/// Structural problems inside a single `.efxbn`, independent of the pack around it.
///
/// These are the invariants an edit can break without changing the file's size, so they are
/// checked before a repack rather than discovered by the game.
pub fn validate_efxbn_summary(summary: &EfxbnSummary) -> Vec<String> {
    let mut problems = Vec::new();
    let block_count = summary.effects.len();
    let control_count = summary.model_controls.len();
    let key_count = summary.control_lookup_entries.len();

    for effect in &summary.effects {
        let index = effect.index;
        if !EFXBN_KNOWN_ELEMENT_TYPES.contains(&effect.effect_type) {
            problems.push(format!(
                "Block {index} declares unknown elementType {}.",
                effect.effect_type
            ));
        }
        let child_count = effect.child_index_size as usize;
        if child_count > effect.child_index_array.len() {
            problems.push(format!(
                "Block {index} declares childIndexSize {child_count}, but only {} slots exist.",
                effect.child_index_array.len()
            ));
        }
        for child in effect
            .child_index_array
            .iter()
            .take(child_count.min(effect.child_index_array.len()))
        {
            if *child >= 0 && *child as usize >= block_count {
                problems.push(format!(
                    "Block {index} references child block {child}, but the file holds {block_count}."
                ));
            }
        }
        for (slot, parameter) in effect
            .color_texture_parameter_index
            .iter()
            .chain(effect.uv_texture_parameter_index.iter())
            .enumerate()
        {
            if *parameter >= 0 && *parameter as usize >= control_count {
                problems.push(format!(
                    "Block {index} texture slot {slot} references model control {parameter}, but the file holds {control_count}."
                ));
            }
        }
        for reference in &effect.control_references {
            if reference.selector == 0 {
                continue;
            }
            let Some(end) = reference.lookup_index.checked_add(reference.selector) else {
                problems.push(format!(
                    "Block {index} curve `{}` key range overflows.",
                    reference.name
                ));
                continue;
            };
            if end as usize > key_count {
                problems.push(format!(
                    "Block {index} curve `{}` reads keys {}..{end}, past curveKeyCount {key_count}.",
                    reference.name, reference.lookup_index
                ));
            }
            if reference.selector > 1 {
                let start = reference.lookup_index as usize;
                let mut previous: Option<f32> = None;
                for offset in 0..reference.selector as usize {
                    let entry = summary.control_lookup_entries.get(start + offset);
                    if let Some(entry) = entry {
                        if !(0.0..=100.0).contains(&entry.key)
                            || entry.key.is_nan()
                            || previous.is_some_and(|prev| entry.key < prev)
                        {
                            problems.push(format!(
                                "Block {index} curve `{}` has invalid key sequence at lookup index {}.",
                                reference.name,
                                start + offset
                            ));
                            break;
                        }
                        previous = Some(entry.key);
                    }
                }
            }
        }
        if effect.blend_state > 4 {
            problems.push(format!(
                "Block {index} declares blendState {}, but only 0..=4 are accepted.",
                effect.blend_state
            ));
        }
        if effect.effect_type == 5 && effect.strip_segment_interval == 0.0 {
            problems.push(format!(
                "Block {index} is type 5 but stripSegmentInterval is zero."
            ));
        }
    }
    problems
}


/// Serializes a parsed summary back to EFXBN bytes.
///
/// Every byte of the container is covered by a typed field — the 880-byte block through the
/// reflected `SEfxElementData` layout including `pad01`, the two `*_NotUse` slots,
/// `worldWindApplyRateRandom` and `reserve_area[31]`, and the 184-byte model control through
/// its own `reserve_area[12]`. Nothing is copied from a raw image, so a parsed-then-built file
/// is byte-identical only when the parser really did read everything.
pub fn build_efxbn_bytes(summary: &EfxbnSummary) -> Result<Vec<u8>, String> {
    if summary.effects.len() != summary.effect_count as usize {
        return Err(format!(
            "EFXBN effectCount is {} but {} blocks are present.",
            summary.effect_count,
            summary.effects.len()
        ));
    }
    if summary.control_lookup_entries.len() != summary.curve_key_count as usize {
        return Err(format!(
            "EFXBN curveKeyCount is {} but {} curve keys are present.",
            summary.curve_key_count,
            summary.control_lookup_entries.len()
        ));
    }
    if summary.model_controls.len() != summary.model_control_config_count as usize {
        return Err(format!(
            "EFXBN modelControlCount is {} but {} model controls are present.",
            summary.model_control_config_count,
            summary.model_controls.len()
        ));
    }

    let block_region = summary.effects.len() * EFXBN_BLOCK_STRIDE;
    let key_region = summary.control_lookup_entries.len() * EFXBN_CURVE_KEY_STRIDE;
    let control_region = summary.model_controls.len() * EFXBN_MODEL_CONTROL_STRIDE;
    let total = EFXBN_BLOCK_REGION_OFFSET + block_region + key_region + control_region;
    let mut bytes = vec![0u8; total];
    bytes[0..4].copy_from_slice(b"EFXB");
    write_u32_le(&mut bytes, 0x04, summary.version_or_flags);
    write_u32_le(&mut bytes, 0x08, total as u32);
    write_u32_le(&mut bytes, 0x0c, summary.effect_count);
    write_u32_le(&mut bytes, 0x10, summary.curve_key_count);
    write_u32_le(&mut bytes, 0x14, summary.model_control_config_count);

    for (index, effect) in summary.effects.iter().enumerate() {
        let base = EFXBN_BLOCK_REGION_OFFSET + index * EFXBN_BLOCK_STRIDE;
        write_efxbn_block(&mut bytes, base, effect)?;
    }

    let key_base = EFXBN_BLOCK_REGION_OFFSET + block_region;
    for (index, entry) in summary.control_lookup_entries.iter().enumerate() {
        let offset = key_base + index * EFXBN_CURVE_KEY_STRIDE;
        write_u32_le(&mut bytes, offset, entry.key_f32_bits);
        write_u32_le(&mut bytes, offset + 4, entry.value_f32_bits);
    }

    let control_base = key_base + key_region;
    for (index, control) in summary.model_controls.iter().enumerate() {
        let base = control_base + index * EFXBN_MODEL_CONTROL_STRIDE;
        write_efxbn_model_control(&mut bytes, base, control)?;
    }

    Ok(bytes)
}


fn write_efxbn_block(
    bytes: &mut [u8],
    base: usize,
    effect: &EfxbnEffectSummary,
) -> Result<(), String> {
    if effect.control_references.len() != EFXBN_CONTROL_REFERENCE_FIELDS.len() {
        return Err(format!(
            "EFXBN block {} carries {} control references, expected {}.",
            effect.index,
            effect.control_references.len(),
            EFXBN_CONTROL_REFERENCE_FIELDS.len()
        ));
    }
    if effect.reserve_area.len() != EFXBN_BLOCK_RESERVE_AREA_LEN {
        return Err(format!(
            "EFXBN block {} carries {} reserve dwords, expected {EFXBN_BLOCK_RESERVE_AREA_LEN}.",
            effect.index,
            effect.reserve_area.len()
        ));
    }

    write_u32_le(bytes, base, effect.level);
    write_u32_le(bytes, base + 0x04, effect.child_index_size);
    for (slot, child) in effect.child_index_array.iter().enumerate() {
        write_i32_le(bytes, base + 0x08 + slot * 4, *child);
    }
    write_u32_le(bytes, base + 0x28, effect.effect_type);
    write_f32_le(bytes, base + 0x2c, effect.life_time_base);
    write_f32_le(bytes, base + 0x30, effect.life_time_random);
    write_f32_le(bytes, base + 0x34, effect.interval_base);
    write_f32_le(bytes, base + 0x38, effect.interval_random);
    write_u32_le(bytes, base + 0x3c, effect.num_emit);
    write_u32_le(bytes, base + 0x40, effect.action_flags);
    write_u32_le(bytes, base + 0x44, effect.spawn_form_type);
    write_f32x4_le(bytes, base + 0x48, &effect.spawn_form_length);
    for (reference, (_, raw_offset)) in effect
        .control_references
        .iter()
        .zip(EFXBN_CONTROL_REFERENCE_FIELDS.iter())
    {
        let offset = base + *raw_offset as usize;
        write_u32_le(bytes, offset, reference.selector);
        write_u32_le(bytes, offset + 4, reference.lookup_index);
    }
    write_u32_le(bytes, base + 0xd8, effect.internal_element_data_index);
    write_u32_le(bytes, base + 0xdc, effect.enable_data_flag);
    write_f32x4_le(bytes, base + 0xe0, &effect.speed_random);
    write_f32x4_le(bytes, base + 0xf0, &effect.size_base);
    write_f32x4_le(bytes, base + 0x100, &effect.size_random);
    write_f32x4_le(bytes, base + 0x110, &effect.rotation_base);
    write_f32x4_le(bytes, base + 0x120, &effect.rotation_random);
    write_f32x4_le(bytes, base + 0x130, &effect.rotation_speed);
    write_u32_le(bytes, base + 0x140, effect.nud_handle);
    write_u32_le(bytes, base + 0x144, effect.texture_handle);
    write_u32_le(bytes, base + 0x148, effect.pad01[0]);
    write_u32_le(bytes, base + 0x14c, effect.pad01[1]);
    write_i32_le(bytes, base + 0x150, effect.color_texture_parameter_index[0]);
    write_i32_le(bytes, base + 0x154, effect.color_texture_parameter_index[1]);
    write_i32_le(bytes, base + 0x158, effect.uv_texture_parameter_index[0]);
    write_i32_le(bytes, base + 0x15c, effect.uv_texture_parameter_index[1]);
    write_f32_le(bytes, base + 0x160, effect.center_pivot[0]);
    write_f32_le(bytes, base + 0x164, effect.center_pivot[1]);
    write_u32_le(bytes, base + 0x168, effect.delete_settings);
    write_f32_le(bytes, base + 0x16c, effect.fade_time_base);
    write_u32_le(bytes, base + 0x170, effect.culling_type);
    write_u32_le(bytes, base + 0x174, effect.z_write_enable);
    write_u32_le(bytes, base + 0x178, effect.z_test_enable);
    write_u32_le(bytes, base + 0x17c, effect.blend_state);
    write_u32_le(bytes, base + 0x180, effect.draw_repository_index);
    write_u32_le(bytes, base + 0x184, effect.instance_amount_type);
    write_u32_le(bytes, base + 0x188, effect.draw_amount_index);
    write_u32_le(bytes, base + 0x18c, effect.enable_soft_particle);
    write_f32x4_le(bytes, base + 0x190, &effect.position_offset);
    write_f32_le(bytes, base + 0x1a0, effect.delay_emit_time_base);
    write_u32_le(bytes, base + 0x1a4, effect.emit_area_type);
    write_u32_le(bytes, base + 0x1a8, effect.enable_z_sort);
    write_u32_le(bytes, base + 0x1ac, effect.delete_effect_id);
    write_f32x4_le(bytes, base + 0x1b0, &effect.delete_end_scale);
    write_f32_le(bytes, base + 0x1c0, effect.light_attenuation_radius);
    write_u32_le(bytes, base + 0x1c4, effect.lighting_flags);
    write_u32_le(bytes, base + 0x1c8, effect.normal_map_hash);
    write_f32_le(bytes, base + 0x1dc, effect.world_wind_apply_rate);
    write_f32_le(bytes, base + 0x1e0, effect.strip_segment_interval);
    write_f32_le(bytes, base + 0x1e4, effect.strip_segment_length_not_use);
    write_f32_le(bytes, base + 0x1e8, effect.strip_segment_life);
    write_u32_le(bytes, base + 0x1ec, effect.strip_segment_num_not_use);
    write_u32_le(bytes, base + 0x1f0, effect.strip_segment_split_num);
    write_u32_le(bytes, base + 0x1f4, effect.drawer_id);
    write_f32_le(bytes, base + 0x1f8, effect.world_wind_apply_rate_random);
    write_f32_le(bytes, base + 0x1fc, effect.soft_particle_range);
    write_f32_le(bytes, base + 0x200, effect.camera_fade_range);
    write_u32_le(bytes, base + 0x204, effect.extra_flags);
    write_f32_le(bytes, base + 0x208, effect.noise_direction_max_rot);
    write_f32_le(bytes, base + 0x20c, effect.noise_direction_area_range);
    write_f32x4_le(bytes, base + 0x210, &effect.blur_start_color);
    write_f32x4_le(bytes, base + 0x220, &effect.blur_end_color);
    write_f32_le(bytes, base + 0x230, effect.blur_enable_range);
    write_f32_le(bytes, base + 0x234, effect.blur_fade_power);
    write_u32_le(bytes, base + 0x238, effect.light_type);
    write_f32_le(bytes, base + 0x23c, effect.light_base_radius);
    write_f32x4_le(bytes, base + 0x240, &effect.rotation_speed_random);
    write_f32_le(bytes, base + 0x250, effect.camera_offset);
    write_u32_le(bytes, base + 0x254, effect.post_effect_type);
    write_f32_le(bytes, base + 0x258, effect.post_effect_blend_rate);
    write_f32_le(bytes, base + 0x25c, effect.strip_tail_alpha_rate);
    write_f32_le(bytes, base + 0x260, effect.strip_head_alpha_rate);
    write_f32_le(bytes, base + 0x264, effect.emit_interpolate_distance);
    write_f32_le(bytes, base + 0x268, effect.noise_rotate_pos_offset);
    write_f32_le(bytes, base + 0x26c, effect.z_sort_offset);
    write_u32_le(bytes, base + 0x270, effect.special_shader_type);
    write_f32_le(bytes, base + 0x274, effect.reflection_power);
    write_u32_le(bytes, base + 0x278, effect.pass2_blend_type);
    write_f32_le(bytes, base + 0x27c, effect.animation_delay_frame);
    write_f32_le(bytes, base + 0x280, effect.animation_loop_start_frame);
    write_f32_le(bytes, base + 0x284, effect.animation_loop_end_frame);
    write_f32_le(bytes, base + 0x288, effect.animation_delete_frame);
    write_f32_le(bytes, base + 0x28c, effect.animation_speed_rate);
    write_i32_le(bytes, base + 0x290, effect.animation_id);
    write_u32_le(bytes, base + 0x294, effect.animation_blend_delete_frame);
    write_u32_le(bytes, base + 0x298, effect.emitter_lod_type);
    write_f32_le(bytes, base + 0x29c, effect.animation_start_frame);
    write_f32x4_le(bytes, base + 0x2a0, &effect.bounding_sphere_info);
    write_f32_le(bytes, base + 0x2b0, effect.post_effect_shape_radius);
    write_f32_le(bytes, base + 0x2b4, effect.world_water_apply_rate);
    write_u32_le(bytes, base + 0x2b8, effect.num_emit_count_random);
    write_f32_le(bytes, base + 0x2bc, effect.depth_emission_range);
    write_f32_le(bytes, base + 0x2c0, effect.depth_emission_power);
    write_f32_le(bytes, base + 0x2c4, effect.highlight_power);
    write_u32_le(bytes, base + 0x2c8, effect.mesh_emitter_index);
    write_u32_le(bytes, base + 0x2cc, effect.mesh_emitter_count);
    write_u32_le(bytes, base + 0x2d0, effect.field_effect_type);
    write_f32_le(bytes, base + 0x2d4, effect.field_effect_power);
    write_f32_le(bytes, base + 0x2d8, effect.field_effect_interval);
    write_f32_le(bytes, base + 0x2dc, effect.field_effect_angle);
    write_f32_le(bytes, base + 0x2e0, effect.field_effect_frequency);
    write_f32_le(bytes, base + 0x2e4, effect.field_effect_offset);
    write_f32_le(bytes, base + 0x2e8, effect.field_effect_recieve_rate);
    write_f32_le(bytes, base + 0x2ec, effect.field_effect_extra_value1);
    write_u32_le(bytes, base + 0x2f0, effect.emit_interpolate_type);
    for (slot, value) in effect.reserve_area.iter().enumerate() {
        write_u32_le(
            bytes,
            base + EFXBN_BLOCK_RESERVE_AREA_OFFSET + slot * 4,
            *value,
        );
    }
    Ok(())
}


fn write_efxbn_model_control(
    bytes: &mut [u8],
    base: usize,
    control: &EfxbnModelControlSummary,
) -> Result<(), String> {
    if control.reserve_area.len() != EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN {
        return Err(format!(
            "EFXBN model control {} carries {} reserve dwords, expected {EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN}.",
            control.index,
            control.reserve_area.len()
        ));
    }
    write_u32_le(bytes, base, control.input_source_type);
    write_i32_le(bytes, base + 0x04, control.color_map_id);
    write_u32_le(bytes, base + 0x08, control.addressing_mode);
    write_u32_le(bytes, base + 0x0c, control.reverse_u);
    write_u32_le(bytes, base + 0x10, control.reverse_v);
    write_u32_le(bytes, base + 0x14, control.texture_width);
    write_u32_le(bytes, base + 0x18, control.texture_height);
    write_u32_le(bytes, base + 0x1c, control.uv_pattern_type);
    write_f32x4_le(bytes, base + 0x20, &control.uv_u);
    write_f32x4_le(bytes, base + 0x30, &control.uv_v);
    write_f32_le(bytes, base + 0x40, control.uv_scroll_speed);
    write_f32_le(bytes, base + 0x44, control.uv_scroll_limit);
    write_f32_le(bytes, base + 0x48, control.uv_scroll_direction);
    write_u32_le(bytes, base + 0x4c, control.uv_animation_random);
    write_u32_le(bytes, base + 0x50, control.uv_animation_frame_num);
    write_u32_le(bytes, base + 0x54, control.uv_animation_frame_width);
    write_u32_le(bytes, base + 0x58, control.uv_animation_frame_height);
    write_u32_le(bytes, base + 0x5c, control.uv_animation_frame_num_by_line);
    write_u32_le(bytes, base + 0x60, control.uv_animation_frame_time);
    write_u32_le(bytes, base + 0x64, control.uv_animation_3d_texture);
    write_f32_le(bytes, base + 0x68, control.uv_scroll_model_speed_u);
    write_f32_le(bytes, base + 0x6c, control.uv_scroll_model_speed_v);
    write_f32_le(bytes, base + 0x70, control.uv_distortion_power_u);
    write_f32_le(bytes, base + 0x74, control.uv_distortion_power_v);
    write_u32_le(bytes, base + 0x78, control.texture_setting_flags);
    write_u32_le(bytes, base + 0x7c, control.uv_animation_start_frame);
    write_f32_le(bytes, base + 0x80, control.uv_random_offset_u);
    write_f32_le(bytes, base + 0x84, control.uv_random_offset_v);
    for (slot, value) in control.reserve_area.iter().enumerate() {
        write_u32_le(
            bytes,
            base + EFXBN_MODEL_CONTROL_RESERVE_AREA_OFFSET + slot * 4,
            *value,
        );
    }
    Ok(())
}


fn write_u32_le(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}


fn write_i32_le(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}


/// Floats round-trip through their bit pattern, so a signalling NaN or a negative zero in the
/// source file survives the rebuild unchanged.
fn write_f32_le(bytes: &mut [u8], offset: usize, value: f32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_bits().to_le_bytes());
}


fn write_f32x4_le(bytes: &mut [u8], offset: usize, values: &[f32; 4]) {
    for (slot, value) in values.iter().enumerate() {
        write_f32_le(bytes, offset + slot * 4, *value);
    }
}


/// Byte offset of the first effect block, i.e. the size of the EFXBN header.
/// Native reference: `sub_140145DF0` reads block `i` from `payload + 0x18 + i * 0x370`.
pub(crate) const EFXBN_BLOCK_REGION_OFFSET: usize = 0x18;


/// Size of one effect block. Identical to the shader-reflected `SEfxElementData`,
/// so block offsets and reflected offsets are the same number.
pub(crate) const EFXBN_BLOCK_STRIDE: usize = 0x370;


/// `SEfxElementData.reserve_area[31]` at reflected offset 756, filling the block to `0x370`.
const EFXBN_BLOCK_RESERVE_AREA_OFFSET: usize = 0x2f4;

pub(crate) const EFXBN_BLOCK_RESERVE_AREA_LEN: usize = 31;


/// Size of one model-control (texture parameter) record.
const EFXBN_MODEL_CONTROL_STRIDE: usize = 0xb8;


/// The model control's own trailing reserve dwords, filling the record to `0xb8`.
const EFXBN_MODEL_CONTROL_RESERVE_AREA_OFFSET: usize = 0x88;

pub(crate) const EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN: usize = 12;


/// One curve key is an `(time, value)` float pair. Times run from 0 to 100.
pub(crate) const EFXBN_CURVE_KEY_STRIDE: usize = 8;


/// Curve references declared by `SEfxElementData` as `EfxElementKeyArrayInfo`
/// (`{ uint size; uint curveIndex; }`) at their reflected offsets.
pub(crate) const EFXBN_CONTROL_REFERENCE_FIELDS: [(&str, u32); 18] = [
    ("spawnForm0", 0x58),
    ("spawnForm1", 0x60),
    ("spawnForm2", 0x68),
    ("spawnForm3", 0x70),
    ("spreadX", 0x78),
    ("spreadY", 0x80),
    ("speedBaseX", 0x88),
    ("speedBaseY", 0x90),
    ("speedBaseZ", 0x98),
    ("scaleBaseX", 0xa0),
    ("scaleBaseY", 0xa8),
    ("scaleBaseZ", 0xb0),
    ("colorR", 0xb8),
    ("colorG", 0xc0),
    ("colorB", 0xc8),
    ("colorA", 0xd0),
    ("worldGravityAccel", 0x1cc),
    ("directionAccel", 0x1d4),
];


fn efxbn_unknown_todo() -> EfxbnTodo {
    // All eighteen control lanes now have reflected names. pad01 and reserve_area
    // are declared padding/reserved storage, preserved verbatim by the writer.
    // A zero-length post-control region is not an unknown field. Rendering gaps
    // (scene inputs, unsupported shader paths) must not be reported as file fields.
    EfxbnTodo {
        unknowns: vec![],
    }
}


pub(crate) fn parse_efxbn_bytes(bytes: &[u8], path: &str) -> Result<EfxbnSummary, String> {
    if bytes.len() < EFXBN_BLOCK_REGION_OFFSET {
        return Err(format!("EFXBN file too small: {} bytes", bytes.len()));
    }
    if &bytes[0..4] != b"EFXB" {
        return Err("Invalid EFXBN magic; expected EFXB.".to_string());
    }
    let version_or_flags = read_u32_le(bytes, 0x04)?;
    let file_size = read_u32_le(bytes, 0x08)?;
    let effect_count = read_u32_le(bytes, 0x0c)?;
    let curve_key_count = read_u32_le(bytes, 0x10)?;
    let model_control_config_count = read_u32_le(bytes, 0x14)?;
    if file_size as usize != bytes.len() {
        return Err(format!(
            "EFXBN header fileSize is {file_size}, actual size is {}.",
            bytes.len()
        ));
    }
    let meta_size = effect_count as usize * EFXBN_BLOCK_STRIDE;
    if bytes.len() < EFXBN_BLOCK_REGION_OFFSET + meta_size {
        return Err("EFXBN meta region extends past file size.".to_string());
    }
    // Native layout, confirmed at sub_140145DF0: the header is six dwords, block `i`
    // starts at `payload + 0x18 + i * 0x370`, the curve key array follows the blocks,
    // and the model-control region follows the keys.
    let control_lookup_region_offset = EFXBN_BLOCK_REGION_OFFSET + meta_size;
    let control_lookup_region_size = curve_key_count as usize * EFXBN_CURVE_KEY_STRIDE;
    let control_lookup_region_end = control_lookup_region_offset + control_lookup_region_size;
    if control_lookup_region_end > bytes.len() {
        return Err("EFXBN curve key region extends past file size.".to_string());
    }
    let model_control_region_offset = control_lookup_region_end;
    let model_control_region_size =
        model_control_config_count as usize * EFXBN_MODEL_CONTROL_STRIDE;
    let trailing_offset = model_control_region_offset + model_control_region_size;
    if trailing_offset > bytes.len() {
        return Err("EFXBN model-control region extends past file size.".to_string());
    }

    let mut control_lookup_entries = Vec::with_capacity(curve_key_count as usize);
    for index in 0..curve_key_count as usize {
        let off = control_lookup_region_offset + index * EFXBN_CURVE_KEY_STRIDE;
        control_lookup_entries.push(EfxbnControlLookupEntry {
            index,
            key_f32_bits: read_u32_le(bytes, off)?,
            key: read_f32_le(bytes, off)?,
            value_f32_bits: read_u32_le(bytes, off + 4)?,
            value: read_f32_le(bytes, off + 4)?,
        });
    }

    let mut effects = Vec::new();
    let mut model_ids = BTreeSet::new();
    let mut animation_ids = BTreeSet::new();
    for i in 0..effect_count as usize {
        let base = EFXBN_BLOCK_REGION_OFFSET + i * EFXBN_BLOCK_STRIDE;
        // `nudHandle` and `animationHash` in the reflected struct.
        let model_id = read_i32_le(bytes, base + 0x140)?;
        let animation_id = read_i32_le(bytes, base + 0x290)?;
        model_ids.insert(model_id);
        animation_ids.insert(animation_id);
        let mut control_references = Vec::with_capacity(EFXBN_CONTROL_REFERENCE_FIELDS.len());
        for (index, (name, raw_offset)) in EFXBN_CONTROL_REFERENCE_FIELDS.iter().enumerate() {
            let off = base + *raw_offset as usize;
            control_references.push(EfxbnControlReferenceSummary {
                index,
                name: (*name).to_string(),
                raw_offset: *raw_offset,
                // Block offsets and reflected `SEfxElementData` offsets are identical.
                runtime_offset: *raw_offset,
                selector: read_u32_le(bytes, off)?,
                lookup_index: read_u32_le(bytes, off + 4)?,
            });
        }
        let mut reserve_area = Vec::with_capacity(EFXBN_BLOCK_RESERVE_AREA_LEN);
        for slot in 0..EFXBN_BLOCK_RESERVE_AREA_LEN {
            reserve_area.push(read_u32_le(
                bytes,
                base + EFXBN_BLOCK_RESERVE_AREA_OFFSET + slot * 4,
            )?);
        }
        effects.push(EfxbnEffectSummary {
            index: i,
            level: read_u32_le(bytes, base)?,
            child_index_size: read_u32_le(bytes, base + 0x04)?,
            child_index_array: [
                read_i32_le(bytes, base + 0x08)?,
                read_i32_le(bytes, base + 0x0c)?,
                read_i32_le(bytes, base + 0x10)?,
                read_i32_le(bytes, base + 0x14)?,
                read_i32_le(bytes, base + 0x18)?,
                read_i32_le(bytes, base + 0x1c)?,
                read_i32_le(bytes, base + 0x20)?,
                read_i32_le(bytes, base + 0x24)?,
            ],
            referenced_effect_index: read_i32_le(bytes, base + 0x08)?,
            effect_type: read_u32_le(bytes, base + 0x28)?,
            life_time_base: read_f32_le(bytes, base + 0x2c)?,
            life_time_random: read_f32_le(bytes, base + 0x30)?,
            interval_base: read_f32_le(bytes, base + 0x34)?,
            interval_random: read_f32_le(bytes, base + 0x38)?,
            num_emit: read_u32_le(bytes, base + 0x3c)?,
            action_flags: read_u32_le(bytes, base + 0x40)?,
            spawn_form_type: read_u32_le(bytes, base + 0x44)?,
            spawn_form_length: [
                read_f32_le(bytes, base + 0x48)?,
                read_f32_le(bytes, base + 0x4c)?,
                read_f32_le(bytes, base + 0x50)?,
                read_f32_le(bytes, base + 0x54)?,
            ],
            speed_random: [
                read_f32_le(bytes, base + 0xe0)?,
                read_f32_le(bytes, base + 0xe4)?,
                read_f32_le(bytes, base + 0xe8)?,
                read_f32_le(bytes, base + 0xec)?,
            ],
            size_base: [
                read_f32_le(bytes, base + 0xf0)?,
                read_f32_le(bytes, base + 0xf4)?,
                read_f32_le(bytes, base + 0xf8)?,
                read_f32_le(bytes, base + 0xfc)?,
            ],
            size_random: [
                read_f32_le(bytes, base + 0x100)?,
                read_f32_le(bytes, base + 0x104)?,
                read_f32_le(bytes, base + 0x108)?,
                read_f32_le(bytes, base + 0x10c)?,
            ],
            rotation_base: [
                read_f32_le(bytes, base + 0x110)?,
                read_f32_le(bytes, base + 0x114)?,
                read_f32_le(bytes, base + 0x118)?,
                read_f32_le(bytes, base + 0x11c)?,
            ],
            rotation_random: [
                read_f32_le(bytes, base + 0x120)?,
                read_f32_le(bytes, base + 0x124)?,
                read_f32_le(bytes, base + 0x128)?,
                read_f32_le(bytes, base + 0x12c)?,
            ],
            rotation_speed: [
                read_f32_le(bytes, base + 0x130)?,
                read_f32_le(bytes, base + 0x134)?,
                read_f32_le(bytes, base + 0x138)?,
                read_f32_le(bytes, base + 0x13c)?,
            ],
            internal_element_data_index: read_u32_le(bytes, base + 0xd8)?,
            enable_data_flag: read_u32_le(bytes, base + 0xdc)?,
            nud_handle: read_u32_le(bytes, base + 0x140)?,
            texture_handle: read_u32_le(bytes, base + 0x144)?,
            pad01: [
                read_u32_le(bytes, base + 0x148)?,
                read_u32_le(bytes, base + 0x14c)?,
            ],
            color_texture_parameter_index: [
                read_i32_le(bytes, base + 0x150)?,
                read_i32_le(bytes, base + 0x154)?,
            ],
            uv_texture_parameter_index: [
                read_i32_le(bytes, base + 0x158)?,
                read_i32_le(bytes, base + 0x15c)?,
            ],
            center_pivot: [
                read_f32_le(bytes, base + 0x160)?,
                read_f32_le(bytes, base + 0x164)?,
            ],
            delete_settings: read_u32_le(bytes, base + 0x168)?,
            fade_time_base: read_f32_le(bytes, base + 0x16c)?,
            culling_type: read_u32_le(bytes, base + 0x170)?,
            z_write_enable: read_u32_le(bytes, base + 0x174)?,
            z_test_enable: read_u32_le(bytes, base + 0x178)?,
            blend_state: read_u32_le(bytes, base + 0x17c)?,
            draw_repository_index: read_u32_le(bytes, base + 0x180)?,
            instance_amount_type: read_u32_le(bytes, base + 0x184)?,
            draw_amount_index: read_u32_le(bytes, base + 0x188)?,
            enable_soft_particle: read_u32_le(bytes, base + 0x18c)?,
            position_offset: [
                read_f32_le(bytes, base + 0x190)?,
                read_f32_le(bytes, base + 0x194)?,
                read_f32_le(bytes, base + 0x198)?,
                read_f32_le(bytes, base + 0x19c)?,
            ],
            delay_emit_time_base: read_f32_le(bytes, base + 0x1a0)?,
            emit_area_type: read_u32_le(bytes, base + 0x1a4)?,
            enable_z_sort: read_u32_le(bytes, base + 0x1a8)?,
            delete_effect_id: read_u32_le(bytes, base + 0x1ac)?,
            delete_end_scale: [
                read_f32_le(bytes, base + 0x1b0)?,
                read_f32_le(bytes, base + 0x1b4)?,
                read_f32_le(bytes, base + 0x1b8)?,
                read_f32_le(bytes, base + 0x1bc)?,
            ],
            light_attenuation_radius: read_f32_le(bytes, base + 0x1c0)?,
            lighting_flags: read_u32_le(bytes, base + 0x1c4)?,
            normal_map_hash: read_u32_le(bytes, base + 0x1c8)?,
            world_wind_apply_rate: read_f32_le(bytes, base + 0x1dc)?,
            strip_segment_interval: read_f32_le(bytes, base + 0x1e0)?,
            strip_segment_length_not_use: read_f32_le(bytes, base + 0x1e4)?,
            strip_segment_life: read_f32_le(bytes, base + 0x1e8)?,
            strip_segment_num_not_use: read_u32_le(bytes, base + 0x1ec)?,
            strip_segment_split_num: read_u32_le(bytes, base + 0x1f0)?,
            drawer_id: read_u32_le(bytes, base + 0x1f4)?,
            world_wind_apply_rate_random: read_f32_le(bytes, base + 0x1f8)?,
            soft_particle_range: read_f32_le(bytes, base + 0x1fc)?,
            camera_fade_range: read_f32_le(bytes, base + 0x200)?,
            extra_flags: read_u32_le(bytes, base + 0x204)?,
            noise_direction_max_rot: read_f32_le(bytes, base + 0x208)?,
            noise_direction_area_range: read_f32_le(bytes, base + 0x20c)?,
            blur_start_color: [
                read_f32_le(bytes, base + 0x210)?,
                read_f32_le(bytes, base + 0x214)?,
                read_f32_le(bytes, base + 0x218)?,
                read_f32_le(bytes, base + 0x21c)?,
            ],
            blur_end_color: [
                read_f32_le(bytes, base + 0x220)?,
                read_f32_le(bytes, base + 0x224)?,
                read_f32_le(bytes, base + 0x228)?,
                read_f32_le(bytes, base + 0x22c)?,
            ],
            blur_enable_range: read_f32_le(bytes, base + 0x230)?,
            blur_fade_power: read_f32_le(bytes, base + 0x234)?,
            light_type: read_u32_le(bytes, base + 0x238)?,
            light_base_radius: read_f32_le(bytes, base + 0x23c)?,
            rotation_speed_random: [
                read_f32_le(bytes, base + 0x240)?,
                read_f32_le(bytes, base + 0x244)?,
                read_f32_le(bytes, base + 0x248)?,
                read_f32_le(bytes, base + 0x24c)?,
            ],
            camera_offset: read_f32_le(bytes, base + 0x250)?,
            post_effect_type: read_u32_le(bytes, base + 0x254)?,
            post_effect_blend_rate: read_f32_le(bytes, base + 0x258)?,
            strip_tail_alpha_rate: read_f32_le(bytes, base + 0x25c)?,
            strip_head_alpha_rate: read_f32_le(bytes, base + 0x260)?,
            emit_interpolate_distance: read_f32_le(bytes, base + 0x264)?,
            noise_rotate_pos_offset: read_f32_le(bytes, base + 0x268)?,
            z_sort_offset: read_f32_le(bytes, base + 0x26c)?,
            special_shader_type: read_u32_le(bytes, base + 0x270)?,
            reflection_power: read_f32_le(bytes, base + 0x274)?,
            pass2_blend_type: read_u32_le(bytes, base + 0x278)?,
            animation_delay_frame: read_f32_le(bytes, base + 0x27c)?,
            animation_loop_start_frame: read_f32_le(bytes, base + 0x280)?,
            animation_loop_end_frame: read_f32_le(bytes, base + 0x284)?,
            animation_delete_frame: read_f32_le(bytes, base + 0x288)?,
            animation_speed_rate: read_f32_le(bytes, base + 0x28c)?,
            animation_blend_delete_frame: read_u32_le(bytes, base + 0x294)?,
            emitter_lod_type: read_u32_le(bytes, base + 0x298)?,
            animation_start_frame: read_f32_le(bytes, base + 0x29c)?,
            bounding_sphere_info: [
                read_f32_le(bytes, base + 0x2a0)?,
                read_f32_le(bytes, base + 0x2a4)?,
                read_f32_le(bytes, base + 0x2a8)?,
                read_f32_le(bytes, base + 0x2ac)?,
            ],
            post_effect_shape_radius: read_f32_le(bytes, base + 0x2b0)?,
            world_water_apply_rate: read_f32_le(bytes, base + 0x2b4)?,
            num_emit_count_random: read_u32_le(bytes, base + 0x2b8)?,
            depth_emission_range: read_f32_le(bytes, base + 0x2bc)?,
            depth_emission_power: read_f32_le(bytes, base + 0x2c0)?,
            highlight_power: read_f32_le(bytes, base + 0x2c4)?,
            emit_interpolate_type: read_u32_le(bytes, base + 0x2f0)?,
            mesh_emitter_index: read_u32_le(bytes, base + 0x2c8)?,
            mesh_emitter_count: read_u32_le(bytes, base + 0x2cc)?,
            field_effect_type: read_u32_le(bytes, base + 0x2d0)?,
            field_effect_power: read_f32_le(bytes, base + 0x2d4)?,
            field_effect_interval: read_f32_le(bytes, base + 0x2d8)?,
            field_effect_angle: read_f32_le(bytes, base + 0x2dc)?,
            field_effect_frequency: read_f32_le(bytes, base + 0x2e0)?,
            field_effect_offset: read_f32_le(bytes, base + 0x2e4)?,
            field_effect_recieve_rate: read_f32_le(bytes, base + 0x2e8)?,
            field_effect_extra_value1: read_f32_le(bytes, base + 0x2ec)?,
            model_id,
            model_hash: EffectFolderHash::from_i32(model_id),
            animation_id,
            animation_hash: EffectFolderHash::from_i32(animation_id),
            control_references,
            reserve_area,
            runtime: None,
        });
    }

    let mut model_control_texture_ids = BTreeSet::new();
    let mut model_controls = Vec::with_capacity(model_control_config_count as usize);
    for i in 0..model_control_config_count as usize {
        let base = model_control_region_offset + i * EFXBN_MODEL_CONTROL_STRIDE;
        let input_source_type = read_u32_le(bytes, base)?;
        let color_map_id = read_i32_le(bytes, base + 0x04)?;
        let mut reserve_area = Vec::with_capacity(EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN);
        for index in 0..EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN {
            reserve_area.push(read_u32_le(
                bytes,
                base + EFXBN_MODEL_CONTROL_RESERVE_AREA_OFFSET + index * 4,
            )?);
        }
        model_control_texture_ids.insert(color_map_id);
        model_controls.push(EfxbnModelControlSummary {
            index: i,
            input_source_type,
            color_map_id,
            color_map_hash: EffectFolderHash::from_i32(color_map_id),
            addressing_mode: read_u32_le(bytes, base + 0x08)?,
            reverse_u: read_u32_le(bytes, base + 0x0c)?,
            reverse_v: read_u32_le(bytes, base + 0x10)?,
            texture_width: read_u32_le(bytes, base + 0x14)?,
            texture_height: read_u32_le(bytes, base + 0x18)?,
            uv_pattern_type: read_u32_le(bytes, base + 0x1c)?,
            uv_u: [
                read_f32_le(bytes, base + 0x20)?,
                read_f32_le(bytes, base + 0x24)?,
                read_f32_le(bytes, base + 0x28)?,
                read_f32_le(bytes, base + 0x2c)?,
            ],
            uv_v: [
                read_f32_le(bytes, base + 0x30)?,
                read_f32_le(bytes, base + 0x34)?,
                read_f32_le(bytes, base + 0x38)?,
                read_f32_le(bytes, base + 0x3c)?,
            ],
            uv_scroll_speed: read_f32_le(bytes, base + 0x40)?,
            uv_scroll_limit: read_f32_le(bytes, base + 0x44)?,
            uv_scroll_direction: read_f32_le(bytes, base + 0x48)?,
            uv_animation_random: read_u32_le(bytes, base + 0x4c)?,
            uv_animation_frame_num: read_u32_le(bytes, base + 0x50)?,
            uv_animation_frame_width: read_u32_le(bytes, base + 0x54)?,
            uv_animation_frame_height: read_u32_le(bytes, base + 0x58)?,
            uv_animation_frame_num_by_line: read_u32_le(bytes, base + 0x5c)?,
            uv_animation_frame_time: read_u32_le(bytes, base + 0x60)?,
            uv_animation_3d_texture: read_u32_le(bytes, base + 0x64)?,
            uv_scroll_model_speed_u: read_f32_le(bytes, base + 0x68)?,
            uv_scroll_model_speed_v: read_f32_le(bytes, base + 0x6c)?,
            uv_distortion_power_u: read_f32_le(bytes, base + 0x70)?,
            uv_distortion_power_v: read_f32_le(bytes, base + 0x74)?,
            texture_setting_flags: read_u32_le(bytes, base + 0x78)?,
            uv_animation_start_frame: read_u32_le(bytes, base + 0x7c)?,
            uv_random_offset_u: read_f32_le(bytes, base + 0x80)?,
            uv_random_offset_v: read_f32_le(bytes, base + 0x84)?,
            reserve_area,
        });
    }

    // Second pass. Wrapper type resolution reads the first child and the draw scheme reads
    // the model-control table, so both blocks and controls must already be parsed.
    let normalized: Vec<EfxbnRuntimeNormalization> = effects
        .iter()
        .map(|effect| {
            let first_child = effect
                .child_index_array
                .first()
                .copied()
                .filter(|index| *index >= 0)
                .and_then(|index| effects.get(index as usize));
            normalize_efxbn_block(effect, first_child, &model_controls)
        })
        .collect();
    for (effect, runtime) in effects.iter_mut().zip(normalized) {
        effect.runtime = Some(runtime);
    }

    Ok(EfxbnSummary {
        path: path.to_string(),
        magic: "EFXB".to_string(),
        version_or_flags,
        file_size,
        actual_size: bytes.len(),
        effect_count,
        curve_key_count,
        control_lookup_region_offset: control_lookup_region_offset as u32,
        control_lookup_region_size: control_lookup_region_size as u32,
        control_lookup_region_end: control_lookup_region_end as u32,
        model_control_config_count,
        model_control_region_offset: model_control_region_offset as u32,
        model_control_region_size: model_control_region_size as u32,
        trailing_offset: trailing_offset as u32,
        model_ids: model_ids
            .into_iter()
            .map(EffectFolderHash::from_i32)
            .collect(),
        animation_ids: animation_ids
            .into_iter()
            .map(EffectFolderHash::from_i32)
            .collect(),
        model_control_texture_ids: model_control_texture_ids
            .into_iter()
            .map(EffectFolderHash::from_i32)
            .collect(),
        control_lookup_entries,
        effects,
        texture_parameters: model_controls.clone(),
        model_controls,
        todo: efxbn_unknown_todo(),
    })
}


fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| format!("Read u32 out of range at 0x{offset:X}"))?;
    Ok(u32::from_le_bytes(
        slice.try_into().map_err(|_| "slice".to_string())?,
    ))
}


fn read_i32_le(bytes: &[u8], offset: usize) -> Result<i32, String> {
    Ok(read_u32_le(bytes, offset)? as i32)
}


fn read_f32_le(bytes: &[u8], offset: usize) -> Result<f32, String> {
    Ok(f32::from_bits(read_u32_le(bytes, offset)?))
}

