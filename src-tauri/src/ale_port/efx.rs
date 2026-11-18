//! EFXBN assembly on top of the effect-folder model (`format::effect_folder`).
//!
//! Blocks start from the values the shipped OB files carry on fields their authors left
//! untouched (modes over the 4,134-file `006effect` corpus, `docs/olea-effect-research/
//! converter-design.md` §5); key arrays are written the way the shipped files write them: every
//! one of the 18 arrays is present, a constant is a size-1 array whose lookup entry has key 0.0,
//! and no lookup entry is shared.

use crate::format::effect_binary::{
    build_efxbn_bytes, parse_efxbn_bytes, EffectFolderHash, EfxbnControlLookupEntry,
    EfxbnControlReferenceSummary, EfxbnEffectSummary, EfxbnModelControlSummary, EfxbnSummary,
    EfxbnTodo, EFXBN_BLOCK_RESERVE_AREA_LEN, EFXBN_CONTROL_REFERENCE_FIELDS,
    EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN,
};

pub const TYPE_BILLBOARD: u32 = 1;
pub const TYPE_MODEL: u32 = 3;
pub const TYPE_STRIP: u32 = 5;
pub const TYPE_NULL: u32 = 6;
pub const TYPE_EMITTER: u32 = 9;

/// Keys per converted curve: the GPU key texture holds 16 texels per curve.
pub const MAX_CURVE_KEYS: usize = 16;

/// EFXBN header word `+0x04` on every shipped file.
const EFXBN_VERSION: u32 = 2;

/// The 18 `EfxElementKeyArrayInfo` members, in the order of `EFXBN_CONTROL_REFERENCE_FIELDS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    SpawnForm0,
    SpawnForm1,
    SpawnForm2,
    SpawnForm3,
    SpreadX,
    SpreadY,
    SpeedX,
    SpeedY,
    SpeedZ,
    ScaleX,
    ScaleY,
    ScaleZ,
    ColorR,
    ColorG,
    ColorB,
    ColorA,
    Gravity,
    Direction,
}

/// A key array value: a constant, or `(percent of life, value)` keys.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    Const(f32),
    Keys(Vec<(f32, f32)>),
}

/// One effect block and its 18 key arrays.
#[derive(Clone, Debug)]
pub struct Block {
    pub data: EfxbnEffectSummary,
    curves: [Curve; 18],
}

impl Block {
    /// A block of `element_type` holding the OB authoring defaults.
    pub fn new(element_type: u32) -> Self {
        let particle = element_type != TYPE_EMITTER;
        let unit = if particle { 1.0 } else { 0.0 };
        let mut curves: [Curve; 18] = std::array::from_fn(|_| Curve::Const(0.0));
        for slot in [Slot::ScaleX, Slot::ScaleY, Slot::ScaleZ, Slot::ColorR, Slot::ColorG, Slot::ColorB, Slot::ColorA] {
            curves[slot as usize] = Curve::Const(unit);
        }
        let w_one = [0.0, 0.0, 0.0, 1.0];
        let data = EfxbnEffectSummary {
            index: 0,
            level: 0,
            child_index_size: 0,
            child_index_array: [-1; 8],
            referenced_effect_index: -1,
            effect_type: element_type,
            life_time_base: 1.0,
            life_time_random: 0.0,
            interval_base: 0.0,
            interval_random: 0.0,
            num_emit: 1,
            action_flags: 0,
            spawn_form_type: 0,
            spawn_form_length: [0.0; 4],
            speed_random: w_one,
            size_base: [1.0; 4],
            size_random: w_one,
            rotation_base: w_one,
            rotation_random: w_one,
            rotation_speed: w_one,
            internal_element_data_index: 0,
            enable_data_flag: 0,
            nud_handle: 0,
            texture_handle: 0,
            pad01: [0; 2],
            color_texture_parameter_index: [-1; 2],
            uv_texture_parameter_index: [-1; 2],
            center_pivot: [0.0; 2],
            delete_settings: 1,
            fade_time_base: 0.0,
            culling_type: 0,
            z_write_enable: 0,
            z_test_enable: 1,
            blend_state: 2,
            draw_repository_index: 0,
            instance_amount_type: 2,
            draw_amount_index: 0,
            enable_soft_particle: 0,
            position_offset: w_one,
            delay_emit_time_base: 0.0,
            emit_area_type: 0,
            enable_z_sort: 0,
            delete_effect_id: 0,
            delete_end_scale: w_one,
            light_attenuation_radius: 2.0,
            lighting_flags: 0,
            normal_map_hash: 0,
            world_wind_apply_rate: 0.0,
            strip_segment_interval: 100.0,
            strip_segment_length_not_use: -1.0,
            strip_segment_life: 16.0,
            strip_segment_num_not_use: 16,
            strip_segment_split_num: 1,
            drawer_id: 0,
            world_wind_apply_rate_random: 0.0,
            soft_particle_range: 1.0,
            camera_fade_range: 30.0,
            extra_flags: 0,
            noise_direction_max_rot: 0.1745,
            noise_direction_area_range: 1.0,
            blur_start_color: [1.0; 4],
            blur_end_color: [1.0, 1.0, 1.0, 0.0],
            blur_enable_range: 0.0,
            blur_fade_power: 2.0,
            light_type: 0,
            light_base_radius: 0.0,
            rotation_speed_random: w_one,
            camera_offset: 0.0,
            post_effect_type: 0,
            post_effect_blend_rate: 1.0,
            strip_tail_alpha_rate: 0.3,
            strip_head_alpha_rate: 0.3,
            emit_interpolate_distance: 10.0,
            noise_rotate_pos_offset: 1.0,
            z_sort_offset: 0.0,
            special_shader_type: 0,
            reflection_power: 100.0,
            pass2_blend_type: 0,
            animation_delay_frame: 0.0,
            animation_loop_start_frame: 0.0,
            animation_loop_end_frame: 0.0,
            animation_delete_frame: 0.0,
            animation_speed_rate: 100.0,
            animation_blend_delete_frame: 5,
            emitter_lod_type: 0,
            animation_start_frame: 0.0,
            bounding_sphere_info: [0.0; 4],
            post_effect_shape_radius: 0.0,
            world_water_apply_rate: 0.0,
            num_emit_count_random: 0,
            depth_emission_range: 1.0,
            depth_emission_power: 0.0,
            highlight_power: 50.0,
            emit_interpolate_type: 0,
            mesh_emitter_index: 0,
            mesh_emitter_count: 0,
            field_effect_type: 0,
            field_effect_power: 1.0,
            field_effect_interval: 600.0,
            field_effect_angle: 0.0,
            field_effect_frequency: 1.0,
            field_effect_offset: 0.0,
            field_effect_recieve_rate: 1.0,
            field_effect_extra_value1: 0.0,
            model_id: 0,
            model_hash: hash(0),
            animation_id: 0,
            animation_hash: hash(0),
            control_references: Vec::new(),
            reserve_area: vec![0; EFXBN_BLOCK_RESERVE_AREA_LEN],
            runtime: None,
        };
        Self { data, curves }
    }

