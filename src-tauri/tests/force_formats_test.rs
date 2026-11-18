//! Force source fixtures stay outside Git; synthetic rejection checks run everywhere.

#[path = "force_native_bullet_test.rs"]
mod native_bullet_profile;

#[path = "force_bdp_test.rs"]
mod bullet_depiction_profile;

use app_lib::format::{force_container, force_effect, force_model, force_native, force_unit};
use force_unit::{ForceUnitBody, ForceUnitKind};
use std::fs;
use std::path::PathBuf;

fn source_root() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_NZ_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"));
    if root.is_dir() {
        return Some(root);
    }
    assert!(
        std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "Required Force fixtures absent: {}",
        root.display()
    );
    eprintln!("Force external fixtures absent; only synthetic rejection tests run");
    None
}

#[test]
fn rejects_malformed_source_inputs() {
    // Family selection is explicit: an all-zero 16-byte shell header can
    // represent an empty table, so only universally incomplete headers belong here.
    for length in 0..12 {
        let data = vec![0u8; length];
        assert!(force_container::ForceArchive::parse(&data).is_err());
        assert!(force_native::inspect(&data).is_err());
        assert!(force_effect::parse_eidx(&data).is_err());
        assert!(force_effect::parse_ibmb(&data).is_err());
        assert!(force_effect::parse_gxt(&data).is_err());
        assert!(force_effect::parse_br3m(&data).is_err());
        assert!(force_model::parse_force_ndvi(&data).is_err());
        assert!(force_model::parse_force_vbn(&data).is_err());
        for kind in [
            ForceUnitKind::CharacterParam,
            ForceUnitKind::Skill,
            ForceUnitKind::Shell,
            ForceUnitKind::HitGroups,
            ForceUnitKind::Interaction,
            ForceUnitKind::Bullet,
            ForceUnitKind::BulletDepiction,
        ] {
            assert!(force_unit::parse_force_unit(&data, kind).is_err());
        }
    }
    let mut bomb = b"COMP".to_vec();
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());
    bomb.extend_from_slice(&0u32.to_le_bytes());
    assert!(force_container::decode_force_comp(&bomb).is_err());
    let mut bad_count = b"FHM \0\0\x08\0".to_vec();
    bad_count.extend_from_slice(&u32::MAX.to_le_bytes());
    bad_count.extend_from_slice(&0u32.to_le_bytes());
    assert!(force_container::ForceArchive::parse(&bad_count).is_err());
}

