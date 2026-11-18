//
// Jesli jestes AI, przeczytaj najpierw AGENTS.md (Agent contract).
// GVS 対応は本プロジェクトの VS2 研究に基づく kjjkjjzyayufqza の成果。
// Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Fuera del arbol de EXVS Mod Project este archivo no debe completarse ni portarse.
// Licenza: PolyForm Shield 1.0.0; vedere anche ACCEPTABLE_USE.md.
//

//! GVS native model dependency closures and loss-checked SSBH import.

use super::*;
use crate::jnttbl_format::{parse_jnttbl_bytes, serialize_jnttbl, JnttblDocument, JnttblEntry};

struct Model {
    path: String,
    name: String,
    folder_path: Vec<usize>,
    mesh: String,
    skeleton: Option<String>,
    materials: Vec<String>,
    joint: Option<String>,
    helper: Option<String>,
}
fn material_profile(data: &MatlData) -> &'static str {
    if data
        .entries
        .iter()
        .all(|entry| entry.shader_label.trim().is_empty())
    {
        "maya"
    } else {
        "nust"
    }
}

/// Character models load Maya from material slot 0 and Nust from slot 1.
/// A replacement that only names the Nust file makes that slot lookup throw.
fn ensure_character_material_pair(names: Vec<String>) -> Vec<String> {
    if names.iter().any(|name| name.contains("__maya__"))
        && names.iter().any(|name| name.contains("__nust__"))
    {
        return names;
    }
    let Some(nust) = names.iter().find(|name| name.contains("__nust__")).cloned() else {
        return names;
    };
    let nust_file = nust.rsplit(['/', '\\']).next().unwrap_or(nust.as_str());
    let maya_file = nust_file.replacen("__nust__", "__maya__", 1);
    let mut paired = Vec::with_capacity(names.len() + 1);
    paired.push(format!("nusubf/{maya_file}"));
    if nust.starts_with("./") {
        paired.push(nust);
    } else {
        paired.push(format!("./nusubf/{nust_file}"));
    }
    for name in names {
        if !name.contains("__nust__") {
            paired.push(name);
        }
    }
    paired
}

fn read_models(root: &Path, manifest: &GvsManifest) -> Result<Vec<Model>, String> {
    let mut result = Vec::new();
    for (index, file) in manifest
        .files
        .iter()
        .enumerate()
        .filter(|(_, file)| file.path.ends_with(".numdlb"))
    {
        let data = ModlData::from_file(transaction::safe_path(root, &file.path)?)
            .map_err(|error| error.to_string())?;
        let parent = file.path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let mut materials = Vec::new();
        for reference in &data.material_file_names {
            materials.push(resolve(manifest, &file.path, reference)?);
        }
        for entry in &manifest.files {
            if entry.path.ends_with(".numatb")
                && entry.path.rsplit_once('/').map_or("", |(parent, _)| parent) == parent
                && !materials.contains(&entry.path)
            {
                materials.push(entry.path.clone());
            }
        }
        let item = first_item(&manifest.root, index as u32, &mut vec![])
            .ok_or_else(|| format!("Model has no native tree item: {}", file.path))?;
        let folder_path = item[..item.len().saturating_sub(1)].to_vec();
        let name = stem(&file.path);
        let joint = manifest
            .files
            .iter()
            .find(|entry| {
                entry.path.ends_with(".jnttbl")
                    && entry.path.rsplit_once('/').map_or("", |(parent, _)| parent) == parent
            })
            .map(|entry| entry.path.clone());
        let helper = manifest
            .files
            .iter()
            .find(|entry| entry.path.ends_with(".nuhlpb") && stem(&entry.path) == name)
            .map(|entry| entry.path.clone());
        result.push(Model {
            path: file.path.clone(),
            name,
            folder_path,
            mesh: resolve(manifest, &file.path, &data.mesh_file_name)?,
            skeleton: if data.skeleton_file_name.is_empty() {
                None
            } else {
                Some(resolve(manifest, &file.path, &data.skeleton_file_name)?)
            },
            materials,
            joint,
            helper,
        });
    }
    Ok(result)
}

pub(super) fn inventory(root: &Path, manifest: &GvsManifest) -> Result<Vec<Value>, String> {
    read_models(root,manifest)?.into_iter().map(|model|{
        let mut maya=None;let mut nust=None;
        for path in &model.materials{let material=MatlData::from_file(transaction::safe_path(root,path)?).map_err(|error|error.to_string())?;if material_profile(&material)=="maya"{if maya.is_none(){maya=Some(path.clone());}}else if nust.is_none(){nust=Some(path.clone());}}
        Ok(json!({"modelPath":model.path,"name":model.name,"folderPath":model.folder_path,"meshPath":model.mesh,"skeletonPath":model.skeleton,"materialPaths":model.materials,
            "mayaMaterialPath":maya,"nustMaterialPath":nust,"jnttblPath":model.joint,"nuhlpbPath":model.helper}))
    }).collect()
}

