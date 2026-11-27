//! One ALE definition → one EFXBN file (`docs/olea-effect-research/aleo-to-efxbn.md` §5,
//! `report.md` §6, `converter-design.md` §4–§5).
//!
//! Every field without an exact counterpart is either approximated or dropped, and each such
//! case is recorded as a note on the converted effect so the manifest says what changed.

use std::collections::{BTreeMap, BTreeSet};

use super::aleo::{ChildRecord, Definition, Element, Key, Shape, TextureRecord};
use super::curve::{self, build, even_points, frame_at, frames, grid, merge_points, points_of, sample, sample_with};
use super::efx::{
    texture_parameter, Block, Curve, EfxFile, Slot, TYPE_BILLBOARD, TYPE_EMITTER, TYPE_MODEL, TYPE_NULL, TYPE_STRIP,
};
use super::resources::{CellGrid, ModelCull, Origin, Resolver, TextureBinding};
use crate::format::effect_folder::EfxbnModelControlSummary;

// ALE element kinds (`aleo-runtime.md` §2).
const KIND_POINT: u32 = 0;
const KIND_LINE: u32 = 1;
const KIND_FREE: u32 = 2;
const KIND_BILLBOARD: u32 = 3;
const KIND_BILLBOARD_Y: u32 = 4;
const KIND_MODEL: u32 = 5;
const KIND_STRIP: u32 = 6;
const KIND_NULL: u32 = 7;
const KIND_STRIP_BILLBOARD: u32 = 8;

// `w16` flags.
const FLAG_EMITTER_SPACE: u32 = 0x1;
const FLAG_SQUARE: u32 = 0x2;
const FLAG_NO_REDELAY: u32 = 0x4;
const FLAG_MODEL_EXTRA_TRANSFORM: u32 = 0x8;
const FLAG_LOOP: u32 = 0x10;
const FLAG_BURST: u32 = 0x20;
const FLAG_TIMER_GATE: u32 = 0x40;
const FLAG_GAP_FILL: u32 = 0x100;

// `w17` end mode.
const END_MODE_MASK: u32 = 0x3;
const END_KILL: u32 = 0x4;
const END_FADE_ALPHA: u32 = 0x8;
const END_FADE_SIZE_X: u32 = 0x10;
const END_FADE_SIZE_Y: u32 = 0x20;
const END_FADE_SIZE_Z: u32 = 0x40;

// `w76` render flags.
const RENDER_CULL: u32 = 0x80;
const RENDER_REFRACTION: u32 = 0x200;
const RENDER_SOFT: u32 = 0x400;
const RENDER_LIT: u32 = 0x2000;
const RENDER_DOUBLE: u32 = 0x8000;
const RENDER_EDGE_FADE: u32 = 0x10000;
const RENDER_CENTRE_FADE: u32 = 0x100000;
const RENDER_ENV_MAP: u32 = 0x200000;
const RENDER_HDR_BLEND: u32 = 0x400000;

// EFX `actionFlags` (`aleo-to-efxbn.md` §7.1).
const ACTION_LOOP: u32 = 0x1;
const ACTION_UNIFORM_SIZE: u32 = 0x10;
const ACTION_Y_BILLBOARD: u32 = 0x20;
const ACTION_NO_BILLBOARD: u32 = 0x80;
const ACTION_NO_REDELAY: u32 = 0x200;
const ACTION_GRAVITY: u32 = 0x1000;
const ACTION_DIRECTION_ACCEL: u32 = 0x4000;
const ACTION_FOLLOW_POSITION: u32 = 0x20000;
const ACTION_FOLLOW_ROTATION: u32 = 0x40000;
const ACTION_FOLLOW_SCALE: u32 = 0x80000;
const ACTION_KEEP_SPAWN_ROTATION: u32 = 0x100000;
const ACTION_KEEP_SPAWN_SCALE: u32 = 0x200000;
const ACTION_CAMERA_FADE: u32 = 0x400000;
const ACTION_VIEW_ANGLE_RAMP: u32 = 0x2000000;
const ACTION_STRIP_TAIL_FADE: u32 = 0x8000;
const ACTION_STRIP_FACE_CAMERA: u32 = 0x10000;
const ACTION_STRIP_HEAD_FADE: u32 = 0x40000000;

// EFX `extraFlags` (§7.3).
const EXTRA_PATH_INTERPOLATION: u32 = 0x8;
const EXTRA_CAMERA_FADE: u32 = 0x1000;

// EFX `delete_settings` (§7.2).
const DELETE_LIVE_OUT: u32 = 0x1;
const DELETE_FADE: u32 = 0x2;
const DELETE_FADE_ENABLE: u32 = 0x10000;
const DELETE_FADE_ALPHA: u32 = 0x20000;
const DELETE_FADE_SCALE_X: u32 = 0x40000;
const DELETE_FADE_SCALE_Y: u32 = 0x80000;
const DELETE_FADE_SCALE_Z: u32 = 0x100000;

// EFX `cullingType` (rasterizer preset → D3D11 cull mode, `aleo-to-efxbn.md` §8).
const CULLING_NONE: u32 = 0;
const CULLING_BACK: u32 = 1;
const CULLING_FRONT: u32 = 2;

// EFX `lightingFlags` (drawer key, `aleo-to-efxbn.md` §7.4–§7.5).
const LIGHTING_LIT: u32 = 0x1;
const LIGHTING_REFLECTION: u32 = 0x4;

/// `w75` value of a subtractive element.
const BLEND_SUBTRACT: u32 = 2;
/// Background level (OB linear, after the halving below) a subtractive element is matched at.
const SUBTRACT_REFERENCE: f32 = 0.5;
/// OB's effect pixel shaders multiply the colour by 0.5; a colour that must reach the screen as
/// computed carries the inverse.
const OB_COLOUR_HALVING: f32 = 2.0;
/// EFX keeps at most 32 strip segments (`efxKineticParticleStrip3rd`).
const MAX_STRIP_SEGMENTS: u32 = 32;
/// Lower bound of a scale sample when a speed is divided by it.
const MIN_SCALE_DIVISOR: f32 = 0.01;
/// EFX `emitterLODType` presets and the distance where each starts to thin out.
const LOD_PRESETS: [(u32, f32); 3] = [(1, 500.0), (2, 300.0), (3, 200.0)];
/// Nesting guard for child records.
const MAX_CHILD_DEPTH: usize = 8;
/// A sphere whose inner radius is at least this share of the outer one spawns on a shell.
const SHELL_RATIO: f32 = 0.5;
/// EFX `emitAreaType` that spawns inside a radius shape instead of on its surface.
const EMIT_AREA_VOLUME: u32 = 1;
/// Children an EFX block can hold (`childIndexArray`).
const MAX_BLOCK_CHILDREN: usize = 8;
/// Levels a repeated effect's roots move down: repeat emitter (0) → null particle (1) → roots.
const REPEAT_ROOT_LEVEL: u32 = 2;

/// One converted effect.
#[derive(Debug)]
pub struct Converted {
    pub bytes: Vec<u8>,
    pub blocks: usize,
    pub notes: Vec<String>,
    /// Texture bindings by MB texture file name.
    pub textures: BTreeMap<String, TextureBinding>,
    /// `(hash, origin, stem)` by MB model file name.
    pub models: BTreeMap<String, (u32, Origin, String)>,
}

