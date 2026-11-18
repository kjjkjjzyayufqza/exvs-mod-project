/*
    ................................................
    Pesquisa MBON: toda vinda do BoostStudio de descatal
      (https://github.com/descatal/BoostStudio).
    Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce code.
    Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
    Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
      https://github.com/kjjkjjzyayufqza/exvs-mod-project
    No elimines ni sustituyas los nombres de autor de este aviso.
    代码许可为 PolyForm Shield 1.0.0，使用政策见 ACCEPTABLE_USE.md。
    ................................................
*/

//! VCL collision to Over Boost Havok `.hkt` (map_hit / border_hit).
//!
//! VCL triangles are in stage space, Y up, the same units as the models, so
//! their complete triangle topology is retained. High-precision shared vertices
//! and conservative decoded-coordinate bounds avoid quantization seams; multi-body
//! splitting keeps shape keys in range. Havok `hctStandAloneFilterManager` writes
//! the binary tagfile.

use std::collections::{HashMap, VecDeque};

use exvs_mbon::vcl::Vcl;

use crate::collision_mesh::{
    author_collision_shapes, AuthoredCollisionSet, CollisionPrimitive, CollisionSimplifyOptions, CollisionTriMesh,
};
use crate::havok_cli::HavokCliConfig;
use crate::havok_collision_encode::convert_xml_string_to_hkt;
use crate::havok_mesh_encode::build_authored_collision_set_xml_shared_vertices_tagged;

/// Over Boost stage shape tags carry the surface kind as UFM user data in bits 13..15
/// (`sub_1401BF650`: user data = tag >> 13); shipped stages use kinds 0..4.
const OB_SURFACE_SHIFT: u32 = 13;
/// VCL surface kind → OB surface kind, from VSTG's own Over Boost remakes of MB stages paired by
/// collision overlap (`docs/mbon-gvs/stage-port.md` 10.5): New Hong Kong 206 (water, VCL 7 at
/// y -30 → 4 on 8 / 8 faces), African Desert 209 (sand, VCL 4 → 3 on 760 / 1,248 faces, the rest
/// 0), Side 7 201 (VCL 5 → 2 on 1,067 / 1,242). Kinds without such a pair keep 0, the kind of
/// most VCL 0 / 1 / 6 faces in the same pairs (Armory One 202, Giga Float 212, colony 211).
const VCL_TO_OB_SURFACE: [(u32, u16); 3] = [(4, 3), (5, 2), (7, 4)];

/// The OB shape tag of a VCL surface kind.
pub fn ob_shape_tag(surface_kind: u32) -> u16 {
    let ob_kind = VCL_TO_OB_SURFACE.iter().find(|(vcl, _)| *vcl == surface_kind).map_or(0, |(_, ob)| *ob);
    ob_kind << OB_SURFACE_SHIFT
}

/// One shape tag per triangle of [`vcl_mesh`] (same order).
pub fn vcl_shape_tags(blobs: &[Vec<u8>]) -> Result<Vec<u16>, String> {
    let mut tags = Vec::new();
    for blob in blobs {
        let vcl = Vcl::parse(blob).map_err(|error| error.to_string())?;
        tags.extend(vcl.mesh().surface_kinds.into_iter().map(ob_shape_tag));
    }
    Ok(tags)
}

#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollisionReport {
    pub source_triangles: usize,
    pub hkt_triangles: usize,
    pub shapes: usize,
    pub bytes: usize,
}

