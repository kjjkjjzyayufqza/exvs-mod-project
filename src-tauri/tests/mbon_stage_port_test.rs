//! MBON stage port: conversion rules that do not need game files.

use app_lib::mbon::stage_port::info::{
    border_grid, fit_border_frame, placement_csv, placement_csv_with_effects, plan_param_bytes, EffectRow,
    ObjectRow,
};
use app_lib::mbon::stage_port::material::{
    build_matl_pair, surface_of, texture_alpha_is_coverage, MaterialKey, Surface,
};
use app_lib::mbon::stage_port::model::{transform_point, write_model, BuiltMesh, IDENTITY};
use app_lib::mbon::stage_port::stage_list::{add_stage_row, NewStageRow};
use app_lib::mbon::stage_port::texture::{has_alpha_channel, ntp3_to_nutexb};
use app_lib::collision_mesh::{author_collision_shapes, CollisionPrimitive, CollisionSimplifyOptions, CollisionTriMesh};
use app_lib::mbon::stage_port::collision::{mesh_to_hkt, vcl_mesh};
use exvs_mbon::ntp3::Ntp3Texture;
use exvs_mbon::stage::SpawnPlan;
use serde_json::{json, Value};
use ssbh_data::mesh_data::{MeshData, VectorData};
use ssbh_data::modl_data::ModlData;

fn key(surface: Surface, sky: bool) -> MaterialKey {
    MaterialKey {
        texture: "mbon460_1754940a".into(),
        surface,
        double_sided: false,
        sky,
        vertex_opacity: false,
        scroll: None,
    }
}

#[test]
fn nud_blend_factors_pick_a_surface() {
    assert_eq!(surface_of(0, 0, 0), Surface::Opaque);
    assert_eq!(surface_of(0, 0, 2), Surface::Cutout);
    assert_eq!(surface_of(1, 1, 0), Surface::Blend);
    assert_eq!(surface_of(5, 2, 0), Surface::Additive);
    // Destination 3 is One (Smash 4 NUD), additive like 2.
    assert_eq!(surface_of(5, 3, 0), Surface::Additive);
}

/// Shipped OB stage `202stage202`: its material animation reads and writes back byte for byte
/// through ssbh_lib, and a two-key linear translate track encodes exactly like its buffers.
#[test]
fn material_animation_matches_shipped_v12_layout() {
    use app_lib::mbon::stage_port::uv_scroll::track_buffer;
    use ssbh_lib::formats::anim::Anim;
    let path = std::path::Path::new("E:/XB/解包/vs2/bak/001stage/202stage202/base/nusubf/202stage202_base__nust__.nuanmb");
    if !path.is_file() {
        eprintln!("skipped: {} is not present", path.display());
        return;
    }
    let original = std::fs::read(path).unwrap();
    let anim = Anim::from_file(path).unwrap();
    let mut cursor = std::io::Cursor::new(Vec::new());
    anim.write(&mut cursor).unwrap();
    assert_eq!(cursor.into_inner(), original);
    let Anim::V12 { buffers, .. } = &anim else { panic!("202stage202 is not anim v1.2") };
    // Buffer 0: TexcoordTranslate (0, 0) -> (1, -1) over frames 0..3000 (sign bits as shipped).
    assert_eq!(track_buffer(&[(0, [-0.0, 0.0]), (3000, [1.0, -1.0])]), buffers.elements[0].elements);
}