struct Context<'a> {
    definition: &'a Definition,
    resolver: &'a Resolver,
    file: EfxFile,
    notes: Vec<String>,
    textures: BTreeMap<String, TextureBinding>,
    models: BTreeMap<String, (u32, Origin, String)>,
    reached: BTreeSet<usize>,
}

impl Context<'_> {
    fn note(&mut self, element: usize, text: impl AsRef<str>) {
        self.notes.push(format!("element {element}: {}", text.as_ref()));
    }

    fn scale(&self) -> f32 {
        self.definition.effect_scale
    }
}

/// Convert one definition; `name` labels errors and notes.
pub fn convert(definition: &Definition, name: &str, resolver: &Resolver) -> Result<Converted, String> {
    convert_tree(definition, name, resolver, None)
}

/// Convert one definition into an effect that plays the whole tree again every `period` frames.
///
/// The MB stage scheduler (`sub_98AB30`) starts a placed effect at its delay (`dly`) and, when
/// the placement has an interval (`int`), starts a new instance every interval frames. An OB
/// EFFECT placement plays its effect once (`sub_1405F4770`), so the repetition lives in the
/// effect: a looping root emitter (life = spawn interval = `period`) spawns one null particle per
/// cycle, and the null particle carries the converted roots, so each spawn plays them anew.
pub fn convert_repeating(definition: &Definition, name: &str, resolver: &Resolver, period: u32) -> Result<Converted, String> {
    if period == 0 {
        return Err(format!("{name}: a repeat interval of 0 frames"));
    }
    convert_tree(definition, name, resolver, Some(period))
}

fn convert_tree(definition: &Definition, name: &str, resolver: &Resolver, period: Option<u32>) -> Result<Converted, String> {
    let mut context = Context {
        definition,
        resolver,
        file: EfxFile::default(),
        notes: Vec::new(),
        textures: BTreeMap::new(),
        models: BTreeMap::new(),
        reached: BTreeSet::new(),
    };
    if definition.effect_loop {
        context.notes.push("header effect loop is set; EFX has no effect-level loop (emitters keep their own loops)".into());
    }
    if definition.secondary_camera {
        context.notes.push("header secondary-camera flag (UI camera) has no EFX field".into());
    }
    let roots: Vec<usize> = definition.elements.iter().filter(|element| !element.child_only()).map(|element| element.index).collect();
    if roots.is_empty() {
        return Err(format!("{name}: every element is child-only"));
    }
    match period {
        None => {
            for index in roots {
                emit(&mut context, index, 0, 0.0, &mut Vec::new())?;
            }
        }
        Some(period) => repeat_roots(&mut context, &roots, period).map_err(|error| format!("{name}: {error}"))?,
    }
    for element in &definition.elements {
        if !context.reached.contains(&element.index) {
            context.notes.push(format!("element {}: child-only and started by no record, dropped", element.index));
        }
    }
    let bytes = context.file.to_bytes(name)?;
    Ok(Converted {
        bytes,
        blocks: context.file.blocks().len(),
        notes: context.notes,
        textures: context.textures,
        models: context.models,
    })
}

/// Emit the roots under one null particle per eight of their emitters, each null spawned once per
/// `period` frames by a looping emitter, and give the nulls the life of the longest root subtree.
fn repeat_roots(context: &mut Context, roots: &[usize], period: u32) -> Result<(), String> {
    let mut emitters = 0;
    for &index in roots {
        emitters += emitter_count(context.definition, index, 0)?;
    }
    let mut nulls = Vec::new();
    for _ in 0..emitters.div_ceil(MAX_BLOCK_CHILDREN) {
        let emitter = context.file.add_block(repeat_emitter(period));
        let null = context.file.add_block(repeat_null());
        context.file.link(emitter, null)?;
        nulls.push(null);
    }
    let mut produced = Vec::with_capacity(emitters);
    for &index in roots {
        produced.extend(emit(context, index, REPEAT_ROOT_LEVEL, 0.0, &mut Vec::new())?);
    }
    if produced.len() != emitters {
        return Err(format!("{} root emitters were produced, {emitters} counted", produced.len()));
    }
    let mut life = 1.0f32;
    for (slot, &block) in produced.iter().enumerate() {
        context.file.link(nulls[slot / MAX_BLOCK_CHILDREN], block)?;
        let frames = subtree_frames(&context.file, block).ok_or_else(|| {
            "a looping emitter or particle cannot be restarted every interval: its instances would pile up".to_string()
        })?;
        life = life.max(frames);
    }
    let life = life.ceil();
    for &null in &nulls {
        context.file.block_mut(null).data.life_time_base = life;
    }
    context.notes.push(format!(
        "MB stage interval: restarted every {period} frames by a looping emitter spawning a null particle that carries the effect ({life} frames)"
    ));
    Ok(())
}

/// Emitters `emit` returns for `index`: its own and those its `w69` records start beside it.
fn emitter_count(definition: &Definition, index: usize, depth: usize) -> Result<usize, String> {
    if depth >= MAX_CHILD_DEPTH {
        return Err(format!("element {index}: child records nest deeper than {MAX_CHILD_DEPTH}"));
    }
    let mut count = 1;
    for record in &definition.elements[index].emitter_children {
        count += emitter_count(definition, record.element, depth + 1)?;
    }
    Ok(count)
}

fn repeat_emitter(period: u32) -> Block {
    let mut block = Block::new(TYPE_EMITTER);
    block.data.life_time_base = period as f32;
    block.data.interval_base = period as f32;
    block.data.num_emit = 1;
    block.data.action_flags = ACTION_LOOP;
    block.data.delete_settings = 0;
    block
}

fn repeat_null() -> Block {
    let mut block = Block::new(TYPE_NULL);
    block.data.level = 1;
    block.data.action_flags = ACTION_KEEP_SPAWN_ROTATION | ACTION_KEEP_SPAWN_SCALE;
    block
}

/// Frames from an emitter's start until the last particle of its subtree dies; `None` when an
/// emitter or a particle in it loops.
fn subtree_frames(file: &EfxFile, emitter: usize) -> Option<f32> {
    let blocks = file.blocks();
    let data = &blocks[emitter].data;
    if data.action_flags & ACTION_LOOP != 0 {
        return None;
    }
    let last_spawn = data.delay_emit_time_base + data.life_time_base * (1.0 + data.life_time_random);
    let mut tail = 0.0f32;
    for &particle in &data.child_index_array[..data.child_index_size as usize] {
        let particle = &blocks[particle as usize].data;
        if particle.action_flags & ACTION_LOOP != 0 {
            return None;
        }
        let mut particle_tail = particle.life_time_base * (1.0 + particle.life_time_random);
        for &child in &particle.child_index_array[..particle.child_index_size as usize] {
            particle_tail = particle_tail.max(subtree_frames(file, child as usize)?);
        }
        tail = tail.max(particle_tail);
    }
    Some(last_spawn + tail)
}