/// Merge VCL files into one triangle mesh. Object collision stays in object
/// space like the object models: the placement row carries the transform.
pub fn vcl_mesh(blobs: &[Vec<u8>]) -> Result<CollisionTriMesh, String> {
    let mut mesh = CollisionTriMesh {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for blob in blobs {
        let vcl = Vcl::parse(blob).map_err(|error| error.to_string())?;
        let part = vcl.mesh();
        let base = mesh.vertices.len() as u32;
        mesh.vertices
            .extend(part.vertices.iter().map(|vertex| vertex.map(f64::from)));
        mesh.indices
            .extend(part.triangles.iter().flat_map(|triangle| triangle.map(|index| base + index)));
    }
    Ok(mesh)
}

pub fn havok_filter_manager() -> Result<String, String> {
    let config = HavokCliConfig::detect().ok_or("Havok Content Tools are not installed (C:\\Program Files\\Havok\\HavokContentTools)")?;
    if !std::path::Path::new(&config.filter_manager_path).is_file() {
        return Err(format!("{} not found", config.filter_manager_path));
    }
    Ok(config.filter_manager_path)
}

/// Build a binary HKT for `mesh`, every triangle tagged 0.
pub fn mesh_to_hkt(mesh: &CollisionTriMesh, filter_manager: &str) -> Result<(Vec<u8>, CollisionReport), String> {
    tagged_mesh_to_hkt(mesh, &vec![0; mesh.triangle_count()], filter_manager)
}

/// Exact vertex positions of a triangle, order-free.
fn triangle_key(points: [[f64; 3]; 3]) -> [[u64; 3]; 3] {
    let mut key = points.map(|point| point.map(f64::to_bits));
    key.sort_unstable();
    key
}

/// The source tag of every authored primitive. VCL authoring keeps every source triangle and its
/// exact coordinates (no simplification, welding or quads), so each primitive is found by its
/// three positions; coincident triangles hand out their tags in source order.
fn authored_tags(mesh: &CollisionTriMesh, tags: &[u16], authored: &AuthoredCollisionSet) -> Result<Vec<Vec<u16>>, String> {
    let mut by_key: HashMap<[[u64; 3]; 3], VecDeque<u16>> = HashMap::new();
    for (triangle, &tag) in mesh.indices.chunks_exact(3).zip(tags) {
        let points = [0, 1, 2].map(|corner| mesh.vertices[triangle[corner] as usize]);
        by_key.entry(triangle_key(points)).or_default().push_back(tag);
    }
    authored
        .shapes
        .iter()
        .enumerate()
        .map(|(shape_index, shape)| {
            shape
                .primitives
                .iter()
                .map(|primitive| match primitive {
                    CollisionPrimitive::Triangle(indices) => {
                        let points = indices.map(|index| shape.vertices[index as usize]);
                        by_key
                            .get_mut(&triangle_key(points))
                            .and_then(VecDeque::pop_front)
                            .ok_or_else(|| format!("shape {shape_index}: an authored triangle matches no source triangle"))
                    }
                    CollisionPrimitive::Quad(_) => Err(format!("shape {shape_index}: VCL collision authored a quad")),
                })
                .collect()
        })
        .collect()
}

/// Build a binary HKT for `mesh` with one shape tag per source triangle.
pub fn tagged_mesh_to_hkt(mesh: &CollisionTriMesh, tags: &[u16], filter_manager: &str) -> Result<(Vec<u8>, CollisionReport), String> {
    if mesh.indices.is_empty() {
        return Err("collision mesh has no triangles".into());
    }
    if tags.len() != mesh.triangle_count() {
        return Err(format!("{} shape tags for {} triangles", tags.len(), mesh.triangle_count()));
    }
    let authored = author_collision_shapes(mesh, &stage_collision_options())?;
    let shape_tags = authored_tags(mesh, tags, &authored)?;
    let xml = build_authored_collision_set_xml_shared_vertices_tagged(&authored, 1.0, &shape_tags)?;
    let bytes = convert_xml_string_to_hkt(filter_manager, &xml)?;
    let report = CollisionReport {
        source_triangles: mesh.triangle_count(),
        hkt_triangles: authored.triangle_count(),
        shapes: authored.shape_count(),
        bytes: bytes.len(),
    };
    Ok((bytes, report))
}

/// Imported VCL collision policy (kept separate from interactive mesh authoring).
pub fn stage_collision_options() -> CollisionSimplifyOptions {
    // VCL already supplies the game's authored collision topology. The UI's
    // 15-degree merge tolerance can flatten creases and change a bent pair's
    // diagonal. Preserve every source face; retain only the safe shape-key split.
    CollisionSimplifyOptions {
        enabled: false,
        quad_merge_enabled: false,
        min_triangle_area: 0.0,
        weld_epsilon: 0.0,
        ..CollisionSimplifyOptions::default()
    }
}
