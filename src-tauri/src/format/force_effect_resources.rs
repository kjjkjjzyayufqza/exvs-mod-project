//! Force effect resource conversion using the existing OB texture/SSBH writers.
//! Source namespaces and mapping choices are caller supplied; no unit is hardcoded.
//! GXT block layout follows VitaSDK types and the independently expressed Y-low
//! Morton coordinate mapping. Material, color-space and color-order policies are
//! explicit contracts rather than inferred Force/OB shader equivalence.

use super::force_container::ForceArchive;
use super::force_effect::{parse_br3m, parse_eidx, parse_gxt, validate_eidx_children};
use crate::mbon::stage_port::model::{tangent_frames, BuiltMesh};
use glam::{Vec2, Vec3, Vec4};
use nutexb::{NutexbFile, NutexbFormat, Surface};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ssbh_data::mesh_data::{AttributeData, MeshData, MeshObjectData, VectorData};
use ssbh_data::modl_data::{ModlData, ModlEntryData};
use ssbh_data::skel_data::SkelData;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Cursor;
use std::path::Path;

const MAX_RESOURCES: usize = 4096;
const MAX_RESOURCE_BYTES: usize = 128 * 1024 * 1024;
const MAX_REQUESTS: usize = 16_384;
const MAX_SIDECAR_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceTextureColorSpace {
    Linear,
    Srgb,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceLinearTexture {
    pub width: u32,
    pub height: u32,
    pub source_format: u32,
    pub block_bytes: usize,
    /// Row-major compressed blocks, with each authored mip retained separately.
    pub mips: Vec<Vec<u8>>,
}

/// Reorder intact BC1/2/3 blocks from a POT swizzled GXT texture.
/// No channel conversion, recompression, mip generation or image flip occurs.
pub fn linearize_gxt_texture(
    bytes: &[u8],
    image_index: usize,
) -> Result<ForceLinearTexture, String> {
    let parsed = parse_gxt(bytes)?;
    if parsed.palette_count_p4 != 0 || parsed.palette_count_p8 != 0 {
        return Err("Force GXT conversion does not support palette data".into());
    }
    let texture = parsed
        .textures
        .get(image_index)
        .ok_or("Force GXT image index is absent")?;
    if texture.texture_type != 0 || texture.mips.len() != usize::from(texture.mip_count) {
        return Err("Force GXT conversion supports POT swizzled BC1/2/3 only".into());
    }
    if texture
        .unclassified_payload
        .as_ref()
        .is_some_and(|p| p.length != 0)
    {
        return Err("Force GXT conversion refuses unclassified trailing payload".into());
    }
    let block_bytes = texture
        .bcn_block_bytes
        .ok_or("Unsupported Force GXT compression format")?;
    let mut mips = Vec::with_capacity(texture.mips.len());
    for mip in &texture.mips {
        let bx = mip.width.div_ceil(4) as usize;
        let by = mip.height.div_ceil(4) as usize;
        if !bx.is_power_of_two() || !by.is_power_of_two() {
            return Err("Force GXT Morton block grid is not a power of two".into());
        }
        let count = bx.checked_mul(by).ok_or("Force GXT block-count overflow")?;
        let size = count
            .checked_mul(block_bytes)
            .ok_or("Force GXT mip-size overflow")?;
        if size != mip.payload.length || size > MAX_RESOURCE_BYTES {
            return Err("Force GXT mip extent does not match block geometry".into());
        }
        let end = mip
            .payload
            .offset
            .checked_add(size)
            .ok_or("Force GXT payload overflow")?;
        let source = bytes
            .get(mip.payload.offset..end)
            .ok_or("Force GXT mip is truncated")?;
        let mut linear = vec![0; size];
        let x_bits = bx.trailing_zeros();
        let y_bits = by.trailing_zeros();
        for y in 0..by {
            for x in 0..bx {
                // Interleave existing Y/X bits; the larger axis keeps its extra bits.
                let mut source_index = 0usize;
                let mut output_bit = 0;
                for bit in 0..x_bits.max(y_bits) {
                    if bit < y_bits {
                        source_index |= ((y >> bit) & 1) << output_bit;
                        output_bit += 1;
                    }
                    if bit < x_bits {
                        source_index |= ((x >> bit) & 1) << output_bit;
                        output_bit += 1;
                    }
                }
                if source_index >= count {
                    return Err("Force GXT Morton index exceeds source grid".into());
                }
                let src = source_index * block_bytes;
                let dst = (y * bx + x) * block_bytes;
                linear[dst..dst + block_bytes].copy_from_slice(&source[src..src + block_bytes]);
            }
        }
        mips.push(linear);
    }
    Ok(ForceLinearTexture {
        width: u32::from(texture.width),
        height: u32::from(texture.height),
        source_format: texture.format,
        block_bytes,
        mips,
    })
}

/// A legacy DXT1/3/5 DDS. Its color space is deliberately untagged.
pub fn gxt_to_dds(bytes: &[u8], image_index: usize) -> Result<Vec<u8>, String> {
    let texture = linearize_gxt_texture(bytes, image_index)?;
    let fourcc = match texture.source_format {
        0x8500_0000 => *b"DXT1",
        0x8600_0000 => *b"DXT3",
        0x8700_0000 => *b"DXT5",
        _ => return Err("Unsupported Force DDS format".into()),
    };
    let mut header = [0u32; 31];
    header[0] = 124;
    header[1] = 0x81007 | if texture.mips.len() > 1 { 0x20000 } else { 0 };
    header[2] = texture.height;
    header[3] = texture.width;
    header[4] = texture.mips.first().ok_or("Force DDS has no mip")?.len() as u32;
    header[6] = texture.mips.len() as u32;
    header[18] = 32;
    header[19] = 4;
    header[20] = u32::from_le_bytes(fourcc);
    header[26] = 0x1000 | if texture.mips.len() > 1 { 0x400008 } else { 0 };
    let mut output = b"DDS ".to_vec();
    for word in header {
        output.extend_from_slice(&word.to_le_bytes());
    }
    for mip in texture.mips {
        output.extend_from_slice(&mip);
    }
    Ok(output)
}

pub fn gxt_to_nutexb(
    bytes: &[u8],
    image_index: usize,
    name: &str,
    color_space: ForceTextureColorSpace,
) -> Result<NutexbFile, String> {
    safe_stem(name)?;
    let texture = linearize_gxt_texture(bytes, image_index)?;
    let image_format = match (texture.source_format, color_space) {
        (0x8500_0000, ForceTextureColorSpace::Linear) => NutexbFormat::BC1Unorm,
        (0x8500_0000, ForceTextureColorSpace::Srgb) => NutexbFormat::BC1Srgb,
        (0x8600_0000, ForceTextureColorSpace::Linear) => NutexbFormat::BC2Unorm,
        (0x8600_0000, ForceTextureColorSpace::Srgb) => NutexbFormat::BC2Srgb,
        (0x8700_0000, ForceTextureColorSpace::Linear) => NutexbFormat::BC3Unorm,
        (0x8700_0000, ForceTextureColorSpace::Srgb) => NutexbFormat::BC3Srgb,
        _ => return Err("Unsupported Force Nutexb format".into()),
    };
    NutexbFile::from_surface(
        Surface {
            width: texture.width,
            height: texture.height,
            depth: 1,
            layer_count: 1,
            mipmap_count: texture.mips.len() as u32,
            image_format,
            image_data: texture.mips.concat(),
        },
        name.to_string(),
    )
    .map_err(|e| e.to_string())
}

pub fn gxt_to_nutexb_bytes(
    bytes: &[u8],
    image_index: usize,
    name: &str,
    color_space: ForceTextureColorSpace,
) -> Result<Vec<u8>, String> {
    let texture = gxt_to_nutexb(bytes, image_index, name, color_space)?;
    let mut out = Cursor::new(Vec::new());
    texture.write(&mut out).map_err(|e| e.to_string())?;
    let reopened = NutexbFile::read(&mut Cursor::new(out.get_ref())).map_err(|e| e.to_string())?;
    if reopened.data != texture.data
        || reopened.footer.width != texture.footer.width
        || reopened.footer.height != texture.footer.height
        || reopened.footer.mipmap_count != texture.footer.mipmap_count
        || reopened.footer.image_format != texture.footer.image_format
    {
        return Err("Force Nutexb write/read changed payload or format".into());
    }
    Ok(out.into_inner())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceColorByteOrder {
    Rgba,
    Bgra,
    Argb,
    Abgr,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceUvPolicy {
    Preserve,
    FlipV,
}

/// Required policy choices. Source native color packing/UV handedness are not guessed.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBr3mMapping {
    pub color_order: ForceColorByteOrder,
    pub uv_policy: ForceUvPolicy,
    /// Shipped OB effect layout uses effect_lambert; the effect supplies material state.
    pub material_label: String,
}

fn safe_stem(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 63
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("Force target name must be 1..63 ASCII letters, digits, '_' or '-'".into());
    }
    Ok(())
}

fn attribute(data: VectorData, name: &str) -> AttributeData {
    AttributeData {
        name: name.to_string(),
        data,
    }
}

fn attribute_data_equal(left: &[AttributeData], right: &[AttributeData]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a.data == b.data)
}