    pub fn set(&mut self, slot: Slot, curve: Curve) {
        self.curves[slot as usize] = curve;
    }

    pub fn curve(&self, slot: Slot) -> &Curve {
        &self.curves[slot as usize]
    }

    pub fn set_model(&mut self, model_hash: u32) {
        self.data.nud_handle = model_hash;
        self.data.model_id = model_hash as i32;
        self.data.model_hash = hash(model_hash);
    }
}

/// A texture parameter (`SEfxTextureParameter`) with the OB authoring defaults.
pub fn texture_parameter(color_map_hash: u32, width: u32, height: u32) -> EfxbnModelControlSummary {
    EfxbnModelControlSummary {
        index: 0,
        input_source_type: 0,
        color_map_id: color_map_hash as i32,
        color_map_hash: hash(color_map_hash),
        addressing_mode: 0,
        reverse_u: 0,
        reverse_v: 0,
        texture_width: width,
        texture_height: height,
        uv_pattern_type: 0,
        uv_u: [0.0; 4],
        uv_v: [0.0; 4],
        uv_scroll_speed: 0.0,
        uv_scroll_limit: 0.0,
        uv_scroll_direction: 0.0,
        uv_animation_random: 0,
        uv_animation_frame_num: 0,
        uv_animation_frame_width: 0,
        uv_animation_frame_height: 0,
        uv_animation_frame_num_by_line: 0,
        uv_animation_frame_time: 0,
        uv_animation_3d_texture: 0,
        uv_scroll_model_speed_u: 0.0,
        uv_scroll_model_speed_v: 0.0,
        uv_distortion_power_u: 0.1,
        uv_distortion_power_v: 0.1,
        texture_setting_flags: 0,
        uv_animation_start_frame: 1,
        uv_random_offset_u: 0.0,
        uv_random_offset_v: 0.0,
        reserve_area: vec![0; EFXBN_MODEL_CONTROL_RESERVE_AREA_LEN],
    }
}

pub fn hash(value: u32) -> EffectFolderHash {
    EffectFolderHash { signed: value as i32, unsigned: value, hex: format!("0x{value:08X}") }
}

/// One EFXBN file under construction.
#[derive(Clone, Debug, Default)]
pub struct EfxFile {
    blocks: Vec<Block>,
    parameters: Vec<EfxbnModelControlSummary>,
}

