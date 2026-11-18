//! Bounded Force PSV NDVI/VBN readers for in-repository asset research.
//!
//! NDVI group flag 8 and its bone index are preserved without assuming a native
//! position space or emitting OB skin weights. Matrix helpers state their own
//! convention; Force's draw-palette and helper-bone semantics remain separate proof.

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;
const MAX_GROUPS: usize = 4096;
const MAX_MESHES: usize = 32768;
const MAX_VERTICES: usize = 2_000_000;
const MAX_INDICES: usize = 8_000_000;
const MAX_BONES: usize = 4096;
const VBN_NO_PARENT: u32 = 0x0FFF_FFFF;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNdvi {
    pub version_bytes: [u8; 2],
    pub unknown_0c: [u8; 4],
    pub sphere_raw: [f32; 4],
    pub index_range: [usize; 2],
    pub vertex_range: [usize; 2],
    pub auxiliary_range: [usize; 2],
    pub string_offset: usize,
    pub groups: Vec<ForceNdviGroup>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNdviGroup {
    pub name: String,
    pub flags: u16,
    pub bone_index: i16,
    pub source_offset: usize,
    pub raw_record: Vec<u8>,
    pub meshes: Vec<ForceNdviMesh>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNdviMesh {
    pub source_offset: usize,
    pub index_relative_offset: u32,
    pub vertex_relative_offset: u32,
    pub auxiliary_relative_offset: u32,
    pub main_format: u8,
    pub uv_format: u8,
    pub mesh_flags: u16,
    pub raw_record: Vec<u8>,
    pub material_offsets: [u32; 4],
    pub materials: Vec<ForceNdviMaterial>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 4]>,
    pub binormals: Vec<[f32; 4]>,
    pub tangents: Vec<[f32; 4]>,
    /// GXM U8-normalized values; no MBON color compensation is applied.
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub source_indices: Vec<u16>,
    /// Alternating triangle-strip winding; repeated-index degenerates omitted.
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNdviMaterial {
    pub source_offset: usize,
    pub raw_header: Vec<u8>,
    pub textures: Vec<ForceNdviTextureRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNdviTextureRef {
    pub texture_id: u32,
    pub raw_descriptor: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceVbn {
    pub version: u16,
    pub unknown_06: u16,
    pub rig_flags: u32,
    pub animation_bone_count: u32,
    pub attachment_bone_count: u32,
    pub header_padding: Vec<u8>,
    pub matrix_padding: Vec<u8>,
    pub bones: Vec<ForceVbnBone>,
    /// Parent-before-child indices; source bone indices remain unchanged.
    pub parent_first_order: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceVbnBone {
    pub name: String,
    pub bone_type: u32,
    pub parent_raw: u32,
    pub parent_index: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    /// Two stored 16-float blocks; native bind/inverse-bind direction unassigned.
    pub matrix_block_a: [[f32; 4]; 4],
    pub matrix_block_b: [[f32; 4]; 4],
}

fn span(data: &[u8], at: usize, size: usize, end: usize) -> Result<&[u8], String> {
    let stop = at.checked_add(size).ok_or("Force byte range overflow")?;
    if end > data.len() || stop > end {
        return Err(format!(
            "Force byte range {at:#X}+{size:#X} exceeds {end:#X}"
        ));
    }
    data.get(at..stop)
        .ok_or_else(|| "Force byte range is invalid".to_string())
}

fn array<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N], String> {
    span(data, at, N, data.len())?
        .try_into()
        .map_err(|_| "Force fixed-size read failed".to_string())
}

fn u16_le(data: &[u8], at: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(array(data, at)?))
}

fn u32_le(data: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(array(data, at)?))
}

fn u16_be(data: &[u8], at: usize) -> Result<u16, String> {
    Ok(u16::from_be_bytes(array(data, at)?))
}

fn u32_be(data: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_be_bytes(array(data, at)?))
}

fn finite(value: f32) -> Result<f32, String> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err("Non-finite Force model value".to_string())
    }
}

fn f32s<const N: usize>(data: &[u8], at: usize, big: bool) -> Result<[f32; N], String> {
    let mut values = [0.0; N];
    for (i, value) in values.iter_mut().enumerate() {
        let bits = if big {
            u32_be(data, at + i * 4)?
        } else {
            u32_le(data, at + i * 4)?
        };
        *value = finite(f32::from_bits(bits))?;
    }
    Ok(values)
}

// Binary16 decoding stays local to this Vita reader: the PS4 crate is isolated.
fn half(bits: u16) -> Result<f32, String> {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let mantissa = f32::from(bits & 1023);
    finite(match exponent {
        0 => sign * mantissa * 2.0f32.powi(-24),
        31 => f32::NAN,
        _ => sign * (1.0 + mantissa / 1024.0) * 2.0f32.powi(i32::from(exponent) - 15),
    })
}

