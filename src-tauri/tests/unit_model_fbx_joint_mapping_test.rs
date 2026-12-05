use std::fs;
use std::path::Path;

use app_lib::format::unit_model_models::{
    load_unit_model_joint_template, preview_unit_model_model_replacement,
    replace_unit_model_model_with_jnttbl, UnitModelJointAssignment,
};
use glam::Mat4;
use serde_json::json;
use ssbh_data::prelude::{MatlData, MeshData, ModlData, SkelData};
use ssbh_data::skel_data::{BillboardType, BoneData};

fn write_model(dir: &Path, name: &str, bone_names: &[&str]) {
    fs::create_dir_all(dir).unwrap();
    ModlData {
        major_version: 1,
        minor_version: 0,
        model_name: name.to_string(),
        skeleton_file_name: format!("{name}.nusktb"),
        material_file_names: vec![format!("{name}__maya__.numatb")],
        animation_file_name: None,
        mesh_file_name: format!("{name}.numshb"),
        entries: Vec::new(),
    }
    .write_to_file(dir.join(format!("{name}.numdlb")))
    .unwrap();
    MeshData {
        major_version: 1,
        minor_version: 10,
        objects: Vec::new(),
        is_vs2: false,
    }
    .write_to_file(dir.join(format!("{name}.numshb")))
    .unwrap();
    SkelData {
        major_version: 1,
        minor_version: 0,
        bones: bone_names
            .iter()
            .map(|name| BoneData {
                name: (*name).to_string(),
                transform: Mat4::IDENTITY,
                parent_index: None,
                billboard_type: BillboardType::Disabled,
            })
            .collect(),
    }
    .write_to_file(dir.join(format!("{name}.nusktb")))
    .unwrap();
    for profile in ["maya", "nust"] {
        MatlData {
            major_version: 1,
            minor_version: 6,
            entries: Vec::new(),
        }
        .write_to_file(dir.join(format!("{name}__{profile}__.numatb")))
        .unwrap();
    }
}

fn write_structure(path: &Path, has_skeleton: bool, has_joint_table: bool) {
    let files = [
        ("target.nusktb", ".nusktb", "10000000"),
        ("target__maya__.numatb", ".numatb", "21000000"),
        ("target__nust__.numatb", ".numatb", "21000000"),
        ("target.numshb", ".numshb", "30000000"),
        ("target.numdlb", ".numdlb", "40000000"),
        ("target.jnttbl", ".jnttbl", "50000000"),
    ]
    .into_iter()
    .filter(|(_, file_type, _)| {
        (*file_type != ".nusktb" || has_skeleton) && (*file_type != ".jnttbl" || has_joint_table)
    })
    .collect::<Vec<_>>();
    let mut entries = vec![json!({ "type": "Folder", "folderCount": 1 }); 2];
    entries.push(json!({ "type": "Folder", "folderCount": files.len() }));
    let mut data = Vec::new();
    for (index, (filename, file_type, unk2)) in files.into_iter().enumerate() {
        let name = filename.trim_end_matches(file_type);
        entries.push(json!({ "type": "Item", "fileIndex": index, "Name": name, "unk2": unk2 }));
        data.push(json!({
            "fileIndex": index,
            "fileType": file_type,
            "fileUrl": format!(".\\package\\models\\target\\{filename}"),
            "fileBaseName": name,
        }));
    }
    entries.extend(vec![json!({ "type": "EndMark", "endMarkCount": 1 }); 3]);
    let structure = json!({
        "Magic": 10,
        "Fhm2dTotalCount": data.len(),
        "SubFileData": data,
        "SubFileStructure": entries,
    });
    fs::write(path, serde_json::to_vec(&structure).unwrap()).unwrap();
}

fn jntt_bytes(bone_count: u32, entries: &[(u32, u32)]) -> Vec<u8> {
    let mut bytes = b"JNTT".to_vec();
    bytes.extend(7u32.to_le_bytes());
    bytes.extend(bone_count.to_le_bytes());
    bytes.extend((-2i32).to_le_bytes());
    for (id, index) in entries {
        bytes.extend(id.to_le_bytes());
        bytes.extend(index.to_le_bytes());
    }
    bytes
}

