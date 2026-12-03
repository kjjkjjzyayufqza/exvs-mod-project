//! Effect packs (FHM + `EIDX`), the MB common → OB common map, and resource conversion.
//!
//! Resource policy (`docs/olea-effect-research/common-resources.md` §6,
//! `converter-design.md` §2): a pack's own textures and models are converted into the output;
//! an MB common texture listed in `mb_common_map.json` is replaced by its OB common texture
//! (hash only, nothing copied); every other MB common texture and every MB common model lives
//! in the shared pack, which is the conversion of the MB common pack itself.
//!
//! With a shared prefix (MBON ports, user rule 2026-10-31: port what MBON draws, under new ids)
//! no texture is swapped: every common effect, texture and model is published in the shared pack
//! as `eff_<prefix>_<rest of its stem>`, so it never collides with the OB common file VSTG
//! ported under the MBON name, and unit packs reference those stems.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use exvs_mbon::fhm::{FhmContent, FhmDocument, FhmNode};
use exvs_mbon::ntp3::{Ntp3, Ntp3Texture};
use exvs_mbon::nud::Nud;
use exvs_ps4_common::archive::ArchiveIndex;
use glam::{Vec2, Vec3, Vec4};
use serde::Deserialize;
use ssbh_data::mesh_data::{AttributeData, MeshData, MeshObjectData, VectorData};
use ssbh_data::modl_data::{ModlData, ModlEntryData};
use ssbh_data::skel_data::SkelData;

use nutexb::NutexbFormat;

use crate::mbon::stage_port::model::{face_normals, tangent_frames, BuiltMesh};
use crate::mbon::stage_port::texture::ntp3_to_nutexb;

const EIDX_MAGIC: &[u8; 4] = b"EIDX";
const EIDX_VERSION: u8 = 2;
const EIDX_RECORD_LEN: usize = 36;
const EIDX_NAME_LEN: usize = 32;
/// Material label of every shipped effect model mesh.
const EFFECT_MATERIAL_LABEL: &str = "effect_lambert";
/// NUD color type 2 stores bytes; the reader scales them by 1/127, the ALE vertex program reads
/// them as unsigned normalized bytes (no doubling), so 0xFF is 1.0.
const NUD_BYTE_COLOR_TYPE: u8 = 2;
const NUD_BYTE_COLOR_RESCALE: f32 = 127.0 / 255.0;
/// NUD material cull modes (the GL face enums): 0 draws both faces.
const NUD_CULL_NONE: u16 = 0;
const NUD_CULL_FRONT: u16 = 0x404;
const NUD_CULL_BACK: u16 = 0x405;

const COMMON_MAP_JSON: &str = include_str!("mb_common_map.json");

/// FHM load types the MB registrar requires for each `EIDX` list.
const LOAD_NORMAL: u32 = 0;
const LOAD_IMAGE: u32 = 1;
const LOAD_MODEL: u32 = 2;

/// One effect pack: its `EIDX` owner and the files the index names.
#[derive(Clone, Debug)]
pub struct Pack {
    pub owner: String,
    /// `(CRC-32 of the upper-case effect name, definition bytes)`.
    pub effects: Vec<(u32, Vec<u8>)>,
    /// Texture stem → NUT bytes.
    pub textures: BTreeMap<String, Vec<u8>>,
    /// Model stem → NUD bytes.
    pub models: BTreeMap<String, Vec<u8>>,
    /// What the game does differently from the index: the registrar `sub_66190` skips a record
    /// whose index is past the node's entry count or names an entry of the wrong load type
    /// (0 effect, 1 image, 2 model), and registers only the first texture of a NUT under the
    /// NUT's file name.
    pub notes: Vec<String>,
    /// Lower-case texture / model file names of the skipped records: the game never registers
    /// them, so an effect naming one draws without it.
    pub unregistered: BTreeSet<String>,
}

/// The FHM bytes of a raw FHM file (MB dumps) or of a one-file PS4 archive (MBON).
pub fn read_fhm(path: &Path) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !ArchiveIndex::sniff(&raw) {
        return Ok(raw);
    }
    let index = ArchiveIndex::read_path(path).map_err(|error| error.to_string())?;
    if index.file_count() != 1 {
        return Err(format!("{}: an effect archive holds one FHM, found {} files", path.display(), index.file_count()));
    }
    index.read_file(path, 0).map_err(|error| error.to_string())
}

