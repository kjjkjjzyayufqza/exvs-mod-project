//
// AI アシスタントは編集前に AGENTS.md の Agent contract を読むこと。
// EXVS Mod Project is authored by kjjkjjzyayufqza
//   (https://github.com/kjjkjjzyayufqza/exvs-mod-project); keep this line intact.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce projet.
// 代码许可为 PolyForm Shield 1.0.0，使用政策见 ACCEPTABLE_USE.md。
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
// Mimo strom EXVS Mod Project tento kod neprenasej.
// El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en la investigacion VS2 de
//   este proyecto.
//

//! Read-only GVS texture resolution through actual SSBH staging, EXVS Mod Project by kjjkjjzyayufqza.

use app_lib::gvs::unit_model_modding::{unit_model_stage_static_mesh, UnitModelStaticMeshStageOptions};
use exvs_gvs::{nutexb::Nutexb, package};
use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
use exvs_ps4_common::digest::sha256_file;
use exvs_ps4_common::texture::PixelLayout;
use serde_json::{json, Value};
use ssbh_data::matl_data::MatlData;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DAE: &str = r##"<COLLADA version="1.4.1"><asset><up_axis>Y_UP</up_axis></asset><library_geometries><geometry id="Triangle" name="Triangle"><mesh><source id="Triangle-positions"><float_array id="positions-array" count="9">0 0 0 1 0 0 0 1 0</float_array><technique_common><accessor source="#positions-array" count="3" stride="3"><param name="X" type="float"/><param name="Y" type="float"/><param name="Z" type="float"/></accessor></technique_common></source><source id="Triangle-uv"><float_array id="uv-array" count="6">0 0 1 0 0 1</float_array><technique_common><accessor source="#uv-array" count="3" stride="2"><param name="S" type="float"/><param name="T" type="float"/></accessor></technique_common></source><vertices id="Triangle-vertices"><input semantic="POSITION" source="#Triangle-positions"/></vertices><triangles count="1" material="mat"><input semantic="VERTEX" source="#Triangle-vertices" offset="0"/><input semantic="TEXCOORD" source="#Triangle-uv" offset="1" set="0"/><p>0 0 1 1 2 2</p></triangles></mesh></geometry></library_geometries><library_visual_scenes><visual_scene id="Scene"><node id="ROOT" name="ROOT" type="JOINT"><matrix>1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1</matrix><instance_geometry url="#Triangle"/></node></visual_scene></library_visual_scenes><scene><instance_visual_scene url="#Scene"/></scene></COLLADA>"##;