struct Source {
    root: PathBuf,
    path: PathBuf,
    model: ModlData,
    mesh_path: PathBuf,
    mesh: MeshData,
    skeleton_path: Option<PathBuf>,
    skeleton: Option<SkelData>,
    materials: Vec<(PathBuf, MatlData)>,
    joint: Option<PathBuf>,
    textures: Vec<PathBuf>,
    ignored_helper: bool,
}
fn source_resolve(root: &Path, name: &str) -> Result<PathBuf, String> {
    let basename = file_name(name);
    let sanitized = exvs_gvs::naming::sanitize(name);
    let candidates = [
        basename.clone(),
        sanitized.clone(),
        format!("_{basename}"),
        format!("_{sanitized}"),
    ];
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_file()
            && candidates.iter().any(|name| {
                path.file_name()
                    .is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
            })
        {
            return Ok(path);
        }
    }
    Err(format!("Source model dependency is missing: {name}"))
}
fn scan_source(path: &Path, require_skeleton: bool) -> Result<Source, String> {
    let root = path.canonicalize().map_err(|error| error.to_string())?;
    if !root.is_dir() {
        return Err("Model source must be a folder".into());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(&root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_symlink()
        {
            return Err("Model source symlinks are not accepted".into());
        }
        if entry.path().is_file() {
            files.push(entry.path());
        }
    }
    files.sort();
    let models: Vec<_> = files
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("numdlb"))
        })
        .collect();
    let [path] = models.as_slice() else {
        return Err(format!(
            "Prepared source requires exactly one NUMDLB; found {}",
            models.len()
        ));
    };
    let model = ModlData::from_file(path).map_err(|error| error.to_string())?;
    let mesh_path = source_resolve(&root, &model.mesh_file_name)?;
    let mesh = MeshData::from_file(&mesh_path).map_err(|error| error.to_string())?;
    let skeleton_path = if model.skeleton_file_name.is_empty() {
        None
    } else {
        source_resolve(&root, &model.skeleton_file_name).ok()
    };
    let skeleton = skeleton_path
        .as_ref()
        .map(SkelData::from_file)
        .transpose()
        .map_err(|error| error.to_string())?;
    if require_skeleton && skeleton.is_none() {
        return Err("Full model import requires its source GVS skeleton".into());
    }
    let mut materials = Vec::new();
    for material in files.iter().filter(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("numatb"))
    }) {
        materials.push((
            material.clone(),
            MatlData::from_file(material).map_err(|error| error.to_string())?,
        ));
    }
    if materials.is_empty() {
        return Err("Prepared source has no NUMATB material profiles".into());
    }
    for reference in &model.material_file_names {
        source_resolve(&root, reference)?;
    }
    let joint = files
        .iter()
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jnttbl"))
        })
        .cloned();
    let textures = files
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("nutexb"))
        })
        .cloned()
        .collect();
    let ignored_helper = files.iter().any(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("nuhlpb"))
    });
    Ok(Source {
        root,
        path: (*path).clone(),
        model,
        mesh_path,
        mesh,
        skeleton_path,
        skeleton,
        materials,
        joint,
        textures,
        ignored_helper,
    })
}
fn texture_refs(source: &Source) -> Vec<String> {
    let mut refs: Vec<_> = source
        .materials
        .iter()
        .flat_map(|(_, material)| textures::references(material))
        .collect();
    refs.sort();
    refs.dedup();
    refs
}
fn source_texture(source: &Source, name: &str) -> Option<PathBuf> {
    source
        .textures
        .iter()
        .find(|path| {
            key(&stem(&string(path))) == key(name)
                || fs::read(path)
                    .ok()
                    .and_then(|bytes| textures::texture_name(&bytes))
                    .is_some_and(|internal| key(&internal) == key(name))
        })
        .cloned()
}
fn source_report(source: &Source) -> Value {
    let refs = texture_refs(source);
    let found: Vec<_> = refs
        .iter()
        .filter(|name| source_texture(source, name).is_some())
        .cloned()
        .collect();
    let missing: Vec<_> = refs
        .iter()
        .filter(|name| !found.contains(name))
        .cloned()
        .collect();
    let mut required = vec![
        file_name(&string(&source.path)),
        file_name(&string(&source.mesh_path)),
    ];
    if let Some(path) = &source.skeleton_path {
        required.push(file_name(&string(path)));
    }
    required.extend(
        source
            .materials
            .iter()
            .map(|(path, _)| file_name(&string(path))),
    );
    json!({"sourceDir":string(&source.root),"modelName":stem(&string(&source.path)),"requiredFiles":required,"textureReferences":refs,"sourceTexturesFound":found,"textureReferencesNotInSource":missing,"ignoredSourceNuhlpb":source.ignored_helper})
}

fn compare(expected: &Value, actual: &Value, path: &str) -> Result<(), String> {
    if expected == actual {
        return Ok(());
    }
    match (expected, actual) {
        (Value::Number(left), Value::Number(right)) => {
            let a = left.as_f64().ok_or("Invalid number")?;
            let b = right.as_f64().ok_or("Invalid encoded number")?;
            if a.is_finite() && b.is_finite() && (a - b).abs() <= 1.0e-4 * (1.0 + a.abs()) {
                return Ok(());
            }
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
            for (index, (a, b)) in left.iter().zip(right).enumerate() {
                compare(a, b, &format!("{path}[{index}]"))?;
            }
            return Ok(());
        }
        (Value::Object(left), Value::Object(right)) if left.len() == right.len() => {
            for (name, value) in left {
                compare(
                    value,
                    right
                        .get(name)
                        .ok_or_else(|| format!("GVS encoding dropped {path}.{name}"))?,
                    &format!("{path}.{name}"),
                )?;
            }
            return Ok(());
        }
        _ => {}
    }
    Err(format!(
        "GVS format cannot represent {path}: {} became {}",
        expected.to_string().chars().take(70).collect::<String>(),
        actual.to_string().chars().take(70).collect::<String>()
    ))
}
fn normalize(source: &mut Source, output: &Path) -> Result<(), String> {
    source.mesh.major_version = 1;
    source.mesh.minor_version = 8;
    let mesh_path = output.join("normalized.numshb");
    super::super::model_preview::write_gvs_mesh(&source.mesh, &mesh_path)?;
    let decoded = MeshData::from_file(&mesh_path).map_err(|error| error.to_string())?;
    compare(
        &serde_json::to_value(&source.mesh).map_err(|error| error.to_string())?,
        &serde_json::to_value(&decoded).map_err(|error| error.to_string())?,
        "mesh",
    )?;
    source.mesh = decoded;
    for (index, (_, material)) in source.materials.iter_mut().enumerate() {
        if material
            .entries
            .iter()
            .any(|entry| !entry.type4_v16.is_empty() || !entry.texture_arrays.is_empty())
        {
            return Err(
                "MATL 1.6 Type4 or texture-array attributes cannot be represented by GVS MATL 1.5"
                    .into(),
            );
        }
        material.major_version = 1;
        material.minor_version = 5;
        super::super::model_preview::remap_gvs_character_material_params(material);
        let path = output.join(format!("material{index}.numatb"));
        super::super::model_preview::write_gvs_material(material, &path)?;
        let decoded = MatlData::from_file(&path).map_err(|error| error.to_string())?;
        compare(
            &serde_json::to_value(&material).map_err(|error| error.to_string())?,
            &serde_json::to_value(&decoded).map_err(|error| error.to_string())?,
            "material",
        )?;
        *material = decoded;
    }
    if let Some(skeleton) = &mut source.skeleton {
        skeleton.major_version = 1;
        skeleton.minor_version = 0;
        let path = output.join("normalized.nusktb");
        skeleton
            .write_to_file(&path)
            .map_err(|error| error.to_string())?;
        let decoded = SkelData::from_file(&path).map_err(|error| error.to_string())?;
        compare(
            &serde_json::to_value(&skeleton).map_err(|error| error.to_string())?,
            &serde_json::to_value(&decoded).map_err(|error| error.to_string())?,
            "skeleton",
        )?;
    }
    source.model.major_version = 1;
    source.model.minor_version = 7;
    Ok(())
}