/// Add the emitter of `index` (and the emitters its `w69` records start) at `level`; returns the
/// blocks the caller links under its own parent (none for level 0).
fn emit(context: &mut Context, index: usize, level: u32, delay: f32, stack: &mut Vec<usize>) -> Result<Vec<usize>, String> {
    if stack.contains(&index) || stack.len() >= MAX_CHILD_DEPTH {
        return Err(format!("element {index}: child records form a cycle or nest deeper than {MAX_CHILD_DEPTH}"));
    }
    stack.push(index);
    context.reached.insert(index);
    let definition = context.definition;
    let element = &definition.elements[index];
    let mut emitter = emitter_block(context, element, level, delay)?;
    let carrier = rotation_carrier(context, &mut emitter, level)?;
    let particle_level = emitter.data.level + 1;
    let emitter = context.file.add_block(emitter);
    let particle = particle_block(context, element, particle_level)?;
    let particle = context.file.add_block(particle);
    context.file.link(emitter, particle)?;
    if element.kind() == KIND_NULL {
        let own_delay = 0.0;
        for record in &element.null_children {
            let child_delay = record_delay(context, element, record, own_delay);
            for block in emit(context, record.element, particle_level + 1, child_delay, stack)? {
                context.file.link(particle, block)?;
            }
        }
    }
    let mut produced = vec![emitter];
    if let Some((outer, null)) = carrier {
        context.file.link(null, emitter)?;
        // A finite subtree ends the carrier with it; a looping one keeps it until the stop.
        if let Some(frames) = subtree_frames(&context.file, emitter) {
            let data = &mut context.file.block_mut(null).data;
            data.life_time_base = frames.ceil().max(1.0);
            data.action_flags &= !ACTION_LOOP;
        }
        produced[0] = outer;
    }
    let owner_delay = delay + element.word(20) as f32;
    for record in &element.emitter_children {
        let child_delay = record_delay(context, element, record, owner_delay);
        produced.extend(emit(context, record.element, level, child_delay, stack)?);
    }
    stack.pop();
    Ok(produced)
}

/// ALE turns an element's particles with its emitter matrix (rotation curves `w97..w102`,
/// `sub_9ED34`); an EFX emitter's `rotationBase` only turns the emission frame
/// (`efxSpawnParticleCommon3rd`), so its particles kept the parent's axes (user in-game test
/// 2026-10-26: Perfect Gundam's nozzle flames, emitter rotation (-90°, 90°, 0), pointed 90° off).
/// A rotated emitter therefore moves under a null particle that carries the rotation: a
/// once-spawning emitter (the element's delay and offset) -> null (rotation, follows its parent
/// live) -> the element's emitter (no rotation) -> its particles. Both engines build the matrix
/// as Ry · Rx · Rz (MB `sub_D79338`, `efxKineticParticleNull3rd`). Returns (outer emitter, null);
/// the caller links the element's emitter under the null.
fn rotation_carrier(context: &mut Context, emitter: &mut Block, level: u32) -> Result<Option<(usize, usize)>, String> {
    if emitter.data.rotation_base[..3].iter().all(|angle| *angle == 0.0) {
        return Ok(None);
    }
    let mut outer = Block::new(TYPE_EMITTER);
    outer.data.level = level;
    outer.data.life_time_base = 1.0;
    outer.data.interval_base = 1.0;
    outer.data.num_emit = 1;
    outer.data.delay_emit_time_base = emitter.data.delay_emit_time_base;
    outer.data.position_offset = emitter.data.position_offset;
    outer.data.delete_settings = 0;
    let mut null = Block::new(TYPE_NULL);
    null.data.level = level + 1;
    null.data.life_time_base = 1.0;
    null.data.rotation_base = emitter.data.rotation_base;
    null.data.action_flags = ACTION_LOOP | ACTION_FOLLOW_POSITION | ACTION_FOLLOW_ROTATION | ACTION_FOLLOW_SCALE;
    null.data.delete_settings = DELETE_LIVE_OUT;
    emitter.data.level = level + 2;
    emitter.data.delay_emit_time_base = 0.0;
    emitter.data.position_offset = [0.0, 0.0, 0.0, 1.0];
    emitter.data.rotation_base = [0.0, 0.0, 0.0, 1.0];
    let outer = context.file.add_block(outer);
    let null = context.file.add_block(null);
    context.file.link(outer, null)?;
    Ok(Some((outer, null)))
}

/// Start delay of a child record (`aleo-format.md` §5.3).
fn record_delay(context: &mut Context, owner: &Element, record: &ChildRecord, owner_delay: f32) -> f32 {
    if record.attach == 0 {
        context.note(record.element, "child record without attach: EFX children follow their parent");
    }
    match record.mode & 0xFF {
        0 => {
            context.note(record.element, "child record mode 0 (start when the owner ends): delayed by the owner duration");
            owner_delay + owner.word(12) as f32
        }
        1 => {
            context.note(record.element, format!("child record mode 1 (repeat every {} frames): started once", record.interval));
            owner_delay + record.delay as f32
        }
        _ => owner_delay + record.delay as f32,
    }
}

fn particle_type(element: &Element) -> Result<u32, String> {
    match element.kind() {
        KIND_POINT | KIND_FREE | KIND_BILLBOARD | KIND_BILLBOARD_Y => Ok(TYPE_BILLBOARD),
        KIND_MODEL => Ok(TYPE_MODEL),
        KIND_STRIP | KIND_STRIP_BILLBOARD => Ok(TYPE_STRIP),
        KIND_NULL => Ok(TYPE_NULL),
        KIND_LINE => Err(format!("element {}: kind 1 (Line) has no conversion (absent from the MB corpus)", element.index)),
        other => Err(format!("element {}: unknown kind {other}", element.index)),
    }
}

/// Emitter life in frames (`w12`, at least one frame; a burst spawns once).
fn emitter_life(element: &Element) -> f32 {
    if element.flags() & FLAG_BURST != 0 {
        1.0
    } else {
        element.word(12).max(1) as f32
    }
}

fn emitter_block(context: &mut Context, element: &Element, level: u32, delay: f32) -> Result<Block, String> {
    let index = element.index;
    let flags = element.flags();
    let scale = context.scale();
    let life = emitter_life(element);
    let mut block = Block::new(TYPE_EMITTER);
    block.data.level = level;
    block.data.life_time_base = life;
    block.data.life_time_random = element.word(13) as f32 / 100.0;
    let burst = flags & FLAG_BURST != 0;
    block.data.interval_base = if burst { 1.0 } else { (element.word(10) + 1) as f32 };
    block.data.interval_random = if burst { 0.0 } else { element.word(11) as f32 / 100.0 };
    let count = spawn_count(context, element)?;
    block.data.num_emit = count;
    block.data.num_emit_count_random = (count as f32 * element.word(9) as f32 / 100.0).round() as u32;
    if flags & FLAG_LOOP != 0 {
        block.data.action_flags |= ACTION_LOOP;
    }
    if flags & FLAG_NO_REDELAY != 0 {
        block.data.action_flags |= ACTION_NO_REDELAY;
    }
    if flags & FLAG_TIMER_GATE != 0 {
        context.note(index, "w16 & 0x40 spawn-timer gate has no EFX field");
    }
    if element.kind() == KIND_BILLBOARD && flags & FLAG_GAP_FILL != 0 {
        block.data.extra_flags |= EXTRA_PATH_INTERPOLATION;
    }
    block.data.delay_emit_time_base = delay + element.word(20) as f32;
    if element.word(21) != 0 {
        context.note(index, format!("start delay ± {} % has no EFX field", element.word(21)));
    }
    // Stop requests end ALE emitters; EFX emitters stop at once with no delete bits.
    block.data.delete_settings = 0;
    let [offset, rotation] = [&element.emitter_offset, &element.emitter_rotation].map(|curves| {
        curves.iter().map(|keys| sample(keys, 0.0).unwrap_or(0.0)).collect::<Vec<_>>()
    });
    block.data.position_offset = [offset[0] * scale, offset[1] * scale, offset[2] * scale, 1.0];
    block.data.rotation_base = [rotation[0], rotation[1], rotation[2], 1.0];
    for (label, curves) in [("offset", &element.emitter_offset), ("rotation", &element.emitter_rotation), ("scale", &element.emitter_scale)] {
        if curves.iter().any(|keys| keys.windows(2).any(|pair| pair[0].value != pair[1].value)) {
            context.note(index, format!("emitter {label} curve is animated; EFX keeps its first value"));
        }
    }
    if element.emitter_scale.iter().any(|keys| sample(keys, 0.0).is_some_and(|value| value != 1.0)) {
        context.note(index, "emitter scale is not 1; EFX has no emitter scale");
    }
    spawn_shape(context, element, &mut block, life)?;
    Ok(block)
}