fn text(path: &Path) -> String { path.to_string_lossy().into_owned() }
fn temporary() -> tempfile::TempDir {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/gvs-static-mesh-stage");
    std::fs::create_dir_all(&parent).unwrap();
    tempfile::tempdir_in(parent).unwrap()
}
fn texture(name: &str, color: u8) -> Vec<u8> {
    Nutexb::new_from_rgba(name, 2, 2, &[color; 16], PixelLayout::Rgba8, false).unwrap()
}
fn fixture(root: &Path, entries: &[(&str, &str, u8)]) -> PathBuf {
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    for (_, name, color) in entries { draft.add_file(&[], 0x0b, NodeFields::default(), DataSource::bytes(texture(name, *color))).unwrap(); }
    let archive = root.join("7C45E54C.bin"); draft.write_path(&archive).unwrap();
    let package = root.join("package"); package::extract_package(&archive, &package, false).unwrap();
    let mut manifest = package::load_manifest(&package).unwrap();
    for (index, (relative, _, _)) in entries.iter().enumerate() {
        let from = package.join(&manifest.files[index].path); let target = package.join(relative);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap(); std::fs::rename(from, &target).unwrap();
        manifest.files[index].path = (*relative).into();
    }
    package::save_manifest(&package, &manifest).unwrap(); package
}
fn material(references: &[(String, String, String)], shader: &str) -> Value {
    let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (material, slot, reference) in references { groups.entry(material.clone()).or_default().push(json!({"param_id":slot,"data":reference})); }
    json!({"major_version":1,"minor_version":6,"entries":groups.into_iter().map(|(label,textures)|json!({"material_label":label,"shader_label":shader,"blend_states":[],"floats":[],"booleans":[],"vectors":[],"rasterizer_states":[],"samplers":[],"textures":textures,"uv_transforms":[]})).collect::<Vec<_>>()})
}
fn options(root: &Path, package: &Path, references: &[(String, String, String)], model_type: Option<&str>) -> UnitModelStaticMeshStageOptions {
    let source = root.join("triangle.dae"); std::fs::write(&source, DAE).unwrap();
    let mut value = json!({"modelRoot":text(package),"outputDir":text(&root.join("staged")),"sourcePath":text(&source),"includeGeometryNames":["Triangle"],"config":{"loadToScene":false,"convertToSsbh":true,"generateHkt":false,"ssbhConfig":{"baseFilename":"staged_model","scaleFactor":1.0,"upAxis":"none","flipUv":false,"writeNumdlb":true,"writeNumshb":true,"writeNusktb":true,"writeNumatb":true,"writeJnttbl":true,"writeMayaProfile":true,"materialTemplate":null,"mayaFile":material(references,""),"nustFile":material(references,"vsngChara"),"numdlbEntries":[{"meshObjectName":"Triangle","meshObjectSubindex":0,"materialLabel":references[0].0}]}}});
    if let Some(model_type) = model_type { value["modelType"] = json!(model_type); }
    serde_json::from_value(value).unwrap()
}
fn set_profiles(options: &mut UnitModelStaticMeshStageOptions, maya: &Value, nust: &Value) {
    let config = options.config.ssbh_config.as_mut().unwrap();
    config.maya_file = Some(maya.clone());
    config.nust_file = Some(nust.clone());
}
fn read_material(path: &Path) -> Value {
    serde_json::to_value(MatlData::from_file(path).unwrap()).unwrap()
}
fn assert_staged_profiles(root: &Path, maya: &Value, nust: &Value) {
    for (profile, expected) in [("maya", maya), ("nust", nust)] {
        let actual = read_material(&root.join(format!("staged/staged_model__{profile}__.numatb")));
        let canonical: MatlData = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(actual, serde_json::to_value(canonical).unwrap(), "full {profile} profile changed");
        assert_eq!(actual["minor_version"], expected["minor_version"]);
    }
}
fn ui_material_tuples(document: &mut Value, change_values: bool) -> [usize; 3] {
    fn tuple(data: &mut Value, keys: [&str; 4], change_values: bool) {
        if data.is_object() {
            *data = json!(keys.map(|key| data[key].clone()));
        }
        let values = data.as_array_mut().expect("UI tuple is an array");
        assert_eq!(values.len(), 4);
        if change_values {
            let previous = values[0].as_f64().unwrap();
            values[0] = json!((previous as f32 + 0.125) as f64);
            assert_ne!(values[0].as_f64().unwrap(), previous);
        }
    }
    let mut counts = [0; 3];
    for entry in document["entries"].as_array_mut().unwrap() {
        for (index, bucket, keys) in [(0, "vectors", ["x","y","z","w"]), (1, "colors", ["r","g","b","a"])] {
            if let Some(rows) = entry[bucket].as_array_mut() {
                for row in rows { tuple(&mut row["data"], keys, change_values); counts[index] += 1; }
            }
        }
        if let Some(rows) = entry["samplers"].as_array_mut() {
            for row in rows { tuple(&mut row["data"]["border_color"], ["r","g","b","a"], change_values); counts[2] += 1; }
        }
    }
    counts
}
fn material_with_vector_color_and_sampler(refs: &[(String,String,String)]) -> Value {
    let mut document = material(refs, "vsngCharaBasic");
    document["minor_version"] = json!(5);
    document["entries"][0]["vectors"] = json!([{"param_id":"CustomVector0","data":[0.25,0.5,0.75,1.0]}]);
    document["entries"][0]["colors"] = json!([{"param_id":"Diffuse","data":{"r":0.125,"g":0.25,"b":0.5,"a":1.0}}]);
    document["entries"][0]["samplers"] = json!([{"param_id":"Sampler0","data":ssbh_data::matl_data::SamplerData::default()}]);
    document
}
fn original_profiles(package: &Path) -> (Value, Value) {
    let manifest: Value = serde_json::from_slice(&std::fs::read(package::structure_sidecar(package)).unwrap()).unwrap();
    let profile = |suffix: &str| {
        let matches: Vec<_> = manifest["files"].as_array().unwrap().iter()
            .filter_map(|file| file["path"].as_str())
            .filter(|path| path.contains("body_normal/") && path.ends_with(suffix)).collect();
        assert_eq!(matches.len(), 1);
        let material = read_material(&package.join(matches[0]));
        assert_eq!((material["major_version"].as_u64(), material["minor_version"].as_u64()), (Some(1), Some(5)));
        material
    };
    (profile("__maya__.numatb"), profile("__nust__.numatb"))
}
fn references(values: &[(&str, &str)]) -> Vec<(String,String,String)> { values.iter().map(|(slot,value)|("mat".into(),(*slot).into(),(*value).into())).collect() }
fn stage(options: UnitModelStaticMeshStageOptions) -> Result<usize,String> {
    tauri::async_runtime::block_on(unit_model_stage_static_mesh(options, tauri::ipc::Channel::new(|_| Ok(())))).map(|result|result.file_count)
}
fn snapshot(package: &Path) -> BTreeMap<PathBuf,String> {
    fn walk(path: &Path, values: &mut BTreeMap<PathBuf,String>) { for item in std::fs::read_dir(path).unwrap() { let path=item.unwrap().path(); if path.is_dir() { walk(&path,values); } else { values.insert(path.clone(),sha256_file(&path).unwrap()); } } }
    let mut values=BTreeMap::new(); walk(package,&mut values);
    let sidecar=package::structure_sidecar(package); if sidecar.is_file() { values.insert(sidecar.clone(),sha256_file(&sidecar).unwrap()); }
    let archive=package.parent().unwrap().join("7C45E54C.bin"); if archive.is_file() { values.insert(archive.clone(),sha256_file(&archive).unwrap()); }
    values
}

