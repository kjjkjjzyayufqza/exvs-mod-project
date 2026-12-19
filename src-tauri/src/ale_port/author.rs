//! Spec-driven EFXBN authoring: one JSON effect-set spec → a staging folder that `ale_port import`
//! appends to an extracted OB effect pack (`efxbn/`, `texture/`, `ale_port_manifest.json`).
//!
//! The spec names blocks by id, links children by id, overrides `SEfxElementData` fields by their
//! `efx-json` names on top of the OB authoring defaults (`efx::Block::new`), gives the 18 key
//! arrays as constants or `[percent, value]` keys, and references textures by PNG name, by OB
//! common hash, or as the scene colour (`inputSourceType` 1); a texture only a separately staged effect
//! uses (a model layer) names that effect in `usedBy`. Field meanings:
//! `docs/olea-effect-research/aleo-to-efxbn.md` §2–§8. Every written EFXBN round-trips through the
//! repo writer (`EfxFile::to_bytes`) and is read back and compared with the authored values.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use image_dds::image::RgbaImage;
use image_dds::{dds_from_image, ImageFormat as DdsImageFormat, Mipmaps, Quality};
use nutexb::{NutexbFile, NutexbFormat};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::efx::{self, Block, Curve, EfxFile, Slot};
use super::resources::crc;
use super::{EffectEntry, Manifest, ResourceEntry, MANIFEST_NAME};
use crate::format::effect_binary::{
    parse_efxbn_bytes, EfxbnEffectSummary, EfxbnModelControlSummary, EXTRA_FLAG_FULL_BRIGHTNESS,
};

const ACTION_FLAGS: &[(&str, u32)] = &[
    ("loop", 0x1),
    ("followAll", 0x8),
    ("uniformSize", 0x10),
    ("yAxisBillboard", 0x20),
    ("noBillboard", 0x80),
    ("emissionFrame", 0x100),
    ("noDelayOnLoop", 0x200),
    ("parentAlpha", 0x400),
    ("worldGravity", 0x1000),
    ("stageWind", 0x2000),
    ("directionAccel", 0x4000),
    ("stripTailFade", 0x8000),
    ("cameraFacing", 0x10000),
    ("followPosition", 0x20000),
    ("followRotation", 0x40000),
    ("followScale", 0x80000),
    ("keepSpawnRotation", 0x100000),
    ("keepSpawnScale", 0x200000),
    ("cameraFade", 0x400000),
    ("surviveSoftStop", 0x800000),
    ("viewAngleColor", 0x2000000),
    ("hold", 0x8000000),
    ("stageColor", 0x10000000),
    ("alignToTravel", 0x20000000),
    ("stripHeadFade", 0x40000000),
];

const EXTRA_FLAGS: &[(&str, u32)] = &[
    ("noiseDirection", 0x1),
    ("xAxisBillboard", 0x4),
    ("interpolateEmission", 0x8),
    ("ignoreParentScaleX", 0x10),
    ("ignoreParentScaleY", 0x20),
    ("ignoreParentScaleZ", 0x40),
    ("stripStopOnParentState", 0x80),
    ("cameraFadeMode", 0x1000),
    ("fullColor", 0x2000),
    ("stageWater", 0x8000),
    // Keep updating while the game timestep is zero (the loader sets it on full-brightness effects): an effect
    // still alive when a battle ends then plays out during the result pause instead of freezing into the scene
    // change (story markers without it crashed the next scene's effect creation, 2026-12-06).
    ("updateWhilePaused", 0x800000),
];

const DELETE_SETTINGS: &[(&str, u32)] = &[
    ("liveOut", 0x1),
    ("fadeOut", 0x2),
    ("dieWithParent", 0x4),
    ("enableFade", 0x10000),
    ("fadeAlpha", 0x20000),
    ("fadeScaleX", 0x40000),
    ("fadeScaleY", 0x80000),
    ("fadeScaleZ", 0x100000),
];