/// MB `cTextureScroll0`: a linear V scroll over 260 frames rises one texture per cycle
/// (unwrapped) and needs two keys; an axis in mode 0 stays still.
#[test]
fn texture_scroll_follows_the_mb_program() {
    use app_lib::mbon::stage_port::uv_scroll::{UvScroll, ANIMATION_FRAMES};
    let properties = |name: &str| -> Option<Vec<f32>> {
        Some(match name {
            "NU_VGM_TROLL0_VAL0" => vec![0.0, 1.0, 0.0, 0.0],
            "NU_VGM_TROLL0_VAL1" => vec![0.0, 260.0, 0.0, 0.0],
            "NU_VGM_TROLL0_VAL2" => vec![0.0, 0.0, 0.0, 0.0],
            "NU_VGM_TROLL0_VAL3" => vec![1.0, 1.0, 0.0, 0.0],
            _ => return None,
        })
    };
    let scroll = UvScroll::from_properties(properties).unwrap().unwrap();
    assert_eq!(scroll.offset_at(0.0), [0.0, 0.0]);
    assert!((scroll.offset_at(130.0)[1] - 0.5).abs() < 1e-6);
    let (keys, tolerance) =
        scroll.translate_keys(app_lib::format::ob_anim_converter::CONVERTER_INITIAL_CAPACITY).unwrap();
    assert_eq!(tolerance, 1.0 / 1024.0);
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[1].0 as u32, ANIMATION_FRAMES);
    assert_eq!(keys[1].1[0], -0.0);
    assert!((keys[1].1[1] - ANIMATION_FRAMES as f32 / 260.0).abs() < 1e-3);
}

#[test]
fn material_flags_tell_coverage_from_mask_alpha() {
    // Heliopolis decal and cutout shaders.
    assert!(texture_alpha_is_coverage(0x1120_0000));
    assert!(texture_alpha_is_coverage(0x1110_1100));
    assert!(texture_alpha_is_coverage(0x1130_0100));
    // Practice outer floor, opaque masked walls, blinking lights, sky.
    assert!(!texture_alpha_is_coverage(0x1144_0000));
    assert!(!texture_alpha_is_coverage(0x1141_0000));
    assert!(!texture_alpha_is_coverage(0x1171_0100));
    assert!(!texture_alpha_is_coverage(0x1100_0000));
}

#[test]
fn material_recipes_pick_the_shipped_shaders() {
    let materials = vec![
        ("a".to_string(), key(Surface::Opaque, false)),
        ("b".to_string(), key(Surface::Blend, false)),
        ("c".to_string(), key(Surface::Opaque, true)),
        ("d".to_string(), key(Surface::Additive, true)),
    ];
    let (nust, maya) = build_matl_pair(&materials).unwrap();
    let shaders: Vec<&str> = nust.entries.iter().map(|entry| entry.shader_label.as_str()).collect();
    assert_eq!(
        shaders,
        ["vstgStandard_VertexColor", "vsngTransparent_BeforeEffect", "vsngSkydome", "vsngSkyTransparent"]
    );
    assert_eq!(nust.entries[0].textures[0].data, "../../textures/mbon460_1754940a");
    assert!(maya.entries.iter().all(|entry| entry.shader_label.is_empty()));
    assert_eq!(maya.entries[3].textures[0].data, "../../textures/mbon460_1754940a");
    let value = serde_json::to_value(&nust).unwrap();
    assert_eq!(value["entries"][3]["blend_states"][0]["data"]["destination_color"], "One");
    let receives_shadow = |entry: &Value| {
        entry["booleans"]
            .as_array()
            .unwrap()
            .iter()
            .any(|flag| flag["param_id"] == "ReceiveShadow" && flag["data"] == true)
    };
    assert!(receives_shadow(&value["entries"][0]), "opaque field geometry receives shadows");
    assert!(!receives_shadow(&value["entries"][2]), "the sky keeps the shipped sky parameters");
}

#[test]
fn cutouts_alpha_test_in_the_opaque_pass() {
    let (nust, _) = build_matl_pair(&[("a".to_string(), key(Surface::Cutout, false))]).unwrap();
    let value = serde_json::to_value(&nust).unwrap();
    let entry = &value["entries"][0];
    assert_eq!(entry["shader_label"], "vstgStandard_VertexColor");
    assert!(entry["blend_states"].as_array().unwrap().is_empty());
    assert!(entry["booleans"]
        .as_array()
        .unwrap()
        .iter()
        .any(|flag| flag["param_id"] == "EnableTransparency" && flag["data"] == true));
}