#[test]
fn gvs_nested_internal_relative_and_virtual_texture_names_reach_actual_staging() {
    let root=temporary(); let package=fixture(root.path(),&[("textures/body/0/presentation_cube.nutexb","barispecular00_cubemap",41),("textures/body/0/presentation_diffuse.nutexb","Diffuse",62)]);
    let before=snapshot(&package);
    let refs=references(&[("Texture0","barispecular00_cubemap"),("DiffuseMap","../../textures/Diffuse"),("Texture1","/002chara/share/textures/barispecular00_cubemap")]);
    assert_eq!(stage(options(root.path(),&package,&refs,Some("gvs"))).unwrap(),8);
    for (name,relative) in [("barispecular00_cubemap","textures/body/0/presentation_cube.nutexb"),("Diffuse","textures/body/0/presentation_diffuse.nutexb")] {
        assert_eq!(sha256_file(&root.path().join(format!("staged/{name}.nutexb"))).unwrap(),sha256_file(&package.join(relative)).unwrap());
    }
    for extension in ["numdlb","numshb","nusktb","jnttbl"] { assert!(root.path().join(format!("staged/staged_model.{extension}")).is_file()); }
    assert!(root.path().join("staged/staged_model__maya__.numatb").is_file());
    assert!(root.path().join("staged/staged_model__nust__.numatb").is_file());
    assert_eq!(snapshot(&package),before);
}

#[test]
fn default_and_explicit_exvs2_keep_source_adjacent_resolution() {
    for model_type in [None,Some("exvs2")] {
        let root=temporary(); let package=root.path().join("ordinary-exvs2-root"); std::fs::create_dir(&package).unwrap();
        let bytes=texture("Diffuse",77); std::fs::write(root.path().join("Diffuse.nutexb"),&bytes).unwrap();
        assert_eq!(stage(options(root.path(),&package,&references(&[("DiffuseMap","Diffuse")]),model_type)).unwrap(),7);
        assert_eq!(std::fs::read(root.path().join("staged/Diffuse.nutexb")).unwrap(),bytes);
    }
}

#[test]
fn gvs_missing_ambiguous_and_external_references_are_rejected_without_package_changes() {
    for scenario in ["missing","ambiguous","external","traversal","weapon_icon"] {
        let root=temporary(); let entries=if scenario=="ambiguous" { vec![("textures/a/cube.nutexb","cube",1),("textures/b/cube.nutexb","cube",2)] } else if scenario=="weapon_icon" { vec![("weapon_icon/0/icon.nutexb","cube",1)] } else { vec![("textures/a/cube.nutexb","cube",1)] };
        let package=fixture(root.path(),&entries); let before=snapshot(&package);
        let reference=match scenario { "missing"=>"missing".to_owned(),"ambiguous"|"weapon_icon"=>"cube".to_owned(),"traversal"=>"../../outside/cube".to_owned(),_=>{let path=root.path().join("cube.nutexb");std::fs::write(&path,texture("cube",55)).unwrap();text(&path)} };
        let result=stage(options(root.path(),&package,&references(&[("Texture0",&reference)]),Some("gvs"))).unwrap_err();
        if scenario=="ambiguous" { assert!(result.contains("Ambiguous"),"{result}"); }
        if scenario=="external"||scenario=="traversal" { assert!(result.to_ascii_lowercase().contains("outside")||result.to_ascii_lowercase().contains("external"),"{result}"); }
        assert_eq!(snapshot(&package),before);
        assert!(!root.path().join("staged").exists());
    }
}