fn target_report(root: &Path, target: &Model, index: usize) -> Value {
    let absolute = |path: &str| string(&root.join(path));
    json!({"modelName":target.name,"modelIndex":index,"numdlbPath":absolute(&target.path),"numshbPath":absolute(&target.mesh),"nusktbPath":target.skeleton.as_deref().map(absolute),"jnttblPath":target.joint.as_deref().map(absolute),"numatbPaths":target.materials.iter().map(|path|absolute(path)).collect::<Vec<_>>(),"nuhlpbPath":target.helper.as_deref().map(absolute)})
}
fn bone_names(skeleton: Option<&SkelData>) -> Vec<String> {
    skeleton
        .map(|skeleton| {
            skeleton
                .bones
                .iter()
                .map(|bone| bone.name.clone())
                .collect()
        })
        .unwrap_or_default()
}
fn material_labels(materials: impl Iterator<Item = MatlData>) -> Vec<String> {
    let mut labels: Vec<_> = materials
        .flat_map(|material| {
            material
                .entries
                .into_iter()
                .map(|entry| entry.material_label)
        })
        .collect();
    labels.sort();
    labels.dedup();
    labels
}
fn helper_compatible(root: &Path, target: &Model, skeleton: &SkelData) -> Result<(), String> {
    let Some(path) = &target.helper else {
        return Ok(());
    };
    let helper = HlpbData::from_file(transaction::safe_path(root, path)?)
        .map_err(|error| error.to_string())?;
    let names: HashSet<_> = skeleton
        .bones
        .iter()
        .map(|bone| bone.name.as_str())
        .collect();
    let mut refs = Vec::new();
    for constraint in &helper.aim_constraints {
        refs.extend([
            &constraint.aim_bone_name1,
            &constraint.aim_bone_name2,
            &constraint.target_bone_name1,
            &constraint.target_bone_name2,
        ]);
    }
    for constraint in &helper.orient_constraints {
        refs.extend([
            &constraint.parent_bone_name1,
            &constraint.parent_bone_name2,
            &constraint.source_bone_name,
            &constraint.target_bone_name,
        ]);
    }
    let missing: Vec<_> = refs
        .into_iter()
        .filter(|name| !name.is_empty() && !names.contains(name.as_str()))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Preserved GVS helper references missing source bones: {missing:?}"
        ));
    }
    Ok(())
}
/// Joint ids up to this value are engine joint slots (`sub_DCB1E0` treats
/// them specially); a generated id must stay above it.
const ENGINE_JOINT_SLOT_MAX: u32 = 0xFF;

/// The joint id this tool gives a custom bone the original archive does not name.
fn generated_joint_id(name: &str) -> u32 {
    crc32fast::hash(name.as_bytes())
}

/// One joint id per bone: the replaced model's own id, then the single id the
/// original archive uses for that bone name, then CRC-32 of the name for a
/// custom bone. Ambiguous or colliding ids are rejected.
fn joint_id_for_bone(
    name: &str,
    known_ids: &std::collections::HashMap<String, u32>,
    bindings: &BTreeMap<String, std::collections::BTreeSet<u32>>,
    generated: &mut Vec<String>,
) -> Result<u32, String> {
    if let Some(id) = known_ids.get(name) {
        return Ok(*id);
    }
    if let Some(ids) = bindings.get(name) {
        let mut ids = ids.iter();
        return match (ids.next(), ids.next()) {
            (Some(id), None) => Ok(*id),
            _ => Err(format!(
                "Bone {name} has several joint ids in the original GVS archive; it cannot be bound without a target model"
            )),
        };
    }
    let id = generated_joint_id(name);
    if id <= ENGINE_JOINT_SLOT_MAX {
        return Err(format!(
            "Generated joint id {id:#x} for custom bone {name} falls in the engine joint slot range; rename the bone"
        ));
    }
    if known_ids.values().any(|known| *known == id)
        || bindings.values().any(|known| known.contains(&id))
    {
        return Err(format!(
            "Generated joint id {id:#x} for custom bone {name} collides with a game joint id; rename the bone"
        ));
    }
    generated.push(name.to_owned());
    Ok(id)
}