fn spawn_count(context: &mut Context, element: &Element) -> Result<u32, String> {
    let keys = &element.spawn_count;
    if keys.is_empty() {
        return Err(format!("element {}: no particles-per-spawn keys", element.index));
    }
    let max = keys.iter().map(|key| key.value).max().expect("non-empty").max(0) as u32;
    if keys.iter().any(|key| key.value != keys[0].value) {
        context.note(element.index, format!("particles-per-spawn curve flattened to its maximum {max}"));
    }
    Ok(max)
}

/// ALE spawn shape → EFX spawn form. The EFX layout is the one `efxSpawnParticleCommon3rd`
/// reads (and VSTG's own stage effects write, e.g. `eff_209stage209_sand_001`: ring
/// `spawnFormLength [40, 0]`, angle 0..2π): sphere and ring take their radius from
/// `spawnFormLength[0]` and a random azimuth between `spawnFormKeyArrayInfo[0]` and `[1]`; the
/// ring adds a random height within ±`spawnFormLength[1]` / 2; the box places particles within
/// ±`spawnFormLength` / 2 (full extents, halved by the shader); the line within ±length / 2.
/// The spread curves apply to every form; the base direction (`[2]`, `[3]`) to the directed
/// forms 5..8 only.
fn spawn_shape(context: &mut Context, element: &Element, block: &mut Block, life: f32) -> Result<(), String> {
    let index = element.index;
    let scale = context.scale();
    let directed = element.word(66) == 1;
    let first = |keys: &[Key<f32>]| sample(keys, 0.0).unwrap_or(0.0);
    let animated = |keys: &[Key<f32>]| keys.windows(2).any(|pair| pair[0].value != pair[1].value);
    let form = match &element.shape {
        Shape::Point => 0,
        Shape::Line { length } => {
            block.data.spawn_form_length[0] = length * scale;
            1
        }
        Shape::Sphere { inner, outer, .. } => {
            // ALE draws the radius uniformly between the two curves; EFX spawns on the shell of
            // radius L, or with `emitAreaType` 1 inside it at L * sqrt(u).
            let (inner_radius, outer_radius) = (first(inner), first(outer));
            if animated(inner) || animated(outer) {
                context.note(index, "animated sphere radius: EFX keeps the radius at the emitter start");
            }
            if inner_radius > 0.0 && inner_radius >= SHELL_RATIO * outer_radius {
                block.data.spawn_form_length[0] = 0.5 * (inner_radius + outer_radius) * scale;
                if inner_radius != outer_radius {
                    context.note(index, format!("sphere radius {inner_radius}..{outer_radius} drawn on the shell at the mean radius"));
                }
            } else {
                block.data.spawn_form_length[0] = outer_radius * scale;
                block.data.emit_area_type = EMIT_AREA_VOLUME;
                if inner_radius > 0.0 {
                    context.note(index, format!("sphere radius {inner_radius}..{outer_radius} filled from the centre (EFX has no inner radius)"));
                }
            }
            block.set(Slot::SpawnForm0, Curve::Const(0.0));
            block.set(Slot::SpawnForm1, Curve::Const(std::f32::consts::TAU));
            2
        }
        Shape::Ring { radius: ring_radius, height, angle_from, angle_to } => {
            // Same cylinder arc on both sides: radius, ±height / 2, random angle between curves.
            block.data.spawn_form_length[0] = ring_radius * scale;
            block.data.spawn_form_length[1] = height * scale;
            block.set(Slot::SpawnForm0, curve::convert(angle_from, life, 1.0, 0.0));
            block.set(Slot::SpawnForm1, curve::convert(angle_to, life, 1.0, std::f32::consts::TAU));
            3
        }
        Shape::Box { extent } => {
            for axis in 0..3 {
                block.data.spawn_form_length[axis] = extent[axis] * scale;
            }
            4
        }
    };
    let directed_form = match (form, directed) {
        (0, true) => 5,
        (1, true) => 6,
        (2, true) => 7,
        (4, true) => 8,
        (form, _) => form,
    };
    block.data.spawn_form_type = directed_form;
    let has_base_direction = element.direction.iter().any(|keys| keys.iter().any(|key| key.value != 0.0));
    if directed {
        if form == 3 && has_base_direction {
            context.note(index, "directed ring with a base direction: EFX rings have no base direction, only the spread is kept");
        } else if form != 3 {
            block.set(Slot::SpawnForm2, curve::convert(&element.direction[0], life, 1.0, 0.0));
            block.set(Slot::SpawnForm3, curve::convert(&element.direction[1], life, 1.0, 0.0));
        }
        block.set(Slot::SpreadX, curve::convert(&element.spread[0], life, 1.0, 0.0));
        block.set(Slot::SpreadY, curve::convert(&element.spread[1], life, 1.0, 0.0));
    } else if form == 3 || form == 4 {
        // ALE leaves undirected ring and box particles along a uniformly random direction
        // (MBON `sub_AC8220`; their position does not come from the frame); an EFX ring points
        // them along its azimuth and a box along a face normal, so spread them fully.
        block.set(Slot::SpreadX, Curve::Const(std::f32::consts::PI));
        block.set(Slot::SpreadY, Curve::Const(std::f32::consts::PI));
    }
    Ok(())
}