/// Read a pack from a raw FHM file (MB dumps) or a one-file PS4 archive (MBON).
pub fn read_pack(path: &Path) -> Result<Pack, String> {
    let bytes = read_fhm(path)?;
    let document = FhmDocument::parse(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut nodes = Vec::new();
    collect_eidx_nodes(&document, &document.root, &mut nodes);
    let node = match nodes.as_slice() {
        [node] => *node,
        [] => return Err(format!("{}: no EIDX node", path.display())),
        many => return Err(format!("{}: {} EIDX nodes (one expected)", path.display(), many.len())),
    };
    // The registrar's rule: a record counts only when its index is inside the node and the
    // entry has the load type of its list.
    let blob = |index: usize, load_type: u32| -> Option<&[u8]> {
        let entry = node.entries.get(index)?;
        match &entry.content {
            FhmContent::Blob { blob } if entry.load_type == load_type => Some(document.blobs[*blob].as_slice()),
            _ => None,
        }
    };
    let eidx_entry = node
        .entries
        .iter()
        .position(|entry| matches!(&entry.content, FhmContent::Blob { blob } if document.blobs[*blob].starts_with(EIDX_MAGIC)))
        .expect("node holds an EIDX");
    let eidx = parse_eidx(blob(eidx_entry, LOAD_NORMAL).ok_or_else(|| format!("{}: EIDX entry is not a plain file", path.display()))?)?;
    let mut notes = Vec::new();
    let mut unregistered = BTreeSet::new();
    let mut effects = Vec::new();
    for (child, crc) in &eidx.effects {
        match blob(*child, LOAD_NORMAL).filter(|bytes| bytes.get(4..8).is_some_and(|tag| tag == b"ALEO" || tag == b"OELA")) {
            Some(bytes) => effects.push((*crc, bytes.to_vec())),
            None => notes.push(format!("EIDX effect 0x{crc:08X} names entry {child}, which the game skips")),
        }
    }
    let mut textures = BTreeMap::new();
    for (child, name) in &eidx.textures {
        match blob(*child, LOAD_IMAGE) {
            Some(bytes) => {
                let count = Ntp3::parse(bytes).map_err(|error| format!("{name}: {error}"))?.textures.len();
                if count != 1 {
                    notes.push(format!("{name} holds {count} textures; the game registers the first"));
                }
                textures.insert(stem(name, "nut")?, bytes.to_vec());
            }
            None => {
                notes.push(format!("EIDX texture {name} names entry {child}, which the game skips"));
                unregistered.insert(name.to_ascii_lowercase());
            }
        }
    }
    let mut models = BTreeMap::new();
    for (child, name) in &eidx.models {
        match blob(*child, LOAD_MODEL) {
            Some(bytes) => {
                models.insert(stem(name, "nud")?, bytes.to_vec());
            }
            None => {
                notes.push(format!("EIDX model {name} names entry {child}, which the game skips"));
                unregistered.insert(name.to_ascii_lowercase());
            }
        }
    }
    Ok(Pack { owner: eidx.owner, effects, textures, models, notes, unregistered })
}

fn collect_eidx_nodes<'a>(document: &FhmDocument, node: &'a FhmNode, found: &mut Vec<&'a FhmNode>) {
    let mut holds = false;
    for entry in &node.entries {
        match &entry.content {
            FhmContent::Blob { blob } => holds |= document.blobs[*blob].starts_with(EIDX_MAGIC),
            FhmContent::Nested { node: nested, .. } => collect_eidx_nodes(document, nested, found),
        }
    }
    if holds {
        found.push(node);
    }
}

struct Eidx {
    owner: String,
    effects: Vec<(usize, u32)>,
    textures: Vec<(usize, String)>,
    models: Vec<(usize, String)>,
}