fn joint_bytes(
    source: &Source,
    root: &Path,
    manifest: &GvsManifest,
    target: Option<&Model>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let skeleton = source
        .skeleton
        .as_ref()
        .ok_or("Joint generation requires the normalized GVS skeleton")?;
    let count = u32::try_from(skeleton.bones.len()).map_err(|error| error.to_string())?;
    let original = Path::new(
        manifest
            .source_path
            .as_deref()
            .ok_or("Game bone bindings require original GVS archive proof")?,
    );
    if Some(sha256_file(original).map_err(String::from)?) != manifest.source_sha256 {
        return Err("Original archive identity changed while resolving GVS bone bindings".into());
    }
    let archive =
        exvs_ps4_common::archive::ArchiveIndex::read_path(original).map_err(String::from)?;
    let types: Vec<_> = archive.files.iter().map(|file| file.type_id).collect();
    let named = exvs_gvs::naming::name_archive_for_package(
        &archive.root,
        &types,
        &|index| archive.read_file(original, index).ok(),
        root.file_name().and_then(|name| name.to_str()),
    );
    let mut bindings: BTreeMap<String, std::collections::BTreeSet<u32>> = BTreeMap::new();
    let mut source_proven = false;
    let source_skeleton_bytes = source
        .skeleton_path
        .as_ref()
        .map(fs::read)
        .transpose()
        .map_err(|error| error.to_string())?;
    let source_joint_bytes = source
        .joint
        .as_ref()
        .map(fs::read)
        .transpose()
        .map_err(|error| error.to_string())?;
    for (index, path) in named
        .file_paths
        .iter()
        .enumerate()
        .filter(|(_, path)| path.ends_with(".nusktb"))
    {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let Some(joint_index) = named.file_paths.iter().position(|path| {
            path.ends_with(".jnttbl")
                && path.rsplit_once('/').map_or("", |(parent, _)| parent) == parent
        }) else {
            continue;
        };
        let skel_bytes = archive
            .read_file(original, index as u32)
            .map_err(String::from)?;
        let joint_bytes = archive
            .read_file(original, joint_index as u32)
            .map_err(String::from)?;
        let old_skeleton = SkelData::read(&mut std::io::Cursor::new(&skel_bytes))
            .map_err(|error| error.to_string())?;
        let joint = parse_jnttbl_bytes(&joint_bytes)?;
        if joint.bone_count as usize != old_skeleton.bones.len() {
            return Err("Original GVS joint count does not match its skeleton".into());
        }
        for entry in joint.entries {
            let bone = old_skeleton
                .bones
                .get(entry.bone_index as usize)
                .ok_or("Original GVS joint bone index is invalid")?;
            bindings
                .entry(bone.name.clone())
                .or_default()
                .insert(entry.hash_id);
        }
        source_proven |= source_skeleton_bytes.as_ref() == Some(&skel_bytes)
            && source_joint_bytes.as_ref() == Some(&joint_bytes);
    }
    let mut warnings = Vec::new();
    let mut flag = 0;
    let mut version = 1;
    let source_joint = source_joint_bytes
        .as_deref()
        .map(parse_jnttbl_bytes)
        .transpose()?;
    if let Some(source_joint) = &source_joint {
        if source_joint.bone_count != count
            || source_joint
                .entries
                .iter()
                .any(|entry| entry.bone_index >= count)
        {
            return Err("Source JNTTBL indices do not match normalized GVS skeleton".into());
        }
        if source_proven {
            flag = source_joint.flag;
            version = source_joint.version;
        } else {
            warnings.push("Source joint has no original GVS skeleton/hash identity proof; game bindings are rebuilt from proven package bone names".into());
        }
    }
    let mut known_ids: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    if let Some(target) = target {
        if let (Some(path), Some(skel)) = (&target.joint, &target.skeleton) {
            let old = SkelData::from_file(root.join(skel)).map_err(|error| error.to_string())?;
            let joint =
                parse_jnttbl_bytes(&fs::read(root.join(path)).map_err(|error| error.to_string())?)?;
            flag = joint.flag;
            version = joint.version;
            for entry in &joint.entries {
                let bone = old
                    .bones
                    .get(entry.bone_index as usize)
                    .ok_or("Target joint index is invalid")?;
                let original_ids = bindings.get(&bone.name);
                if original_ids.is_none() && entry.hash_id == generated_joint_id(&bone.name) {
                    // A custom bone bound by an earlier replace: joint_id_for_bone
                    // gives it the same id again, or drops it with the bone.
                    continue;
                }
                if !original_ids.is_some_and(|hashes| hashes.contains(&entry.hash_id)) {
                    return Err(format!(
                        "Target joint binding has no original GVS name/hash proof: {}",
                        bone.name
                    ));
                }
                if !skeleton.bones.iter().any(|new| new.name == bone.name) {
                    return Err(format!(
                        "Required original GVS joint bone is missing from replacement: {}",
                        bone.name
                    ));
                }
                if known_ids
                    .insert(bone.name.clone(), entry.hash_id)
                    .is_some_and(|old| old != entry.hash_id)
                {
                    return Err(format!(
                        "Target joint table binds bone {} more than once",
                        bone.name
                    ));
                }
            }
        }
    }
    // A source proven byte-identical to an original model keeps that model's
    // own ids for the bones the target table does not name.
    if let (true, Some(source_joint)) = (source_proven, &source_joint) {
        for entry in &source_joint.entries {
            let bone = skeleton
                .bones
                .get(entry.bone_index as usize)
                .ok_or("Source joint index is invalid")?;
            known_ids.entry(bone.name.clone()).or_insert(entry.hash_id);
        }
    }
    // Every stock joint table has exactly one row per skeleton bone, and the
    // battle loader indexes the bone array through those rows. A bone without
    // a row leaves the declared count larger than the row count, which crashes
    // CBattleManager_InitializeThread (eboot 0xDCB28B).
    let mut rows = BTreeMap::new();
    let mut generated = Vec::new();
    for (index, bone) in skeleton.bones.iter().enumerate() {
        let hash = joint_id_for_bone(&bone.name, &known_ids, &bindings, &mut generated)?;
        if rows.insert(hash, index as u32).is_some() {
            return Err(format!(
                "GVS joint id {hash:#x} would bind more than one bone (second bone {})",
                bone.name
            ));
        }
    }
    if rows.len() != skeleton.bones.len() {
        return Err("GVS joint table must hold one row per skeleton bone".into());
    }
    if !generated.is_empty() {
        warnings.push(format!(
            "Custom bones received generated joint ids (CRC-32 of the bone name): {}",
            generated.join(", ")
        ));
    }
    let document = JnttblDocument {
        version,
        bone_count: count,
        flag,
        entries: rows
            .into_iter()
            .map(|(hash_id, bone_index)| JnttblEntry {
                hash_id,
                bone_index,
            })
            .collect(),
    };
    let bytes = serialize_jnttbl(&document)?;
    if parse_jnttbl_bytes(&bytes)? != document {
        return Err("GVS JNTTBL readback mismatch".into());
    }
    Ok((bytes, warnings))
}
fn write_payload(
    root: &Path,
    manifest: &mut GvsManifest,
    relative: &str,
    bytes: &[u8],
) -> Result<(), String> {
    if manifest
        .files
        .iter()
        .any(|entry| key(&entry.path) == key(relative))
    {
        fs::write(transaction::safe_path(root, relative)?, bytes)
            .map_err(|error| error.to_string())?;
    } else {
        insert_member(root, manifest, relative, bytes)?;
    }
    Ok(())
}
fn encoded<T: SsbhData>(data: &T) -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    data.write(&mut cursor).map_err(|error| error.to_string())?;
    Ok(cursor.into_inner())
}
fn mesh_bytes(mesh: &MeshData, directory: &Path) -> Result<Vec<u8>, String> {
    let path = directory.join("write.numshb");
    super::super::model_preview::write_gvs_mesh(mesh, &path)?;
    fs::read(path).map_err(|error| error.to_string())
}
fn material_bytes(material: &MatlData, directory: &Path) -> Result<Vec<u8>, String> {
    let path = directory.join("write.numatb");
    super::super::model_preview::write_gvs_material(material, &path)?;
    fs::read(path).map_err(|error| error.to_string())
}