fn halves<const N: usize>(data: &[u8], at: usize) -> Result<[f32; N], String> {
    let mut values = [0.0; N];
    for (i, value) in values.iter_mut().enumerate() {
        *value = half(u16_le(data, at + i * 2)?)?;
    }
    Ok(values)
}

fn c_string(data: &[u8], at: usize, end: usize) -> Result<String, String> {
    let bytes = span(
        data,
        at,
        end.checked_sub(at)
            .ok_or("Force string offset is invalid")?
            .min(1025),
        end,
    )?;
    let size = bytes
        .iter()
        .position(|&b| b == 0)
        .ok_or("Unterminated Force string")?;
    if size > 1024 || !bytes[..size].is_ascii() {
        return Err("Unsupported Force string".to_string());
    }
    String::from_utf8(bytes[..size].to_vec()).map_err(|_| "Invalid Force string".to_string())
}

fn section_end(start: usize, size: u32, limit: usize) -> Result<usize, String> {
    start
        .checked_add(size as usize)
        .filter(|&end| end <= limit)
        .ok_or_else(|| "Force section exceeds input".to_string())
}

fn material(data: &[u8], at: usize, metadata_end: usize) -> Result<ForceNdviMaterial, String> {
    let raw_header = span(data, at, 32, metadata_end)?.to_vec();
    let count = usize::from(u16_le(data, at + 10)?);
    if count > 64 {
        return Err("Force material texture count exceeds supported limit".to_string());
    }
    span(data, at + 32, count * 24, metadata_end)?;
    let textures = (0..count)
        .map(|i| {
            let start = at + 32 + i * 24;
            Ok(ForceNdviTextureRef {
                texture_id: u32_le(data, start)?,
                raw_descriptor: data[start..start + 24].to_vec(),
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(ForceNdviMaterial {
        source_offset: at,
        raw_header,
        textures,
    })
}

/// Read the observed Force 0x0002 NDVI layout, group flag 8, vertex 7/UV 0x12.
/// Positions and bone references remain in source space; no binding is invented.
pub fn parse_force_ndvi(data: &[u8]) -> Result<ForceNdvi, String> {
    if data.len() > MAX_FILE_BYTES || span(data, 0, 48, data.len())?[..4] != *b"NDVI" {
        return Err("Missing or oversized Force NDVI header".to_string());
    }
    if u32_le(data, 4)? as usize != data.len() || array::<2>(data, 8)? != [2, 0] {
        return Err("Unsupported Force NDVI size/version".to_string());
    }
    let group_count = usize::from(u16_le(data, 10)?);
    if group_count > MAX_GROUPS {
        return Err("Force NDVI group limit exceeded".to_string());
    }
    let indices_at = section_end(48, u32_le(data, 16)?, data.len())?;
    let vertices_at = section_end(indices_at, u32_le(data, 20)?, data.len())?;
    let auxiliary_at = section_end(vertices_at, u32_le(data, 24)?, data.len())?;
    let strings_at = section_end(auxiliary_at, u32_le(data, 28)?, data.len())?;
    span(data, 48, group_count * 48, indices_at)?;
    let mut groups = Vec::with_capacity(group_count);
    let (mut total_meshes, mut total_vertices, mut total_indices) = (0, 0, 0);
    for gi in 0..group_count {
        let at = 48 + gi * 48;
        let flags = u16_le(data, at + 38)?;
        let bone_index = u16_le(data, at + 40)? as i16;
        if flags != 8 || bone_index < 0 {
            return Err(format!("Unsupported Force group flags/bone at {at:#X}"));
        }
        let count = usize::from(u16_le(data, at + 42)?);
        total_meshes += count;
        if total_meshes > MAX_MESHES {
            return Err("Force NDVI mesh limit exceeded".to_string());
        }
        let mesh_at = u32_le(data, at + 44)? as usize;
        span(data, mesh_at, count * 48, indices_at)?;
        let name_at = strings_at
            .checked_add(u32_le(data, at + 32)? as usize)
            .ok_or("Force group name overflow")?;
        let mut meshes = Vec::with_capacity(count);
        for mi in 0..count {
            let mo = mesh_at + mi * 48;
            let count = usize::from(u16_le(data, mo + 12)?);
            let index_count = usize::from(u16_le(data, mo + 32)?);
            let main_format = data[mo + 14];
            let uv_format = data[mo + 15];
            let mesh_flags = u16_le(data, mo + 34)?;
            if main_format != 7 || uv_format != 0x12 || mesh_flags != 0 || count == 0 {
                return Err(format!("Unsupported Force mesh layout at {mo:#X}"));
            }
            total_vertices += count;
            total_indices += index_count;
            if total_vertices > MAX_VERTICES || total_indices > MAX_INDICES {
                return Err("Force NDVI aggregate geometry limit exceeded".to_string());
            }
            let index_relative_offset = u32_le(data, mo)?;
            let vertex_relative_offset = u32_le(data, mo + 4)?;
            let auxiliary_relative_offset = u32_le(data, mo + 8)?;
            let io = section_end(indices_at, index_relative_offset, vertices_at)?;
            let vo = section_end(vertices_at, vertex_relative_offset, auxiliary_at)?;
            span(data, io, index_count * 2, vertices_at)?;
            span(data, vo, count * 44, auxiliary_at)?;
            let mut mesh = ForceNdviMesh {
                source_offset: mo,
                index_relative_offset,
                vertex_relative_offset,
                auxiliary_relative_offset,
                main_format,
                uv_format,
                mesh_flags,
                raw_record: data[mo..mo + 48].to_vec(),
                material_offsets: [0; 4],
                materials: Vec::new(),
                positions: Vec::with_capacity(count),
                normals: Vec::with_capacity(count),
                binormals: Vec::with_capacity(count),
                tangents: Vec::with_capacity(count),
                colors: Vec::with_capacity(count),
                uvs: Vec::with_capacity(count),
                source_indices: Vec::with_capacity(index_count),
                triangles: Vec::new(),
            };
            for slot in 0..4 {
                let offset = u32_le(data, mo + 16 + slot * 4)?;
                mesh.material_offsets[slot] = offset;
                if offset != 0 {
                    mesh.materials
                        .push(material(data, offset as usize, indices_at)?);
                }
            }
            for vi in 0..count {
                let v = vo + vi * 44;
                mesh.positions.push(f32s(data, v, false)?);
                mesh.normals.push(halves(data, v + 12)?);
                mesh.binormals.push(halves(data, v + 20)?);
                mesh.tangents.push(halves(data, v + 28)?);
                mesh.colors
                    .push(std::array::from_fn(|i| f32::from(data[v + 36 + i]) / 255.0));
                mesh.uvs.push(halves(data, v + 40)?);
            }
            for ii in 0..index_count {
                let index = u16_le(data, io + ii * 2)?;
                if usize::from(index) >= count {
                    return Err("Force strip index exceeds vertex count; restart semantics are not inferred".to_string());
                }
                mesh.source_indices.push(index);
            }
            for ii in 0..index_count.saturating_sub(2) {
                let (a, b) = if ii % 2 == 0 {
                    (ii, ii + 1)
                } else {
                    (ii + 1, ii)
                };
                let tri = [
                    mesh.source_indices[a],
                    mesh.source_indices[b],
                    mesh.source_indices[ii + 2],
                ];
                if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                    mesh.triangles.push(tri.map(u32::from));
                }
            }
            meshes.push(mesh);
        }
        groups.push(ForceNdviGroup {
            name: c_string(data, name_at, data.len())?,
            flags,
            bone_index,
            source_offset: at,
            raw_record: data[at..at + 48].to_vec(),
            meshes,
        });
    }
    Ok(ForceNdvi {
        version_bytes: [2, 0],
        unknown_0c: array(data, 12)?,
        sphere_raw: f32s(data, 32, false)?,
        index_range: [indices_at, vertices_at],
        vertex_range: [vertices_at, auxiliary_at],
        auxiliary_range: [auxiliary_at, strings_at],
        string_offset: strings_at,
        groups,
    })
}

fn hierarchy_order(parents: &[Option<usize>]) -> Result<Vec<usize>, String> {
    let mut children = vec![Vec::new(); parents.len()];
    let mut ready = VecDeque::new();
    for (index, parent) in parents.iter().enumerate() {
        match parent {
            Some(parent) if *parent < parents.len() && *parent != index => {
                children[*parent].push(index)
            }
            Some(_) => return Err("Force VBN parent is invalid".to_string()),
            None => ready.push_back(index),
        }
    }
    let mut order = Vec::with_capacity(parents.len());
    while let Some(index) = ready.pop_front() {
        order.push(index);
        ready.extend(children[index].iter().copied());
    }
    if order.len() != parents.len() {
        return Err("Force VBN parent cycle".to_string());
    }
    Ok(order)
}

/// Parse the observed big-endian Force VBN layout, retaining both matrix blocks.
pub fn parse_force_vbn(data: &[u8]) -> Result<ForceVbn, String> {
    if data.len() > MAX_FILE_BYTES || span(data, 0, 32, data.len())?[..4] != *b"VBN " {
        return Err("Missing or oversized Force VBN header".to_string());
    }
    let count = u32_be(data, 12)? as usize;
    if count > MAX_BONES || u16_be(data, 4)? != 2 {
        return Err("Unsupported Force VBN count/version".to_string());
    }
    let animated = u32_be(data, 16)?;
    let attached = u32_be(data, 20)?;
    if animated.checked_add(attached) != Some(count as u32) {
        return Err("Force VBN bone counts disagree".to_string());
    }
    let transforms_at = 32 + count * 24;
    let transforms_end = transforms_at + count * 36;
    let matrices_at = transforms_end.div_ceil(16) * 16;
    if matrices_at + count * 128 != data.len() {
        return Err("Force VBN sections do not partition the file".to_string());
    }
    let mut bones = Vec::with_capacity(count);
    for i in 0..count {
        let at = 32 + i * 24;
        let parent_raw = u32_be(data, at + 20)?;
        let parent_index = if parent_raw == VBN_NO_PARENT {
            None
        } else if (parent_raw as usize) < count {
            Some(parent_raw as usize)
        } else {
            return Err("Force VBN parent index exceeds bone count".to_string());
        };
        let mut matrix_block_a = [[0.0; 4]; 4];
        let mut matrix_block_b = [[0.0; 4]; 4];
        for column in 0..4 {
            matrix_block_a[column] = f32s(data, matrices_at + i * 64 + column * 16, true)?;
            matrix_block_b[column] =
                f32s(data, matrices_at + (count + i) * 64 + column * 16, true)?;
        }
        let trs_at = transforms_at + i * 36;
        bones.push(ForceVbnBone {
            name: c_string(data, at, at + 16)?,
            bone_type: u32_be(data, at + 16)?,
            parent_raw,
            parent_index,
            translation: f32s(data, trs_at, true)?,
            rotation: f32s(data, trs_at + 12, true)?,
            scale: f32s(data, trs_at + 24, true)?,
            matrix_block_a,
            matrix_block_b,
        });
    }
    let parent_first_order =
        hierarchy_order(&bones.iter().map(|b| b.parent_index).collect::<Vec<_>>())?;
    Ok(ForceVbn {
        version: 2,
        unknown_06: u16_be(data, 6)?,
        rig_flags: u32_be(data, 8)?,
        animation_bone_count: animated,
        attachment_bone_count: attached,
        header_padding: data[24..32].to_vec(),
        matrix_padding: data[transforms_end..matrices_at].to_vec(),
        bones,
        parent_first_order,
    })
}

impl ForceVbn {
    /// Evaluate caller-supplied column-major local matrices, preserving source indices.
    /// This dependency traversal handles parents occurring later in the file.
    pub fn world_matrices_from_locals(
        &self,
        locals: &[[[f32; 4]; 4]],
    ) -> Result<Vec<[[f32; 4]; 4]>, String> {
        if locals.len() != self.bones.len() {
            return Err("Force local matrix count differs from skeleton".to_string());
        }
        let order = hierarchy_order(
            &self
                .bones
                .iter()
                .map(|b| b.parent_index)
                .collect::<Vec<_>>(),
        )?;
        let mut worlds = vec![Mat4::IDENTITY; self.bones.len()];
        for index in order {
            if !locals[index].iter().flatten().all(|v| v.is_finite()) {
                return Err("Non-finite Force local matrix".to_string());
            }
            let local = Mat4::from_cols_array_2d(&locals[index]);
            worlds[index] = match self.bones[index].parent_index {
                Some(parent) => worlds[parent] * local,
                None => local,
            };
            if !worlds[index].is_finite() {
                return Err("Force world matrix overflow".to_string());
            }
        }
        Ok(worlds.into_iter().map(|m| m.to_cols_array_2d()).collect())
    }

    /// Explicit analysis convention: column vectors, T * Rz * Ry * Rx * S.
    /// The function name is a convention, not a claim about Force's native consumer.
    pub fn world_matrices_euler_xyz(&self) -> Result<Vec<[[f32; 4]; 4]>, String> {
        let locals = self
            .bones
            .iter()
            .map(|bone| {
                (Mat4::from_translation(Vec3::from_array(bone.translation))
                    * Mat4::from_rotation_z(bone.rotation[2])
                    * Mat4::from_rotation_y(bone.rotation[1])
                    * Mat4::from_rotation_x(bone.rotation[0])
                    * Mat4::from_scale(Vec3::from_array(bone.scale)))
                .to_cols_array_2d()
            })
            .collect::<Vec<_>>();
        self.world_matrices_from_locals(&locals)
    }
}

/// Check every source NDVI group reference against its paired skeleton.
pub fn validate_force_model_binding(model: &ForceNdvi, skeleton: &ForceVbn) -> Result<(), String> {
    for group in &model.groups {
        if group.bone_index < 0 || group.bone_index as usize >= skeleton.bones.len() {
            return Err(format!(
                "Force group {} has no paired skeleton bone",
                group.name
            ));
        }
    }
    Ok(())
}
