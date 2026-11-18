//! Force bone-bound character resources through the existing VS2 SSBH writers.
//!
//! NDVI groups provide a single bone owner. Their model-space vertices become
//! ordinary VS2 one-bone influences; no second world transform is applied.
//! Materials are cloned from caller-provided VS2 templates, never new shaders.

use super::force_model::{parse_force_ndvi, parse_force_vbn, validate_force_model_binding};
use crate::jnttbl_format::{identity_jnttbl, parse_jnttbl_bytes, serialize_jnttbl, JnttblEntry};
use glam::{Mat4, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use ssbh_data::matl_data::{MatlData, MatlEntryData, ParamId};
use ssbh_data::mesh_data::{
    AttributeData, BoneInfluence, MeshData, MeshObjectData, VectorData, VertexWeight,
};
use ssbh_data::modl_data::{ModlData, ModlEntryData};
use ssbh_data::skel_data::{BillboardType, BoneData, SkelData};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCharacterMapping {
    pub target_stem: String,
    pub scale: f32,
    pub template_material_label: String,
    /// Source NTVI/GIDX identity to the existing target texture reference.
    pub texture_names: BTreeMap<u32, String>,
    /// Explicit target material parameter to source texture ordinal.
    pub texture_parameters: BTreeMap<String, usize>,
}

impl ForceCharacterMapping {
    pub fn diffuse_only(
        target_stem: String,
        template_material_label: String,
        texture_names: BTreeMap<u32, String>,
    ) -> Self {
        Self {
            target_stem,
            scale: 1.0,
            template_material_label,
            texture_names,
            texture_parameters: BTreeMap::from([
                ("DiffuseMap".into(), 0),
                ("BaseColorMap".into(), 0),
                ("Texture0".into(), 0),
            ]),
        }
    }
}

pub struct ForceCharacterTemplates<'a> {
    pub maya_material: &'a [u8],
    pub nust_material: &'a [u8],
    /// A paired existing VS2 skeleton/JNTT lets stock MSC joint IDs retain their
    /// meaning for bones with matching names. Omit both to use the core's
    /// imported-skeleton identity table.
    pub joint_skeleton: Option<&'a [u8]>,
    pub joint_table: Option<&'a [u8]>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCharacterBone {
    pub source_index: usize,
    pub target_index: usize,
    pub name: String,
    pub parent_index: Option<usize>,
    pub source_type: u32,
    pub animated: bool,
    pub ath_helper: bool,
    pub joint_ids: Vec<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCharacterMesh {
    pub source_group_index: usize,
    pub source_mesh_index: usize,
    pub source_group_name: String,
    pub target_mesh_name: String,
    pub bone_index: usize,
    pub bone_name: String,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub material_label: String,
    pub source_texture_ids: Vec<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCharacterReport {
    pub target_stem: String,
    pub scale: f32,
    pub animated_bone_count: u32,
    pub attachment_bone_count: u32,
    pub bones: Vec<ForceCharacterBone>,
    pub meshes: Vec<ForceCharacterMesh>,
    pub material_count: usize,
    pub template_shader_labels: [String; 2],
    pub retained_template_texture_dependencies: Vec<String>,
    pub unmapped_template_joint_ids: Vec<u32>,
    pub maximum_bind_matrix_difference: f32,
    pub vertex_space: String,
    pub in_game_verified: bool,
}

pub struct ForceCharacterBundle {
    pub files: BTreeMap<String, Vec<u8>>,
    pub report: ForceCharacterReport,
}

fn fail(message: impl AsRef<str>) -> String {
    format!("Force character export: {}", message.as_ref())
}

fn attribute(data: VectorData, name: &str) -> AttributeData {
    AttributeData {
        name: name.into(),
        data,
    }
}

fn vec3s(values: &[[f32; 4]]) -> VectorData {
    VectorData::Vector3(values.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect())
}

fn template_entry(bytes: &[u8], label: &str) -> Result<(MatlData, MatlEntryData), String> {
    let data = MatlData::read(&mut Cursor::new(bytes)).map_err(|e| fail(e.to_string()))?;
    let entry = data
        .entries
        .iter()
        .find(|entry| entry.material_label == label)
        .cloned()
        .ok_or_else(|| fail(format!("material template has no label '{label}'")))?;
    Ok((data, entry))
}

fn parameter_name(id: ParamId) -> String {
    format!("{id:?}")
}

fn remap_material(
    entry: &MatlEntryData,
    label: &str,
    source_ids: &[u32],
    mapping: &ForceCharacterMapping,
) -> Result<MatlEntryData, String> {
    let mut result = entry.clone();
    result.material_label = label.into();
    let mut changed = 0;
    for texture in &mut result.textures {
        if let Some(index) = mapping
            .texture_parameters
            .get(&parameter_name(texture.param_id))
        {
            let id = source_ids
                .get(*index)
                .ok_or_else(|| fail("source material texture ordinal absent"))?;
            texture.data = mapping
                .texture_names
                .get(id)
                .cloned()
                .ok_or_else(|| fail(format!("missing source texture ID {id:08X}")))?;
            changed += 1;
        }
    }
    for texture in &mut result.textures2 {
        if let Some(index) = mapping
            .texture_parameters
            .get(&parameter_name(texture.param_id))
        {
            let id = source_ids
                .get(*index)
                .ok_or_else(|| fail("source material texture ordinal absent"))?;
            texture.data = mapping
                .texture_names
                .get(id)
                .cloned()
                .ok_or_else(|| fail(format!("missing source texture ID {id:08X}")))?;
            changed += 1;
        }
    }
    if changed == 0 {
        return Err(fail(format!(
            "template '{label}' has no configured target texture parameter"
        )));
    }
    Ok(result)
}

/// Convert one source NDVI/VBN pair. Source bone names and indices are stable.
/// Output files use the existing shipped VS2 model layout and stock materials.
pub fn force_character_to_ssbh_bytes(
    ndvi: &[u8],
    vbn: &[u8],
    templates: &ForceCharacterTemplates<'_>,
    mapping: &ForceCharacterMapping,
) -> Result<ForceCharacterBundle, String> {
    if mapping.target_stem.is_empty()
        || mapping.target_stem.len() > 100
        || !mapping
            .target_stem
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || v == b'_')
        || !mapping.scale.is_finite()
        || mapping.scale <= 0.0
        || mapping.texture_parameters.is_empty()
    {
        return Err(fail("invalid target name, scale or texture mapping"));
    }
    let model = parse_force_ndvi(ndvi)?;
    let source_skeleton = parse_force_vbn(vbn)?;
    validate_force_model_binding(&model, &source_skeleton)?;
    let mut names = BTreeSet::new();
    if source_skeleton
        .bones
        .iter()
        .any(|bone| bone.name.is_empty() || !names.insert(bone.name.clone()))
    {
        return Err(fail("empty or duplicate source bone name"));
    }
    let (mut maya, maya_entry) =
        template_entry(templates.maya_material, &mapping.template_material_label)?;
    let (mut nust, nust_entry) =
        template_entry(templates.nust_material, &mapping.template_material_label)?;
    maya.entries.clear();
    nust.entries.clear();
    let skeleton = SkelData {
        major_version: 1,
        minor_version: 0,
        bones: source_skeleton
            .bones
            .iter()
            .map(|bone| BoneData {
                name: bone.name.clone(),
                transform: Mat4::from_translation(
                    Vec3::from_array(bone.translation) * mapping.scale,
                ) * Mat4::from_rotation_z(bone.rotation[2])
                    * Mat4::from_rotation_y(bone.rotation[1])
                    * Mat4::from_rotation_x(bone.rotation[0])
                    * Mat4::from_scale(Vec3::from_array(bone.scale)),
                parent_index: bone.parent_index,
                billboard_type: BillboardType::Disabled,
            })
            .collect(),
    };
    let mut max_bind_difference = 0.0f32;
    for (source, target) in source_skeleton.bones.iter().zip(&skeleton.bones) {
        let actual = skeleton
            .calculate_world_transform(target)
            .map_err(|e| fail(e.to_string()))?;
        let mut expected = Mat4::from_cols_array_2d(&source.matrix_block_a);
        expected.w_axis *= Vec4::new(mapping.scale, mapping.scale, mapping.scale, 1.0);
        let delta = actual
            .to_cols_array()
            .into_iter()
            .zip(expected.to_cols_array())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        max_bind_difference = max_bind_difference.max(delta);
    }
    if max_bind_difference > 0.001 * mapping.scale.max(1.0) {
        return Err(fail("source TRS and stored bind matrices disagree"));
    }

    let mut joint_table = identity_jnttbl(skeleton.bones.len() as u32);
    let mut unmapped_template_joint_ids = Vec::new();
    match (templates.joint_skeleton, templates.joint_table) {
        (Some(skel), Some(joints)) => {
            let reference =
                SkelData::read(&mut Cursor::new(skel)).map_err(|e| fail(e.to_string()))?;
            let reference_joints = parse_jnttbl_bytes(joints)?;
            let source_names: BTreeMap<&str, usize> = skeleton
                .bones
                .iter()
                .enumerate()
                .map(|(i, b)| (b.name.as_str(), i))
                .collect();
            let mut entries = Vec::new();
            let mut used_ids = BTreeSet::new();
            let mut mapped = BTreeSet::new();
            for entry in reference_joints.entries {
                if !used_ids.insert(entry.hash_id) {
                    return Err(fail("duplicate template joint ID"));
                }
                let name = reference
                    .bones
                    .get(entry.bone_index as usize)
                    .ok_or_else(|| fail("template JNTT bone index outside skeleton"))?
                    .name
                    .as_str();
                if let Some(&index) = source_names.get(name) {
                    entries.push(JnttblEntry {
                        hash_id: entry.hash_id,
                        bone_index: index as u32,
                    });
                    mapped.insert(index);
                } else {
                    // Reserve old IDs rather than give unrelated source
                    // attachment bones the missing stock bone's meaning.
                    unmapped_template_joint_ids.push(entry.hash_id);
                }
            }
            let mut candidate = 0u32;
            for index in 0..skeleton.bones.len() {
                if !mapped.contains(&index) {
                    while used_ids.contains(&candidate) {
                        candidate = candidate
                            .checked_add(1)
                            .ok_or_else(|| fail("joint ID space exhausted"))?;
                    }
                    used_ids.insert(candidate);
                    entries.push(JnttblEntry {
                        hash_id: candidate,
                        bone_index: index as u32,
                    });
                }
            }
            entries.sort_by_key(|entry| entry.hash_id);
            joint_table.entries = entries;
            joint_table.flag = reference_joints.flag;
        }
        (None, None) => {}
        _ => {
            return Err(fail(
                "provide both template skeleton and joint table, or neither",
            ))
        }
    }
    let mut mesh_objects = Vec::new();
    let mut entries = Vec::new();
    let mut mesh_reports = Vec::new();
    let mut material_indices = BTreeMap::<Vec<u32>, usize>::new();
    for (group_index, group) in model.groups.iter().enumerate() {
        let bone_index = group.bone_index as usize;
        let bone_name = &skeleton.bones[bone_index].name;
        for (mesh_index, mesh) in group.meshes.iter().enumerate() {
            let source_ids: Vec<u32> = mesh
                .materials
                .first()
                .ok_or_else(|| fail("source mesh has no material"))?
                .textures
                .iter()
                .map(|t| t.texture_id)
                .collect();
            let material_index = if let Some(index) = material_indices.get(&source_ids) {
                *index
            } else {
                let index = material_indices.len();
                let label = format!("force_m{index:03}");
                maya.entries
                    .push(remap_material(&maya_entry, &label, &source_ids, mapping)?);
                nust.entries
                    .push(remap_material(&nust_entry, &label, &source_ids, mapping)?);
                material_indices.insert(source_ids.clone(), index);
                index
            };
            let material_label = format!("force_m{material_index:03}");
            let name = format!("force_g{group_index:03}_m{mesh_index:03}");
            let positions: Vec<Vec3> = mesh
                .positions
                .iter()
                .map(|v| Vec3::from_array(*v) * mapping.scale)
                .collect();
            if !positions.iter().all(|v| v.is_finite()) {
                return Err(fail("scaled vertex overflow"));
            }
            let vertex_count = positions.len();
            mesh_objects.push(MeshObjectData {
                name: name.clone(),
                subindex: 0,
                positions: vec![attribute(VectorData::Vector3(positions), "")],
                normals: vec![attribute(vec3s(&mesh.normals), "")],
                binormals: vec![
                    attribute(vec3s(&mesh.binormals), ""),
                    attribute(vec3s(&mesh.binormals), ""),
                ],
                tangents: vec![
                    attribute(vec3s(&mesh.tangents), ""),
                    attribute(vec3s(&mesh.tangents), ""),
                ],
                texture_coordinates: vec![
                    attribute(
                        VectorData::Vector2(
                            mesh.uvs.iter().copied().map(Vec2::from_array).collect(),
                        ),
                        "",
                    ),
                    attribute(
                        VectorData::Vector4(
                            mesh.colors.iter().copied().map(Vec4::from_array).collect(),
                        ),
                        "HalfFloat2_0",
                    ),
                ],
                vertex_indices: mesh.triangles.iter().flatten().copied().collect(),
                bone_influences: vec![BoneInfluence {
                    bone_name: bone_name.clone(),
                    vertex_weights: (0..vertex_count)
                        .map(|i| VertexWeight {
                            vertex_index: i as u32,
                            vertex_weight: 1.0,
                        })
                        .collect(),
                }],
                ..Default::default()
            });
            entries.push(ModlEntryData {
                mesh_object_name: name.clone(),
                mesh_object_subindex: 0,
                material_label: material_label.clone(),
            });
            mesh_reports.push(ForceCharacterMesh {
                source_group_index: group_index,
                source_mesh_index: mesh_index,
                source_group_name: group.name.clone(),
                target_mesh_name: name,
                bone_index,
                bone_name: bone_name.clone(),
                vertex_count,
                triangle_count: mesh.triangles.len(),
                material_label,
                source_texture_ids: source_ids,
            });
        }
    }
    let mesh = MeshData {
        major_version: 1,
        minor_version: 8,
        is_vs2: true,
        objects: mesh_objects,
    };
    let stem = &mapping.target_stem;
    let modl = ModlData {
        major_version: 1,
        minor_version: 7,
        model_name: stem.clone(),
        skeleton_file_name: format!("nusubf/{stem}__maya__.nusktb"),
        material_file_names: vec![
            format!("nusubf/{stem}__maya__.numatb"),
            format!("./nusubf/{stem}__nust__.numatb"),
        ],
        animation_file_name: Some(format!("nusubf/{stem}__maya__.nuanmb")),
        mesh_file_name: format!("nusubf/{stem}__maya__.numshb"),
        entries,
    };
    let mut output = BTreeMap::new();
    let mut cursor = Cursor::new(Vec::new());
    mesh.write(&mut cursor).map_err(|e| fail(e.to_string()))?;
    let reopened =
        MeshData::read(&mut Cursor::new(cursor.get_ref())).map_err(|e| fail(e.to_string()))?;
    if reopened.objects.len() != mesh.objects.len() {
        return Err(fail("mesh write/read changed object count"));
    }
    for (before, after) in mesh.objects.iter().zip(&reopened.objects) {
        if before.name != after.name
            || before.vertex_indices != after.vertex_indices
            || after.bone_influences.len() != 1
            || before.bone_influences[0].bone_name != after.bone_influences[0].bone_name
            || before.bone_influences[0].vertex_weights.len()
                != after.bone_influences[0].vertex_weights.len()
        {
            return Err(fail(
                "mesh write/read changed topology or group bone ownership",
            ));
        }
    }
    output.insert(format!("{stem}__maya__.numshb"), cursor.into_inner());
    let mut cursor = Cursor::new(Vec::new());
    skeleton
        .write(&mut cursor)
        .map_err(|e| fail(e.to_string()))?;
    let skel_read =
        SkelData::read(&mut Cursor::new(cursor.get_ref())).map_err(|e| fail(e.to_string()))?;
    if skel_read.bones.len() != skeleton.bones.len()
        || skel_read
            .bones
            .iter()
            .zip(&skeleton.bones)
            .any(|(a, b)| a.name != b.name || a.parent_index != b.parent_index)
    {
        return Err(fail(
            "skeleton write/read changed bone identities or hierarchy",
        ));
    }
    output.insert(format!("{stem}__maya__.nusktb"), cursor.into_inner());
    for (suffix, material) in [("__maya__.numatb", &maya), ("__nust__.numatb", &nust)] {
        let mut cursor = Cursor::new(Vec::new());
        material
            .write(&mut cursor)
            .map_err(|e| fail(e.to_string()))?;
        let after =
            MatlData::read(&mut Cursor::new(cursor.get_ref())).map_err(|e| fail(e.to_string()))?;
        if after.entries.len() != material.entries.len() {
            return Err(fail("material write/read changed entry count"));
        }
        output.insert(format!("{stem}{suffix}"), cursor.into_inner());
    }
    let mut cursor = Cursor::new(Vec::new());
    modl.write(&mut cursor).map_err(|e| fail(e.to_string()))?;
    let after =
        ModlData::read(&mut Cursor::new(cursor.get_ref())).map_err(|e| fail(e.to_string()))?;
    if after.entries.len() != modl.entries.len()
        || after.skeleton_file_name != modl.skeleton_file_name
    {
        return Err(fail("model write/read changed references"));
    }
    output.insert(format!("{stem}.numdlb"), cursor.into_inner());
    output.insert(format!("{stem}.jnttbl"), serialize_jnttbl(&joint_table)?);
    let source_textures: BTreeSet<&str> =
        mapping.texture_names.values().map(String::as_str).collect();
    let retained = maya
        .entries
        .iter()
        .chain(&nust.entries)
        .flat_map(|e| {
            e.textures
                .iter()
                .map(|t| t.data.as_str())
                .chain(e.textures2.iter().map(|t| t.data.as_str()))
        })
        .filter(|name| !source_textures.contains(name))
        .map(str::to_string)
        .collect::<BTreeSet<_>>();
    let bones = source_skeleton
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| ForceCharacterBone {
            source_index: i,
            target_index: i,
            name: b.name.clone(),
            parent_index: b.parent_index,
            source_type: b.bone_type,
            animated: b.bone_type == 0,
            ath_helper: b
                .name
                .rsplit(['/', ':', '\\'])
                .next()
                .unwrap_or(&b.name)
                .to_ascii_uppercase()
                .starts_with("ATH_"),
            joint_ids: joint_table
                .entries
                .iter()
                .filter(|e| e.bone_index as usize == i)
                .map(|e| e.hash_id)
                .collect(),
        })
        .collect();
    Ok(ForceCharacterBundle { files: output, report: ForceCharacterReport { target_stem: stem.clone(), scale: mapping.scale,
        animated_bone_count: source_skeleton.animation_bone_count, attachment_bone_count: source_skeleton.attachment_bone_count,
        bones, meshes: mesh_reports, material_count: maya.entries.len(), template_shader_labels: [maya_entry.shader_label,nust_entry.shader_label],
        retained_template_texture_dependencies: retained.into_iter().collect(), unmapped_template_joint_ids, maximum_bind_matrix_difference: max_bind_difference,
        vertex_space: "source model bind-space; unchanged except explicit uniform scale; one group-owner influence per vertex".into(),
        in_game_verified: false } })
}