#[test]
fn full_fbx_joint_mapping_preserves_aliases_reserved_ids_and_final_file() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("package");
    let structure = temp.path().join("package_structure.json");
    let target = root.join("models").join("target");
    write_model(&target, "target", &["BODY", "REMOVED", "UNMAPPED"]);
    write_structure(&structure, true, true);
    let target_path = target.join("target.jnttbl");
    let original = jntt_bytes(3, &[(0xA1B2_C3D4, 0), (1, 1), (2, 0)]);
    fs::write(&target_path, &original).unwrap();

    let source = temp.path().join("staged");
    write_model(&source, "incoming", &["UNMAPPED", "NEW", "BODY"]);
    let skel_path = source.join("incoming.nusktb");
    let jnttbl_path = source.join("incoming.jnttbl");
    let analysis_names = ["BODY", "NEW", "UNMAPPED"].map(str::to_owned);
    let template =
        load_unit_model_joint_template(root.to_str().unwrap(), structure.to_str(), "target")
            .unwrap();
    let plan = template.plan(&analysis_names).unwrap();
    assert_eq!(plan.reserved_ids, [1, 2, 0xA1B2_C3D4]);
    assert_eq!(
        plan.rows
            .iter()
            .map(|row| (row.bone_name.as_str(), row.hash_id, row.inherited))
            .collect::<Vec<_>>(),
        [
            ("BODY", 0xA1B2_C3D4, true),
            ("BODY", 2, true),
            ("NEW", 3, false),
            ("UNMAPPED", 4, false),
        ]
    );

    let mut rows: Vec<_> = plan
        .rows
        .into_iter()
        .map(|row| UnitModelJointAssignment {
            bone_name: row.bone_name,
            hash_id: row.hash_id,
        })
        .collect();
    rows[2].hash_id = 1;
    assert!(template
        .write_staged(&skel_path, &jnttbl_path, &rows)
        .is_err());
    rows[2].hash_id = 4;
    assert!(template
        .write_staged(&skel_path, &jnttbl_path, &rows)
        .is_err());
    rows[2].hash_id = 0xE1;
    assert!(template
        .write_staged(&skel_path, &jnttbl_path, &rows[1..])
        .is_err());
    assert!(template.plan(&["BODY".into(), "BODY".into()]).is_err());

    template
        .write_staged(&skel_path, &jnttbl_path, &rows)
        .unwrap();
    let expected = jntt_bytes(3, &[(0xA1B2_C3D4, 2), (2, 2), (4, 0), (0xE1, 1)]);
    assert_eq!(fs::read(&jnttbl_path).unwrap(), expected);
    let replace = || {
        replace_unit_model_model_with_jnttbl(
            root.to_str().unwrap(),
            structure.to_str(),
            "target",
            source.to_str().unwrap(),
            true,
        )
    };
    let newer = jntt_bytes(3, &[(0xA1B2_C3D4, 0), (1, 1), (2, 0), (0x77, 0)]);
    fs::write(&target_path, &newer).unwrap();
    assert!(replace().is_err());
    assert_eq!(fs::read(&target_path).unwrap(), newer);

    fs::write(&target_path, &original).unwrap();
    replace().unwrap();
    assert_eq!(fs::read(&target_path).unwrap(), expected);
}

#[test]
fn full_fbx_joint_mapping_can_replace_a_legacy_slot_without_a_skeleton_or_joint_rows() {
    let cases = [
        (false, None),
        (false, Some(jntt_bytes(0, &[]))),
        (true, Some(Vec::new())),
    ];
    for (has_skeleton_item, original) in cases {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("package");
        let structure = temp.path().join("package_structure.json");
        let target = root.join("models").join("target");
        write_model(&target, "target", &[]);
        fs::remove_file(target.join("target.nusktb")).unwrap();
        write_structure(&structure, has_skeleton_item, original.is_some());
        let target_jnttbl = target.join("target.jnttbl");
        if let Some(bytes) = &original {
            fs::write(&target_jnttbl, jntt_bytes(1, &[(4, 0)])).unwrap();
            let error = match load_unit_model_joint_template(
                root.to_str().unwrap(),
                structure.to_str(),
                "target",
            ) {
                Ok(_) => panic!("A legacy mapping with no skeleton cannot be resolved"),
                Err(error) => error,
            };
            assert!(error.to_ascii_lowercase().contains("nusktb"), "{error}");
            fs::write(&target_jnttbl, bytes).unwrap();
        }

        let source = temp.path().join("staged");
        write_model(&source, "incoming", &["NEW"]);
        let template =
            load_unit_model_joint_template(root.to_str().unwrap(), structure.to_str(), "target")
                .unwrap();
        let plan = template.plan(&["NEW".into()]).unwrap();
        assert!(plan.reserved_ids.is_empty());
        assert_eq!(plan.rows.len(), 1);
        assert_eq!(plan.rows[0].hash_id, 1);
        let staged_jnttbl = source.join("incoming.jnttbl");
        template
            .write_staged(
                &source.join("incoming.nusktb"),
                &staged_jnttbl,
                &[UnitModelJointAssignment {
                    bone_name: "NEW".into(),
                    hash_id: 1,
                }],
            )
            .unwrap();
        let preview = preview_unit_model_model_replacement(
            root.to_str().unwrap(),
            structure.to_str(),
            "target",
            source.to_str().unwrap(),
        )
        .unwrap();
        assert_eq!(preview.compatibility.skeleton.target_bone_count, 0);
        replace_unit_model_model_with_jnttbl(
            root.to_str().unwrap(),
            structure.to_str(),
            "target",
            source.to_str().unwrap(),
            true,
        )
        .unwrap();
        let mut expected = jntt_bytes(1, &[(1, 0)]);
        if original.is_none_or(|bytes| bytes.is_empty()) {
            expected[4..8].copy_from_slice(&1u32.to_le_bytes());
            expected[12..16].copy_from_slice(&0i32.to_le_bytes());
        }
        assert_eq!(fs::read(&target_jnttbl).unwrap(), expected);
    }
}