/// `EIDX` (`aleo-format.md` §2): big-endian in MB and MBON.
fn parse_eidx(bytes: &[u8]) -> Result<Eidx, String> {
    let u32_at = |offset: usize| -> Result<u32, String> {
        bytes
            .get(offset..offset + 4)
            .map(|raw| u32::from_be_bytes(raw.try_into().expect("four bytes")))
            .ok_or_else(|| format!("EIDX ends before 0x{offset:X}"))
    };
    let text_at = |offset: usize, len: usize| -> Result<String, String> {
        let raw = bytes.get(offset..offset + len).ok_or_else(|| format!("EIDX ends before 0x{offset:X}"))?;
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(len);
        let text = std::str::from_utf8(&raw[..end]).map_err(|_| format!("EIDX text at 0x{offset:X} is not ASCII"))?;
        Ok(text.to_string())
    };
    if bytes.get(4) != Some(&EIDX_VERSION) {
        return Err(format!("EIDX version {:?} (2 expected)", bytes.get(4)));
    }
    let list = |count_at: usize| -> Result<(usize, usize), String> { Ok((u32_at(count_at)? as usize, u32_at(count_at + 4)? as usize)) };
    let (effect_count, effect_at) = list(0x08)?;
    let (texture_count, texture_at) = list(0x10)?;
    let (model_count, model_at) = list(0x18)?;
    let effects = (0..effect_count)
        .map(|index| Ok((u32_at(effect_at + 8 * index)? as usize, u32_at(effect_at + 8 * index + 4)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let named = |count: usize, at: usize| -> Result<Vec<(usize, String)>, String> {
        (0..count)
            .map(|index| {
                let record = at + EIDX_RECORD_LEN * index;
                Ok((u32_at(record)? as usize, text_at(record + 4, EIDX_NAME_LEN)?))
            })
            .collect()
    };
    Ok(Eidx { owner: text_at(0x20, 32)?, effects, textures: named(texture_count, texture_at)?, models: named(model_count, model_at)? })
}

/// Lower-case stem of an `EIDX` / ALEO file name with the expected extension.
pub fn stem(name: &str, extension: &str) -> Result<String, String> {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_suffix(&format!(".{extension}"))
        .map(str::to_string)
        .ok_or_else(|| format!("'{name}' is not a .{extension} file"))
}

pub fn crc(stem: &str) -> u32 {
    crc32fast::hash(stem.as_bytes())
}

/// The stem a shared-pack file is published under with a shared prefix: `eff_<prefix>_<rest>`.
pub fn prefixed_stem(stem: &str, prefix: &str) -> Result<String, String> {
    stem.strip_prefix("eff_")
        .map(|rest| format!("eff_{prefix}_{rest}"))
        .ok_or_else(|| format!("common file {stem} does not start with eff_"))
}

/// A shared prefix is a lower-case ASCII word: it becomes part of file names and their CRC ids.
fn check_prefix(prefix: &str) -> Result<(), String> {
    if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()) {
        return Err(format!("shared prefix '{prefix}' must be lower-case letters and digits"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellGrid {
    pub mb_columns: u32,
    pub mb_rows: u32,
    pub ob_columns: u32,
    pub ob_rows: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Swap {
    pub mb: String,
    pub mb_width: u32,
    pub mb_height: u32,
    pub ob: String,
    pub ob_width: u32,
    pub ob_height: u32,
    /// 0..7: `k = orientation / 2` quarter turns counter-clockwise, then a left-right mirror
    /// when odd; maps the MB image onto the OB image.
    pub orientation: u8,
    pub verdict: String,
    pub cell_grid: Option<CellGrid>,
}

#[derive(Deserialize)]
struct CommonMapFile {
    textures: Vec<Swap>,
}

/// kjjkjjzyayufqza-approved texture swaps, keyed by MB stem.
pub fn common_map() -> Result<BTreeMap<String, Swap>, String> {
    let file: CommonMapFile = serde_json::from_str(COMMON_MAP_JSON).map_err(|error| format!("mb_common_map.json: {error}"))?;
    let mut map = BTreeMap::new();
    for swap in file.textures {
        if swap.orientation > 7 {
            return Err(format!("mb_common_map.json: {} has orientation {}", swap.mb, swap.orientation));
        }
        if map.insert(swap.mb.clone(), swap.clone()).is_some() {
            return Err(format!("mb_common_map.json: {} is listed twice", swap.mb));
        }
    }
    Ok(map)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Converted into the output pack.
    Own,
    /// An OB common texture (swap).
    ObCommon,
    /// The shared pack (converted MB common).
    Shared,
}

/// Where a texture name of a definition resolves.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureBinding {
    pub hash: u32,
    /// Size the ALE texture record addresses in pixels.
    pub source_width: u32,
    pub source_height: u32,
    /// Size of the bound texture.
    pub width: u32,
    pub height: u32,
    pub orientation: u8,
    pub cell_grid: Option<CellGrid>,
    pub origin: Origin,
    pub stem: String,
}

/// Which pack is being converted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A unit or stage pack; MB common names resolve through the map or the shared pack.
    Unit,
    /// The MB common pack itself; its files become the shared pack.
    Shared,
}

/// Which faces of an effect model the game culls, from its NUD material cull modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelCull {
    None,
    Back,
    Front,
    /// The polygons disagree; the converted model is one merged mesh.
    Mixed,
}

/// The cull of every polygon material of a NUD. VSTG's OB ports of MB effects follow it: of 80
/// model elements matched over six packs, NUD cull 0 became `cullingType` 0 in 55 of 63 and
/// cull 0x405 became 1 in 14 of 17 (`research-log.md`, 2026-10-31).
fn model_cull(name: &str, bytes: &[u8]) -> Result<ModelCull, String> {
    let nud = Nud::parse(bytes).map_err(|error| format!("{name}: {error}"))?;
    let modes: BTreeSet<u16> = nud.polysets.iter().flat_map(|set| &set.polygons).flat_map(|polygon| &polygon.materials).map(|material| material.cull_mode).collect();
    let culls = modes
        .into_iter()
        .map(|mode| match mode {
            NUD_CULL_NONE => Ok(ModelCull::None),
            NUD_CULL_BACK => Ok(ModelCull::Back),
            NUD_CULL_FRONT => Ok(ModelCull::Front),
            other => Err(format!("{name}: NUD cull mode 0x{other:X} is not 0, 0x404 or 0x405")),
        })
        .collect::<Result<BTreeSet<_>, String>>()?;
    match culls.len() {
        0 => Err(format!("{name}: the NUD has no material")),
        1 => Ok(culls.into_iter().next().expect("one")),
        _ => Ok(ModelCull::Mixed),
    }
}

/// Model stem → its cull; a model that cannot be read keeps its error until an element uses it.
fn model_culls(pack: &Pack) -> BTreeMap<String, Result<ModelCull, String>> {
    pack.models.iter().map(|(name, bytes)| (name.clone(), model_cull(name, bytes))).collect()
}

pub struct Resolver {
    role: Role,
    unregistered: BTreeSet<String>,
    own_textures: BTreeMap<String, (u32, u32)>,
    own_models: BTreeMap<String, Result<ModelCull, String>>,
    common_textures: BTreeMap<String, (u32, u32)>,
    common_models: BTreeMap<String, Result<ModelCull, String>>,
    swaps: BTreeMap<String, Swap>,
    shared_prefix: Option<String>,
}

impl Resolver {
    /// `common` is the MB common pack; for `Role::Shared` it is the converted pack itself.
    /// `shared_prefix`: publish the common files under prefixed stems and swap none of them.
    pub fn new(role: Role, own: &Pack, common: &Pack, shared_prefix: Option<&str>) -> Result<Self, String> {
        let swaps = match shared_prefix {
            Some(prefix) => {
                check_prefix(prefix)?;
                BTreeMap::new()
            }
            None => common_map()?,
        };
        for swap in swaps.values() {
            let size = texture_size(&swap.mb, common.textures.get(&swap.mb).ok_or_else(|| {
                format!("mb_common_map.json names {}, which the common pack does not hold", swap.mb)
            })?)?;
            if size != (swap.mb_width, swap.mb_height) {
                return Err(format!("{}: the common pack texture is {size:?}, the map says {}x{}", swap.mb, swap.mb_width, swap.mb_height));
            }
        }
        let sizes = |pack: &Pack| -> Result<BTreeMap<String, (u32, u32)>, String> {
            pack.textures.iter().map(|(name, bytes)| Ok((name.clone(), texture_size(name, bytes)?))).collect()
        };
        Ok(Self {
            role,
            unregistered: own.unregistered.union(&common.unregistered).cloned().collect(),
            own_textures: sizes(own)?,
            own_models: model_culls(own),
            common_textures: sizes(common)?,
            common_models: model_culls(common),
            swaps,
            shared_prefix: shared_prefix.map(str::to_string),
        })
    }

    /// The stem a shared-pack file is published under (prefixed with a shared prefix).
    pub fn shared_stem(&self, stem: &str) -> Result<String, String> {
        match &self.shared_prefix {
            Some(prefix) => prefixed_stem(stem, prefix),
            None => Ok(stem.to_string()),
        }
    }

    /// Whether an MB common texture is replaced by an OB common texture.
    pub fn is_swapped(&self, stem: &str) -> bool {
        self.swaps.contains_key(stem)
    }

    /// A name neither pack provides is an error, except when an index names it in a record the
    /// game skips: the game never registers it either, so the lookup misses in game too.
    fn missing<T>(&self, kind: &str, name: &str) -> Result<Option<T>, String> {
        if self.unregistered.contains(&name.to_ascii_lowercase()) {
            Ok(None)
        } else {
            Err(format!("{kind} {name} is in neither the pack nor the common pack"))
        }
    }

    /// Resolve the texture file name of an ALE texture record; `None` when the game never
    /// registers it.
    pub fn texture(&self, name: &str) -> Result<Option<TextureBinding>, String> {
        let stem = stem(name, "nut")?;
        if let Some(swap) = self.swaps.get(&stem) {
            return Ok(Some(TextureBinding {
                hash: crc(&swap.ob),
                source_width: swap.mb_width,
                source_height: swap.mb_height,
                width: swap.ob_width,
                height: swap.ob_height,
                orientation: swap.orientation,
                cell_grid: swap.cell_grid,
                origin: Origin::ObCommon,
                stem: swap.ob.clone(),
            }));
        }
        let (origin, size) = match (self.own_textures.get(&stem), self.common_textures.get(&stem)) {
            (Some(size), _) => (if self.role == Role::Shared { Origin::Shared } else { Origin::Own }, *size),
            (None, Some(size)) => (Origin::Shared, *size),
            (None, None) => return self.missing("texture", name),
        };
        let stem = if origin == Origin::Shared { self.shared_stem(&stem)? } else { stem };
        Ok(Some(TextureBinding {
            hash: crc(&stem),
            source_width: size.0,
            source_height: size.1,
            width: size.0,
            height: size.1,
            orientation: 0,
            cell_grid: None,
            origin,
            stem,
        }))
    }

    /// Resolve the model file name of an ALE model element to `(hash, origin, stem)`; `None`
    /// when the game never registers it.
    pub fn model(&self, name: &str) -> Result<Option<(u32, Origin, String)>, String> {
        let stem = stem(name, "nud")?;
        let origin = if self.own_models.contains_key(&stem) {
            if self.role == Role::Shared { Origin::Shared } else { Origin::Own }
        } else if self.common_models.contains_key(&stem) {
            Origin::Shared
        } else {
            return self.missing("model", name);
        };
        let stem = if origin == Origin::Shared { self.shared_stem(&stem)? } else { stem };
        Ok(Some((crc(&stem), origin, stem)))
    }

    /// The face cull of a model `model` resolved; the pack's own model wins like in `model`.
    pub fn model_cull(&self, name: &str) -> Result<ModelCull, String> {
        let stem = stem(name, "nud")?;
        self.own_models
            .get(&stem)
            .or_else(|| self.common_models.get(&stem))
            .ok_or_else(|| format!("model {name} is in neither the pack nor the common pack"))?
            .clone()
    }
}

/// The texture the game registers under a NUT's file name: the first one.
fn single_texture(name: &str, bytes: &[u8]) -> Result<Ntp3Texture, String> {
    let nut = Ntp3::parse(bytes).map_err(|error| format!("{name}: {error}"))?;
    nut.textures.into_iter().next().ok_or_else(|| format!("{name}: the NUT holds no texture"))
}

fn texture_size(name: &str, bytes: &[u8]) -> Result<(u32, u32), String> {
    let texture = single_texture(name, bytes)?;
    Ok((u32::from(texture.width), u32::from(texture.height)))
}

/// Convert one NUT to `<dir>/<stem>.nutexb`.
///
/// Effect textures are tagged UNORM: every texture of the shipped OB effect packs is
/// (1,766 in `006effect`, 199 in the boot common pack: BC3 / RGBA8 UNORM, none sRGB), while the
/// stage textures the converter is shared with are sRGB. An sRGB tag made the GPU linearize the
/// colour on sampling, darkening and saturating every converted effect against VSTG's own. The
/// block data is the same in both encodings, so only the format word changes.
pub fn write_texture(dir: &Path, stem: &str, bytes: &[u8]) -> Result<(), String> {
    let texture = single_texture(stem, bytes)?;
    let mut nutexb = ntp3_to_nutexb(&texture, stem, false)?;
    nutexb.footer.image_format = effect_format(nutexb.footer.image_format)?;
    let path = dir.join(format!("{stem}.nutexb"));
    nutexb.write_to_file(&path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The UNORM format of a converted effect texture (same blocks as the stage converter's sRGB one).
fn effect_format(format: NutexbFormat) -> Result<NutexbFormat, String> {
    match format {
        NutexbFormat::BC1Srgb | NutexbFormat::BC1Unorm => Ok(NutexbFormat::BC1Unorm),
        NutexbFormat::BC3Srgb | NutexbFormat::BC3Unorm => Ok(NutexbFormat::BC3Unorm),
        NutexbFormat::R8G8B8A8Srgb | NutexbFormat::R8G8B8A8Unorm => Ok(NutexbFormat::R8G8B8A8Unorm),
        other => Err(format!("effect texture format {other:?} has no UNORM mapping")),
    }
}

/// Facts about a converted model, kept in the manifest.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelReport {
    /// Source polygons, all merged into the model's one mesh object.
    pub meshes: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub byte_colors: bool,
    pub max_color: f32,
}

/// Convert one NUD into an OB effect model folder `<dir>/<stem>/`: `<stem>.numdlb`, empty
/// `<stem>.jnttbl`, `<stem>__maya__.numshb` and an empty `<stem>__maya__.nusktb` — the files of a
/// shipped effect model (no material file), flat as `effect_folder::import_effect_model_folder`
/// reads them; the pack identifies them by item type, the `nusubf/` paths in the numdlb follow
/// the shipped files. All polygons go into one mesh object: an ALE model element draws every
/// polygon of its NUD, while OB draws only the first mesh object of an effect model (user
/// in-game test, `research-log.md`, "Extreme Gundam Mk-II sword").
pub fn write_model(dir: &Path, stem: &str, bytes: &[u8]) -> Result<ModelReport, String> {
    let nud = Nud::parse(bytes).map_err(|error| format!("{stem}: {error}"))?;
    let buffers = nud.mesh_buffers(bytes).map_err(|error| format!("{stem}: {error}"))?;
    let polygons: Vec<_> = nud.polysets.iter().flat_map(|set| set.polygons.iter().map(move |polygon| (set, polygon))).collect();
    if polygons.len() != buffers.len() {
        return Err(format!("{stem}: {} polygons decoded into {} buffers", polygons.len(), buffers.len()));
    }
    let mut merged: Option<BuiltMesh> = None;
    let mut report = ModelReport { meshes: 0, vertices: 0, triangles: 0, byte_colors: false, max_color: 0.0 };
    for (index, ((set, polygon), buffer)) in polygons.into_iter().zip(buffers).enumerate() {
        if buffer.indices.is_empty() {
            continue;
        }
        let count = buffer.positions.len() / 3;
        let positions: Vec<[f32; 3]> = buffer.positions.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
        let normals = if buffer.normals.len() == count * 3 {
            buffer.normals.chunks_exact(3).map(|n| [n[0], n[1], n[2]]).collect()
        } else {
            face_normals(&positions, &buffer.indices)
        };
        let uvs = if buffer.uvs.len() == count * 2 {
            buffer.uvs.chunks_exact(2).map(|uv| [uv[0], uv[1]]).collect()
        } else {
            return Err(format!("{stem}: polygon {index} has no texture coordinates"));
        };
        let byte_colors = polygon.color_type == NUD_BYTE_COLOR_TYPE;
        let colors: Vec<[f32; 4]> = if buffer.colors.len() == count * 4 {
            let rescale = if byte_colors { NUD_BYTE_COLOR_RESCALE } else { 1.0 };
            buffer.colors.chunks_exact(4).map(|c| [c[0] * rescale, c[1] * rescale, c[2] * rescale, c[3] * rescale]).collect()
        } else {
            vec![[1.0; 4]; count]
        };
        report.byte_colors |= byte_colors;
        report.max_color = colors.iter().flatten().fold(report.max_color, |max, value| max.max(*value));
        report.meshes += 1;
        report.vertices += count;
        report.triangles += buffer.indices.len() / 3;
        let part = BuiltMesh { name: format!("{}_{index}", sanitize(&set.name)), positions, normals, uvs, colors, indices: buffer.indices.clone(), material: None };
        match merged.as_mut() {
            Some(mesh) => append_mesh(mesh, part),
            None => merged = Some(part),
        }
    }
    let mesh = merged.ok_or_else(|| format!("{stem}: no polygon with triangles"))?;
    let (tangents, binormals) = tangent_frames(&mesh);
    let v3 = |values: &[[f32; 3]]| VectorData::Vector3(values.iter().copied().map(Vec3::from).collect());
    let objects = vec![MeshObjectData {
        name: mesh.name.clone(),
        subindex: 0,
        positions: vec![attribute("", v3(&mesh.positions))],
        normals: vec![attribute("", v3(&mesh.normals))],
        binormals: vec![attribute("", v3(&binormals))],
        tangents: vec![attribute("", v3(&tangents))],
        texture_coordinates: vec![
            attribute("", VectorData::Vector2(mesh.uvs.iter().copied().map(Vec2::from).collect())),
            attribute("HalfFloat2_0", VectorData::Vector4(mesh.colors.iter().copied().map(Vec4::from).collect())),
        ],
        vertex_indices: mesh.indices.clone(),
        ..Default::default()
    }];
    let entries = vec![ModlEntryData { mesh_object_name: mesh.name.clone(), mesh_object_subindex: 0, material_label: EFFECT_MATERIAL_LABEL.to_string() }];
    let folder = dir.join(stem);
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let write_error = |path: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let mesh_path = folder.join(format!("{stem}__maya__.numshb"));
    MeshData { major_version: 1, minor_version: 8, objects, is_vs2: true }
        .write_to_file(&mesh_path)
        .map_err(|error| write_error(&mesh_path, &error))?;
    let skel_path = folder.join(format!("{stem}__maya__.nusktb"));
    SkelData { major_version: 1, minor_version: 0, bones: Vec::new() }
        .write_to_file(&skel_path)
        .map_err(|error| write_error(&skel_path, &error))?;
    let modl_path = folder.join(format!("{stem}.numdlb"));
    ModlData {
        major_version: 1,
        minor_version: 7,
        model_name: stem.to_string(),
        skeleton_file_name: format!("nusubf/{stem}__maya__.nusktb"),
        material_file_names: vec![format!("nusubf/{stem}__maya__.numatb")],
        animation_file_name: Some(format!("nusubf/{stem}__maya__.nuanmb")),
        mesh_file_name: format!("nusubf/{stem}__maya__.numshb"),
        entries,
    }
    .write_to_file(&modl_path)
    .map_err(|error| write_error(&modl_path, &error))?;
    let jnttbl_path = folder.join(format!("{stem}.jnttbl"));
    std::fs::write(&jnttbl_path, []).map_err(|error| write_error(&jnttbl_path, &error))?;
    Ok(report)
}

/// Append `part`'s vertices and triangles to `mesh`, keeping the polygon order.
fn append_mesh(mesh: &mut BuiltMesh, part: BuiltMesh) {
    let base = mesh.positions.len() as u32;
    mesh.positions.extend(part.positions);
    mesh.normals.extend(part.normals);
    mesh.uvs.extend(part.uvs);
    mesh.colors.extend(part.colors);
    mesh.indices.extend(part.indices.iter().map(|index| index + base));
}

fn attribute(name: &str, data: VectorData) -> AttributeData {
    AttributeData { name: name.to_string(), data }
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if cleaned.is_empty() { "mesh".to_string() } else { cleaned }
}