/// Build the existing shipped OB effect-model layout in memory. Every source
/// vertex/triangle is retained in one mesh object; no standalone shader is invented.
pub fn br3m_to_ssbh_bytes(
    bytes: &[u8],
    target_stem: &str,
    mapping: &ForceBr3mMapping,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    safe_stem(target_stem)?;
    safe_stem(&mapping.material_label)?;
    let source = parse_br3m(bytes)?;
    if source.indices.is_empty() {
        return Err("Force effect model has no triangles".into());
    }
    let colors = source
        .vertices
        .iter()
        .map(|v| {
            let [a, b, c, d] = v.color_raw.to_le_bytes();
            let rgba = match mapping.color_order {
                ForceColorByteOrder::Rgba => [a, b, c, d],
                ForceColorByteOrder::Bgra => [c, b, a, d],
                ForceColorByteOrder::Argb => [b, c, d, a],
                ForceColorByteOrder::Abgr => [d, c, b, a],
            };
            rgba.map(|x| f32::from(x) / 255.0)
        })
        .collect::<Vec<_>>();
    let uvs = source
        .vertices
        .iter()
        .map(|v| match mapping.uv_policy {
            ForceUvPolicy::Preserve => v.uv,
            ForceUvPolicy::FlipV => [v.uv[0], 1.0 - v.uv[1]],
        })
        .collect::<Vec<_>>();
    let mesh = BuiltMesh {
        name: target_stem.to_string(),
        positions: source.vertices.iter().map(|v| v.position).collect(),
        normals: source.vertices.iter().map(|v| v.normal).collect(),
        uvs,
        colors,
        indices: source.indices.iter().map(|&i| u32::from(i)).collect(),
        material: None,
    };
    let (tangents, binormals) = tangent_frames(&mesh);
    if !tangents
        .iter()
        .chain(&binormals)
        .flatten()
        .all(|v| v.is_finite())
    {
        return Err("Force effect tangent construction produced non-finite values".into());
    }
    let vectors = |values: &[[f32; 3]]| {
        VectorData::Vector3(values.iter().copied().map(Vec3::from_array).collect())
    };
    let mesh_data = MeshData {
        major_version: 1,
        minor_version: 8,
        is_vs2: true,
        objects: vec![MeshObjectData {
            name: target_stem.to_string(),
            subindex: 0,
            positions: vec![attribute(vectors(&mesh.positions), "")],
            normals: vec![attribute(vectors(&mesh.normals), "")],
            tangents: vec![attribute(vectors(&tangents), "")],
            binormals: vec![attribute(vectors(&binormals), "")],
            texture_coordinates: vec![
                attribute(
                    VectorData::Vector2(mesh.uvs.iter().copied().map(Vec2::from_array).collect()),
                    "",
                ),
                attribute(
                    VectorData::Vector4(
                        mesh.colors.iter().copied().map(Vec4::from_array).collect(),
                    ),
                    "HalfFloat2_0",
                ),
            ],
            vertex_indices: mesh.indices.clone(),
            ..Default::default()
        }],
    };
    let skeleton = SkelData {
        major_version: 1,
        minor_version: 0,
        bones: Vec::new(),
    };
    let model = ModlData {
        major_version: 1,
        minor_version: 7,
        model_name: target_stem.to_string(),
        skeleton_file_name: format!("nusubf/{target_stem}__maya__.nusktb"),
        material_file_names: vec![format!("nusubf/{target_stem}__maya__.numatb")],
        animation_file_name: Some(format!("nusubf/{target_stem}__maya__.nuanmb")),
        mesh_file_name: format!("nusubf/{target_stem}__maya__.numshb"),
        entries: vec![ModlEntryData {
            mesh_object_name: target_stem.to_string(),
            mesh_object_subindex: 0,
            material_label: mapping.material_label.clone(),
        }],
    };
    let mut mesh_out = Cursor::new(Vec::new());
    mesh_data.write(&mut mesh_out).map_err(|e| e.to_string())?;
    let mut skel_out = Cursor::new(Vec::new());
    skeleton.write(&mut skel_out).map_err(|e| e.to_string())?;
    let mut modl_out = Cursor::new(Vec::new());
    model.write(&mut modl_out).map_err(|e| e.to_string())?;
    let reopened =
        MeshData::read(&mut Cursor::new(mesh_out.get_ref())).map_err(|e| e.to_string())?;
    if reopened.objects.len() != 1
        || reopened.objects[0].vertex_indices != mesh.indices
        || !attribute_data_equal(
            &reopened.objects[0].positions,
            &mesh_data.objects[0].positions,
        )
        || !attribute_data_equal(
            &reopened.objects[0].texture_coordinates,
            &mesh_data.objects[0].texture_coordinates,
        )
    {
        return Err("Force effect SSBH write/read changed geometry or vertex channels".into());
    }
    let skel_read =
        SkelData::read(&mut Cursor::new(skel_out.get_ref())).map_err(|e| e.to_string())?;
    let model_read =
        ModlData::read(&mut Cursor::new(modl_out.get_ref())).map_err(|e| e.to_string())?;
    if !skel_read.bones.is_empty()
        || model_read.entries.len() != 1
        || model_read.entries[0].material_label != mapping.material_label
    {
        return Err("Force effect SSBH write/read changed skeleton or material binding".into());
    }
    Ok(BTreeMap::from([
        (
            format!("{target_stem}__maya__.numshb"),
            mesh_out.into_inner(),
        ),
        (
            format!("{target_stem}__maya__.nusktb"),
            skel_out.into_inner(),
        ),
        (format!("{target_stem}.numdlb"), modl_out.into_inner()),
        (format!("{target_stem}.jnttbl"), Vec::new()),
    ]))
}