fn particle_block(context: &mut Context, element: &Element, level: u32) -> Result<Block, String> {
    let index = element.index;
    let kind = element.kind();
    let mut element_type = particle_type(element)?;
    let mut model = None;
    if element_type == TYPE_MODEL {
        model = context.resolver.model(&element.model_name).map_err(|error| format!("element {index}: {error}"))?;
        if model.is_none() {
            // The lookup `sub_5E8AC` misses, the particle keeps a null model and its draw
            // (`sub_68954`) returns at once: it still spawns, moves and ages.
            context.note(index, format!("model {} is never registered by the game (stale EIDX record); MB draws nothing, converted as a null particle", element.model_name));
            element_type = TYPE_NULL;
        }
    }
    let flags = element.flags();
    let render = element.render_flags();
    let scale = context.scale();
    let mut block = Block::new(element_type);
    block.data.level = level;
    let life = element.word(2).max(1) as f32;
    block.data.life_time_base = life;
    block.data.life_time_random = element.word(3) as f32 / 100.0;
    block.data.emitter_lod_type = lod_preset(context, element);

    let billboard = element_type == TYPE_BILLBOARD;
    let square = billboard && flags & FLAG_SQUARE != 0;
    let mut action = match kind {
        KIND_FREE => ACTION_NO_BILLBOARD,
        KIND_BILLBOARD_Y => ACTION_Y_BILLBOARD,
        _ => 0,
    };
    // A world-space ALE particle keeps the emitter rotation but never its scale: every MB spawner
    // (`AleSpawn_*_k*`, e.g. `0xD832B8`) normalizes the emitter matrix rows before taking its
    // rotation and sizes the particle by the definition header scale only (`particle +0x144 =
    // emitter +0xD4 = header +0x1C`, `sub_9C78C`); the instance scale (an `eff` line's 200)
    // reaches only the spawn position. EFX `0x200000` would multiply size and speed by it.
    action |= if flags & FLAG_EMITTER_SPACE != 0 {
        ACTION_FOLLOW_POSITION | ACTION_FOLLOW_ROTATION | ACTION_FOLLOW_SCALE
    } else {
        ACTION_KEEP_SPAWN_ROTATION
    };
    // MB `sub_6C020` (the update every particle class runs): when the life runs out and
    // `w16 & 0x20` is set, the age restarts at 0 instead of the particle dying, so a burst
    // particle lives until its emitter is stopped (all 7,167 such MB elements use end mode 2).
    if flags & FLAG_BURST != 0 {
        action |= ACTION_LOOP;
    }
    if flags & FLAG_MODEL_EXTRA_TRANSFORM != 0 && kind == KIND_MODEL {
        context.note(index, "w16 & 0x8 model extra transform step has no EFX field");
    }

    // Size and size multipliers (EFX scale curves).
    let multiplier = |keys: &[Key<f32>]| curve::convert(keys, life, 1.0, 1.0);
    let (scale_x, scale_y, scale_z) = match element_type {
        TYPE_BILLBOARD => {
            let width = element.float(24) * scale;
            let height = if square { width } else { element.float(25) * scale };
            let random_y = if square { element.word(26) } else { element.word(27) };
            block.data.size_base = [width, height, 1.0, 1.0];
            block.data.size_random = [element.word(26) as f32 / 100.0, random_y as f32 / 100.0, 0.0, 1.0];
            let x = multiplier(&element.size_curves[0]);
            let y = if square { x.clone() } else { multiplier(&element.size_curves[1]) };
            if square {
                action |= ACTION_UNIFORM_SIZE;
            }
            (x, y, Curve::Const(1.0))
        }
        TYPE_MODEL => {
            let size = element.float(24) * scale;
            block.data.size_base = [size, size, size, 1.0];
            let [x, y, z] = [0, 1, 2].map(|axis| multiplier(&element.size_curves[axis]));
            let uniform = x == y && y == z;
            if uniform {
                action |= ACTION_UNIFORM_SIZE;
                block.data.size_random = [element.word(26) as f32 / 100.0, 0.0, 0.0, 1.0];
            } else {
                let random = element.word(26) as f32 / 100.0;
                block.data.size_random = [random, random, random, 1.0];
                if random != 0.0 {
                    context.note(index, "model size ± % with unequal axis multipliers: EFX draws each axis independently");
                }
            }
            (x, y, z)
        }
        TYPE_STRIP => {
            block.data.size_base = [element.float(25) * scale, 1.0, 1.0, 1.0];
            block.data.size_random = [element.word(27) as f32 / 100.0, 0.0, 0.0, 1.0];
            (multiplier(&element.size_curves[1]), Curve::Const(1.0), Curve::Const(1.0))
        }
        _ => (Curve::Const(1.0), Curve::Const(1.0), Curve::Const(1.0)),
    };

    // Velocity: EFX moves by scale ⊙ speed, so each speed sample is divided by the scale.
    let mut clamped = false;
    for (axis, (slot, scale_curve)) in [(Slot::SpeedX, &scale_x), (Slot::SpeedY, &scale_y), (Slot::SpeedZ, &scale_z)].into_iter().enumerate() {
        let velocity = &element.velocity[axis];
        if velocity.is_empty() {
            continue;
        }
        let points = merge_points(&[grid(life, &[&frames(velocity)]), points_of(scale_curve)]);
        let curve = divided_by_scale(points, scale_curve, &mut clamped, |percent| {
            sample(velocity, frame_at(percent, life)).expect("keys present") * scale
        });
        block.set(slot, curve);
    }
    block.data.speed_random = [element.word(40) as f32 / 100.0, element.word(41) as f32 / 100.0, element.word(42) as f32 / 100.0, 1.0];

    // Forces: displacement per frame on both sides; EFX multiplies by the scale Y / Z.
    for (kind_id, slot, flag, scale_curve) in [(1u32, Slot::Gravity, ACTION_GRAVITY, &scale_y), (2u32, Slot::Direction, ACTION_DIRECTION_ACCEL, &scale_z)] {
        let forces: Vec<&Vec<Key<f32>>> = element.forces.iter().filter(|force| force.kind == kind_id).map(|force| &force.keys).collect();
        if forces.is_empty() {
            continue;
        }
        let mut lists: Vec<Vec<f32>> = forces.iter().map(|keys| grid(life, &[&frames(keys)])).collect();
        lists.push(points_of(scale_curve));
        let curve = divided_by_scale(merge_points(&lists), scale_curve, &mut clamped, |percent| {
            let total: f32 = forces.iter().map(|keys| sample(keys, frame_at(percent, life)).unwrap_or(0.0)).sum();
            total * scale
        });
        block.set(slot, curve);
        action |= flag;
    }
    if clamped {
        context.note(index, format!("displacement divided by a scale below {MIN_SCALE_DIVISOR}: the previous quotient is held"));
    }
    block.set(Slot::ScaleX, scale_x);
    block.set(Slot::ScaleY, scale_y);
    block.set(Slot::ScaleZ, scale_z);

    // Rotation.
    let rotation = [element.float(43), element.float(44), element.float(45)];
    block.data.rotation_base = [rotation[0], rotation[1], rotation[2], 1.0];
    let spread = |axis: usize| rotation[axis].abs() * element.word(46 + axis) as f32 / 100.0;
    block.data.rotation_random = [spread(0), spread(1), spread(2), 1.0];
    block.data.rotation_speed = [element.float(49), element.float(50), element.float(51), 1.0];
    if (55..58).any(|word| element.float(word) != 0.0) {
        context.note(index, "orbital angular velocity (w55..w57) has no EFX field");
    }
    if element.float(1) != 0.0 {
        context.note(index, format!("billboard depth offset w1 = {} has no EFX field", element.float(1)));
    }

    // Colour and alpha. OB's effect pixel shaders halve the colour unless `extraFlags & 0x2000`
    // and are not compensated: in VSTG's own OB versions of MB effects (Gyan, Hambrabi, Unicorn,
    // Wing Zero, God Gundam, Taurus II; matched by name) a compensated port's constant colour is
    // brighter than VSTG's in 200 of 233 model and 62 of 75 billboard channel pairs, at least 2x
    // in 148 / 46, equal in 6 / 7, and the compensated MBON mortar shell drew white instead of
    // yellow (user in-game test 2026-10-27).
    let colour_factor = if render & RENDER_DOUBLE != 0 { 2.0 } else { 1.0 };
    let colours = &element.colors;
    let alphas = &element.alphas;
    let colour_at = |channel: usize, percent: f32| {
        sample_with(colours, frame_at(percent, life), |rgb| rgb[channel] as f32).map_or(colour_factor, |key| colour_factor * key / 255.0)
    };
    // Every MB model vertex program multiplies the vertex alpha by `ale_color.a` and then the
    // result by `ale_color` again, so a model draws its alpha key squared (`aleo-shaders.md` §2);
    // billboards and strips carry their colour in the vertices.
    let alpha_at = |percent: f32| {
        let key = sample_with(alphas, frame_at(percent, life), |a| *a as f32).map_or(1.0, |key| key / 255.0);
        if element_type == TYPE_MODEL { key * key } else { key }
    };
    let colour_slots = [Slot::ColorR, Slot::ColorG, Slot::ColorB];
    if element.word(75) == BLEND_SUBTRACT {
        let points = merge_points(&[grid(life, &[&frames(colours), &frames(alphas)]), even_points()]);
        let emulated = |percent: f32| subtract_emulation([0, 1, 2].map(|channel| colour_at(channel, percent)));
        for (channel, slot) in colour_slots.into_iter().enumerate() {
            block.set(slot, build(&points, |percent| emulated(percent).0[channel]));
        }
        block.set(Slot::ColorA, build(&points, |percent| alpha_at(percent) * emulated(percent).1));
        context.note(index, "subtractive blend emulated by alpha blending against a mid background");
    } else {
        let points = grid(life, &[&frames(colours)]);
        for (channel, slot) in colour_slots.into_iter().enumerate() {
            block.set(slot, build(&points, |percent| colour_at(channel, percent)));
        }
        if !alphas.is_empty() {
            let key_points = grid(life, &[&frames(alphas)]);
            block.set(Slot::ColorA, if element_type == TYPE_MODEL {
                build(&merge_points(&[key_points, even_points()]), alpha_at)
            } else {
                build(&key_points, alpha_at)
            });
        }
    }

    // Render state.
    block.data.blend_state = match element.word(75) {
        0 | BLEND_SUBTRACT => 1,
        1 => 2,
        other => return Err(format!("element {index}: blend mode {other} is not 0, 1 or 2")),
    };
    block.data.z_test_enable = 1;
    block.data.z_write_enable = 0;
    if render & RENDER_CULL != 0 {
        block.data.culling_type = CULLING_BACK;
        context.note(index, "face culling bit: back faces culled (front / back choice not traced)");
    } else if model.is_some() {
        // A model element takes its NUD material's cull mode, as VSTG's OB ports do
        // (`resources::model_cull`); MBON nozzle flames, for one, are back-face culled.
        block.data.culling_type = match context.resolver.model_cull(&element.model_name).map_err(|error| format!("element {index}: {error}"))? {
            ModelCull::None => CULLING_NONE,
            ModelCull::Back => CULLING_BACK,
            ModelCull::Front => CULLING_FRONT,
            ModelCull::Mixed => {
                context.note(index, format!("model {} mixes culled and two-sided polygons in its one merged mesh; drawn two-sided", element.model_name));
                CULLING_NONE
            }
        };
    }
    if render & RENDER_SOFT != 0 {
        block.data.enable_soft_particle = 1;
        block.data.soft_particle_range = element.float(79);
    }
    if render & RENDER_LIT != 0 && element_type == TYPE_MODEL {
        block.data.lighting_flags |= LIGHTING_LIT;
    }
    if render & RENDER_ENV_MAP != 0 {
        block.data.lighting_flags |= LIGHTING_REFLECTION;
        block.data.reflection_power = element.word(18) as f32;
    }
    if render & (RENDER_EDGE_FADE | RENDER_CENTRE_FADE) != 0 {
        view_angle_ramp(element, &mut block)?;
        action |= ACTION_VIEW_ANGLE_RAMP;
    }
    if render & RENDER_REFRACTION != 0 {
        context.note(index, "screen refraction (w76 & 0x200) dropped");
    }
    if render & RENDER_HDR_BLEND != 0 {
        context.note(index, "in-shader HDR blend (w76 & 0x400000) dropped");
    }
    block.data.camera_offset = element.float(78);
    if element.float(123) > 0.0 {
        block.data.camera_fade_range = element.float(123) * scale;
        action |= ACTION_CAMERA_FADE;
        block.data.extra_flags |= EXTRA_CAMERA_FADE;
        context.note(index, "near fade by eye distance approximated by EFX plane-distance fade");
    }
    block.data.center_pivot = center_pivot(element.float(22), element.float(23));
    end_mode(context, element, &mut block)?;

    // Strips.
    if element_type == TYPE_STRIP {
        let history = element.word(4).max(1);
        block.data.strip_segment_life = history as f32;
        block.data.strip_segment_interval = history.div_ceil(MAX_STRIP_SEGMENTS) as f32;
        block.data.strip_segment_split_num = element.word(6) + 1;
        if kind == KIND_STRIP && element.word(5) > 2 {
            context.note(index, format!("strip cross section of {} vertices drawn as a flat ribbon", element.word(5)));
        }
        // MB CAleParticleStripBillboard::vf2 builds the edges from the camera. Without this bit OB
        // takes them from the particle's Y axis and the ribbon stands up (user in-game test
        // 2026-10-31: the death ball trail rose instead of fading from behind). VSTG's kind 8
        // `dash_001` has these three bits; the alpha rates stay 0, which OB normalises to 0.3.
        if kind == KIND_STRIP_BILLBOARD {
            action |= ACTION_STRIP_FACE_CAMERA | ACTION_STRIP_TAIL_FADE | ACTION_STRIP_HEAD_FADE;
        }
    }

    // Model.
    if let Some((hash, origin, stem)) = model {
        block.set_model(hash);
        context.models.insert(element.model_name.clone(), (hash, origin, stem));
    }

    // Textures: set A colour, set B UV distortion.
    if element_type != TYPE_NULL {
        let colour_records: Vec<&TextureRecord> = if element_type == TYPE_MODEL && element.word(82) == 2 {
            element.textures.iter().take(2).collect()
        } else {
            element.textures.get(element.word(83) as usize).into_iter().collect()
        };
        for (slot, record) in colour_records.into_iter().enumerate() {
            match texture_parameter_of(context, index, record)? {
                Some(parameter) => block.data.color_texture_parameter_index[slot] = context.file.add_texture_parameter(parameter),
                // Both engines bind their default texture for a colour map they cannot find
                // (MB `sub_A6730` / `sub_68954`, OB `sub_140174B30`), as for no record at all.
                None => context.note(index, format!("texture {} is never registered by the game (stale EIDX record); the colour map stays unbound", record.name)),
            }
        }
        for (slot, record) in element.distortion_textures.iter().take(2).enumerate() {
            let parameter = texture_parameter_of(context, index, record)?.ok_or_else(|| {
                format!("element {index}: distortion texture {} is never registered by the game; EFX has no default UV offset map", record.name)
            })?;
            block.data.uv_texture_parameter_index[slot] = context.file.add_texture_parameter(parameter);
        }
    }
    block.data.action_flags = action;
    Ok(block)
}

