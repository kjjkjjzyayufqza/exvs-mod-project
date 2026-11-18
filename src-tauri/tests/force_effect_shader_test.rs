//! Source binaries remain external. Numeric native oracles live in local-note.

use app_lib::format::force_effect_shader::*;
use serde_json::Value;
use std::{fs, path::PathBuf};

fn fixture(path: PathBuf) -> Option<Vec<u8>> {
    if path.is_file() { return Some(fs::read(path).unwrap()); }
    assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "Required fixture is missing: {}", path.display());
    None
}

fn evidence(name: &str) -> Option<Value> {
    fixture(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../local-note/force-nz999-port/evidence").join(name))
        .map(|bytes| serde_json::from_slice(&bytes).unwrap())
}

fn layout() -> ForceShaderCatalogLayout {
    ForceShaderCatalogLayout { key_count: 3588, vertex_key_table: 0x8162_8BC0,
        fragment_key_table: 0x8162_C3D0, vertex_name_table: 0x8162_FBE0,
        vertex_count: 176, fragment_name_table: 0x8162_FEA0, fragment_count: 768 }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn elf_fixture_offset(bytes: &[u8], address: u32) -> usize {
    let table = word(bytes, 28) as usize;
    let count = u16::from_le_bytes(bytes[44..46].try_into().unwrap()) as usize;
    for index in 0..count {
        let at = table + index * 32;
        let start = word(bytes, at + 8);
        if word(bytes, at) == 1 && address >= start && address - start < word(bytes, at + 16) {
            return word(bytes, at + 4) as usize + (address - start) as usize;
        }
    }
    panic!("Fixture address is not file-backed");
}

#[test]
fn catalog_resolves_all_native_ids_to_actual_source_programs() {
    let source = std::env::var_os("FORCE_SHADER_ELF").map(PathBuf::from).unwrap_or_else(||
        PathBuf::from("E:/research/gvg_force_research/work/20261018-force-stage/ida/force_origin.elf"));
    let Some(bytes) = fixture(source) else { return; };
    let Some(keys) = evidence("shader-native-program-key-tables.json") else { return; };
    let Some(names) = evidence("shader-native-program-name-tables.json") else { return; };
    let catalog = parse_force_shader_catalog(&bytes, layout()).unwrap();
    assert_eq!((catalog.vertex_names.len(), catalog.fragment_names.len(), catalog.key_pairs.len()), (176, 768, 3588));
    for entry in keys["entries"].as_array().unwrap() {
        let key = entry["key"].as_u64().unwrap() as usize;
        let pair = catalog.resolve(key).unwrap();
        assert_eq!(u64::from(pair.vertex_id), entry["vertex_id"].as_u64().unwrap());
        assert_eq!(u64::from(pair.fragment_id), entry["fragment_id"].as_u64().unwrap());
        assert_eq!(pair.vertex_basename, names["vertex"][pair.vertex_id as usize]["basename"].as_str().unwrap());
        assert_eq!(pair.fragment_basename, names["fragment"][pair.fragment_id as usize]["basename"].as_str().unwrap());
    }
    assert_eq!(catalog.resolve(1536).unwrap().fragment_basename, "MDLC");
    assert_eq!(catalog.resolve(1792).unwrap().fragment_basename, "MDLCT1");
    assert!(catalog.resolve(3588).is_err());
    let mut wrong_id = bytes.clone();
    let at = elf_fixture_offset(&bytes, layout().fragment_key_table);
    wrong_id[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(parse_force_shader_catalog(&wrong_id, layout()).is_err());
    let mut wrong_name = bytes.clone();
    let pointer = word(&bytes, elf_fixture_offset(&bytes, layout().fragment_name_table));
    wrong_name[elf_fixture_offset(&bytes, pointer)] = b'/';
    assert!(parse_force_shader_catalog(&wrong_name, layout()).is_err());
    assert!(parse_force_shader_catalog(&bytes[..64], layout()).is_err());
    eprintln!("3,588 native keys / 176 vertex names / 768 fragment names match independent ELF evidence");
}

#[test]
fn model_key_matches_original_arm_branch_and_arithmetic() {
    let Some(oracle) = evidence("shader-native-key-oracle.json") else { return; };
    assert_eq!(oracle["source_sha256"], "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337");
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 640);
    for case in cases {
        let mut record = vec![0; 1936];
        for (offset, value) in case["words"].as_object().unwrap() {
            let at = offset.parse::<usize>().unwrap();
            record[at..at + 4].copy_from_slice(&(value.as_u64().unwrap() as u32).to_le_bytes());
        }
        for (offset, value) in case["flags"].as_object().unwrap() {
            record[offset.parse::<usize>().unwrap()] = value.as_u64().unwrap() as u8;
        }
        let key = force_model_shader_key(&record, case["has_primary_texture"].as_bool().unwrap()).unwrap();
        assert_eq!(key as u64, case["native_key"].as_u64().unwrap());
    }
    assert!(force_model_shader_key(&[0; 16], false).is_err());
    eprintln!("640 original ARM model-shader key samples match Rust");
}

#[test]
fn all_native_fragment_families_have_verified_blend_kernel_tails() {
    let Some(survey) = evidence("shader-corpus-sop2m-survey.json") else { return; };
    let root = std::env::var_os("FORCE_SHADER_DIRECTORY").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包/shader"));
    if !root.is_dir() {
        assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none());
        return;
    }
    let formulas = [ForceRgbBlend::SourceAlpha, ForceRgbBlend::SourceAlphaAdd,
        ForceRgbBlend::DestinationFade, ForceRgbBlend::Add,
        ForceRgbBlend::InverseSourceMultiply, ForceRgbBlend::Exclusion];
    let mut total = 0;
    let mut kernels = 0;
    for family in survey["families"].as_array().unwrap() {
        assert!(family["problems"].as_array().unwrap().is_empty());
        let bytes = fs::read(root.join(format!("{}.pp", family["basename"].as_str().unwrap()))).unwrap();
        let pack = parse_force_fragment_pack(&bytes).unwrap();
        assert_eq!(pack.programs.len(), 28);
        for (index, program) in pack.programs.iter().enumerate() {
            let raw = &family["programs"][index];
            assert_eq!(program.primary_instruction_count as u64, raw["instructions"].as_u64().unwrap());
            let variant = index % 14 / 2;
            let selected = pack.select(variant as u32, (index % 2) as u8, index >= 14).unwrap();
            assert_eq!(selected.index, index);
            if variant == 0 { assert!(program.blend_tail.is_none()); }
            else {
                let tail = program.blend_tail.as_ref().unwrap_or_else(|| panic!("{} program {index}", family["basename"]));
                assert_eq!(tail.rgb, formulas[variant - 1]);
                assert_eq!(tail.output_lane as usize, index % 2);
                assert!(tail.preserves_destination_register_alpha);
                kernels += 1;
            }
            total += 1;
        }
        assert!(pack.select(7, 0, false).is_err());
        assert!(pack.select(0, 2, false).is_err());
    }
    assert_eq!((total, kernels), (21_504, 18_432));
    let bytes = fs::read(root.join("C.pp")).unwrap();
    let mut trailing = bytes.clone(); trailing.push(0);
    assert!(parse_force_fragment_pack(&trailing).is_err());
    assert!(parse_force_fragment_pack(&bytes[..bytes.len() - 1]).is_err());
    let parsed = parse_force_fragment_pack(&bytes).unwrap();
    let p = &parsed.programs[2];
    let mut predicated = bytes.clone();
    let at = p.offset + p.primary_offset + p.blend_tail.as_ref().unwrap().instruction_index * 8;
    predicated[at + 7] |= 2; // SOP2M predicate, not its RGB factor selectors.
    assert!(parse_force_fragment_pack(&predicated).unwrap().programs[2].blend_tail.is_none());
    assert_eq!(force_ob_rgb_blend_candidate(ForceRgbBlend::SourceAlpha).unwrap().blend_state, 1);
    assert_eq!(force_ob_rgb_blend_candidate(ForceRgbBlend::SourceAlphaAdd).unwrap().blend_state, 2);
    assert!(force_ob_rgb_blend_candidate(ForceRgbBlend::Exclusion).is_none());
    eprintln!("768 native fragment families / 21,504 programs / 18,432 blend tails match independent opcode survey");
}

#[test]
fn model_packets_match_original_arm_color_and_matrix_consumers() {
    let Some(oracle) = evidence("shader-native-model-input-oracle.json") else { return; };
    let Some(descriptors) = evidence("shader-native-uniform-descriptor-oracle.json") else { return; };
    let vertex = &descriptors["stages"][0];
    let fragment = &descriptors["stages"][1];
    assert_eq!((vertex["buffer_bytes"].as_u64(), fragment["buffer_bytes"].as_u64()), (Some(464), Some(160)));
    for (name, offset) in [("WorldMatrix", 128), ("Tex1Matrix", 192), ("Tex2Matrix", 256), ("DiffuseColor", 336)] {
        let descriptor = vertex["descriptors"].as_array().unwrap().iter().find(|entry| entry["name"] == name).unwrap();
        assert_eq!(descriptor["standard_buffer_offset"], offset);
    }
    assert_eq!(fragment["descriptors"][1]["name"], "ColorScale");
    assert_eq!(fragment["descriptors"][1]["standard_buffer_offset"], 64);
    let matrices = oracle["matrices"].as_array().unwrap();
    let colors = oracle["colors"].as_array().unwrap();
    assert_eq!((matrices.len(), colors.len()), (8, 256));
    for (index, color) in colors.iter().enumerate() {
        let raw = color["material_color_raw"].as_u64().unwrap() as u32;
        let rgba = force_material_rgba(raw);
        for component in 0..4 {
            assert_eq!(u64::from(rgba[component].to_bits()), color["native_rgba_bits"][component].as_u64().unwrap());
        }
        let mut packet = vec![0; 212];
        for matrix in 0..3 {
            let source = &matrices[(index + matrix) % matrices.len()]["source_bits"];
            for component in 0..16 {
                let at = matrix * 64 + component * 4;
                packet[at..at + 4].copy_from_slice(&(source[component].as_u64().unwrap() as u32).to_le_bytes());
            }
        }
        for component in 0..4 {
            packet[192 + component * 4..196 + component * 4].copy_from_slice(&rgba[component].to_le_bytes());
        }
        packet[208..212].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        let mut parameters = vec![0; 160];
        for (component, value) in [1051260355u32, 1051260355, 1051260355, 0x3F80_0000].into_iter().enumerate() {
            parameters[64 + component * 4..68 + component * 4].copy_from_slice(&value.to_le_bytes());
        }
        let inputs = decode_force_model_shader_inputs(&packet, raw, &parameters).unwrap();
        for (matrix, actual) in [inputs.world_matrix, inputs.texture_matrices[0], inputs.texture_matrices[1]].iter().enumerate() {
            let expected = &matrices[(index + matrix) % matrices.len()]["native_uniform_bits"];
            for component in 0..16 { assert_eq!(u64::from(actual[component].to_bits()), expected[component].as_u64().unwrap()); }
        }
        assert_eq!(inputs.auxiliary_word, 0x1234_5678);
        assert_eq!(inputs.particle_tint, rgba);
        assert_eq!(inputs.fragment_color_scale[0].to_bits(), 1051260355);
        assert_eq!(inputs.fragment_color_scale[3], 1.0);
        assert!(decode_force_model_shader_inputs(&packet[..211], raw, &parameters).is_err());
        packet[192..196].copy_from_slice(&1.5f32.to_le_bytes());
        assert!(decode_force_model_shader_inputs(&packet, raw, &parameters).is_err());
    }
    eprintln!("256 material colors / 8 matrices match original ARM; native descriptors bind World/Tex1/Tex2/Diffuse/ColorScale");
}

#[test]
fn model_color_product_lowers_through_actual_ob_writer_without_alpha_squaring() {
    use app_lib::{ale_port::efx::{Block, Curve, EfxFile, Slot, TYPE_EMITTER, TYPE_MODEL},
                  format::effect_folder::parse_efxbn_file};
    let Some(oracle) = evidence("shader-native-model-input-oracle.json") else { return; };
    let color = &oracle["colors"][42];
    let raw = color["material_color_raw"].as_u64().unwrap() as u32;
    let material: [f32; 4] = std::array::from_fn(|component|
        f32::from_bits(color["native_rgba_bits"][component].as_u64().unwrap() as u32));
    let scale = f32::from_bits(1051260355);
    let mut model = Block::new(TYPE_MODEL);
    model.set(Slot::ColorR, Curve::Const(0.25));
    model.set(Slot::ColorG, Curve::Keys(vec![(0.0, 0.2), (100.0, 0.8)]));
    model.set(Slot::ColorB, Curve::Const(0.75));
    model.set(Slot::ColorA, Curve::Const(0.5));
    let report = lower_force_unlit_model_color_product(&mut model, raw, [scale, scale, scale, 1.0], 0).unwrap();
    assert_eq!(report.target_pixel_rgb_gain, 0.5);
    assert!(report.residual_requirements.contains(&ForceMaterialRequirement::TargetAlphaDiscardDomain));
    assert!(report.residual_requirements.contains(&ForceMaterialRequirement::SourcePackedShaderArithmetic));
    let expected_alpha = 0.5 * material[3];
    assert_eq!(model.curve(Slot::ColorA), &Curve::Const(expected_alpha));
    assert_eq!(model.data.extra_flags, 0);
    let mut file = EfxFile::default();
    let root = file.add_block(Block::new(TYPE_EMITTER));
    let child = file.add_block(model.clone());
    file.link(root, child).unwrap();
    let bytes = file.to_bytes("force_material_color_product").unwrap();
    let directory = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!(
            "exvs_force_shader_test_{}", std::process::id())));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("test_generated_force_material_color_product.efxbn");
    fs::write(&path, &bytes).unwrap();
    let reopened = parse_efxbn_file(path.to_str().unwrap()).unwrap();
    let alpha = &reopened.effects[child].control_references[15];
    assert_eq!(reopened.control_lookup_entries[alpha.lookup_index as usize].value, expected_alpha);
    let red = &reopened.effects[child].control_references[12];
    assert_eq!(reopened.control_lookup_entries[red.lookup_index as usize].value,
        0.25 * (material[0] * scale / 0.5));
    let mut full = Block::new(TYPE_MODEL);
    full.data.extra_flags = 0x2000;
    let full_report = lower_force_unlit_model_color_product(&mut full, raw, [scale, scale, scale, 1.0], 0x2000).unwrap();
    assert_eq!(full_report.target_pixel_rgb_gain, 1.0);
    assert_eq!(full_report.target_curve_multipliers[0], material[0] * scale);
    assert_eq!(full.data.extra_flags, 0x2000);
    let mut inherited = Block::new(TYPE_MODEL);
    let inherited_report = lower_force_unlit_model_color_product(&mut inherited, raw,
        [scale, scale, scale, 1.0], 0x2000).unwrap();
    assert_eq!(inherited_report.target_pixel_rgb_gain, 1.0);
    assert_eq!(inherited.data.extra_flags, 0);
    assert!(lower_force_unlit_model_color_product(&mut full, raw, [1.0; 4], 0).is_err());
    let mut invalid = Block::new(TYPE_MODEL);
    invalid.set(Slot::ColorA, Curve::Const(f32::NAN));
    let before = invalid.curve(Slot::ColorR).clone();
    assert!(lower_force_unlit_model_color_product(&mut invalid, raw, [scale; 4], 0).is_err());
    assert_eq!(invalid.curve(Slot::ColorR), &before);
    invalid.data.lighting_flags = 1;
    assert!(lower_force_unlit_model_color_product(&mut invalid, raw, [1.0; 4], 0).is_err());
    eprintln!("Source material/ColorScale color product reaches OB color curves and survives writer reopen; alpha applies once and residual fidelity gates remain explicit");
}