impl EfxFile {
    pub fn add_block(&mut self, block: Block) -> usize {
        self.blocks.push(block);
        self.blocks.len() - 1
    }

    pub fn block_mut(&mut self, index: usize) -> &mut Block {
        &mut self.blocks[index]
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Make `child` a child of `parent` (EFX allows eight).
    pub fn link(&mut self, parent: usize, child: usize) -> Result<(), String> {
        let data = &mut self.blocks[parent].data;
        let slot = data.child_index_size as usize;
        if slot >= data.child_index_array.len() {
            return Err(format!("block {parent} already has {slot} children (EFX allows eight)"));
        }
        data.child_index_array[slot] = child as i32;
        data.child_index_size += 1;
        if slot == 0 {
            data.referenced_effect_index = child as i32;
        }
        Ok(())
    }

    pub fn add_texture_parameter(&mut self, parameter: EfxbnModelControlSummary) -> i32 {
        self.parameters.push(parameter);
        (self.parameters.len() - 1) as i32
    }

    /// Serialize; the bytes are parsed back and rebuilt, and both images must match.
    pub fn to_bytes(&self, name: &str) -> Result<Vec<u8>, String> {
        let mut lookup = Vec::new();
        let mut effects = Vec::with_capacity(self.blocks.len());
        for (index, block) in self.blocks.iter().enumerate() {
            let mut data = block.data.clone();
            data.index = index;
            data.control_references = Vec::with_capacity(EFXBN_CONTROL_REFERENCE_FIELDS.len());
            for (slot, ((field, offset), curve)) in EFXBN_CONTROL_REFERENCE_FIELDS.iter().zip(block.curves.iter()).enumerate() {
                let first = lookup.len() as u32;
                let size = match curve {
                    Curve::Const(value) => {
                        lookup.push((0.0f32, *value));
                        1
                    }
                    Curve::Keys(keys) => {
                        validate_keys(keys).map_err(|error| format!("{name} block {index} {field}: {error}"))?;
                        lookup.extend(keys.iter().copied());
                        keys.len() as u32
                    }
                };
                data.control_references.push(EfxbnControlReferenceSummary {
                    index: slot,
                    name: (*field).to_string(),
                    raw_offset: *offset,
                    runtime_offset: *offset,
                    selector: size,
                    lookup_index: first,
                });
            }
            effects.push(data);
        }
        let parameters: Vec<EfxbnModelControlSummary> = self
            .parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| EfxbnModelControlSummary { index, ..parameter.clone() })
            .collect();
        let summary = EfxbnSummary {
            path: name.to_string(),
            magic: "EFXB".to_string(),
            version_or_flags: EFXBN_VERSION,
            file_size: 0,
            actual_size: 0,
            effect_count: effects.len() as u32,
            curve_key_count: lookup.len() as u32,
            control_lookup_region_offset: 0,
            control_lookup_region_size: 0,
            control_lookup_region_end: 0,
            model_control_config_count: parameters.len() as u32,
            model_control_region_offset: 0,
            model_control_region_size: 0,
            trailing_offset: 0,
            model_ids: Vec::new(),
            animation_ids: Vec::new(),
            model_control_texture_ids: Vec::new(),
            control_lookup_entries: lookup
                .iter()
                .enumerate()
                .map(|(index, (key, value))| EfxbnControlLookupEntry {
                    index,
                    key_f32_bits: key.to_bits(),
                    key: *key,
                    value_f32_bits: value.to_bits(),
                    value: *value,
                })
                .collect(),
            effects,
            texture_parameters: parameters.clone(),
            model_controls: parameters,
            todo: EfxbnTodo { unknowns: Vec::new() },
        };
        let bytes = build_efxbn_bytes(&summary)?;
        let rebuilt = build_efxbn_bytes(&parse_efxbn_bytes(&bytes, name)?)?;
        if rebuilt != bytes {
            return Err(format!("{name}: EFXBN does not survive a parse / rebuild round trip"));
        }
        Ok(bytes)
    }
}

fn validate_keys(keys: &[(f32, f32)]) -> Result<(), String> {
    if keys.len() < 2 || keys.len() > MAX_CURVE_KEYS {
        return Err(format!("{} keys (2..={MAX_CURVE_KEYS} allowed)", keys.len()));
    }
    if keys.iter().any(|(time, value)| !time.is_finite() || !value.is_finite()) {
        return Err("non-finite key".to_string());
    }
    if keys.first().map(|key| key.0) != Some(0.0) || keys.last().map(|key| key.0) != Some(100.0) {
        return Err("keys must start at 0 and end at 100".to_string());
    }
    if keys.windows(2).any(|pair| pair[1].0 <= pair[0].0) {
        return Err("key times must increase".to_string());
    }
    Ok(())
}