pub fn write_br3m_effect_model(
    bytes: &[u8],
    directory: &Path,
    target_stem: &str,
    mapping: &ForceBr3mMapping,
) -> Result<Vec<String>, String> {
    let files = br3m_to_ssbh_bytes(bytes, target_stem, mapping)?;
    let folder = directory.join(target_stem);
    if folder.exists() {
        return Err(format!(
            "Preserving existing Force effect model {}",
            folder.display()
        ));
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut names = Vec::new();
    for (name, bytes) in files {
        std::fs::write(folder.join(&name), bytes).map_err(|e| e.to_string())?;
        names.push(name);
    }
    let mesh = MeshData::from_file(folder.join(format!("{target_stem}__maya__.numshb")))
        .map_err(|e| e.to_string())?;
    if mesh.objects.len() != 1 {
        return Err("Reopened Force effect model has an invalid mesh count".into());
    }
    Ok(names)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceEffectResourceKind {
    Texture,
    Model,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectResource {
    pub namespace: String,
    pub stem: String,
    pub filename: String,
    pub kind: ForceEffectResourceKind,
    pub child_path: Vec<usize>,
    pub filename_fnv1a: u32,
    #[serde(skip)]
    payload: Vec<u8>,
}

impl ForceEffectResource {
    pub fn source_bytes(&self) -> &[u8] {
        &self.payload
    }
}

/// Build a typed source registry from a pack's EIDX. A supplied sidecar must
/// match every child; its texture/model namespace is authoritative for shared packs.
pub fn catalog_from_pack(
    archive: &ForceArchive,
    folder_path: &[usize],
    sidecar: Option<&str>,
) -> Result<Vec<ForceEffectResource>, String> {
    let folder = if folder_path.is_empty() {
        &archive.root
    } else {
        archive
            .member(folder_path)?
            .folder
            .as_ref()
            .ok_or("Force effect catalog path is not a folder")?
    };
    let names = if let Some(text) = sidecar {
        if text.len() > MAX_SIDECAR_BYTES {
            return Err("Force effect sidecar exceeds byte budget".into());
        }
        let mut names = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let name = line.split('\t').next().unwrap_or("");
            if names.len() >= folder.members.len() || name.len() > 512 {
                return Err("Force effect sidecar exceeds child/name budget".into());
            }
            names.push(name.replace('\\', "/"));
        }
        if names.len() != folder.members.len() {
            return Err("Force effect sidecar count differs from FHM children".into());
        }
        Some(names)
    } else {
        None
    };
    let payloads = folder
        .members
        .iter()
        .map(|member| {
            let Some(start) = member.payload_offset else {
                // Unindexed null children are legal; EIDX validation rejects
                // a resource that actually references one of these empty spans.
                return Ok(&[] as &[u8]);
            };
            let end = start
                .checked_add(member.payload_size)
                .ok_or("Force effect child overflow")?;
            archive
                .decoded_bytes()
                .get(start..end)
                .ok_or_else(|| "Force effect child exceeds archive".to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let index = parse_eidx(payloads.first().ok_or("Force effect folder is empty")?)?;
    validate_eidx_children(&index, &payloads)?;
    if index.textures.len() + index.models.len() > MAX_RESOURCES {
        return Err("Force effect resource-count budget exceeded".into());
    }
    let mut result = Vec::new();
    let mut size = 0usize;
    let mut keys = BTreeSet::new();
    for (resource, kind, category, suffix) in index
        .textures
        .iter()
        .map(|r| (r, ForceEffectResourceKind::Texture, "texture", ".gxt"))
        .chain(
            index
                .models
                .iter()
                .map(|r| (r, ForceEffectResourceKind::Model, "model", ".m3r")),
        )
    {
        let stem = resource
            .name
            .strip_suffix(suffix)
            .ok_or("Force effect EIDX resource extension disagrees with kind")?;
        safe_stem(stem)?;
        let namespace = if let Some(names) = &names {
            let source = names
                .get(resource.child_index as usize)
                .ok_or("Force effect sidecar child is absent")?;
            let parts = source.split('/').collect::<Vec<_>>();
            if parts.len() != 3 || parts[0] != category || parts[2] != resource.name {
                return Err("Force effect sidecar/EIDX namespace join is inconsistent".into());
            }
            parts[1].to_string()
        } else {
            index.owner.clone()
        };
        safe_stem(&namespace)?;
        if !keys.insert((namespace.clone(), stem.to_string(), kind)) {
            return Err("Duplicate Force resource namespace/stem/kind".into());
        }
        let payload = payloads[resource.child_index as usize];
        size = size
            .checked_add(payload.len())
            .ok_or("Force effect resource-byte budget overflow")?;
        if size > MAX_RESOURCE_BYTES {
            return Err("Force effect resource-byte budget exceeded".into());
        }
        let mut path = folder_path.to_vec();
        path.push(resource.child_index as usize);
        let hash = resource.name.bytes().fold(0x811c9dc5u32, |hash, b| {
            (hash ^ u32::from(b)).wrapping_mul(0x01000193)
        });
        result.push(ForceEffectResource {
            namespace,
            stem: stem.to_string(),
            filename: resource.name.clone(),
            kind,
            child_path: path,
            filename_fnv1a: hash,
            payload: payload.to_vec(),
        });
    }
    Ok(result)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectResourceReference {
    pub source_path: String,
    pub required_kind: Option<ForceEffectResourceKind>,
    pub candidates: Vec<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectResourceClosure {
    pub references: Vec<ForceEffectResourceReference>,
    pub selected_resources: Vec<usize>,
    pub complete: bool,
    pub typed_bindings_complete: bool,
}

/// Resolve observed owner/stem paths, then every selected BR3M's texture name.
/// Untyped model/image ambiguities stay explicit; no source kind is guessed.
pub fn resolve_resource_closure(
    paths: &[String],
    resources: &[ForceEffectResource],
) -> Result<ForceEffectResourceClosure, String> {
    if paths.len() > MAX_REQUESTS
        || resources.len() > MAX_RESOURCES
        || paths.iter().any(|path| path.len() > 256)
    {
        return Err("Force resource closure budget exceeded".into());
    }
    let requests = paths
        .iter()
        .cloned()
        .map(|path| (path, None))
        .collect::<Vec<_>>();
    resolve_resource_requests(&requests, resources)
}

/// Resolve paths whose owning source fields already establish their resource
/// kinds. A model and a texture may legitimately share one namespace/stem.
pub fn resolve_typed_resource_closure(
    paths: &[(String, ForceEffectResourceKind)],
    resources: &[ForceEffectResource],
) -> Result<ForceEffectResourceClosure, String> {
    if paths.len() > MAX_REQUESTS
        || resources.len() > MAX_RESOURCES
        || paths.iter().any(|(path, _)| path.len() > 256)
    {
        return Err("Force resource closure budget exceeded".into());
    }
    let requests = paths
        .iter()
        .map(|(path, kind)| (path.clone(), Some(*kind)))
        .collect::<Vec<_>>();
    resolve_resource_requests(&requests, resources)
}

fn resolve_resource_requests(
    paths: &[(String, Option<ForceEffectResourceKind>)],
    resources: &[ForceEffectResource],
) -> Result<ForceEffectResourceClosure, String> {
    if paths.len() > MAX_REQUESTS
        || resources.len() > MAX_RESOURCES
        || paths.iter().any(|(path, _)| path.len() > 256)
    {
        return Err("Force resource closure budget exceeded".into());
    }
    let mut queue = paths.iter().cloned().collect::<VecDeque<_>>();
    let mut seen = BTreeSet::new();
    let mut selected = BTreeSet::new();
    let mut references = Vec::new();
    while let Some((path, kind)) = queue.pop_front() {
        if !seen.insert((path.clone(), kind)) {
            continue;
        }
        if seen.len() > MAX_REQUESTS || path.len() > 256 {
            return Err("Force resource closure request budget exceeded".into());
        }
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.is_empty()
            || parts.len() > 2
            || parts
                .iter()
                .any(|part| part.is_empty() || *part == "." || *part == "..")
        {
            return Err("Invalid Force resource path".into());
        }
        let stem = parts[parts.len() - 1];
        let candidates = resources
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.stem == stem
                    && (parts.len() == 1 || r.namespace == parts[0])
                    && kind.map_or(true, |k| r.kind == k)
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for &i in &candidates {
            if selected.insert(i) && resources[i].kind == ForceEffectResourceKind::Model {
                let model = parse_br3m(resources[i].source_bytes())?;
                queue.push_back((model.texture_name, Some(ForceEffectResourceKind::Texture)));
            }
        }
        references.push(ForceEffectResourceReference {
            source_path: path,
            required_kind: kind,
            candidates,
        });
    }
    Ok(ForceEffectResourceClosure {
        complete: references.iter().all(|r| !r.candidates.is_empty()),
        typed_bindings_complete: references.iter().all(|r| r.candidates.len() == 1),
        references,
        selected_resources: selected.into_iter().collect(),
    })
}

/// A namespace-qualified digest plus readable source stem. Callers should still
/// reject duplicate target stems when combining catalogs; no finite hash is collision-free.
pub fn resource_target_stem(
    resource: &ForceEffectResource,
    prefix: &str,
) -> Result<String, String> {
    qualified_resource_target_stem(&resource.namespace, &resource.filename, &resource.stem, prefix)
}

/// Metadata-only form of `resource_target_stem`, preserving its exact digest
/// preimage, case, readable suffix, and 63-byte name budget.
pub fn qualified_resource_target_stem(
    namespace: &str,
    filename: &str,
    source_stem: &str,
    prefix: &str,
) -> Result<String, String> {
    safe_stem(prefix)?;
    safe_stem(namespace)?;
    safe_stem(source_stem)?;
    let readable_bytes = 63usize
        .checked_sub(prefix.len() + 18)
        .filter(|&count| count > 0)
        .ok_or("Force target prefix leaves no room for resource identity")?;
    let identity = format!("{namespace}/{filename}");
    let hash = Sha256::digest(identity.as_bytes());
    let tag = hash[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let readable = &source_stem[..source_stem.len().min(readable_bytes)];
    let stem = format!("{prefix}_{tag}_{readable}");
    safe_stem(&stem)?;
    Ok(stem)
}

/// Source definition metadata, distinct from model/texture resource metadata.
/// `lookup_key` is the original source EIDX key, not a target registration ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectDefinitionSource {
    pub lookup_key: u32,
    pub namespace: String,
    pub filename: String,
    pub stem: String,
}

/// A proposed owned definition identity. Creating this mapping does not rename
/// files or rewrite any MSC, depiction, or EFXBN reference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectDefinitionIdentity {
    pub source: ForceEffectDefinitionSource,
    pub target_stem: String,
    pub target_key: u32,
}

/// Plan independently owned EFXBN names and registration keys without side effects.
///
/// Names reuse the existing qualified resource policy, then become lowercase;
/// keys are CRC32 of those lowercase stems, matching effect-folder validation.
/// `occupied_effect_keys` must contain effect-definition keys only. Model and
/// texture hashes belong to separate registries and are not implicitly remapped.
/// Duplicate source lookup keys are rejected even across namespaces because an
/// unqualified source-key-to-target-key rewrite would otherwise be ambiguous.
/// Collisions fail instead of salting names or returning a partial mapping.
pub fn namespace_force_effect_definitions(
    sources: &[ForceEffectDefinitionSource],
    prefix: &str,
    occupied_effect_keys: &BTreeSet<u32>,
) -> Result<Vec<ForceEffectDefinitionIdentity>, String> {
    if sources.len() > MAX_RESOURCES || occupied_effect_keys.len() > MAX_REQUESTS {
        return Err("Force effect definition namespace budget exceeded".into());
    }
    safe_stem(prefix)?;
    let mut source_keys = BTreeSet::new();
    let mut source_identities = BTreeSet::new();
    for source in sources {
        safe_stem(&source.namespace)?;
        safe_stem(&source.stem)?;
        if source.lookup_key == 0 || !source_keys.insert(source.lookup_key) {
            return Err("Zero or duplicate Force effect definition lookup key".into());
        }
        if source.filename.is_empty()
            || source.filename.len() > 128
            || !source.filename.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
            })
            || source.filename.ends_with('.')
            || Path::new(&source.filename).file_stem().and_then(|stem| stem.to_str())
                != Some(source.stem.as_str())
        {
            return Err("Force effect definition filename/stem is inconsistent or unsafe".into());
        }
        let identity = (
            source.namespace.to_ascii_lowercase(),
            source.filename.to_ascii_lowercase(),
        );
        if !source_identities.insert(identity) {
            return Err("Duplicate Force effect definition namespace/filename".into());
        }
    }

    let prefix = prefix.to_ascii_lowercase();
    let mut target_stems = BTreeSet::new();
    let mut target_keys = BTreeSet::new();
    let mut result = Vec::with_capacity(sources.len());
    for source in sources {
        let target_stem = qualified_resource_target_stem(
            &source.namespace,
            &source.filename,
            &source.stem,
            &prefix,
        )?
        .to_ascii_lowercase();
        let target_key = crc32fast::hash(target_stem.as_bytes());
        if target_key == 0
            || source_keys.contains(&target_key)
            || occupied_effect_keys.contains(&target_key)
            || !target_stems.insert(target_stem.clone())
            || !target_keys.insert(target_key)
        {
            return Err("Force effect definition target identity collides with a reserved or planned key".into());
        }
        result.push(ForceEffectDefinitionIdentity {
            source: source.clone(),
            target_stem,
            target_key,
        });
    }
    Ok(result)
}