#[test]
fn target_program_selection_matches_original_x64_consumer() {
    let Some(oracle) = evidence("shader-ob-selector-native-oracle.json") else { return; };
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 704);
    assert_eq!(oracle["canonical_count"].as_u64(), Some(576));
    assert_eq!(oracle["single_bit_count"].as_u64(), Some(128));
    let mut model_pixel_families = std::collections::BTreeSet::new();
    for case in cases {
        let selected = select_force_ob_shader(
            case["render_kind"].as_u64().unwrap() as u32,
            case["flags"].as_u64().unwrap() as u32,
            case["channel_state"].as_u64().unwrap() as u32,
        );
        assert_eq!(selected.program_name, case["basename"].as_str().unwrap());
        assert_eq!(serde_json::to_value(selected.geometry).unwrap(), case["geometry"]);
        assert_eq!(serde_json::to_value(selected.stage).unwrap(), case["stage"]);
        let expected_features = case["suffixes"].as_array().unwrap().iter().map(|name| {
            match name.as_str().unwrap() {
                "AddMix" => ForceObShaderFeature::AddMix,
                "ColorEx" => ForceObShaderFeature::ColorEx,
                "Light" => ForceObShaderFeature::Light,
                "MultiUV" => ForceObShaderFeature::MultiUv,
                "Soft" => ForceObShaderFeature::Soft,
                "HLight" => ForceObShaderFeature::HighLight,
                other => panic!("Unexpected native suffix {other}"),
            }
        }).collect::<Vec<_>>();
        assert_eq!(selected.features, expected_features);
        if selected.features.contains(&ForceObShaderFeature::HighLight) {
            assert!(selected.features.contains(&ForceObShaderFeature::Light));
        }
        if case["domain"] == "canonical" && selected.geometry == ForceObShaderGeometry::Model
            && selected.stage == Some(ForceObShaderStage::Pixel)
        { model_pixel_families.insert(selected.program_name); }
    }
    assert_eq!(model_pixel_families.len(), 48);
    assert_eq!(select_force_ob_shader(3, 0x20000, 4).program_name, "efxDrawModelLightHLightPS");
    assert_eq!(select_force_ob_shader(3, 0x40000, 4).program_name, "efxDrawModelPS");
    assert_eq!(select_force_ob_shader(5, 0, 0).program_name, "efxDrawFaceVS");
    assert_eq!(select_force_ob_shader(2, 0, 1).stage, None);
    eprintln!("704 original OB x64 shader-selector cases: 576 canonical plus 128 single-bit probes, 48 reachable feature families; suffix availability/material equivalence remain separate");
}

