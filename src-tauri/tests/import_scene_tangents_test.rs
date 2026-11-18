//! Black-box check of the import-scene mesh writer's tangent frame: the numshb written from an
//! `ImportScene` must carry the stock EXVS2 layout (Tangent = smooth tangent along +U,
//! Binormal = cross(normal, tangent) * handedness), which normal maps depend on.

use app_lib::ssbh_dae::{
    convert_import_scene_file, DaeConvertConfig, ImportBone, ImportBoneInfluence, ImportMesh,
    ImportScene, ImportVertexWeight, UpAxisConversion,
};
use glam::Vec3;
use ssbh_data::mesh_data::{MeshData, VectorData};

const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// A unit quad in the XY plane facing +Z; `mirror_u` runs U along -X instead of +X.
fn quad(name: &str, mirror_u: bool) -> ImportMesh {
    let u = |x: f32| if mirror_u { 1.0 - x } else { x };
    ImportMesh {
        name: name.to_string(),
        vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        uvs: vec![[u(0.0), 0.0], [u(1.0), 0.0], [u(1.0), 1.0], [u(0.0), 1.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
        material_name: None,
        bone_influences: vec![ImportBoneInfluence {
            bone_name: "GBL_RT".to_string(),
            vertex_weights: (0..4)
                .map(|vertex_index| ImportVertexWeight { vertex_index, weight: 1.0 })
                .collect(),
        }],
    }
}

fn vectors(data: &VectorData) -> Vec<Vec3> {
    match data {
        VectorData::Vector3(values) => values.clone(),
        VectorData::Vector4(values) => values.iter().map(|value| value.truncate()).collect(),
        VectorData::Vector2(_) => panic!("a tangent frame attribute is never two-component"),
    }
}

#[test]
fn import_scene_writer_derives_the_stock_tangent_frame_from_uvs() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = ImportScene {
        meshes: vec![quad("plain", false), quad("mirrored", true)],
        materials: Vec::new(),
        bones: vec![ImportBone {
            name: "GBL_RT".to_string(),
            parent_index: None,
            transform: IDENTITY,
            inverse_bind_matrix: None,
        }],
        up_axis: UpAxisConversion::YUp,
        fbx_import_source: None,
    };
    let config = DaeConvertConfig {
        output_directory: dir.path().to_path_buf(),
        base_filename: "tangent_quad".to_string(),
        write_numdlb: false,
        write_nusktb: false,
        ..DaeConvertConfig::default()
    };
    let (files, _) = convert_import_scene_file(scene, &config).expect("convert scene");
    let mesh = MeshData::from_file(files.numshb_path.expect("numshb written")).expect("read numshb");

    // Expected per mesh: (tangent, binormal). Mirroring U flips the tangent and the handedness,
    // so the binormal keeps pointing along +V.
    let expected = [("plain", Vec3::X, Vec3::Y), ("mirrored", Vec3::NEG_X, Vec3::Y)];
    for (name, tangent, binormal) in expected {
        let object = mesh
            .objects
            .iter()
            .find(|object| object.name == name)
            .unwrap_or_else(|| panic!("mesh object {name} missing"));
        assert!(!object.tangents.is_empty() && !object.binormals.is_empty());
        for attribute in &object.tangents {
            for value in vectors(&attribute.data) {
                assert!(value.abs_diff_eq(tangent, 1e-3), "{name}: tangent {value} != {tangent}");
            }
        }
        for attribute in &object.binormals {
            for value in vectors(&attribute.data) {
                assert!(value.abs_diff_eq(binormal, 1e-3), "{name}: binormal {value} != {binormal}");
            }
        }
    }
}