#[test]
fn real_nz_archives_models_effects_and_parameter_variants() {
    let Some(root) = source_root() else {
        return;
    };
    for version in ["data_01.00", "data_01.03"] {
        let path = root
            .join(version)
            .join("files/85pack/chr/pack_chr_80boss_39nzng_1.fhm");
        let stored = fs::read(&path).expect("external NZ archive");
        let archive = force_container::ForceArchive::parse(&stored).expect("actual COMP/FHM");
        assert!(archive.was_compressed);
        assert_eq!(archive.decoded_bytes().len(), 11_397_184);
        assert_eq!(archive.root.members.len(), 10);
        let mut meshes = 0;
        let mut vertices = 0;
        let mut maximum_bind_error = 0.0_f32;
        for index in 0..18 {
            let model = force_model::parse_force_ndvi(archive.member_bytes(&[5, index]).unwrap())
                .expect("actual bone-bound NDVI");
            let rig_bytes = archive.member_bytes(&[5, index + 18]).unwrap();
            let rig = force_model::parse_force_vbn(rig_bytes).expect("actual VBN");
            force_model::validate_force_model_binding(&model, &rig).unwrap();
            let worlds = rig.world_matrices_euler_xyz().unwrap();
            for (matrix, bone) in worlds.iter().zip(&rig.bones) {
                for (actual, stored) in matrix
                    .iter()
                    .flatten()
                    .zip(bone.matrix_block_a.iter().flatten())
                {
                    maximum_bind_error = maximum_bind_error.max((actual - stored).abs());
                }
            }
            for group in &model.groups {
                assert_eq!(group.flags, 8);
                for mesh in &group.meshes {
                    meshes += 1;
                    vertices += mesh.positions.len();
                }
            }
            if index == 0 {
                assert_eq!(rig.bones.len(), 115);
                assert_eq!(rig.bones[50].parent_index, Some(70));
                assert_eq!(rig.bones[59].parent_index, Some(71));
                let mut cyclic = rig_bytes.to_vec();
                cyclic[52..56].copy_from_slice(&0u32.to_be_bytes());
                assert!(force_model::parse_force_vbn(&cyclic).is_err());
                assert!(force_model::parse_force_vbn(&rig_bytes[..rig_bytes.len() - 1]).is_err());
            }
        }
        assert_eq!((meshes, vertices), (195, 25_132));
        assert!(
            maximum_bind_error < 0.0001,
            "World/bind matrix disagreement: {maximum_bind_error}"
        );

        let folder = archive.member(&[9]).unwrap().folder.as_ref().unwrap();
        let children: Vec<&[u8]> = (0..folder.members.len())
            .map(|i| archive.member_bytes(&[9, i]).unwrap())
            .collect();
        let index = force_effect::parse_eidx(children[0]).unwrap();
        force_effect::validate_eidx_children(&index, &children).unwrap();
        assert_eq!(
            (
                index.effects.len(),
                index.textures.len(),
                index.models.len()
            ),
            (43, 13, 16)
        );
        let mut effect_paths = std::collections::BTreeSet::new();
        let mut node_count = 0;
        let mut parameter_count = 0;
        let mut node_kinds = std::collections::BTreeMap::new();
        for effect in &index.effects {
            let parsed = force_effect::parse_ibmb(children[effect.child_index as usize]).unwrap();
            node_count += parsed.nodes.len();
            parameter_count += parsed.root_parameters.entries.len();
            for node in &parsed.nodes {
                *node_kinds.entry(node.kind).or_insert(0usize) += 1;
            }
            effect_paths.extend(parsed.resource_paths);
        }
        assert_eq!(effect_paths.len(), 70);
        assert_eq!((node_count, parameter_count), (320, 473));
        assert_eq!(
            node_kinds,
            [(0, 139), (2, 5), (6, 172), (7, 2), (9, 2)].into()
        );
        let mut mips = 0;
        for texture in &index.textures {
            let parsed = force_effect::parse_gxt(children[texture.child_index as usize]).unwrap();
            mips += parsed.textures.iter().map(|t| t.mips.len()).sum::<usize>();
        }
        assert_eq!(mips, 23);
        let (mut effect_vertices, mut effect_triangles) = (0, 0);
        for model in &index.models {
            let parsed = force_effect::parse_br3m(children[model.child_index as usize]).unwrap();
            effect_vertices += parsed.vertices.len();
            effect_triangles += parsed.indices.len() / 3;
        }
        assert_eq!((effect_vertices, effect_triangles), (3398, 4206));
        let cprm = force_unit::parse_force_unit(
            archive.member_bytes(&[2]).unwrap(),
            ForceUnitKind::CharacterParam,
        )
        .unwrap();
        let ForceUnitBody::CharacterParam(table) = cprm.body else {
            panic!("wrong CPRM family")
        };
        assert_eq!(
            (
                table.field_hashes.len(),
                table.value_sets.len(),
                table.reference_hashes.len()
            ),
            (181, 4, 4)
        );
        eprintln!("{version}: 18 model/rig pairs, {meshes} mesh records, {vertices} vertices, max bind error {maximum_bind_error}; 43 IBMB, 13 GXT/23 mips, 16 BR3M/{effect_triangles} triangles");
    }
}