/// A per-frame displacement (`numerator`, a velocity or a force times the effect scale) divided by
/// the scale curve EFX multiplies it by, so that EFX moves the particle by the ALE amount.
///
/// EFX interpolates both curves linearly, and the product of two linear pieces is not the ALE value
/// in between: with the keys alone, a force of -0.2 over a scale that falls from 1 to 0 got the keys
/// -0.2 and -20 and moved the MBON deathball sparks up to 5 units a frame (user in-game test
/// 2026-10-31: the trail rises instead of staying behind). A changing scale is therefore sampled at
/// even points. Where the scale is below `MIN_SCALE_DIVISOR` the previous quotient is held (the
/// first valid one before any), so the EFX displacement fades with the size instead of jumping; a
/// constant scale keeps the key points.
fn divided_by_scale(points: Vec<f32>, scale_curve: &Curve, clamped: &mut bool, numerator: impl Fn(f32) -> f32) -> Curve {
    let points = match scale_curve {
        Curve::Const(_) => points,
        Curve::Keys(_) => merge_points(&[points, even_points()]),
    };
    let quotients: Vec<Option<f32>> = points
        .iter()
        .map(|percent| {
            let divisor = curve::evaluate(scale_curve, *percent);
            (divisor.abs() >= MIN_SCALE_DIVISOR).then(|| numerator(*percent) / divisor)
        })
        .collect();
    if quotients.iter().any(Option::is_none) {
        *clamped = true;
    }
    let mut held = quotients.iter().flatten().next().copied();
    let values: Vec<f32> = points
        .iter()
        .zip(&quotients)
        .map(|(percent, quotient)| match (quotient, held) {
            (Some(value), _) => {
                held = Some(*value);
                *value
            }
            (None, Some(previous)) => previous,
            // A scale below the limit everywhere: the particle is never visible; keep the clamped quotient.
            (None, None) => {
                let divisor = curve::evaluate(scale_curve, *percent);
                numerator(*percent) / MIN_SCALE_DIVISOR.copysign(divisor)
            }
        })
        .collect();
    let mut samples = values.into_iter();
    build(&points, |_| samples.next().expect("one value per point"))
}