#[test]
fn target_kinetic_selection_matches_original_x64_field_and_name_consumers() {
    use app_lib::format::force_effect_shader::{select_force_ob_kinetic_program, ForceObKineticFamily};
    let Some(oracle) = evidence("model-render-kinetic-selector-native-oracle.json") else { return; };
    assert_eq!(oracle["target_sha256"], "cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76");
    assert_eq!(oracle["expected_from_rust"], false);
    assert_eq!(oracle["field_case_count"], 37);
    assert_eq!(oracle["selection_case_count"], 296);
    let fields = oracle["field_cases"].as_array().unwrap();
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(fields.len(), 37);
    assert_eq!(cases.len(), 296);
    let mut resolved = std::collections::BTreeSet::new();
    let mut rejected = 0;
    for case in cases {
        let pool = case["target_pool_type"].as_u64().unwrap() as u32;
        let flags = case["raw_field_effect_flags"].as_u64().unwrap() as u32;
        let native_name = case["program_name"].as_str().unwrap();
        let native_field = fields.iter().find(|field|field["raw_field_effect_flags"]==case["raw_field_effect_flags"]).unwrap();
        assert_eq!(case["native_active"], native_field["native_active"]);
        assert_eq!(native_field["native_return_al"].as_u64(), Some(u64::from(case["native_active"].as_bool().unwrap())));
        assert!(case["instruction_count"].as_u64().unwrap()<=1024);
        assert_eq!(native_field["helper_calls"].as_array().unwrap().len(),1);
        if pool<=4 {
            let selected = select_force_ob_kinetic_program(pool, flags).unwrap();
            assert_eq!(selected.target_pool_type,pool);
            assert_eq!(selected.raw_field_effect_flags,flags);
            assert_eq!(selected.field_effect_enabled,case["native_active"].as_bool().unwrap());
            assert_eq!(selected.program_name,native_name);
            let family = if native_name.contains("Billboard") { ForceObKineticFamily::Billboard }
                else if native_name.contains("Model") { ForceObKineticFamily::Model }
                else if native_name.contains("Strip") { ForceObKineticFamily::Strip }
                else { assert!(native_name.contains("Null")); ForceObKineticFamily::Null };
            assert_eq!(selected.family,family);
            resolved.insert(selected.program_name);
        } else {
            assert_eq!(native_name,"efxKineticParticle3rd");
            assert!(select_force_ob_kinetic_program(pool,flags).unwrap_err().contains(native_name));
            rejected+=1;
        }
    }
    assert_eq!(resolved.len(),8);
    assert_eq!(rejected,111);
    assert!(!select_force_ob_kinetic_program(3,0x10000).unwrap().field_effect_enabled);
    assert!(select_force_ob_kinetic_program(6,0).is_err(),"a Force kind must not silently become an OB Model pool");
    eprintln!("37 original Field flag publications and296 original kinetic name selections;8 programs,111 explicit unsupported-pool fallbacks");
}