#[test]
fn border_frame_follows_the_wall_extent() {
    // Shipped stages: a 1000-unit wall with grid 6 (frame 200 * (6 - 1)).
    assert_eq!(border_grid(1000.0).unwrap(), 6);
    assert_eq!(border_grid(3179.0).unwrap(), 17);
    assert!(border_grid(6000.0).is_err());
    let dir = std::env::temp_dir().join(format!("border_frame_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("graphic_param.csv"),
        "a,1\r\nborder_able,1\r\nborder_grid_num_x,6\r\nborder_grid_num_y,6\r\n\r\n",
    )
    .unwrap();
    fit_border_frame(&dir, 3179.0, 1222.0).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("graphic_param.csv")).unwrap(),
        "a,1\r\nborder_able,1\r\nborder_grid_num_x,17\r\nborder_grid_num_y,7\r\n\r\n"
    );
    std::fs::write(dir.join("graphic_param.csv"), "a,1\r\nborder_grid_num_x,6\r\n").unwrap();
    assert!(fit_border_frame(&dir, 1000.0, 1000.0).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

fn texture(format: u8, width: u16, height: u16, data: Vec<u8>) -> Ntp3Texture {
    Ntp3Texture {
        format,
        width,
        height,
        mip_sizes: vec![data.len() as u32],
        texture_id: 0x1754_940A,
        cube_map: false,
        data,
    }
}

fn mip_table_total(nutexb: &nutexb::NutexbFile) -> u32 {
    nutexb.layer_mipmaps.iter().flat_map(|layer| &layer.mipmap_sizes).sum()
}

#[test]
fn dxt1_blocks_are_copied_as_bc1_srgb() {
    let block = vec![0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
    let nutexb = ntp3_to_nutexb(&texture(0, 4, 4, block.clone()), "mbon_test_col", false).unwrap();
    assert_eq!(nutexb.footer.image_format, nutexb::NutexbFormat::BC1Srgb);
    assert_eq!(nutexb.footer.width, 4);
    assert_eq!(nutexb.footer.unk3, 0, "unswizzled like shipped Over Boost textures");
    assert_eq!(nutexb.data, block);
}

#[test]
fn argb_and_ramp_pixels_become_rgba() {
    for format in [14, 17] {
        let nutexb = ntp3_to_nutexb(&texture(format, 1, 1, vec![0x80, 0x10, 0x20, 0x30]), "argb", false).unwrap();
        assert_eq!(nutexb.footer.image_format, nutexb::NutexbFormat::R8G8B8A8Srgb);
        assert_eq!(nutexb.data, vec![0x10, 0x20, 0x30, 0x80]);
    }
}

#[test]
fn padded_small_mips_are_cut_to_block_size() {
    // 8x8 DXT1: 32-byte base level, then 4x4 / 2x2 / 1x1 each padded to 16 bytes.
    let mut padded = texture(0, 8, 8, (0..80).map(|byte| byte as u8).collect());
    padded.mip_sizes = vec![32, 16, 16, 16];
    let nutexb = ntp3_to_nutexb(&padded, "padded", false).unwrap();
    assert_eq!(nutexb.footer.mipmap_count, 4);
    assert_eq!(nutexb.data.len(), 32 + 8 + 8 + 8);
    assert_eq!(mip_table_total(&nutexb) as usize, nutexb.data.len());
    assert_eq!(&nutexb.data[32..40], &padded.data[32..40]);
    assert_eq!(&nutexb.data[40..48], &padded.data[48..56]);
}

#[test]
fn non_square_chains_use_4x4_blocks() {
    // 64x16 DXT1 with 5 mips: 512 + 128 + 32 + 16 (8x2) + 8 (4x1) = 696 bytes.
    let mut wide = texture(0, 64, 16, vec![0xAB; 696]);
    wide.mip_sizes = vec![512, 128, 32, 16, 8];
    let nutexb = ntp3_to_nutexb(&wide, "wide", false).unwrap();
    assert_eq!(nutexb.data.len(), 696);
    assert_eq!(mip_table_total(&nutexb), 696);
}

#[test]
fn cube_maps_and_short_payloads_are_rejected() {
    let mut cube = texture(2, 4, 4, vec![0; 96]);
    cube.cube_map = true;
    assert!(ntp3_to_nutexb(&cube, "cube", false).is_err());
    assert!(ntp3_to_nutexb(&texture(0, 8, 8, vec![0; 8]), "short", false).is_err());
}

#[test]
fn opaque_variants_keep_color_and_force_alpha() {
    // One DXT5 block: alpha endpoints 0x10 / 0x80 with mixed indices, then a color block.
    let block: Vec<u8> = vec![
        0x10, 0x80, 0x24, 0x92, 0x49, 0x24, 0x92, 0x49, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0,
    ];
    let kept = ntp3_to_nutexb(&texture(2, 4, 4, block.clone()), "keep", false).unwrap();
    assert_eq!(kept.data, block);
    let opaque = ntp3_to_nutexb(&texture(2, 4, 4, block.clone()), "opaque", true).unwrap();
    assert_eq!(&opaque.data[..8], &[0xFF, 0xFF, 0, 0, 0, 0, 0, 0]);
    assert_eq!(&opaque.data[8..], &block[8..]);

    let argb = ntp3_to_nutexb(&texture(14, 1, 1, vec![0x20, 0x10, 0x20, 0x30]), "argb", true).unwrap();
    assert_eq!(argb.data, vec![0x10, 0x20, 0x30, 0xFF]);

    assert!(has_alpha_channel(&texture(2, 4, 4, block)));
    assert!(!has_alpha_channel(&texture(0, 4, 4, vec![0; 8])));
}

#[test]
fn plan_param_matches_the_shipped_layout() {
    let plan = SpawnPlan {
        header: [0; 3],
        spawn_pairs: vec![[0.0, 400.0, 100.0, 1.0, 0.0, 400.0, -100.0, 1.0]],
        respawn_points: vec![[0.0, 400.0, 0.0]; 21],
        markers: vec![([200.0, 50.0, 0.0], 1), ([-200.0, 50.0, 0.0], 5)],
        limits: vec![1000.0f32.to_bits()],
    };
    let bytes = plan_param_bytes(&plan).unwrap();
    assert_eq!(bytes.len(), 456, "same size as the shipped 0x16F73C97 plan_param");
    assert_eq!(&bytes[..16], &[0xA9, 0xB8, 0xAC, 0xAF, 1, 0, 0, 0, 2, 0, 0, 0, 21, 0, 0, 0]);
    assert_eq!(u64::from_le_bytes(bytes[0x28..0x30].try_into().unwrap()), 0x78);
    assert_eq!(f32::from_le_bytes(bytes[0x30..0x34].try_into().unwrap()), 1000.0);
    assert_eq!(f32::from_le_bytes(bytes[0x58..0x5C].try_into().unwrap()), 200.0);
    let bad = SpawnPlan {
        limits: Vec::new(),
        ..plan
    };
    assert!(plan_param_bytes(&bad).is_err());
}

#[test]
fn placement_rows_follow_the_shipped_column_order() {
    let text = placement_csv(
        1,
        &[ObjectRow {
            object_number: 0,
            position: [300.0, 0.0, -300.0],
            rotation: [0.0, 90.0, 0.0],
            cast_shadow: true,
        }],
    );
    let lines: Vec<&str> = text.split("\r\n").collect();
    assert!(lines[0].starts_with("VDK_TYPE,SKY,"));
    assert!(lines[0].ends_with("VDK_OBJECTNUMBER,1"));
    assert!(lines[1].starts_with("VDK_TYPE,OBJECT,VDK_INITIAL_SPAWN,TRUE,VDK_POSITION_X,300.0,"));
    assert!(lines[1].ends_with("VDK_HITPOINT,UNBREAKABLE,VDK_SHADOW_CAST,TRUE"));
}

#[test]
fn effect_rows_follow_the_shipped_column_order() {
    let text = placement_csv_with_effects(
        0,
        &[],
        &[EffectRow {
            effect_id: "EFF_210STAGE210_SNOW_001".into(),
            position: [445.5, 121.0, 57.25],
            rotation: [0.0, 90.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }],
    );
    let lines: Vec<&str> = text.split("\r\n").collect();
    assert_eq!(lines.len(), 3, "SKY row, EFFECT row, trailing CRLF");
    // Column order of the shipped 210stage210 row (without its optional DRAW_REQUEST_DARK).
    assert_eq!(
        lines[1],
        "VDK_TYPE,EFFECT,VDK_INITIAL_SPAWN,TRUE,VDK_POSITION_X,445.5,VDK_POSITION_Y,121.0,\
         VDK_POSITION_Z,57.25,VDK_ROTATION_X,0.0,VDK_ROTATION_Y,90.0,VDK_ROTATION_Z,0.0,\
         VDK_PLACEMENT_NAME,,VDK_PROGRAMID,0,VDK_EFFECT_ID,EFF_210STAGE210_SNOW_001,\
         VDK_EFFECT_TIME_OFFSET,0,VDK_SCALE_X,1.0,VDK_SCALE_Y,1.0,VDK_SCALE_Z,1.0,\
         VDK_SE_ID,__NULL__,VDK_SE_TIME_OFFSET,0"
    );
}

fn stage_list() -> Value {
    json!({
        "header": {"entryCount": 2},
        "entryIds": [10, 30],
        "entries": [
            {"entryId": 10, "name": "a", "fileName": 100, "selectOrderDefault": 3, "selectOrderAlt": 7, "vsSD": 5},
            {"entryId": 30, "name": "b", "fileName": 300, "selectOrderDefault": 9, "selectOrderAlt": 2, "vsSD": 6}
        ]
    })
}

#[test]
fn stage_row_clones_the_template_and_keeps_ids_sorted() {
    let row = NewStageRow {
        template_entry_id: 30,
        entry_id: 20,
        name: "MBON".into(),
        file_name: 200,
    };
    let (updated, report) = add_stage_row(&stage_list(), &row).unwrap();
    assert_eq!(updated["entryIds"], json!([10, 20, 30]));
    assert_eq!(updated["header"]["entryCount"], 3);
    let added = &updated["entries"][1];
    assert_eq!(added["vsSD"], 6);
    assert_eq!(added["fileName"], 200);
    assert_eq!(report.select_order_default, 10);
    assert_eq!(report.select_order_alt, 8);
}

#[test]
fn stage_row_rejects_duplicate_ids_and_packs() {
    let duplicate_id = NewStageRow {
        template_entry_id: 10,
        entry_id: 30,
        name: "x".into(),
        file_name: 1,
    };
    assert!(add_stage_row(&stage_list(), &duplicate_id).is_err());
    let duplicate_pack = NewStageRow {
        template_entry_id: 10,
        entry_id: 40,
        name: "x".into(),
        file_name: 300,
    };
    assert!(add_stage_row(&stage_list(), &duplicate_pack).is_err());
}

#[test]
fn row_matrices_keep_translation_in_the_last_row() {
    let bind = [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [5.0, 0.0, 0.0, 1.0]];
    assert_eq!(transform_point(&bind, [1.0, 0.0, 0.0]), [5.0, 0.0, -1.0]);
    assert_eq!(transform_point(&IDENTITY, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
}

/// Four walls and a ceiling of a ±500 box, every face wound to face the inside
/// (the MBON `wall_vcl` layout).
fn inward_box() -> CollisionTriMesh {
    let (s, low, high) = (500.0, -300.0, 500.0);
    let vertices = vec![
        [-s, low, -s], [s, low, -s], [s, low, s], [-s, low, s],
        [-s, high, -s], [s, high, -s], [s, high, s], [-s, high, s],
    ];
    let quads: [[u32; 4]; 5] = [
        [0, 1, 5, 4], // z = -s, faces +z
        [1, 2, 6, 5], // x = +s, faces -x
        [2, 3, 7, 6], // z = +s, faces -z
        [3, 0, 4, 7], // x = -s, faces +x
        [4, 5, 6, 7], // ceiling, faces -y
    ];
    let indices = quads
        .iter()
        .flat_map(|&[a, b, c, d]| [a, b, c, a, c, d])
        .collect();
    CollisionTriMesh { vertices, indices }
}

#[test]
fn authored_walls_keep_facing_inward() {
    let mesh = inward_box();
    let authored = author_collision_shapes(&mesh, &CollisionSimplifyOptions::default()).unwrap();
    let mut faces = 0;
    for shape in &authored.shapes {
        for primitive in &shape.primitives {
            let [a, b, c, _] = match primitive {
                CollisionPrimitive::Triangle([a, b, c]) => [*a, *b, *c, *c],
                CollisionPrimitive::Quad(indices) => *indices,
            };
            let [pa, pb, pc] = [a, b, c].map(|index| shape.vertices[index as usize]);
            let e1 = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let e2 = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
            let normal = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            let centre = [(pa[0] + pb[0] + pc[0]) / 3.0, (pa[1] + pb[1] + pc[1]) / 3.0, (pa[2] + pb[2] + pc[2]) / 3.0];
            // Inward means pointing back towards the box axis / below the ceiling.
            let towards_inside = [-centre[0], 100.0 - centre[1], -centre[2]];
            let facing = normal[0] * towards_inside[0] + normal[1] * towards_inside[1] + normal[2] * towards_inside[2];
            assert!(facing > 0.0, "primitive {primitive:?} at {centre:?} faces outward");
            faces += 1;
        }
    }
    assert!(faces >= 5, "every wall and the ceiling survive ({faces} primitives)");
}

#[test]
fn empty_collision_is_rejected_before_havok() {
    let mesh = vcl_mesh(&[]).unwrap();
    assert!(mesh_to_hkt(&mesh, "unused.exe").is_err());
}

fn vector3(data: &VectorData) -> Vec<[f32; 3]> {
    match data {
        VectorData::Vector3(values) => values.iter().map(|value| value.to_array()).collect(),
        other => panic!("expected Vector3, got {other:?}"),
    }
}

#[test]
fn sky_meshes_use_the_shipped_sky_layers() {
    let dir = tempfile::tempdir().unwrap();
    let dome = BuiltMesh {
        name: "sky005_sky_01_0".into(),
        positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        colors: vec![[1.0; 4]; 3],
        indices: vec![0, 1, 2],
        material: Some(key(Surface::Opaque, true)),
    };
    let cap = BuiltMesh {
        name: "sky006_cap_0".into(),
        material: Some(key(Surface::Blend, true)),
        ..dome.clone()
    };
    let floor = BuiltMesh {
        name: "bf001_floor_0".into(),
        material: Some(key(Surface::Opaque, false)),
        ..dome.clone()
    };
    write_model(dir.path(), "mbon_test_sky", "mbon_test_sky", &[dome, cap, floor]).unwrap();
    let mesh = MeshData::from_file(dir.path().join("mbon_test_sky__maya__.numshb")).unwrap();
    let flags: Vec<(i32, bool, bool)> = mesh
        .objects
        .iter()
        .map(|object| (object.sort_bias, object.disable_depth_test, object.disable_depth_write))
        .collect();
    assert_eq!(flags, [(510, true, false), (610, true, false), (0, false, false)]);
}

#[test]
fn written_model_reads_back_with_shipped_layout() {
    let dir = tempfile::tempdir().unwrap();
    let quad = BuiltMesh {
        name: "bf001_floor_0".into(),
        positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        colors: vec![[1.0; 4]; 4],
        indices: vec![0, 2, 1, 1, 2, 3],
        material: Some(key(Surface::Opaque, false)),
    };
    let untextured = BuiltMesh {
        name: "bf001_floor_1".into(),
        material: None,
        ..quad.clone()
    };
    let written = write_model(dir.path(), "mbon_test_base", "mbon_test_base", &[quad, untextured]).unwrap();
    assert_eq!(written.meshes, 1, "meshes without a color texture are dropped");
    assert!(written.notes.is_empty());
    for suffix in [
        ".numdlb",
        "__maya__.numshb",
        "__maya__.nusktb",
        "__maya__.numatb",
        "__nust__.numatb",
        ".jnttbl",
    ] {
        assert!(dir.path().join(format!("mbon_test_base{suffix}")).is_file(), "{suffix}");
    }
    let modl = ModlData::from_file(dir.path().join("mbon_test_base.numdlb")).unwrap();
    assert_eq!((modl.major_version, modl.minor_version), (1, 7));
    assert_eq!(modl.mesh_file_name, "nusubf/mbon_test_base__maya__.numshb");
    assert_eq!(modl.entries[0].material_label, "mbon_test_base_m000");
    let mesh = MeshData::from_file(dir.path().join("mbon_test_base__maya__.numshb")).unwrap();
    let object = &mesh.objects[0];
    let names: Vec<&str> = object
        .texture_coordinates
        .iter()
        .chain(&object.color_sets)
        .map(|attribute| attribute.name.as_str())
        .collect();
    assert_eq!(names, ["TextureCoordinate0", "HalfFloat2_0", "colorSet0", "colorSet1"]);
    let normals = vector3(&object.normals[0].data);
    let tangents = vector3(&object.tangents[0].data);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for (normal, tangent) in normals.iter().zip(&tangents) {
        assert!(dot(*normal, *tangent).abs() < 1e-3, "tangent is orthogonal to the normal");
        assert!((dot(*tangent, *tangent) - 1.0).abs() < 1e-3, "tangent is unit length");
    }
}

/// An anim v1.2 clip of one track whose properties hold buffers of these sizes.
fn clip_with_buffers(sizes: &[usize]) -> ssbh_lib::formats::anim::Anim {
    use ssbh_lib::formats::anim::{Anim, Property, TrackTypeV1, TrackV1};
    Anim::V12 {
        name: "clip".into(),
        unk1: 1.0,
        final_frame_index: 60.0,
        unk2: 59.0,
        unk3: 0.0,
        tracks: vec![TrackV1 {
            name: "bone".into(),
            track_type: TrackTypeV1::Transform,
            properties: (0..sizes.len())
                .map(|i| Property { name: "p".into(), buffer_index: i as u64 })
                .collect::<Vec<_>>()
                .into(),
        }]
        .into(),
        buffers: sizes
            .iter()
            .map(|&size| ssbh_lib::SsbhByteBuffer::from_vec(vec![0; size]))
            .collect::<Vec<_>>()
            .into(),
    }
}

/// OB `Anim_ConvertSsbhV12` (0x14024C680): 0x4000-byte start, one doubling per property.
#[test]
fn converter_buffer_growth_matches_the_game() {
    use app_lib::format::ob_anim_converter::{check_converter_capacity, CONVERTER_INITIAL_CAPACITY};
    // Any property up to the initial capacity fits after whatever precedes it.
    let full = CONVERTER_INITIAL_CAPACITY;
    assert!(check_converter_capacity(&clip_with_buffers(&[6, 16, full, full, full, 6])).is_ok());
    // The 1,700-frame Heliopolis ship clip (plays in game): 30,612-byte rotation curve after 24 bytes.
    assert_eq!(check_converter_capacity(&clip_with_buffers(&[6, 16, 30_612, 23_812, 6])), Ok(2_132));
    // The 7,000-frame Capital Territory clip (crashed at 0x14024CEA2): 126,012-byte rotation curve.
    let error = check_converter_capacity(&clip_with_buffers(&[6, 16, 126_012, 98_012, 6])).unwrap_err();
    assert!(error.contains("126012 bytes at offset 24"), "{error}");
}

#[test]
fn converter_budget_room_is_what_one_doubling_holds() {
    use app_lib::format::ob_anim_converter::ConverterBudget;
    let mut budget = ConverterBudget::default();
    budget.push(6).unwrap();
    budget.push(16).unwrap();
    // 24 bytes used of 0x4000: a curve may end at 0x8000.
    assert_eq!(budget.room(), 0x8000 - 24);
    let mut full = budget;
    assert!(full.push(0x8000 - 24).is_ok());
    assert!(budget.push(0x8000 - 23).is_err());
}

#[test]
fn linear_keys_keep_lines_turns_and_steps() {
    use app_lib::mbon::stage_port::linear_keys::reduce;
    let line: Vec<[f32; 2]> = (0..=36_000).map(|f| [-(f as f32) / 260.0, f as f32 / 512.0]).collect();
    assert_eq!(reduce(&line, 1.0 / 1024.0).unwrap(), vec![0, 36_000]);
    let triangle: Vec<[f32; 2]> = (0..=8).map(|f| [(f.min(8 - f)) as f32 * 0.25, 0.0]).collect();
    assert_eq!(reduce(&triangle, 1.0 / 1024.0).unwrap(), vec![0, 4, 8]);
    let step: Vec<[f32; 2]> = (0..=5).map(|f| [0.0, if f < 3 { 0.0 } else { 1.0 }]).collect();
    assert_eq!(reduce(&step, 1.0 / 1024.0).unwrap(), vec![0, 2, 3, 5]);
}

#[test]
fn linear_keys_keep_every_dropped_frame_within_tolerance() {
    use app_lib::mbon::stage_port::linear_keys::reduce;
    let wave: Vec<[f32; 3]> = (0..2_000)
        .map(|f| {
            let t = f as f32 / 60.0;
            [t.sin() * 40.0, (t * 0.3).cos() * 12.0, t * 3.0]
        })
        .collect();
    let tolerance = 0.05;
    let keys = reduce(&wave, tolerance).unwrap();
    assert!(keys.len() < wave.len() / 4, "{} keys", keys.len());
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for f in a..=b {
            let ratio = (f - a) as f32 / (b - a) as f32;
            for c in 0..3 {
                let value = wave[a][c] + (wave[b][c] - wave[a][c]) * ratio;
                assert!((value - wave[f][c]).abs() <= tolerance * 1.001, "frame {f} component {c}");
            }
        }
    }
}

#[test]
fn a_dense_staircase_is_coarsened_to_fit_the_converter() {
    use app_lib::format::ob_anim_converter::CONVERTER_INITIAL_CAPACITY;
    use app_lib::mbon::stage_port::linear_keys::{keyed_curve_len, reduce_within_limit};
    // A scroll stepping 1/64 every 1.5 frames over 36,001 frames (MB Brussels water).
    let stairs: Vec<[f32; 2]> = (0..=36_000).map(|f| [-((f as f32) / 1.5).floor() / 64.0, 0.0]).collect();
    let (keys, tolerance) = reduce_within_limit(&stairs, 1.0 / 1024.0, CONVERTER_INITIAL_CAPACITY).unwrap();
    assert!(keyed_curve_len(keys.len(), 2) <= CONVERTER_INITIAL_CAPACITY);
    assert!(tolerance > 1.0 / 1024.0 && tolerance <= 1.0 / 64.0, "{tolerance}");
}
