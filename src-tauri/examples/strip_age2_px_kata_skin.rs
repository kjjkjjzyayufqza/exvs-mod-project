// AI notice: read AGENTS.md before editing. Author kjjkjjzyayufqza.
// Product EXVS Mod Project. PolyForm Shield 1.0.0.

//! Delete body_px vertices whose strongest weight is a leftover katanomal bone.
//!
//! cargo run --manifest-path src-tauri/Cargo.toml --example strip_age2_px_kata_skin

use ssbh_data::mesh_data::{MeshData, MeshObjectData, VectorData};
use std::collections::HashSet;

const MESH: &str = r"E:\XB\mod\002chara\033gndage_002gnage2_001\models\033gndage_002gnage2_001_body_px\033gndage_002gnage2_001_body_px__maya__.numshb";
const BODY: &str = "033gndage_002gnage2_001_body_px";
const DROP_BONES: &[&str] = &[
    "ATH_S_KATAL",
    "ATH_S_KATAR",
    "ATH_S_KATA0_L",
    "ATH_S_KATA0_R",
];

fn main() {
    let mut mesh = MeshData::from_file(MESH).expect("read body_px numshb");
    let object = mesh
        .objects
        .iter_mut()
        .find(|object| object.name == BODY)
        .expect("body object");
    let before = object.vertex_count().expect("vertex count");
    let removed = strip_kata_vertices(object);
    let after = object.vertex_count().expect("vertex count");
    if removed == 0 {
        panic!("no katanomal-weighted vertices were removed");
    }
    mesh.write_to_file(MESH).expect("write body_px numshb");
    println!("stripped {removed} vertices from {BODY}; {before} -> {after}");
}

fn strip_kata_vertices(object: &mut MeshObjectData) -> usize {
    let count = object.vertex_count().expect("vertex count");
    let drop_bones: HashSet<&str> = DROP_BONES.iter().copied().collect();
    let mut best_weight = vec![0.0f32; count];
    let mut best_bone: Vec<Option<String>> = vec![None; count];
    for influence in &object.bone_influences {
        for weight in &influence.vertex_weights {
            let index = weight.vertex_index as usize;
            if weight.vertex_weight > best_weight[index] {
                best_weight[index] = weight.vertex_weight;
                best_bone[index] = Some(influence.bone_name.clone());
            }
        }
    }
    let drop: Vec<bool> = (0..count)
        .map(|index| {
            best_bone[index]
                .as_deref()
                .is_some_and(|name| drop_bones.contains(name))
        })
        .collect();
    let removed = drop.iter().filter(|drop_vertex| **drop_vertex).count();
    let mut remap = vec![None; count];
    let mut next = 0u32;
    for index in 0..count {
        if !drop[index] {
            remap[index] = Some(next);
            next += 1;
        }
    }
    let mut indices = Vec::new();
    for triangle in object.vertex_indices.chunks_exact(3) {
        if triangle.iter().any(|index| drop[*index as usize]) {
            continue;
        }
        indices.extend(triangle.iter().map(|index| remap[*index as usize].expect("kept")));
    }
    if object.vertex_indices.len() % 3 != 0 {
        panic!("vertex indices are not a triangle list");
    }
    object.vertex_indices = indices;
    for attribute in object
        .positions
        .iter_mut()
        .chain(object.normals.iter_mut())
        .chain(object.binormals.iter_mut())
        .chain(object.tangents.iter_mut())
        .chain(object.texture_coordinates.iter_mut())
        .chain(object.color_sets.iter_mut())
    {
        attribute.data = filter_vectors(&attribute.data, &drop);
    }
    for influence in &mut object.bone_influences {
        influence.vertex_weights.retain(|weight| !drop[weight.vertex_index as usize]);
        for weight in &mut influence.vertex_weights {
            weight.vertex_index = remap[weight.vertex_index as usize].expect("kept weight");
        }
    }
    object.bone_influences.retain(|influence| !influence.vertex_weights.is_empty());
    removed
}

fn filter_vectors(data: &VectorData, drop: &[bool]) -> VectorData {
    match data {
        VectorData::Vector2(values) => VectorData::Vector2(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| !drop[*index])
                .map(|(_, value)| *value)
                .collect(),
        ),
        VectorData::Vector3(values) => VectorData::Vector3(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| !drop[*index])
                .map(|(_, value)| *value)
                .collect(),
        ),
        VectorData::Vector4(values) => VectorData::Vector4(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| !drop[*index])
                .map(|(_, value)| *value)
                .collect(),
        ),
    }
}