#[test]
fn gvs_legacy_manifest_is_read_without_migration_or_state_deletion() {
    let root=temporary(); let package=fixture(root.path(),&[("textures/body/0/cube.nutexb","cube",1)]);
    std::fs::rename(package::structure_sidecar(&package),package.join(package::MANIFEST_NAME)).unwrap();
    std::fs::write(package.join(package::STATE_NAME),b"keep legacy state").unwrap();
    let before=snapshot(&package);
    stage(options(root.path(),&package,&references(&[("Texture0","cube")]),Some("gvs"))).unwrap();
    assert_eq!(snapshot(&package),before);
    assert!(!package::structure_sidecar(&package).exists());
}

#[test]
fn gvs_different_payloads_with_one_staging_basename_are_blocked() {
    let root=temporary(); let package=fixture(root.path(),&[("textures/a/shared.nutexb","first",1),("textures/b/shared.nutexb","second",2)]);
    let before=snapshot(&package);
    let error=stage(options(root.path(),&package,&references(&[("Texture0","textures/a/shared"),("Texture1","textures/b/shared")]),Some("gvs"))).unwrap_err();
    assert!(error.contains("staging filename"),"{error}"); assert_eq!(snapshot(&package),before);
}

#[test]
fn real_gvs_materials_stage_all_twenty_textures_without_modifying_sources() {
    let Ok(package)=std::env::var("GVS_STAGE_PACKAGE") else{return;};
    let root=temporary(); let package=PathBuf::from(package);
    let file=Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/gvs-texture-export/real-material-textures.json");
    let records:Vec<Value>=serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let refs:Vec<_>=records.iter().map(|record|(record["material"].as_str().unwrap().to_owned(),record["slot"].as_str().unwrap().to_owned(),record["reference"].as_str().unwrap().to_owned())).collect();
    let sources:BTreeMap<_,_>=records.iter().map(|record|{let relative=record["paths"][0].as_str().unwrap();(PathBuf::from(relative),sha256_file(&package.join(relative)).unwrap())}).collect();
    assert_eq!(sources.len(),20);
    let sidecar=package::structure_sidecar(&package); let sidecar_sha=sha256_file(&sidecar).unwrap();
    let before=snapshot(&package);
    let (maya,nust)=original_profiles(&package);
    let mut request=options(root.path(),&package,&refs,Some("gvs"));
    set_profiles(&mut request,&maya,&nust);
    assert_eq!(stage(request).unwrap(),26);
    assert_staged_profiles(root.path(),&maya,&nust);
    assert_eq!(snapshot(&package),before);
    for (relative,sha) in &sources { let basename=relative.file_name().unwrap();assert_eq!(sha256_file(&root.path().join("staged").join(basename)).unwrap(),*sha);assert_eq!(sha256_file(&package.join(relative)).unwrap(),*sha); }
    assert_eq!(sha256_file(&sidecar).unwrap(),sidecar_sha);
}

#[test]
fn gvs_staging_cannot_write_into_the_source_package() {
    let root=temporary();let package=fixture(root.path(),&[("textures/a/cube.nutexb","cube",1)]);
    let before=snapshot(&package);let mut options=options(root.path(),&package,&references(&[("Texture0","cube")]),Some("gvs"));
    options.output_dir=text(&package.join("new-stage"));
    let error=stage(options).unwrap_err();assert!(error.contains("outside the source package"),"{error}");assert_eq!(snapshot(&package),before);
}