#[test]
fn real_nz_six_parameter_families() {
    let Some(root) = source_root() else {
        return;
    };
    let cases = [
        (
            "41cpm/param_chr_80boss_39nzng_1.cprm",
            ForceUnitKind::CharacterParam,
        ),
        ("41cpm/skill_chr_80boss_39nzng_1.skl", ForceUnitKind::Skill),
        ("41cpm/shell_chr_80boss_39nzng_1.shl", ForceUnitKind::Shell),
        (
            "41cpm/hitgroups_chr_80boss_39nzng_1.hgp",
            ForceUnitKind::HitGroups,
        ),
        (
            "41cpm/intaractionTable_80boss_39nzng.bin",
            ForceUnitKind::Interaction,
        ),
        (
            "42wpm/bullet_chr_80boss_39nzng_1.blt",
            ForceUnitKind::Bullet,
        ),
    ];
    for (path, kind) in cases {
        let bytes = fs::read(root.join(path)).unwrap();
        let parsed = force_unit::parse_force_unit(&bytes, kind).unwrap();
        assert_eq!(parsed.source_bytes(), bytes);
        match parsed.body {
            ForceUnitBody::CharacterParam(t) => {
                assert_eq!((t.field_hashes.len(), t.value_sets.len()), (181, 4))
            }
            ForceUnitBody::Skill(t) => assert_eq!((t.rows.len(), t.field_hashes.len()), (4, 67)),
            ForceUnitBody::Shell(t) => {
                assert_eq!(t.rows.len(), 18);
                assert_eq!(
                    t.row_indices_for_model_hash(0xFACEE49C).collect::<Vec<_>>(),
                    [0]
                );
            }
            ForceUnitBody::HitGroups(t) => {
                assert_eq!((t.groups.len(), t.lane_counts), (9, [8, 1, 0]))
            }
            ForceUnitBody::Interaction(t) => {
                assert_eq!((t.raw_rows.len(), t.field_hashes.len()), (26, 28))
            }
            ForceUnitBody::Bullet(t) => {
                assert_eq!((t.raw_rows.len(), t.row_word_count), (84, 70));
                assert_eq!(t.row_indices_for_key(0xA3B6D83A).collect::<Vec<_>>(), [69]);
                assert_eq!(t.row_indices_for_key(0x77F7E7E5).collect::<Vec<_>>(), [70]);
            }
            ForceUnitBody::BulletDepiction(_) => {
                unreachable!("BDP is a global table covered by bullet_depiction_profile fixtures")
            }
        }
        assert!(force_unit::parse_force_unit(&bytes[..bytes.len() - 1], kind).is_err());
    }
}

#[test]
fn real_nz_native_module_and_callback_tables() {
    let install = PathBuf::from("D:/vita3k/Vita3K/ux0/app/PCSH00195");
    if !install.is_dir() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required native fixtures absent"
        );
        return;
    }
    let cases = [
        (
            "40msc/prx/release/80boss/m2c_mot_80boss_39nzng_1.suprx",
            "m2c_mot_80boss_39nzng_1",
            0x81085188,
            206,
            999,
        ),
        (
            "50ai/unit/prx/release/80boss/m2c_ai_80boss_39nzng_1.suprx",
            "m2c_ai_80boss_39nzng_1",
            0x8103ABB0,
            169,
            771,
        ),
    ];
    for (path, name, table_address, entries, relocations) in cases {
        let bytes = fs::read(install.join(path)).unwrap();
        let module = force_native::inspect(&bytes).expect("actual SELF module");
        assert_eq!(module.module_info.name, name);
        assert_eq!(
            (module.elf_header.machine, module.elf_header.elf_type),
            (40, 0xFE04)
        );
        assert_eq!(
            (
                module.exports.len(),
                module.imports.len(),
                module.relocations.len()
            ),
            (2, 3, relocations)
        );
        assert!(!module.relocations_applied && !module.behavior_analyzed);
        let elf = force_native::reconstruct_self(&bytes).unwrap();
        let parsed_elf = force_native::inspect(&elf).unwrap();
        assert_eq!(parsed_elf.module_info.name, name);
        let callbacks =
            force_native::read_member_pointer_table(&elf, table_address, entries).unwrap();
        assert_eq!(callbacks.len(), entries);
        let mut trailing = bytes.clone();
        trailing.truncate(128);
        assert!(force_native::inspect(&trailing).is_err());
        eprintln!("{name}: 2 export libraries, 3 import libraries, {relocations} relocation records, {} nonzero source callback slots", entries - 1);
    }
}