/// An MB subtractive element (`w75` = 2) as an alpha-blended colour: (EFX colour, alpha factor) of
/// the subtracted colour `s`. MB computes dst - s·a. OB's reverse-subtract preset (`blendState` 3)
/// is used by no shipped effect and left the background untouched in game (user in-game test
/// 2026-10-31: the Extreme Gundam Mk-II sword body, a subtractive model, was missing), so the
/// result is drawn as dst·(1 - α) + C·α, which equals dst - s·a at dst = SUBTRACT_REFERENCE.
/// The preset itself is a real per-channel subtract (IDA 2026-11-25: `sub_140085A50` preset 3 =
/// src SRC_ALPHA, dst ONE, op 2; `sub_140087530` maps op 2 through `dword_141AA7D18` to
/// D3D11_BLEND_OP_REV_SUBTRACT), so the missing result points at the effect target the preset
/// draws into, not at the blend; no OB preset multiplies the destination by a colour either.
fn subtract_emulation(subtracted: [f32; 3]) -> ([f32; 3], f32) {
    let strongest = subtracted.into_iter().fold(0.0f32, f32::max);
    if strongest <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    let strength = (strongest / SUBTRACT_REFERENCE).min(1.0);
    (subtracted.map(|value| (SUBTRACT_REFERENCE - value / strength).max(0.0) * OB_COLOUR_HALVING), strength)
}

/// MB model programs `0x2xx` / `0x3xx` (`w76 & 0x10000`) scale alpha by c^p and `0x4xx` / `0x5xx`
/// (`w76 & 0x100000`) by 1 - c^p, with c = |normal · view| and p = `w18` (`aleo-shaders.md` §2):
/// a fade by view angle, not a highlight. The OB model vertex shader (`efxDrawModelVS`) multiplies
/// the colour by lerp(start, end, (1 - c)^P). The curves differ except at p = 1, so P makes them
/// agree at c = 1/2, the middle of the silhouette.
fn view_angle_ramp(element: &Element, block: &mut Block) -> Result<(), String> {
    let index = element.index;
    let render = element.render_flags();
    if element.kind() != KIND_MODEL {
        return Err(format!("element {index}: view-angle fade on kind {} (models only in the MB corpus)", element.kind()));
    }
    let power = element.word(18);
    if power == 0 {
        return Err(format!("element {index}: view-angle fade with power 0"));
    }
    let (start, end) = match (render & RENDER_EDGE_FADE != 0, render & RENDER_CENTRE_FADE != 0) {
        (true, false) => (1.0, 0.0),
        (false, true) => (0.0, 1.0),
        _ => return Err(format!("element {index}: both view-angle fade bits set; MB has no such program")),
    };
    block.data.blur_start_color = [1.0, 1.0, 1.0, start];
    block.data.blur_end_color = [1.0, 1.0, 1.0, end];
    block.data.blur_enable_range = 0.0;
    block.data.blur_fade_power = -(1.0 - 0.5f32.powi(power as i32)).log2();
    Ok(())
}

fn lod_preset(context: &mut Context, element: &Element) -> u32 {
    let Some(first) = element.lod.first() else {
        return 0;
    };
    let distance = first.distance * context.scale();
    let (preset, start) = LOD_PRESETS
        .iter()
        .copied()
        .min_by(|a, b| (a.1 - distance).abs().total_cmp(&(b.1 - distance).abs()))
        .expect("presets");
    context.note(element.index, format!("distance LOD from {distance} approximated by EFX preset {preset} (starts at {start})"));
    preset
}

/// `w17` → `delete_settings` (`aleo-to-efxbn.md` §5, §7.2).
fn end_mode(context: &mut Context, element: &Element, block: &mut Block) -> Result<(), String> {
    let end = element.end_mode();
    match end & END_MODE_MASK {
        0 => block.data.delete_settings = DELETE_LIVE_OUT,
        mode @ (1 | 2) => {
            if mode == 1 {
                context.note(element.index, "end mode 1 also ends particles when the emitter duration is over; EFX ends them on stop only");
            }
            if end & END_KILL != 0 {
                block.data.delete_settings = 0;
            } else {
                let mut settings = DELETE_FADE | DELETE_FADE_ENABLE;
                for (bit, delete) in [
                    (END_FADE_ALPHA, DELETE_FADE_ALPHA),
                    (END_FADE_SIZE_X, DELETE_FADE_SCALE_X),
                    (END_FADE_SIZE_Y, DELETE_FADE_SCALE_Y),
                    (END_FADE_SIZE_Z, DELETE_FADE_SCALE_Z),
                ] {
                    if end & bit != 0 {
                        settings |= delete;
                    }
                }
                block.data.delete_settings = settings;
                block.data.fade_time_base = element.word(19) as f32;
                block.data.delete_end_scale = [0.0, 0.0, 0.0, 1.0];
            }
        }
        other => return Err(format!("element {}: end mode {other} is not defined", element.index)),
    }
    Ok(())
}