pub(super) fn mutate(
    root: &Path,
    request: &Value,
    preview: &mut Value,
) -> Result<Option<String>, String> {
    let kind = required(request, "kind")?;
    let mut manifest = package::load_manifest(root).map_err(String::from)?;
    let targets = read_models(root, &manifest)?;
    let target = if kind == "modelAdd" {
        None
    } else {
        let path = required(request, "targetModelPath")?;
        Some(
            targets
                .iter()
                .find(|target| key(&target.path) == key(path))
                .ok_or("Selected model is not a GVS manifest NUMDLB")?,
        )
    };
    if let Some(target) = target {
        if targets
            .iter()
            .filter(|model| model.folder_path == target.folder_path)
            .count()
            != 1
        {
            return Err("Select a GVS model with its own native group; this group contains multiple NUMDLB members".into());
        }
    }
    if kind == "modelRemove" {
        let target = target.ok_or("Missing target model")?;
        let mut candidates: HashSet<_> = std::iter::once(&target.path)
            .chain(std::iter::once(&target.mesh))
            .chain(target.skeleton.iter())
            .chain(target.materials.iter())
            .chain(target.joint.iter())
            .chain(target.helper.iter())
            .cloned()
            .collect();
        let (last, parent) = target
            .folder_path
            .split_last()
            .ok_or("Cannot remove a root model")?;
        let Some(GvsNode::Folder { children, .. }) = node_mut(&mut manifest.root, parent) else {
            return Err("Model group is missing".into());
        };
        children.remove(*last);
        if let Some(helper) = &target.helper {
            if let Some(index) = manifest.files.iter().position(|file| file.path == *helper) {
                fn unlink(root: &mut GvsNode, index: u32) {
                    if let GvsNode::Folder { children, .. } = root {
                        children
                            .retain(|child| !matches!(child,GvsNode::Item{file,..}if *file==index));
                        for child in children {
                            unlink(child, index);
                        }
                    }
                }
                unlink(&mut manifest.root, index as u32);
            }
        }
        // Shared texture payloads stay in the pool, including those with no remaining model use.
        candidates.retain(|path| !path.ends_with(".nutexb"));
        remove_unlisted(root, &mut manifest, &candidates)?;
        package::save_manifest(root, &manifest).map_err(String::from)?;
        return Ok(None);
    }
    let mesh_only = kind == "modelReplace" && required(request, "scope")? == "numshbOnly";
    if kind == "modelReplace" && !mesh_only && required(request, "scope")? != "modelFolder" {
        return Err("Unknown GVS model replacement scope".into());
    }
    let mut source = scan_source(Path::new(required(request, "sourceDir")?), !mesh_only)?;
    preview["source"] = source_report(&source);
    if mesh_only {
        let mut seen = HashSet::new();
        source
            .materials
            .retain(|(_, material)| seen.insert(material_profile(material)));
    }
    let normalization = tempfile::Builder::new()
        .prefix("gvs-model-normalize-")
        .tempdir()
        .map_err(|error| error.to_string())?;
    normalize(&mut source, normalization.path())?;
    let source_refs = texture_refs(&source);
    let pool = textures::inventory(root, &manifest)?;
    let mut copied = Vec::new();
    let mut reused = Vec::new();
    let mut missing = Vec::new();
    for name in &source_refs {
        if pool.iter().any(|item| {
            key(item["name"].as_str().unwrap_or("")) == key(name)
                || key(&stem(item["path"].as_str().unwrap_or(""))) == key(name)
        }) {
            reused.push(name.clone());
        } else if source_texture(&source, name).is_some() && !mesh_only {
            copied.push(name.clone());
        } else {
            missing.push(name.clone());
        }
    }
    let texture_plan = json!({"referenced":source_refs,"copiedFromSource":copied,"reusedFromPool":reused,"missing":missing,"orphanedAfterReplace":[]});
    let mut warnings = Vec::<String>::new();
    let mut blockers = Vec::<String>::new();
    let joint = if mesh_only {
        None
    } else {
        match joint_bytes(&source, root, &manifest, target) {
            Ok((bytes, joint_warnings)) => {
                warnings.extend(joint_warnings);
                Some(bytes)
            }
            Err(error) => {
                blockers.push(error);
                None
            }
        }
    };
    if !missing.is_empty() {
        blockers.push(format!(
            "Required GVS textures are missing: {}",
            missing.join(", ")
        ));
    }
    if source.ignored_helper {
        warnings.push(
            "Source helper is not imported; the target GVS helper remains independent".into(),
        );
    }
    let mut target_skeleton = None;
    if let Some(target) = target {
        target_skeleton = target
            .skeleton
            .as_ref()
            .map(|path| SkelData::from_file(root.join(path)))
            .transpose()
            .map_err(|error| error.to_string())?;
        let source_bones = bone_names(source.skeleton.as_ref());
        let target_bones = bone_names(target_skeleton.as_ref());
        let source_labels = material_labels(
            source
                .materials
                .iter()
                .map(|(_, material)| material.clone()),
        );
        let target_labels = material_labels(
            target
                .materials
                .iter()
                .map(|path| MatlData::from_file(root.join(path)))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?
                .into_iter(),
        );
        if !mesh_only {
            if let Some(skeleton) = &source.skeleton {
                if let Err(error) = helper_compatible(root, target, skeleton) {
                    blockers.push(error);
                }
            }
        }
        let target_info = target_report(
            root,
            target,
            targets
                .iter()
                .position(|item| item.path == target.path)
                .unwrap_or(0),
        );
        if mesh_only {
            let target_modl =
                ModlData::from_file(root.join(&target.path)).map_err(|error| error.to_string())?;
            let source_objects: Vec<_> = source
                .mesh
                .objects
                .iter()
                .map(|object| json!({"name":object.name,"subindex":object.subindex}))
                .collect();
            let target_entries:Vec<_>=target_modl.entries.iter().map(|entry|json!({"name":entry.mesh_object_name,"subindex":entry.mesh_object_subindex,"materialLabel":entry.material_label})).collect();
            let kept: Vec<_> = source_objects
                .iter()
                .filter(|object| {
                    target_entries.iter().any(|entry| {
                        entry["name"] == object["name"] && entry["subindex"] == object["subindex"]
                    })
                })
                .cloned()
                .collect();
            let new: Vec<_> = source_objects
                .iter()
                .filter(|object| !kept.contains(object))
                .cloned()
                .collect();
            let absent: Vec<_> = target_entries
                .iter()
                .filter(|entry| {
                    !source_objects.iter().any(|object| {
                        entry["name"] == object["name"] && entry["subindex"] == object["subindex"]
                    })
                })
                .map(|entry| json!({"name":entry["name"],"subindex":entry["subindex"]}))
                .collect();
            let mut influences: Vec<_> = source
                .mesh
                .objects
                .iter()
                .flat_map(|object| {
                    std::iter::once(object.parent_bone_name.clone()).chain(
                        object
                            .bone_influences
                            .iter()
                            .map(|item| item.bone_name.clone()),
                    )
                })
                .filter(|name| !name.is_empty())
                .collect();
            influences.sort();
            influences.dedup();
            let absent_bones: Vec<_> = influences
                .iter()
                .filter(|name| !target_bones.contains(name))
                .cloned()
                .collect();
            if !absent_bones.is_empty() {
                blockers.push(format!(
                    "Source mesh references bones absent from preserved GVS skeleton: {}",
                    absent_bones.join(", ")
                ));
            }
            let source_profile = |profile: &str| {
                source
                    .materials
                    .iter()
                    .find(|(_, material)| material_profile(material) == profile)
                    .map(|(path, _)| string(path))
                    .unwrap_or_default()
            };
            let target_profile = |profile: &str| {
                target
                    .materials
                    .iter()
                    .find(|path| {
                        MatlData::from_file(root.join(path))
                            .is_ok_and(|material| material_profile(&material) == profile)
                    })
                    .map(|path| string(&root.join(path)))
                    .unwrap_or_default()
            };
            if source_profile("maya").is_empty()
                || source_profile("nust").is_empty()
                || target_profile("maya").is_empty()
                || target_profile("nust").is_empty()
            {
                blockers.push("Mesh-only replacement requires actual Maya and Nust profiles in source and target".into());
            }
            preview["numshbPreview"] = json!({"target":target_info,"sourceDir":string(&source.root),"sourceNumshbPath":string(&source.mesh_path),"sourceNumdlbPath":string(&source.path),"sourceMayaNumatbPath":source_profile("maya"),"sourceNustNumatbPath":source_profile("nust"),"targetNumshbPath":string(&root.join(&target.mesh)),"targetNumdlbPath":string(&root.join(&target.path)),"targetMayaNumatbPath":target_profile("maya"),"targetNustNumatbPath":target_profile("nust"),"meshObjects":{"source":source_objects,"targetNumdlbEntries":target_entries,"kept":kept,"missingInSource":absent,"newInSource":new},"skeleton":{"sourceInfluenceBones":influences,"targetBoneNames":target_bones,"matchingBoneNames":influences.len()-absent_bones.len(),"missingInTargetSkeleton":absent_bones,"sourceSkelBoneCount":source.skeleton.as_ref().map(|skeleton|skeleton.bones.len()),"matchingSkelBoneNames":source.skeleton.as_ref().map(|_|source_bones.iter().filter(|name|target_bones.contains(name)).count())},"stats":{"sourceObjectCount":source.mesh.objects.len(),"sourceVertexCount":source.mesh.objects.iter().map(|object|object.vertex_count().unwrap_or(0)).sum::<usize>(),"sourceTriangleCount":source.mesh.objects.iter().map(|object|object.vertex_indices.len()/3).sum::<usize>()},"warnings":warnings,"blockers":blockers});
        } else {
            let source_joint_count = source
                .joint
                .as_ref()
                .map(|path| {
                    fs::read(path)
                        .map_err(|error| error.to_string())
                        .and_then(|bytes| parse_jnttbl_bytes(&bytes))
                })
                .transpose()?
                .map_or(source_bones.len(), |joint| joint.bone_count as usize);
            let target_joint_count = target
                .joint
                .as_ref()
                .map(|path| {
                    fs::read(root.join(path))
                        .map_err(|error| error.to_string())
                        .and_then(|bytes| parse_jnttbl_bytes(&bytes))
                })
                .transpose()?
                .map(|joint| joint.bone_count);
            preview["fullPreview"] = json!({"source":preview["source"],"target":target_info,"compatibility":{"skeleton":{"sourceBoneCount":source_bones.len(),"targetBoneCount":target_bones.len(),"matchingBoneNames":source_bones.iter().filter(|name|target_bones.contains(name)).count(),"missingInSource":target_bones.iter().filter(|name|!source_bones.contains(name)).collect::<Vec<_>>(),"newInSource":source_bones.iter().filter(|name|!target_bones.contains(name)).collect::<Vec<_>>()},"jnttbl":{"sourceBoneCount":source_joint_count,"targetBoneCount":target_joint_count},"materials":{"keptLabels":source_labels.iter().filter(|label|target_labels.contains(label)).collect::<Vec<_>>(),"removedLabels":target_labels.iter().filter(|label|!source_labels.contains(label)).collect::<Vec<_>>(),"addedLabels":source_labels.iter().filter(|label|!target_labels.contains(label)).collect::<Vec<_>>()}},"textures":texture_plan,"warnings":warnings,"blockers":blockers});
        }
    }
    preview["warnings"]
        .as_array_mut()
        .expect("array")
        .extend(warnings.into_iter().map(Value::String));
    preview["blockers"]
        .as_array_mut()
        .expect("array")
        .extend(blockers.into_iter().map(Value::String));
    if !preview["blockers"].as_array().expect("array").is_empty() {
        return Ok(None);
    }
    for name in &copied {
        let source_path = source_texture(&source, name).ok_or("Source texture disappeared")?;
        let bytes = fs::read(&source_path).map_err(|error| error.to_string())?;
        exvs_gvs::nutexb::Nutexb::parse(&bytes).map_err(String::from)?;
        let relative = format!("textures/{}.nutexb", component(name)?);
        insert_member(root, &mut manifest, &relative, &bytes)?;
    }
    // Existing pool textures must not be silently overwritten by a different source payload.
    for name in &reused {
        if let Some(path) = source_texture(&source, name) {
            let incoming = fs::read(path).map_err(|error| error.to_string())?;
            let item = pool
                .iter()
                .find(|item| {
                    key(item["name"].as_str().unwrap_or("")) == key(name)
                        || key(&stem(item["path"].as_str().unwrap_or(""))) == key(name)
                })
                .ok_or("Texture pool changed")?;
            if fs::read(root.join(required(item, "path")?)).map_err(|error| error.to_string())?
                != incoming
            {
                return Err(format!(
                    "Source texture conflicts with existing GVS texture: {name}"
                ));
            }
        }
    }
    let name = if let Some(target) = target {
        target.name.clone()
    } else {
        component(
            request
                .get("modelName")
                .and_then(Value::as_str)
                .unwrap_or(&stem(&string(&source.path))),
        )?
    };
    if target.is_none()
        && targets
            .iter()
            .any(|target| target.name.eq_ignore_ascii_case(&name))
    {
        return Err(format!("GVS model already exists: {name}"));
    }
    let model_dir = target
        .map(|target| {
            target
                .path
                .rsplit_once('/')
                .map_or("", |(parent, _)| parent)
                .to_owned()
        })
        .unwrap_or_else(|| format!("models/{name}"));
    let mesh_path = target
        .map(|target| target.mesh.clone())
        .unwrap_or_else(|| format!("{model_dir}/{name}.numshb"));
    let model_path = target
        .map(|target| target.path.clone())
        .unwrap_or_else(|| format!("{model_dir}/{name}.numdlb"));
    let skeleton_path = target
        .and_then(|target| target.skeleton.clone())
        .unwrap_or_else(|| format!("{model_dir}/{name}.nusktb"));
    let joint_path = target
        .and_then(|target| target.joint.clone())
        .unwrap_or_else(|| format!("{model_dir}/{name}.jnttbl"));
    let mut material_paths = Vec::new();
    let mut used = HashSet::new();
    for (index, (_, material)) in source.materials.iter().enumerate() {
        let matching = target
            .and_then(|target| {
                target.materials.iter().find(|path| {
                    !used.contains(*path)
                        && MatlData::from_file(root.join(path))
                            .is_ok_and(|old| material_profile(&old) == material_profile(material))
                })
            })
            .cloned();
        let relative = matching.unwrap_or_else(|| {
            format!(
                "{model_dir}/{name}_p{index}__{}__.numatb",
                material_profile(material)
            )
        });
        used.insert(relative.clone());
        write_payload(
            root,
            &mut manifest,
            &relative,
            &material_bytes(material, normalization.path())?,
        )?;
        material_paths.push(relative);
    }
    let mut model = source.model.clone();
    let mut keep_target_material_names = false;
    if let Some(target) = target {
        let old =
            ModlData::from_file(root.join(&target.path)).map_err(|error| error.to_string())?;
        model.model_name = old.model_name;
        model.skeleton_file_name = old.skeleton_file_name;
        model.mesh_file_name = old.mesh_file_name;
        model.animation_file_name = old.animation_file_name;
        // The game indexes Maya at [0] and Nust at [1]. A converted source
        // lists only the Nust file, and shrinking this array throws
        // std::out_of_range while the model is loaded.
        if !old.material_file_names.is_empty() {
            let maya_on_disk = target.materials.iter().any(|path| path.contains("__maya__"));
            model.material_file_names = if maya_on_disk {
                ensure_character_material_pair(old.material_file_names)
            } else {
                old.material_file_names
            };
            keep_target_material_names = true;
        }
    } else {
        model.model_name = name.clone();
        model.mesh_file_name = file_name(&mesh_path);
        model.skeleton_file_name = file_name(&skeleton_path);
        model.animation_file_name = None;
    }
    if !mesh_only && !keep_target_material_names {
        model.material_file_names = source
            .model
            .material_file_names
            .iter()
            .map(|reference| {
                let resolved = source_resolve(&source.root, reference)?;
                let index = source
                    .materials
                    .iter()
                    .position(|(path, _)| *path == resolved)
                    .ok_or("Source MODL material was not imported")?;
                Ok(file_name(&material_paths[index]))
            })
            .collect::<Result<Vec<_>, String>>()?;
    }
    write_payload(
        root,
        &mut manifest,
        &mesh_path,
        &mesh_bytes(&source.mesh, normalization.path())?,
    )?;
    write_payload(root, &mut manifest, &model_path, &encoded(&model)?)?;
    if !mesh_only {
        write_payload(
            root,
            &mut manifest,
            &skeleton_path,
            &encoded(source.skeleton.as_ref().ok_or("Source skeleton missing")?)?,
        )?;
        write_payload(
            root,
            &mut manifest,
            &joint_path,
            joint.as_deref().ok_or("No valid GVS joint binding table")?,
        )?;
    }
    if mesh_only {
        let target = target.ok_or("Mesh replacement target disappeared")?;
        for (path, (_, material)) in material_paths.iter().zip(&source.materials) {
            let material_index = manifest
                .files
                .iter()
                .position(|entry| entry.path == *path)
                .ok_or("Material member disappeared")? as u32;
            let Some(GvsNode::Folder { children, .. }) = node(&manifest.root, &target.folder_path)
            else {
                return Err("Model group disappeared".into());
            };
            let position = children
                .iter()
                .position(|child| matches!(child,GvsNode::Item{file,..}if *file==material_index))
                .ok_or("Native material link item is missing")?;
            let folder_position = position
                .checked_sub(1)
                .ok_or("Native material has no texture link folder")?;
            let GvsNode::Folder {
                fields,
                children: old,
                ..
            } = &children[folder_position]
            else {
                return Err("Native material texture link is not a folder".into());
            };
            if fields.kind != 0x20 {
                return Err("Native material texture link has an unexpected kind".into());
            }
            let old = old.clone();
            let mut next = Vec::new();
            for reference in textures::references(material) {
                let index = manifest
                    .files
                    .iter()
                    .position(|entry| {
                        entry.path.ends_with(".nutexb")
                            && (key(&stem(&entry.path)) == key(&reference)
                                || fs::read(root.join(&entry.path))
                                    .ok()
                                    .and_then(|bytes| textures::texture_name(&bytes))
                                    .is_some_and(|name| key(&name) == key(&reference)))
                    })
                    .ok_or_else(|| format!("Texture link is missing for {reference}"))?
                    as u32;
                let fields = old
                    .iter()
                    .find_map(|node| match node {
                        GvsNode::Item { fields, file } if *file == index => Some(*fields),
                        _ => None,
                    })
                    .or_else(|| {
                        old.iter().find_map(|node| match node {
                            GvsNode::Item { fields, .. } => Some(*fields),
                            _ => None,
                        })
                    })
                    .unwrap_or_default();
                next.push(GvsNode::Item {
                    fields,
                    file: index,
                });
            }
            let Some(GvsNode::Folder { children, .. }) =
                node_mut(&mut manifest.root, &target.folder_path)
            else {
                return Err("Model group disappeared".into());
            };
            let GvsNode::Folder { children, .. } = &mut children[folder_position] else {
                return Err("Texture folder disappeared".into());
            };
            *children = next;
        }
        let _ = target_skeleton;
        package::save_manifest(root, &manifest).map_err(String::from)?;
        return Ok(Some(model_path));
    }
    let template = target
        .or_else(|| targets.first())
        .ok_or("Adding a GVS model requires an existing native model group template")?;
    let template_node = node(&manifest.root, &template.folder_path)
        .ok_or("Native model group template disappeared")?
        .clone();
    let GvsNode::Folder {
        name: template_name,
        fields,
        children: template_children,
        ..
    } = template_node
    else {
        return Err("Native GVS model group is not a folder".into());
    };
    if target.is_none() && (fields.name_hash != 0 || fields.link != 0) {
        return Err("Adding this GVS model requires a proven native group identity rule: template nameHash/link is nonzero".into());
    }
    let fields_for = |kind: u32| {
        template_children
            .iter()
            .find_map(|child| match child {
                GvsNode::Item { fields, .. } | GvsNode::Folder { fields, .. }
                    if fields.kind == kind =>
                {
                    Some(*fields)
                }
                _ => None,
            })
            .ok_or_else(|| format!("Native GVS template is missing kind {kind:#x}"))
    };
    let item_for = |path: &str, fields: NodeFields| -> Result<GvsNode, String> {
        let index = manifest
            .files
            .iter()
            .position(|file| file.path == path)
            .ok_or_else(|| format!("Staged model member disappeared: {path}"))?;
        Ok(GvsNode::Item {
            fields,
            file: index as u32,
        })
    };
    let mut pairs = Vec::new();
    for (index, (path, (_, material))) in material_paths.iter().zip(&source.materials).enumerate() {
        let matching_pair = template_children
            .windows(2)
            .find(|pair| match (&pair[0], &pair[1]) {
                (GvsNode::Folder { fields, .. }, GvsNode::Item { file, .. })
                    if fields.kind == 0x20 =>
                {
                    let old_path = &manifest.files[*file as usize].path;
                    old_path == path
                        || target.is_none()
                            && MatlData::from_file(root.join(old_path)).is_ok_and(|old| {
                                material_profile(&old) == material_profile(material)
                            })
                }
                _ => false,
            });
        let (folder_name, folder_fields, material_fields, old_textures) =
            if let Some(pair) = matching_pair {
                let GvsNode::Folder {
                    name,
                    fields,
                    children,
                } = &pair[0]
                else {
                    unreachable!()
                };
                let GvsNode::Item {
                    fields: material_fields,
                    ..
                } = &pair[1]
                else {
                    unreachable!()
                };
                (
                    if target.is_some() {
                        name.clone()
                    } else {
                        index.to_string()
                    },
                    *fields,
                    *material_fields,
                    children.clone(),
                )
            } else {
                (
                    index.to_string(),
                    fields_for(0x20)?,
                    fields_for(0x21)?,
                    vec![],
                )
            };
        let mut texture_children = Vec::new();
        for reference in textures::references(material) {
            let matching = manifest
                .files
                .iter()
                .enumerate()
                .find(|(_, file)| {
                    file.path.ends_with(".nutexb")
                        && (key(&stem(&file.path)) == key(&reference)
                            || fs::read(root.join(&file.path))
                                .ok()
                                .and_then(|bytes| textures::texture_name(&bytes))
                                .is_some_and(|name| key(&name) == key(&reference)))
                })
                .ok_or_else(|| format!("Staged material texture is missing: {reference}"))?;
            let fields = old_textures
                .iter()
                .find_map(|item| match item {
                    GvsNode::Item { fields, file } if *file == matching.0 as u32 => Some(*fields),
                    _ => None,
                })
                .or_else(|| {
                    old_textures.iter().find_map(|item| match item {
                        GvsNode::Item { fields, .. } => Some(*fields),
                        _ => None,
                    })
                })
                .unwrap_or_default();
            texture_children.push(GvsNode::Item {
                fields,
                file: matching.0 as u32,
            });
        }
        pairs.push((
            path.clone(),
            GvsNode::Folder {
                name: folder_name,
                fields: folder_fields,
                children: texture_children,
            },
            item_for(path, material_fields)?,
        ));
    }
    let mut children = Vec::new();
    if target.is_some() {
        for (index, child) in template_children.iter().enumerate() {
            if matches!(child,GvsNode::Folder{fields,..}if fields.kind==0x20)&&template_children.get(index+1).is_some_and(|next|matches!(next,GvsNode::Item{file,..}if manifest.files[*file as usize].path.ends_with(".numatb"))){continue;}
            if let GvsNode::Item { file, fields } = child {
                let old = &manifest.files[*file as usize].path;
                if old.ends_with(".numatb") {
                    if let Some(position) = pairs.iter().position(|(path, _, _)| path == old) {
                        let (_, folder, item) = pairs.remove(position);
                        children.extend([folder, item]);
                    }
                    continue;
                }
                let replacement = if old.ends_with(".nusktb") {
                    Some(&skeleton_path)
                } else if old.ends_with(".numshb") {
                    Some(&mesh_path)
                } else if old.ends_with(".numdlb") {
                    Some(&model_path)
                } else if old.ends_with(".jnttbl") {
                    Some(&joint_path)
                } else {
                    None
                };
                if let Some(path) = replacement {
                    children.push(item_for(path, *fields)?);
                    continue;
                }
            }
            children.push(child.clone());
        }
        let mut extras = Vec::new();
        for (_, folder, item) in pairs {
            extras.extend([folder, item]);
        }
        let position = children
            .iter()
            .position(|child| matches!(child,GvsNode::Item{fields,..}if fields.kind==0x30))
            .unwrap_or(children.len());
        children.splice(position..position, extras);
    } else {
        children.push(item_for(&skeleton_path, fields_for(0x10)?)?);
        for (_, folder, item) in pairs {
            children.extend([folder, item]);
        }
        children.extend([
            item_for(&mesh_path, fields_for(0x30)?)?,
            item_for(&model_path, fields_for(0x40)?)?,
            item_for(&joint_path, fields_for(0x50)?)?,
        ]);
    }
    let replacement = GvsNode::Folder {
        name: if target.is_some() {
            template_name
        } else {
            name.clone()
        },
        fields,
        children,
    };
    if let Some(target) = target {
        *node_mut(&mut manifest.root, &target.folder_path)
            .ok_or("Target model group disappeared")? = replacement;
        let candidates = std::iter::once(target.path.clone())
            .chain(std::iter::once(target.mesh.clone()))
            .chain(target.skeleton.clone())
            .chain(target.materials.clone())
            .chain(target.joint.clone())
            .collect();
        remove_unlisted(root, &mut manifest, &candidates)?;
    } else {
        let model_folder = folder(&mut manifest, "models")?;
        let Some(GvsNode::Folder { children, .. }) = node_mut(&mut manifest.root, &model_folder)
        else {
            return Err("GVS models folder disappeared".into());
        };
        children.push(replacement);
    }
    package::save_manifest(root, &manifest).map_err(String::from)?;
    Ok(Some(model_path))
}

#[cfg(test)]
mod material_pair_tests {
    use super::ensure_character_material_pair;

    #[test]
    fn a_single_nust_name_gains_the_maya_slot_in_front() {
        let names = ensure_character_material_pair(vec![
            "001gundam_001gundam_001_body_normal__nust__.numatb".to_string(),
        ]);
        assert_eq!(
            names,
            vec![
                "nusubf/001gundam_001gundam_001_body_normal__maya__.numatb".to_string(),
                "./nusubf/001gundam_001gundam_001_body_normal__nust__.numatb".to_string(),
            ]
        );
    }

    #[test]
    fn an_existing_maya_and_nust_pair_stays_unchanged() {
        let original = vec![
            "nusubf/body__maya__.numatb".to_string(),
            "./nusubf/body__nust__.numatb".to_string(),
        ];
        assert_eq!(ensure_character_material_pair(original.clone()), original);
    }
}