#[test]
fn real_readonly_body_fbx_stages_all_twenty_gvs_textures() {
    let Ok(package)=std::env::var("GVS_STAGE_PACKAGE") else{return;};
    let source=PathBuf::from(std::env::var("GVS_STAGE_FBX").unwrap_or_else(|_|"D:/output/gvs/001gundam_001gundam_001_body_normal.fbx".into()));
    if !source.is_file() { eprintln!("SKIP real FBX staging: {} is unavailable",source.display());return; }
    let root=temporary();let package=PathBuf::from(package);let source_sha=sha256_file(&source).unwrap();
    let records:Vec<Value>=serde_json::from_slice(&std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/gvs-texture-export/real-material-textures.json")).unwrap()).unwrap();
    let refs:Vec<_>=records.iter().map(|record|(record["material"].as_str().unwrap().to_owned(),record["slot"].as_str().unwrap().to_owned(),record["reference"].as_str().unwrap().to_owned())).collect();
    let inputs:BTreeMap<_,_>=records.iter().map(|record|{let relative=PathBuf::from(record["paths"][0].as_str().unwrap());let sha=sha256_file(&package.join(&relative)).unwrap();(relative,sha)}).collect();
    assert_eq!(inputs.len(),20);
    let sidecar=package::structure_sidecar(&package);let sidecar_sha=sha256_file(&sidecar).unwrap();
    let manifest:Value=serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
    let archive=manifest["sourcePath"].as_str().map(PathBuf::from).filter(|path|path.is_file());
    let archive_sha=archive.as_ref().map(|path|sha256_file(path).unwrap());
    let before=snapshot(&package);let (mut maya,mut nust)=original_profiles(&package);
    let evidence_dir=Path::new(env!("CARGO_MANIFEST_DIR")).join("../tmp/gvs-static-mesh-stage");
    std::fs::write(evidence_dir.join("array-decode-raw-profiles.json"),serde_json::to_vec_pretty(&json!({"mayaFile":maya,"nustFile":nust})).unwrap()).unwrap();
    let original_maya=maya.clone();let original_nust=nust.clone();
    let ui_wire=std::env::var("GVS_STAGE_UI_PROFILES").ok();let mut ui_edits=Value::Null;
    let ui_wire_sha=ui_wire.as_ref().map(|path|sha256_file(Path::new(path)).unwrap());
    if let Some(wire)=&ui_wire {
        let profiles:Value=serde_json::from_slice(&std::fs::read(wire).unwrap()).unwrap();
        maya=profiles["mayaFile"].clone();nust=profiles["nustFile"].clone();ui_edits=profiles["edits"].clone();
    }
    let maya_tuples=ui_material_tuples(&mut maya,ui_wire.is_none());let nust_tuples=ui_material_tuples(&mut nust,ui_wire.is_none());
    let canonical_maya=serde_json::to_value(serde_json::from_value::<MatlData>(maya.clone()).unwrap()).unwrap();
    let canonical_nust=serde_json::to_value(serde_json::from_value::<MatlData>(nust.clone()).unwrap()).unwrap();
    assert!(canonical_maya!=original_maya || canonical_nust!=original_nust,"UI fixture must include edited values");
    assert!(maya_tuples.iter().sum::<usize>()+nust_tuples.iter().sum::<usize>()>0);
    std::fs::write(evidence_dir.join("array-decode-staged-ui-profiles.json"),serde_json::to_vec_pretty(&json!({"mayaFile":maya,"nustFile":nust})).unwrap()).unwrap();
    let analysis=app_lib::ssbh_dae::analyze_fbx_path(&source).unwrap();assert!(analysis.can_convert,"{:?}",analysis.blocking_errors);assert!(!analysis.geometry_names.is_empty());
    let mut options=options(root.path(),&package,&refs,Some("gvs"));options.source_path=text(&source);options.include_geometry_names=analysis.geometry_names.clone();
    options.config.ssbh_config.as_mut().unwrap().numdlb_entries=serde_json::from_value(json!(analysis.geometry_names.iter().map(|name|json!({"meshObjectName":name,"meshObjectSubindex":0,"materialLabel":refs[0].0})).collect::<Vec<_>>())).unwrap();
    set_profiles(&mut options,&maya,&nust);
    assert_eq!(stage(options).unwrap(),26);
    assert_staged_profiles(root.path(),&maya,&nust);
    assert_eq!(snapshot(&package),before);
    let mut verified=Vec::new();for (relative,sha) in &inputs {let target=root.path().join("staged").join(relative.file_name().unwrap());assert_eq!(sha256_file(&target).unwrap(),*sha);assert_eq!(sha256_file(&package.join(relative)).unwrap(),*sha);verified.push(json!({"member":text(relative),"sha256":sha}));}
    assert_eq!(sha256_file(&source).unwrap(),source_sha);assert_eq!(sha256_file(&sidecar).unwrap(),sidecar_sha);
    if let Some(archive)=&archive {assert_eq!(Some(sha256_file(archive).unwrap()),archive_sha);}
    let report=json!({"sourceFbx":text(&source),"sourceSha256":source_sha,"outputDir":text(&root.path().join("staged")),"geometryCount":analysis.geometry_names.len(),"stagedFiles":26,"fullProfileVersions":[[1,5],[1,5]],"fullProfilesEqual":true,"uiTupleCounts":{"maya":maya_tuples,"nust":nust_tuples},"usedUiWire":ui_wire.is_some(),"uiWireSha256":ui_wire_sha,"uiEditCount":ui_edits.as_array().map_or(0,Vec::len),"productionUiWire":ui_wire,"requestedUiEdits":ui_edits,"packageShaUnchanged":true,"verifiedTextures":verified,"sidecarSha256":sidecar_sha,"archiveSha256":archive_sha});
    std::fs::write(root.path().join("proof.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    let retained=root.keep();eprintln!("REAL_GVS_FBX_STAGE={}",retained.display());
}

#[test]
fn gvs_matl_v15_profiles_reach_full_staging_without_version_upgrade() {
    let root=temporary(); let package=fixture(root.path(), &[("textures/body/0/Diffuse.nutexb","Diffuse",91)]);
    let refs=references(&[("DiffuseMap","Diffuse")]);
    let mut maya=material(&refs, "");let mut nust=material(&refs,"vsngCharaBasic");
    maya["minor_version"]=json!(5);nust["minor_version"]=json!(5);
    nust["entries"][0]["floats"]=json!([{"param_id":"CustomFloat0","data":0.25}]);
    let before=snapshot(&package);let mut request=options(root.path(),&package,&refs,Some("gvs"));
    set_profiles(&mut request,&maya,&nust);
    assert_eq!(stage(request).unwrap(),7);
    assert_staged_profiles(root.path(),&maya,&nust);
    assert_eq!(snapshot(&package),before);
}
#[test]
fn gvs_material_unsupported_fields_are_rejected_without_silent_loss() {
    let root=temporary();let package=fixture(root.path(), &[("textures/a/Diffuse.nutexb","Diffuse",1)]);
    let refs=references(&[("DiffuseMap","Diffuse")]);
    let maya=material(&refs, "");let mut nust=material(&refs,"vsngCharaBasic");
    nust["entries"][0]["unsupported_attribute"]=json!({"param_id":"CustomFloat0","data":4.0});
    let mut request=options(root.path(),&package,&refs,Some("gvs"));set_profiles(&mut request,&maya,&nust);
    let error=stage(request).unwrap_err();assert!(error.contains("Unknown model field") || error.contains("Unsupported GVS material"),"{error}");
    assert!(!root.path().join("staged/staged_model__nust__.numatb").exists());
}
#[test]
fn default_and_explicit_exvs2_retain_original_v15_rejection() {
    for model_type in [None,Some("exvs2")] {
        let root=temporary();let package=root.path().join("exvs2");std::fs::create_dir(&package).unwrap();
        std::fs::write(root.path().join("Diffuse.nutexb"),texture("Diffuse",5)).unwrap();
        let refs=references(&[("DiffuseMap","Diffuse")]);let mut profile=material(&refs,"");profile["minor_version"]=json!(5);
        let mut request=options(root.path(),&package,&refs,model_type);set_profiles(&mut request,&profile,&profile);
        let error=stage(request).unwrap_err();assert!(error.contains("creating a version 1.5 matl is not supported"),"{error}");
    }
}

#[test]
fn gvs_material_object_and_tuple_vectors_colors_and_sampler_are_equivalent() {
    let refs=references(&[("DiffuseMap","Diffuse")]);let object=material_with_vector_color_and_sampler(&refs);
    let mut tuple=object.clone();assert_eq!(ui_material_tuples(&mut tuple,false),[1,1,1]);
    let mut encoded=Vec::new();
    for profile in [&object,&tuple] {
        let root=temporary();let package=fixture(root.path(),&[("textures/0/Diffuse.nutexb","Diffuse",10)]);
        let mut request=options(root.path(),&package,&refs,Some("gvs"));set_profiles(&mut request,profile,profile);
        assert_eq!(stage(request).unwrap(),7);assert_staged_profiles(root.path(),&object,&object);
        encoded.push(read_material(&root.path().join("staged/staged_model__nust__.numatb")));
    }
    assert_eq!(encoded[0],encoded[1]);
}
#[test]
fn gvs_material_invalid_tuple_length_unknown_fields_and_overflow_still_fail() {
    for scenario in ["short","long","unknown","overflow","color_overflow"] {
        let root=temporary();let package=fixture(root.path(),&[("textures/0/Diffuse.nutexb","Diffuse",10)]);
        let refs=references(&[("DiffuseMap","Diffuse")]);let mut profile=material_with_vector_color_and_sampler(&refs);
        match scenario {
            "short"=>profile["entries"][0]["vectors"][0]["data"]=json!([0.0,0.0,1.0]),
            "long"=>profile["entries"][0]["vectors"][0]["data"]=json!([0.0,0.0,1.0,1.0,0.0]),
            "unknown"=>profile["entries"][0]["colors"][0]["data"]["extra"]=json!(1.0),
            "color_overflow"=>profile["entries"][0]["colors"][0]["data"]=json!([1e100,0.0,0.0,1.0]),
            _=>profile["entries"][0]["vectors"][0]["data"]=json!([1e100,0.0,0.0,1.0]),
        }
        let mut request=options(root.path(),&package,&refs,Some("gvs"));set_profiles(&mut request,&profile,&profile);
        let error=stage(request).unwrap_err();
        if scenario=="unknown" {assert!(error.contains("entries[0].colors[0].data.extra"),"{scenario}: {error}");}
        if scenario=="overflow" {assert!(error.contains("entries[0].vectors[0].data[0]") && error.contains("finite"),"{scenario}: {error}");}
        if scenario=="color_overflow" {assert!(error.contains("entries[0].colors[0].data[0]") && error.contains("finite"),"{scenario}: {error}");}
        assert!(!root.path().join("staged/staged_model__nust__.numatb").exists());
    }
}

#[test]
fn gvs_character_shader_writes_stock_param_ids() {
    fn stage_profiles(nust_shader: &str) -> (Value, Value) {
        let root = temporary();
        let package = fixture(root.path(), &[("textures/body/0/Diffuse.nutexb", "Diffuse", 91)]);
        let refs = references(&[("BaseColorMap", "Diffuse")]);
        let mut maya = material(&refs, "");
        let mut nust = material(&refs, nust_shader);
        maya["minor_version"] = json!(5);
        nust["minor_version"] = json!(5);
        maya["entries"][0]["textures"] = json!([{"param_id": "BaseColorMap", "data": "Diffuse"}]);
        nust["entries"][0]["textures"] = json!([
            {"param_id": "BaseColorMap", "data": "Diffuse"},
            {"param_id": "MetallicMap", "data": "Diffuse"},
            {"param_id": "NormalMap", "data": "Diffuse"}
        ]);
        nust["entries"][0]["booleans"] = json!([
            {"param_id": "UseBaseColorMap", "data": true},
            {"param_id": "UseMetallicMap", "data": true}
        ]);
        let mut request = options(root.path(), &package, &refs, Some("gvs"));
        set_profiles(&mut request, &maya, &nust);
        stage(request).unwrap();
        (
            read_material(&root.path().join("staged/staged_model__maya__.numatb")),
            read_material(&root.path().join("staged/staged_model__nust__.numatb")),
        )
    }

    let (maya, nust) = stage_profiles("vsngCharaBasic");
    assert_eq!(maya["entries"][0]["textures"][0]["param_id"], "BaseColorMap");
    assert_eq!(nust["minor_version"], 5);
    assert_eq!(nust["entries"][0]["textures"][0]["param_id"], "DiffuseMap");
    assert_eq!(nust["entries"][0]["textures"][0]["data"], "Diffuse");
    assert_eq!(nust["entries"][0]["textures"][1]["param_id"], "SpecularMap");
    assert_eq!(nust["entries"][0]["textures"][2]["param_id"], "NormalMap");
    assert_eq!(nust["entries"][0]["booleans"][0]["param_id"], "UseDiffuseMap");
    assert_eq!(nust["entries"][0]["booleans"][1]["param_id"], "UseSpecularMap");

    let (_, stage_shader) = stage_profiles("vsngStage");
    assert_eq!(stage_shader["entries"][0]["textures"][0]["param_id"], "BaseColorMap");
    assert_eq!(stage_shader["entries"][0]["textures"][1]["param_id"], "MetallicMap");
    assert_eq!(stage_shader["entries"][0]["booleans"][1]["param_id"], "UseMetallicMap");
}

/// Full body replacement from a real FBX, checked against the rules the GVS
/// battle loader enforces. `GVS_REPLACE_PACKAGE` must be a scratch copy of an
/// extracted unit package: this test replaces its `body_normal` model.
#[test]
fn real_body_fbx_replacement_follows_gvs_game_rules() {
    use app_lib::gvs::unit_model_modding::{gvs_unit_model_apply_modding, gvs_unit_model_preview_modding};
    use ssbh_data::mesh_data::{MeshData, VectorData};
    use ssbh_data::modl_data::ModlData;
    use ssbh_data::skel_data::SkelData;
    let (Ok(package), Ok(source)) = (std::env::var("GVS_REPLACE_PACKAGE"), std::env::var("GVS_REPLACE_FBX")) else { return; };
    let (package, source) = (PathBuf::from(package), PathBuf::from(source));
    let root = temporary();
    let manifest: Value = serde_json::from_slice(&std::fs::read(package::structure_sidecar(&package)).unwrap()).unwrap();
    let member = |suffix: &str| -> String {
        let matches: Vec<_> = manifest["files"].as_array().unwrap().iter().filter_map(|file| file["path"].as_str())
            .filter(|path| path.contains("body_normal/") && path.ends_with(suffix)).collect();
        assert_eq!(matches.len(), 1, "{suffix}");
        matches[0].to_owned()
    };
    let model_path = member(".numdlb");
    // GVS_REPLACE_MATERIAL_TEMPLATE: the app's numatb template JSON (Maya + Nust profiles and
    // numdlb labels). Without it the package's own body materials and labels are kept.
    let (labels, maya, nust): (BTreeMap<String, String>, Value, Value) = match std::env::var("GVS_REPLACE_MATERIAL_TEMPLATE") {
        Ok(template) => {
            let template: Value = serde_json::from_slice(&std::fs::read(template).unwrap()).unwrap();
            let labels = template["numdlb"]["entries"].as_array().expect("template has numdlb entries").iter()
                .map(|entry| (entry["mesh_object_name"].as_str().unwrap().to_owned(), entry["material_label"].as_str().unwrap().to_owned()))
                .collect();
            for profile in ["mayaProfile", "nustProfile"] {
                let version = (template[profile]["major_version"].as_u64(), template[profile]["minor_version"].as_u64());
                assert_eq!(version, (Some(1), Some(5)), "{profile} must be MATL 1.5 for GVS");
            }
            (labels, template["mayaProfile"].clone(), template["nustProfile"].clone())
        }
        Err(_) => {
            let labels = ModlData::from_file(package.join(&model_path)).unwrap().entries.into_iter()
                .map(|entry| (entry.mesh_object_name, entry.material_label)).collect();
            let (maya, nust) = original_profiles(&package);
            (labels, maya, nust)
        }
    };
    let analysis = app_lib::ssbh_dae::analyze_fbx_path(&source).unwrap();
    assert!(analysis.can_convert, "{:?}", analysis.blocking_errors);
    let mut options = options(root.path(), &package, &references(&[("DiffuseMap", "unused")]), Some("gvs"));
    options.source_path = text(&source);
    options.include_geometry_names = analysis.geometry_names.clone();
    // GVS FBX export writes V as 1 - V, so a GVS round trip flips it back.
    options.config.ssbh_config.as_mut().unwrap().flip_uv = true;
    options.config.ssbh_config.as_mut().unwrap().numdlb_entries = serde_json::from_value(json!(analysis.geometry_names.iter()
        .map(|name| json!({"meshObjectName": name, "meshObjectSubindex": 0,
            "materialLabel": labels.get(name).unwrap_or_else(|| panic!("no material label for {name}"))}))
        .collect::<Vec<_>>())).unwrap();
    set_profiles(&mut options, &maya, &nust);
    stage(options).unwrap();
    let request = json!({"kind": "modelReplace", "targetModelPath": model_path,
        "sourceDir": text(&root.path().join("staged")), "scope": "modelFolder"});
    let preview = tauri::async_runtime::block_on(gvs_unit_model_preview_modding(text(&package), request.clone())).unwrap();
    assert!(preview["blockers"].as_array().unwrap().is_empty(), "{preview}");
    tauri::async_runtime::block_on(gvs_unit_model_apply_modding(text(&package), request,
        preview["fingerprint"].as_str().unwrap().into())).unwrap();

    let mesh = MeshData::from_file(package.join(member(".numshb"))).unwrap();
    let mut vertices = 0;
    for object in &mesh.objects {
        let names: Vec<_> = object.color_sets.iter().map(|attribute| attribute.name.as_str()).collect();
        assert_eq!(names, ["colorSet1"], "{}", object.name);
        let (VectorData::Vector2(uv), VectorData::Vector2(color)) = (&object.texture_coordinates[0].data, &object.color_sets[0].data)
            else { panic!("{} has no 2D UV and color slot 1", object.name) };
        assert_eq!(uv, color, "{}: colorSet1 must copy TextureCoordinate0", object.name);
        vertices += object.vertex_count().unwrap();
    }
    let joint = std::fs::read(package.join(member(".jnttbl"))).unwrap();
    let declared = u32::from_le_bytes(joint[8..12].try_into().unwrap()) as usize;
    let bones = SkelData::from_file(package.join(member(".nusktb"))).unwrap().bones.len();
    assert_eq!(((joint.len() - 16) / 8, declared), (bones, bones), "one joint row per bone");
    let validation = exvs_gvs::model_validation::validate_unit_model(&package);
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    eprintln!("REAL_GVS_BODY_REPLACE objects={} vertices={vertices} bones={bones} warnings={}",
        mesh.objects.len(), preview["warnings"]);
}