/// Fields the tool owns: the tree, the type, the key arrays and the texture links.
const MANAGED_FIELDS: &[&str] = &[
    "index",
    "level",
    "childIndexSize",
    "childIndexArray",
    "referencedEffectIndex",
    "effectType",
    "controlReferences",
    "colorTextureParameterIndex",
    "uvTextureParameterIndex",
    "nudHandle",
    "modelId",
    "modelHash",
    "animationId",
    "animationHash",
    "reserveArea",
    "runtime",
];

const SLOTS: [(&str, Slot); 18] = [
    ("spawnForm0", Slot::SpawnForm0),
    ("spawnForm1", Slot::SpawnForm1),
    ("spawnForm2", Slot::SpawnForm2),
    ("spawnForm3", Slot::SpawnForm3),
    ("spreadX", Slot::SpreadX),
    ("spreadY", Slot::SpreadY),
    ("speedBaseX", Slot::SpeedX),
    ("speedBaseY", Slot::SpeedY),
    ("speedBaseZ", Slot::SpeedZ),
    ("scaleBaseX", Slot::ScaleX),
    ("scaleBaseY", Slot::ScaleY),
    ("scaleBaseZ", Slot::ScaleZ),
    ("colorR", Slot::ColorR),
    ("colorG", Slot::ColorG),
    ("colorB", Slot::ColorB),
    ("colorA", Slot::ColorA),
    ("worldGravityAccel", Slot::Gravity),
    ("directionAccel", Slot::Direction),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetSpec {
    /// Resource name of the effect pack owner: stems are `eff_<pack>_<name>`.
    pack: String,
    #[serde(default)]
    textures: BTreeMap<String, TextureSpec>,
    effects: Vec<EffectSource>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TextureSpec {
    /// Source PNG (relative to the spec file).
    png: PathBuf,
    /// A shipped effect texture whose format and mip count the conversion takes.
    template: PathBuf,
    /// Stem of an effect staged next to this set by another step (a model layer this module does not
    /// author) that references the texture by hash; such a texture is exempt from the unused check.
    #[serde(default)]
    used_by: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EffectSource {
    File(PathBuf),
    Inline(EffectSpec),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EffectSpec {
    name: String,
    #[serde(default)]
    description: String,
    blocks: Vec<BlockSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BlockSpec {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    children: Vec<String>,
    #[serde(default)]
    fields: Map<String, Value>,
    #[serde(default)]
    curves: Map<String, Value>,
    #[serde(default)]
    color_textures: Vec<TextureRef>,
    #[serde(default)]
    uv_textures: Vec<TextureRef>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TextureRef {
    /// A texture of the spec's `textures` table.
    #[serde(default)]
    texture: Option<String>,
    /// An OB common-pack texture hash (`0x...`) with its size.
    #[serde(default)]
    common: Option<String>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    /// `"scene"`: the scene colour (`inputSourceType` 1, screen distortion).
    #[serde(default)]
    source: Option<String>,
    /// `SEfxTextureParameter` overrides by their `efx-json` names.
    #[serde(default)]
    fields: Map<String, Value>,
}

/// A converted texture: hash and pixel size.
struct BuiltTexture {
    hash: u32,
    width: u32,
    height: u32,
}

/// Author every effect of `spec` into the staging folder `output` (must not exist).
pub fn author(spec: &Path, output: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(spec).map_err(|error| format!("{}: {error}", spec.display()))?;
    let set: SetSpec = serde_json::from_str(&text).map_err(|error| format!("{}: {error}", spec.display()))?;
    if set.pack.is_empty() || set.pack != set.pack.to_ascii_lowercase() {
        return Err(format!("{}: pack '{}' must be a non-empty lower-case resource name", spec.display(), set.pack));
    }
    if output.exists() {
        return Err(format!("{} already exists", output.display()));
    }
    let base = spec.parent().unwrap_or(Path::new("."));
    let texture_dir = output.join("texture");
    let efxbn_dir = output.join("efxbn");
    for dir in [&texture_dir, &efxbn_dir] {
        std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }

    let mut textures = BTreeMap::new();
    let mut texture_entries = Vec::new();
    for (name, texture) in &set.textures {
        let stem = format!("eff_{}_{name}", set.pack);
        let built = write_texture(&base.join(&texture.png), &base.join(&texture.template), &texture_dir, &stem)?;
        texture_entries.push(ResourceEntry {
            stem: stem.clone(),
            source: texture.png.display().to_string(),
            hash: hex(built.hash),
            origin: "own".into(),
            file: Some(format!("texture/{stem}.nutexb")),
            model: None,
        });
        textures.insert(name.clone(), built);
    }

    let mut effects = Vec::with_capacity(set.effects.len());
    let mut used_textures = std::collections::BTreeSet::new();
    let mut common = BTreeMap::new();
    for source in set.effects {
        let effect = match source {
            EffectSource::Inline(effect) => effect,
            EffectSource::File(path) => {
                let path = base.join(path);
                let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?
            }
        };
        let stem = format!("eff_{}_{}", set.pack, effect.name);
        let file = build_effect(&effect, &textures, &mut used_textures, &mut common).map_err(|error| format!("{stem}: {error}"))?;
        let bytes = file.to_bytes(&stem)?;
        verify(&file, &bytes, &stem)?;
        let path = efxbn_dir.join(format!("{stem}.efxbn"));
        std::fs::write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        let hash = crc(&stem.to_ascii_lowercase());
        effects.push(EffectEntry {
            source_hash: hex(hash),
            source_name: Some(effect.description.clone()).filter(|text| !text.is_empty()),
            stem: stem.clone(),
            hash: hex(hash),
            file: format!("efxbn/{stem}.efxbn"),
            blocks: file.blocks().len(),
            notes: Vec::new(),
        });
    }
    let unused: Vec<&String> = textures
        .keys()
        .filter(|name| !used_textures.contains(*name) && set.textures[*name].used_by.is_none())
        .collect();
    if !unused.is_empty() {
        return Err(format!("{}: textures no effect references: {unused:?}", spec.display()));
    }
    for (hash, stem) in common {
        texture_entries.push(ResourceEntry { stem, source: String::new(), hash: hex(hash), origin: "obCommon".into(), file: None, model: None });
    }
    let manifest = Manifest {
        tool: "ale_port author".into(),
        source: spec.display().to_string(),
        profile: "authored".into(),
        role: "unit".into(),
        owner: set.pack,
        pack_notes: Vec::new(),
        effects,
        textures: texture_entries,
        models: Vec::new(),
        unreferenced: Vec::new(),
    };
    let path = output.join(MANIFEST_NAME);
    let json = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(manifest)
}

fn hex(value: u32) -> String {
    format!("0x{value:08X}")
}

fn parse_hex(text: &str) -> Result<u32, String> {
    u32::from_str_radix(text.trim_start_matches("0x").trim_start_matches("0X"), 16).map_err(|_| format!("'{text}' is not a hex hash"))
}

fn element_type(kind: &str) -> Result<u32, String> {
    match kind {
        "billboard" => Ok(efx::TYPE_BILLBOARD),
        "strip" => Ok(efx::TYPE_STRIP),
        "null" => Ok(efx::TYPE_NULL),
        "emitter" => Ok(efx::TYPE_EMITTER),
        other => Err(format!("block type '{other}' (expected billboard, strip, null or emitter)")),
    }
}

/// A flag word: a number, a `0x` string or a list of flag names.
fn flag_word(field: &str, value: &Value, names: &[(&str, u32)]) -> Result<u32, String> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|word| u32::try_from(word).ok()).ok_or_else(|| format!("{field}: {number} is not a u32")),
        Value::String(text) => parse_hex(text).map_err(|error| format!("{field}: {error}")),
        Value::Array(items) => items.iter().try_fold(0u32, |word, item| {
            let name = item.as_str().ok_or_else(|| format!("{field}: {item} is not a flag name"))?;
            let bit = names.iter().find(|(known, _)| *known == name).map(|(_, bit)| *bit);
            let bit = bit.ok_or_else(|| format!("{field}: unknown flag '{name}' (known: {})", names.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")))?;
            Ok(word | bit)
        }),
        other => Err(format!("{field}: {other} is neither a number, a hex string nor a list of flag names")),
    }
}

/// The extra flags of an authored block; the full-brightness draw scheme is refused
/// (`EXTRA_FLAG_FULL_BRIGHTNESS`): double the colour keys for the shaders' halving instead.
fn native_extra_flags(field: &str, value: &Value) -> Result<u32, String> {
    let word = flag_word(field, value, EXTRA_FLAGS)?;
    if word & EXTRA_FLAG_FULL_BRIGHTNESS != 0 {
        return Err(format!(
            "{field}: fullColor (0x2000) is a draw scheme no shipped OB effect uses and it blacks out \
             the battle in game; double the colour keys for the shaders' halving instead"
        ));
    }
    Ok(word)
}

/// Override fields of a serde-serializable record by their JSON names; unknown names are errors.
fn apply_fields<T: serde::Serialize + serde::de::DeserializeOwned>(record: &T, fields: &Map<String, Value>, managed: &[&str]) -> Result<T, String> {
    let mut value = serde_json::to_value(record).map_err(|error| error.to_string())?;
    let object = value.as_object_mut().ok_or("record is not an object")?;
    for (name, field) in fields {
        if managed.contains(&name.as_str()) {
            return Err(format!("field '{name}' is set by the tool, not by overrides"));
        }
        let slot = object.get_mut(name).ok_or_else(|| format!("unknown field '{name}'"))?;
        let field = match name.as_str() {
            "actionFlags" => Value::from(flag_word(name, field, ACTION_FLAGS)?),
            "extraFlags" => Value::from(native_extra_flags(name, field)?),
            "deleteSettings" => Value::from(flag_word(name, field, DELETE_SETTINGS)?),
            _ => field.clone(),
        };
        if std::mem::discriminant(slot) != std::mem::discriminant(&field) {
            return Err(format!("field '{name}': {field} does not have the shape of {slot}"));
        }
        if let (Value::Array(old), Value::Array(new)) = (&*slot, &field) {
            if old.len() != new.len() {
                return Err(format!("field '{name}' takes {} values, got {}", old.len(), new.len()));
            }
        }
        *slot = field;
    }
    serde_json::from_value(value).map_err(|error| format!("field overrides: {error}"))
}

fn parse_curve(slot: &str, value: &Value) -> Result<Curve, String> {
    match value {
        Value::Number(number) => number.as_f64().map(|v| Curve::Const(v as f32)).ok_or_else(|| format!("curve {slot}: bad number")),
        Value::Array(keys) => {
            let keys = keys
                .iter()
                .map(|key| match key.as_array().map(Vec::as_slice) {
                    Some([time, value]) => match (time.as_f64(), value.as_f64()) {
                        (Some(time), Some(value)) => Ok((time as f32, value as f32)),
                        _ => Err(format!("curve {slot}: key {key} is not [percent, value]")),
                    },
                    _ => Err(format!("curve {slot}: key {key} is not [percent, value]")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Curve::Keys(keys))
        }
        other => Err(format!("curve {slot}: {other} is neither a constant nor a key list")),
    }
}

fn texture_parameter(
    reference: &TextureRef,
    textures: &BTreeMap<String, BuiltTexture>,
    used: &mut std::collections::BTreeSet<String>,
    common: &mut BTreeMap<u32, String>,
) -> Result<EfxbnModelControlSummary, String> {
    let (hash, width, height, source_type) = match (&reference.texture, &reference.common, &reference.source) {
        (Some(name), None, None) => {
            let texture = textures.get(name).ok_or_else(|| format!("texture '{name}' is not in the spec's textures"))?;
            if reference.width.is_some() || reference.height.is_some() {
                return Err(format!("texture '{name}': the size comes from the PNG"));
            }
            used.insert(name.clone());
            (texture.hash, texture.width, texture.height, 0)
        }
        (None, Some(hash), None) => {
            let hash = parse_hex(hash)?;
            let width = reference.width.ok_or("a common texture needs its width")?;
            let height = reference.height.ok_or("a common texture needs its height")?;
            common.insert(hash, format!("common {}", hex(hash)));
            (hash, width, height, 0)
        }
        (None, None, Some(source)) if source == "scene" => (0, reference.width.unwrap_or(256), reference.height.unwrap_or(256), 1),
        _ => return Err("a texture reference names exactly one of texture, common or source \"scene\"".into()),
    };
    let mut parameter = efx::texture_parameter(hash, width, height);
    parameter.input_source_type = source_type;
    if source_type == 0 {
        // Shipped parameters name the whole texture by its four corners, in pixels.
        parameter.uv_u = [0.0, 0.0, width as f32, width as f32];
        parameter.uv_v = [0.0, height as f32, height as f32, 0.0];
    }
    parameter.uv_animation_frame_num = 1;
    parameter.uv_animation_frame_time = 1;
    apply_fields(&parameter, &reference.fields, &["index", "colorMapId", "colorMapHash", "inputSourceType", "reserveArea"])
}

fn build_effect(
    effect: &EffectSpec,
    textures: &BTreeMap<String, BuiltTexture>,
    used: &mut std::collections::BTreeSet<String>,
    common: &mut BTreeMap<u32, String>,
) -> Result<EfxFile, String> {
    if effect.blocks.is_empty() {
        return Err("no blocks".into());
    }
    let mut index = BTreeMap::new();
    for (position, block) in effect.blocks.iter().enumerate() {
        if index.insert(block.id.as_str(), position).is_some() {
            return Err(format!("block id '{}' is used twice", block.id));
        }
    }
    let mut levels = vec![0u32; effect.blocks.len()];
    let mut parents = vec![None; effect.blocks.len()];
    for (position, block) in effect.blocks.iter().enumerate() {
        if element_type(&block.kind)? == efx::TYPE_EMITTER && block.children.len() != 1 {
            return Err(format!("emitter '{}' has {} children; an EFX emitter spawns exactly its first child", block.id, block.children.len()));
        }
        for child in &block.children {
            let child_index = *index.get(child.as_str()).ok_or_else(|| format!("block '{}': unknown child '{child}'", block.id))?;
            if child_index <= position {
                return Err(format!("block '{}': child '{child}' must come after its parent", block.id));
            }
            if parents[child_index].replace(position).is_some() {
                return Err(format!("block '{child}' has two parents"));
            }
            levels[child_index] = levels[position] + 1;
        }
    }
    let mut file = EfxFile::default();
    for (position, spec) in effect.blocks.iter().enumerate() {
        let mut block = Block::new(element_type(&spec.kind)?);
        block.data = apply_fields(&block.data, &spec.fields, MANAGED_FIELDS).map_err(|error| format!("block '{}': {error}", spec.id))?;
        block.data.level = levels[position];
        for (slot, value) in &spec.curves {
            let target = SLOTS.iter().find(|(name, _)| name == slot).map(|(_, target)| *target);
            let target = target.ok_or_else(|| format!("block '{}': unknown curve slot '{slot}'", spec.id))?;
            block.set(target, parse_curve(slot, value)?);
        }
        for (list, target) in [(&spec.color_textures, 0usize), (&spec.uv_textures, 1usize)] {
            if list.len() > 2 {
                return Err(format!("block '{}': at most two textures per list", spec.id));
            }
            for (slot, reference) in list.iter().enumerate() {
                let parameter = texture_parameter(reference, textures, used, common).map_err(|error| format!("block '{}': {error}", spec.id))?;
                let parameter_index = file.add_texture_parameter(parameter);
                if target == 0 {
                    block.data.color_texture_parameter_index[slot] = parameter_index;
                } else {
                    block.data.uv_texture_parameter_index[slot] = parameter_index;
                }
            }
        }
        file.add_block(block);
    }
    for (position, spec) in effect.blocks.iter().enumerate() {
        for child in &spec.children {
            file.link(position, index[child.as_str()])?;
        }
    }
    Ok(file)
}

/// Read the written bytes back: every block must carry the authored fields and curves.
fn verify(file: &EfxFile, bytes: &[u8], name: &str) -> Result<(), String> {
    let summary = parse_efxbn_bytes(bytes, name)?;
    if summary.effects.len() != file.blocks().len() {
        return Err(format!("{name}: {} blocks read back, {} authored", summary.effects.len(), file.blocks().len()));
    }
    let comparable = |data: &EfxbnEffectSummary| -> Result<Value, String> {
        let mut value = serde_json::to_value(data).map_err(|error| error.to_string())?;
        if let Some(object) = value.as_object_mut() {
            for key in ["index", "controlReferences", "runtime"] {
                object.remove(key);
            }
        }
        Ok(value)
    };
    for (index, (read, block)) in summary.effects.iter().zip(file.blocks()).enumerate() {
        if comparable(read)? != comparable(&block.data)? {
            return Err(format!("{name} block {index}: the fields read back differ from the authored ones"));
        }
        for ((slot, target), reference) in SLOTS.iter().zip(&read.control_references) {
            let start = reference.lookup_index as usize;
            let keys = summary
                .control_lookup_entries
                .get(start..start + reference.selector as usize)
                .ok_or_else(|| format!("{name} block {index} {slot}: lookup outside the table"))?;
            let read_curve = match keys {
                [single] => Curve::Const(single.value),
                many => Curve::Keys(many.iter().map(|key| (key.key, key.value)).collect()),
            };
            if &read_curve != block.curve(*target) {
                return Err(format!("{name} block {index} {slot}: read back {read_curve:?}, authored {:?}", block.curve(*target)));
            }
        }
    }
    Ok(())
}

fn write_texture(png: &Path, template: &Path, dir: &Path, stem: &str) -> Result<BuiltTexture, String> {
    let shipped = NutexbFile::read_from_file(template).map_err(|error| format!("{}: {error}", template.display()))?;
    let format = match shipped.footer.image_format {
        NutexbFormat::BC1Unorm => DdsImageFormat::BC1RgbaUnorm,
        NutexbFormat::BC3Unorm => DdsImageFormat::BC3RgbaUnorm,
        NutexbFormat::BC7Unorm => DdsImageFormat::BC7RgbaUnorm,
        NutexbFormat::R8G8B8A8Unorm => DdsImageFormat::Rgba8Unorm,
        other => return Err(format!("{}: format {other:?} is not an effect texture format (UNORM BC1 / BC3 / BC7 / RGBA8)", template.display())),
    };
    let rgba: RgbaImage = image_dds::image::open(png).map_err(|error| format!("{}: {error}", png.display()))?.to_rgba8();
    let (width, height) = rgba.dimensions();
    if !width.is_power_of_two() || !height.is_power_of_two() || width < 4 || height < 4 {
        return Err(format!("{}: {width}x{height} is not a power-of-two size of at least 4", png.display()));
    }
    let largest = width.max(height);
    let levels = shipped.footer.mipmap_count.min(32 - largest.leading_zeros()).max(1);
    let mipmaps = if levels <= 1 { Mipmaps::Disabled } else { Mipmaps::GeneratedExact(levels) };
    let dds = dds_from_image(&rgba, format, Quality::Slow, mipmaps).map_err(|error| format!("{}: {error}", png.display()))?;
    let nutexb = NutexbFile::from_dds(&dds, stem.to_string()).map_err(|error| format!("{stem}: {error}"))?;
    let path = dir.join(format!("{stem}.nutexb"));
    nutexb.write_to_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let back = NutexbFile::read_from_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if (back.footer.width, back.footer.height) != (width, height) || back.footer.image_format != shipped.footer.image_format {
        return Err(format!("{}: read back {}x{} {:?}", path.display(), back.footer.width, back.footer.height, back.footer.image_format));
    }
    Ok(BuiltTexture { hash: crc(&stem.to_ascii_lowercase()), width, height })
}