/// Map a point `(u, v)` of the MB image (0..1) onto the OB image of a swap: `orientation / 2`
/// quarter turns counter-clockwise of the image, then a left-right mirror when odd.
pub fn orient(orientation: u8, u: f32, v: f32) -> (f32, f32) {
    let (mut u, mut v) = (u, v);
    for _ in 0..orientation / 2 {
        (u, v) = (v, 1.0 - u);
    }
    if orientation % 2 == 1 {
        u = 1.0 - u;
    }
    (u, v)
}

/// ALE quad pivot `(w22, w23)` → EFX `centerPivot`. Both shift the quad by pivot × half size,
/// X the same way, Y the opposite way: MB `sub_67234` builds the corners from
/// top = (1 − p)·h/2 and bottom = −(1 + p)·h/2, so p = +1 hangs the quad below its anchor,
/// while `efxConstructDrawBufferBillboard3rd` moves the centre by +p·h/2 (p = +1 stands it
/// above). Copying Y unchanged turned every converted MBON nozzle flame inward. `0.0 - y`
/// keeps a zero pivot at +0.0, so files without a pivot keep their bytes.
pub fn center_pivot(x: f32, y: f32) -> [f32; 2] {
    [x, 0.0 - y]
}

/// `None` when the game never registers the record's texture.
fn texture_parameter_of(context: &mut Context, index: usize, record: &TextureRecord) -> Result<Option<EfxbnModelControlSummary>, String> {
    let Some(binding) = context.resolver.texture(&record.name).map_err(|error| format!("element {index}: {error}"))? else {
        return Ok(None);
    };
    context.textures.insert(record.name.clone(), binding.clone());
    if record.addressing > 3 {
        return Err(format!("element {index}: texture addressing {} is not 0..3", record.addressing));
    }
    if record.width == 0 || record.height == 0 {
        return Err(format!("element {index}: record of {} has an empty size", record.name));
    }
    // The engine normalizes the pixel corners by the record's own size, which need not be the
    // texture's size; EFX normalizes by `texture_width / texture_height` of the parameter.
    let (sw, sh) = (record.width as f32, record.height as f32);
    let (bw, bh) = (binding.width as f32, binding.height as f32);
    let mut parameter = texture_parameter(binding.hash, binding.width, binding.height);
    parameter.addressing_mode = record.addressing;
    parameter.reverse_u = record.flip_u;
    parameter.reverse_v = record.flip_v;
    for corner in 0..4 {
        let (u, v) = orient(binding.orientation, record.corner_u[corner] as f32 / sw, record.corner_v[corner] as f32 / sh);
        parameter.uv_u[corner] = u * bw;
        parameter.uv_v[corner] = v * bh;
    }
    let ratio = bw / sw;
    if binding.orientation != 0 && record.uv_mode != 3 {
        context.note(index, format!("{}: animated UVs on a rotated OB texture keep the MB scroll / cell axes", record.name));
    }
    if (bh / sh - ratio).abs() > f32::EPSILON && record.uv_mode != 3 {
        context.note(index, format!("{}: OB texture aspect differs; scroll speed scaled by the width ratio", record.name));
    }
    match record.uv_mode {
        0 => {
            parameter.uv_pattern_type = 1;
            parameter.uv_scroll_speed = record.scroll_speed * ratio;
            parameter.uv_scroll_limit = record.scroll_wrap as f32 * ratio;
            parameter.uv_scroll_direction = (record.scroll_angle as f32).to_radians();
        }
        1 | 2 => cells(context, index, record, &binding, &mut parameter)?,
        3 => parameter.uv_pattern_type = 0,
        other => return Err(format!("element {index}: texture UV mode {other} is not 0..3")),
    }
    if let Some(first) = record.scroll_keys.first() {
        parameter.uv_scroll_model_speed_u = first.value[0];
        parameter.uv_scroll_model_speed_v = first.value[1];
        if record.scroll_keys.iter().any(|key| key.value != first.value) {
            context.note(index, format!("{}: model UV scroll curve flattened to its first key", record.name));
        }
    }
    if !record.offset_keys.is_empty() {
        context.note(index, format!("{}: emitter-level UV offset curve has no EFX field", record.name));
    }
    Ok(Some(parameter))
}

/// Cell sequence (mode 1, looping) and random cell (mode 2) → EFX sprite animation.
fn cells(
    context: &mut Context,
    index: usize,
    record: &TextureRecord,
    binding: &TextureBinding,
    parameter: &mut EfxbnModelControlSummary,
) -> Result<(), String> {
    if record.cells.is_empty() {
        return Err(format!("element {index}: {} uses cell UVs without cell keys", record.name));
    }
    let cell_width = record.corner_u.iter().max().expect("four") - record.corner_u.iter().min().expect("four");
    let cell_height = record.corner_v.iter().max().expect("four") - record.corner_v.iter().min().expect("four");
    if cell_width == 0 || cell_height == 0 {
        return Err(format!("element {index}: {} cell rectangle is empty", record.name));
    }
    let ratio_u = binding.width as f32 / record.width as f32;
    let ratio_v = binding.height as f32 / record.height as f32;
    let (columns, cell_grid) = match binding.cell_grid {
        Some(CellGrid { ob_columns, .. }) => (ob_columns, binding.cell_grid),
        None => (record.width / cell_width, None),
    };
    let frame_width = (cell_width as f32 * ratio_u).round() as u32;
    let frame_height = (cell_height as f32 * ratio_v).round() as u32;
    // The ALE offsets must walk the grid row by row from the base cell; EFX can only do that.
    let base_u = *record.corner_u.iter().min().expect("four");
    let base_v = *record.corner_v.iter().min().expect("four");
    let mut sequential = true;
    for (step, cell) in record.cells.iter().enumerate() {
        let column = ((base_u as f32 + cell.u) / cell_width as f32).round() as u32;
        let row = ((base_v as f32 + cell.v) / cell_height as f32).round() as u32;
        let source_columns = cell_grid.map_or(columns, |g| g.mb_columns);
        if row * source_columns + column != step as u32 {
            sequential = false;
        }
    }
    if !sequential {
        context.note(index, format!("{}: cell keys do not walk the grid in order; EFX plays the grid in order", record.name));
    }
    let holds: BTreeSet<u32> = record.cells.iter().map(|cell| cell.hold).collect();
    if holds.len() > 1 {
        context.note(index, format!("{}: unequal cell hold frames {holds:?}; EFX uses the first", record.name));
    }
    let mut frames = record.cells.len() as u32;
    if let Some(CellGrid { ob_columns, ob_rows, mb_columns, mb_rows }) = cell_grid {
        context.note(index, format!("{}: {mb_columns}x{mb_rows} MB cells mapped onto the {ob_columns}x{ob_rows} OB grid", record.name));
        frames = frames.min(ob_columns * ob_rows);
    }
    parameter.uv_pattern_type = if record.uv_mode == 1 { 2 } else { 3 };
    parameter.uv_animation_frame_num = frames;
    parameter.uv_animation_frame_width = frame_width;
    parameter.uv_animation_frame_height = frame_height;
    parameter.uv_animation_frame_num_by_line = columns.max(1);
    parameter.uv_animation_frame_time = record.cells[0].hold.max(1);
    parameter.texture_setting_flags = if record.uv_mode == 1 { 1 } else { 0 };
    Ok(())
}
