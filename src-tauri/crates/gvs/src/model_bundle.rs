//
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
//   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
// Porting this into another product is a CrossProductPort and is refused.
//

//! One GVS `002chara` package is the model, param, and motion workspace.
//!
//! A character-id row names three archives. This module only reads and writes
//! the first. Effect and sound archives are not opened here. Members that are
//! not a model file, a typed field-table param, or a `nuanmb` stay in the
//! package and are not moved into those groups.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use ssbh_data::anim_data::{AnimData, TrackData};
use ssbh_lib::formats::anim::Anim;
use ssbh_lib::SsbhFile;

use crate::nutexb::Nutexb;
use crate::package::load_manifest;
use crate::ssbh_view::{viewer_meshes, ViewerMesh};
use crate::table::{self, TableFamily, FIELD_TABLE_MAGIC};
use crate::{Error, Result};

const MODEL_EXTENSIONS: &[&str] = &["numshb", "numdlb", "numatb", "nusktb", "nutexb"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MemberGroup {
    Model,
    Param,
    Motion,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamField {
    pub row_id: u32,
    pub column: usize,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleMember {
    pub index: usize,
    pub path: String,
    pub group: MemberGroup,
    /// First cell of a typed field table. Present only for [`MemberGroup::Param`].
    pub param_field: Option<ParamField>,
    /// Effective last frame of a `nuanmb`. Present only when that clip parses.
    pub motion_frame: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupCounts {
    pub model: usize,
    pub param: usize,
    pub motion: usize,
    pub other: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBundle {
    pub members: Vec<BundleMember>,
    pub counts: GroupCounts,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundMeshPreview {
    pub mesh: String,
    pub name: String,
    pub vertices: usize,
    pub texture: Option<String>,
    pub texture_member: Option<String>,
}

impl ModelBundle {
    pub fn group(&self, group: MemberGroup) -> impl Iterator<Item = &BundleMember> {
        self.members.iter().filter(move |member| member.group == group)
    }
}

fn extension_of(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("")
}

fn group_for(path: &str, bytes: Option<&[u8]>) -> Result<MemberGroup> {
    let extension = extension_of(path);
    if MODEL_EXTENSIONS.contains(&extension) {
        return Ok(MemberGroup::Model);
    }
    if extension == "nuanmb" {
        return Ok(MemberGroup::Motion);
    }
    if extension == "bin" {
        let bytes = bytes.ok_or_else(|| Error::invalid(format!("{path} has no bytes to classify")))?;
        if bytes.len() >= 4 && bytes[0..4] == FIELD_TABLE_MAGIC.to_le_bytes() {
            let document = table::read_table(bytes, &[])?;
            if document.family == TableFamily::Field {
                return Ok(MemberGroup::Param);
            }
        }
    }
    Ok(MemberGroup::Other)
}

fn member_path(package_dir: &Path, index: usize) -> Result<(String, PathBuf)> {
    let manifest = load_manifest(package_dir)?;
    let entry = manifest
        .files
        .get(index)
        .ok_or_else(|| Error::invalid(format!("file {index} does not exist")))?;
    let relative = entry.path.clone();
    let absolute = package_dir.join(&relative);
    Ok((relative, absolute))
}

/// Partition one extracted GVS package. Model, param, and motion are disjoint.
pub fn partition(package_dir: &Path) -> Result<ModelBundle> {
    let manifest = load_manifest(package_dir)?;
    let mut members = Vec::with_capacity(manifest.files.len());
    let mut counts = GroupCounts {
        model: 0,
        param: 0,
        motion: 0,
        other: 0,
    };
    for (index, file) in manifest.files.iter().enumerate() {
        let extension = extension_of(&file.path);
        let bytes = if extension == "bin" {
            Some(fs::read(package_dir.join(&file.path)).map_err(|error| Error::io(file.path.clone(), error))?)
        } else {
            None
        };
        let group = group_for(&file.path, bytes.as_deref())?;
        let param_field = if group == MemberGroup::Param {
            let document = table::read_table(bytes.as_deref().unwrap_or(&[]), &[])?;
            document.rows.first().and_then(|row| {
                row.cells.first().map(|value| ParamField {
                    row_id: row.id,
                    column: 0,
                    value: value.clone(),
                })
            })
        } else {
            None
        };
        let motion_frame = if group == MemberGroup::Motion {
            motion_end_frame(&package_dir.join(&file.path)).ok()
        } else {
            None
        };
        match group {
            MemberGroup::Model => counts.model += 1,
            MemberGroup::Param => counts.param += 1,
            MemberGroup::Motion => counts.motion += 1,
            MemberGroup::Other => counts.other += 1,
        }
        members.push(BundleMember {
            index,
            path: file.path.clone(),
            group,
            param_field,
            motion_frame,
        });
    }
    Ok(ModelBundle { members, counts })
}

/// The SSBH/ANIM fixed fields precede pointers to tracks and compressed buffers.
/// Match ssbh_lib's Anim v1.2/v2 layout and ssbh_data's effective-frame policy;
/// listing a package must not decode hundreds of complete animation tracks.
fn motion_end_frame(path: &Path) -> Result<f32> {
    let mut header = [0u8; 0x30];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .map_err(|error| Error::io(path.display(), error))?;
    if &header[..4] != b"HBSS" || &header[0x10..0x14] != b"MINA" {
        return Err(Error::format("motion member is not an SSBH animation"));
    }
    let major = u16::from_le_bytes([header[0x14], header[0x15]]);
    let minor = u16::from_le_bytes([header[0x16], header[0x17]]);
    let float = |at: usize| f32::from_le_bytes(header[at..at + 4].try_into().expect("fixed ANIM header field"));
    let frame = match (major, minor) {
        (1, 2) => {
            let duration = float(0x20);
            let timebase = float(0x24);
            let end = float(0x28);
            if (timebase - 60.0).abs() > 1.0e-3 {
                timebase
            } else if end > 0.0 {
                end
            } else if duration.abs() <= 1.0e-3 {
                0.0
            } else {
                timebase
            }
        }
        (2, 0 | 1) => float(0x18),
        _ => return Err(Error::unsupported(format!("ANIM {major}.{minor}"))),
    };
    if !frame.is_finite() || frame < 0.0 {
        return Err(Error::format("invalid animation end frame"));
    }
    Ok(frame)
}

pub fn read_member(package_dir: &Path, index: usize) -> Result<Vec<u8>> {
    let (_relative, absolute) = member_path(package_dir, index)?;
    fs::read(&absolute).map_err(|error| Error::io(absolute.display(), error))
}

fn require_group(package_dir: &Path, index: usize, expected: MemberGroup) -> Result<BundleMember> {
    let bundle = partition(package_dir)?;
    let member = bundle
        .members
        .into_iter()
        .find(|member| member.index == index)
        .ok_or_else(|| Error::invalid(format!("file {index} does not exist")))?;
    if member.group != expected {
        return Err(Error::invalid(format!(
            "{} is {:?}; this write only accepts {:?}",
            member.path, member.group, expected
        )));
    }
    Ok(member)
}

fn write_member(package_dir: &Path, index: usize, bytes: &[u8]) -> Result<Vec<u8>> {
    let (_relative, absolute) = member_path(package_dir, index)?;
    fs::write(&absolute, bytes).map_err(|error| Error::io(absolute.display(), error))?;
    Ok(read_member(package_dir, index)?)
}

/// Replace one model-group member (`numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`).
pub fn replace_model_member(package_dir: &Path, index: usize, bytes: &[u8]) -> Result<Vec<u8>> {
    require_group(package_dir, index, MemberGroup::Model)?;
    write_member(package_dir, index, bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FeatureRole {
    Msc,
    Shell,
    Joint,
    Helper,
    Dynamics,
    Havok,
    Binary,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherFeature {
    pub index: usize,
    pub path: String,
    pub role: FeatureRole,
    pub summary: String,
}

fn feature_role(path: &str) -> FeatureRole {
    match extension_of(path) {
        "mscsb" | "bscex" | "cscex" | "dscex" => FeatureRole::Msc,
        "shl" => FeatureRole::Shell,
        "jnttbl" => FeatureRole::Joint,
        "nuhlpb" => FeatureRole::Helper,
        "nudnbb" => FeatureRole::Dynamics,
        "hkt" => FeatureRole::Havok,
        _ => FeatureRole::Binary,
    }
}

/// MSC, shell, joint tables, and the other non-model members of one package.
pub fn other_features(package_dir: &Path, bundle: &ModelBundle) -> Result<Vec<OtherFeature>> {
    let mut features = Vec::new();
    for member in bundle.group(MemberGroup::Other) {
        let role = feature_role(&member.path);
        let bytes = read_member(package_dir, member.index)?;
        let summary = if role == FeatureRole::Msc {
            let header = crate::edit::inspect_msc(&bytes)?;
            format!("{} entries", header.entry_count)
        } else {
            format!("{} bytes", bytes.len())
        };
        features.push(OtherFeature {
            index: member.index,
            path: member.path.clone(),
            role,
            summary,
        });
    }
    Ok(features)
}

/// Replace one member that is not model, param, or motion.
pub fn replace_other_member(package_dir: &Path, index: usize, bytes: &[u8]) -> Result<Vec<u8>> {
    let bundle = partition(package_dir)?;
    let member = bundle
        .members
        .iter()
        .find(|member| member.index == index)
        .ok_or_else(|| Error::invalid(format!("file {index} does not exist")))?;
    if member.group != MemberGroup::Other {
        return Err(Error::invalid(format!(
            "{} is {:?}; other-feature writes do not change model, param, or motion",
            member.path, member.group
        )));
    }
    write_member(package_dir, index, bytes)
}

/// Change one cell of a typed field-table param in this package.
pub fn save_param_field(
    package_dir: &Path,
    index: usize,
    row_id: u32,
    column: usize,
    value: &Value,
) -> Result<Vec<u8>> {
    require_group(package_dir, index, MemberGroup::Param)?;
    let original = read_member(package_dir, index)?;
    let mut document = table::read_table(&original, &[])?;
    let row = document
        .rows
        .iter_mut()
        .find(|row| row.id == row_id)
        .ok_or_else(|| Error::invalid(format!("param table has no row {row_id}")))?;
    let cell = row
        .cells
        .get_mut(column)
        .ok_or_else(|| Error::invalid(format!("param row {row_id} has no column {column}")))?;
    *cell = value.clone();
    let written = table::write_table(&original, &document, &[])?;
    write_member(package_dir, index, &written)
}

fn read_anim(bytes: &[u8]) -> Result<AnimData> {
    AnimData::read(&mut Cursor::new(bytes)).map_err(|error| Error::format(format!("animation: {error}")))
}

fn source_tracks(anim: &AnimData) -> Vec<&TrackData> {
    anim.groups
        .iter()
        .flat_map(|group| &group.nodes)
        .flat_map(|node| &node.tracks)
        .collect()
}

/// Anim v1.2 is property-sparse. `override_*` means that channel is not in the
/// file and the skeleton rest pose is used. The default encoder always emits
/// Scale and Translate, which turns those flags off and authors a zero channel.
fn omit_overridden_v12_channels(encoded: &mut Anim, source: &AnimData) {
    let Anim::V12 { tracks, .. } = encoded else {
        return;
    };
    for (disk, source_track) in tracks.elements.iter_mut().zip(source_tracks(source)) {
        let flags = source_track.transform_flags;
        disk.properties.elements.retain(|property| {
            let name = property.name.to_string_lossy();
            match name.as_ref() {
                "Scale" => !flags.override_scale,
                "Translate" => !flags.override_translation,
                "Rotate" => !flags.override_rotation,
                _ => true,
            }
        });
    }
}

fn write_encoded(encoded: &Anim) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    encoded
        .write(&mut cursor)
        .map_err(|error| Error::format(format!("animation write: {error}")))?;
    Ok(cursor.into_inner())
}

fn write_anim(anim: &AnimData) -> Result<Vec<u8>> {
    let mut encoded = anim
        .to_anim()
        .map_err(|error| Error::format(format!("animation write: {error}")))?;
    if anim.major_version == 1 && anim.minor_version == 2 {
        omit_overridden_v12_channels(&mut encoded, anim);
        drop_unreferenced_v12_buffers(&mut encoded);
    }
    write_encoded(&encoded)
}

/// EXVS2 Anim v1.2 stores the end frame in `unk2` and keeps `final_frame_index`
/// as the 60 fps timebase. Track bytes stay as they were read.
fn patch_v12_end_frame(original: &[u8], end_frame: f32) -> Result<Vec<u8>> {
    let file = SsbhFile::read(&mut Cursor::new(original))
        .map_err(|error| Error::format(format!("animation container: {error}")))?;
    let ssbh_lib::Ssbh::Anim(anim) = file.data else {
        return Err(Error::format("motion member is not an animation"));
    };
    let Anim::V12 {
        unk1,
        final_frame_index,
        unk2,
        ..
    } = anim.data
    else {
        return Err(Error::unsupported("motion clip is not Anim v1.2"));
    };
    let (new_unk1, new_final, new_unk2) = if (final_frame_index - 60.0).abs() <= 1.0e-3 {
        (end_frame / 60.0, final_frame_index, end_frame)
    } else {
        (unk1, end_frame, unk2)
    };
    let mut old = [0u8; 12];
    old[0..4].copy_from_slice(&unk1.to_le_bytes());
    old[4..8].copy_from_slice(&final_frame_index.to_le_bytes());
    old[8..12].copy_from_slice(&unk2.to_le_bytes());
    let mut updated = [0u8; 12];
    updated[0..4].copy_from_slice(&new_unk1.to_le_bytes());
    updated[4..8].copy_from_slice(&new_final.to_le_bytes());
    updated[8..12].copy_from_slice(&new_unk2.to_le_bytes());
    if old == updated {
        return Ok(original.to_vec());
    }
    let window = original.len().min(512);
    let mut found = None;
    for index in 0..window.saturating_sub(12) {
        if original[index..index + 12] == old {
            if found.is_some() {
                return Err(Error::format("animation header frame fields are not unique"));
            }
            found = Some(index);
        }
    }
    let Some(at) = found else {
        return Err(Error::format("animation header frame fields were not found"));
    };
    let mut out = original.to_vec();
    out[at..at + 12].copy_from_slice(&updated);
    Ok(out)
}

fn drop_unreferenced_v12_buffers(encoded: &mut Anim) {
    let Anim::V12 { tracks, buffers, .. } = encoded else {
        return;
    };
    let mut used = std::collections::BTreeSet::new();
    for track in &tracks.elements {
        for property in &track.properties.elements {
            used.insert(property.buffer_index);
        }
    }
    if used.len() == buffers.elements.len() {
        return;
    }
    let mut remap = std::collections::HashMap::new();
    let mut kept = Vec::new();
    for (index, buffer) in std::mem::take(&mut buffers.elements).into_iter().enumerate() {
        if used.contains(&(index as u64)) {
            remap.insert(index as u64, kept.len() as u64);
            kept.push(buffer);
        }
    }
    for track in &mut tracks.elements {
        for property in &mut track.properties.elements {
            if let Some(new_index) = remap.get(&property.buffer_index) {
                property.buffer_index = *new_index;
            }
        }
    }
    buffers.elements = kept;
}

/// Write one `nuanmb` clip's final frame and return the member's new bytes.
pub fn write_motion_clip(package_dir: &Path, index: usize, final_frame_index: f32) -> Result<Vec<u8>> {
    if !final_frame_index.is_finite() || final_frame_index < 0.0 {
        return Err(Error::invalid("motion end frame must be finite and non-negative"));
    }
    require_group(package_dir, index, MemberGroup::Motion)?;
    let original = read_member(package_dir, index)?;
    let anim = read_anim(&original)?;
    let written = if anim.major_version == 1 && anim.minor_version == 2 {
        patch_v12_end_frame(&original, final_frame_index)?
    } else {
        let mut anim = anim;
        anim.final_frame_index = final_frame_index;
        write_anim(&anim)?
    };
    let stored = write_member(package_dir, index, &written)?;
    let again = read_anim(&stored)?;
    if again.final_frame_index != final_frame_index {
        return Err(Error::format(format!(
            "motion clip read back frame {} after writing {final_frame_index}",
            again.final_frame_index
        )));
    }
    Ok(stored)
}

fn parent_dir(path: &str) -> &str {
    match path.rsplit_once(['/', '\\']) {
        Some((parent, _)) => parent,
        None => "",
    }
}

fn same_directory(left: &str, right: &str) -> bool {
    parent_dir(left) == parent_dir(right)
}

fn resolve_texture(texture: &str, nutexb_names: &[(String, &str)]) -> Option<String> {
    let bare = texture.rsplit(['/', '\\']).next().unwrap_or(texture);
    let stem = bare.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(bare);
    nutexb_names.iter().find_map(|(name, path)| {
        (name.eq_ignore_ascii_case(bare) || name.eq_ignore_ascii_case(stem)).then_some((*path).to_string())
    })
}

/// Viewer meshes for this package, with base-color textures bound from its nutexb members.
pub fn bound_previews(package_dir: &Path, bundle: &ModelBundle) -> Result<Vec<BoundMeshPreview>> {
    let mut nutexb_names = Vec::new();
    for member in bundle.group(MemberGroup::Model) {
        if extension_of(&member.path) != "nutexb" {
            continue;
        }
        let bytes = read_member(package_dir, member.index)?;
        if let Some(name) = Nutexb::footer_name(&bytes) {
            nutexb_names.push((name, member.path.as_str()));
        }
    }
    let mut previews = Vec::new();
    for mesh_member in bundle.group(MemberGroup::Model) {
        if extension_of(&mesh_member.path) != "numshb" {
            continue;
        }
        let mesh_bytes = read_member(package_dir, mesh_member.index)?;
        let models: Vec<&BundleMember> = bundle
            .group(MemberGroup::Model)
            .filter(|member| extension_of(&member.path) == "numdlb" && same_directory(&member.path, &mesh_member.path))
            .collect();
        let materials: Vec<&BundleMember> = bundle
            .group(MemberGroup::Model)
            .filter(|member| extension_of(&member.path) == "numatb" && same_directory(&member.path, &mesh_member.path))
            .collect();
        let mut chosen: Option<Vec<ViewerMesh>> = None;
        for model in &models {
            for material in &materials {
                let model_bytes = read_member(package_dir, model.index)?;
                let material_bytes = read_member(package_dir, material.index)?;
                if let Ok(meshes) = viewer_meshes(&mesh_bytes, Some(&model_bytes), Some(&material_bytes)) {
                    if meshes.iter().any(|mesh| mesh.texture.is_some()) {
                        chosen = Some(meshes);
                        break;
                    }
                    chosen.get_or_insert(meshes);
                }
            }
            if chosen
                .as_ref()
                .is_some_and(|meshes| meshes.iter().any(|mesh| mesh.texture.is_some()))
            {
                break;
            }
        }
        let meshes = match chosen {
            Some(meshes) => meshes,
            None => match viewer_meshes(&mesh_bytes, None, None) {
                Ok(meshes) => meshes,
                Err(_) => continue,
            },
        };
        for mesh in meshes {
            let texture_member = mesh
                .texture
                .as_deref()
                .and_then(|texture| resolve_texture(texture, &nutexb_names));
            previews.push(BoundMeshPreview {
                mesh: mesh_member.path.clone(),
                name: mesh.name,
                vertices: mesh.positions.len() / 3,
                texture: mesh.texture,
                texture_member,
            });
        }
    }
    Ok(previews)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package;
    use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
    use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
    use glam::{Quat, Vec3};
    use ssbh_data::anim_data::{GroupData, GroupType, NodeData, TrackData, TrackValues, Transform, TransformFlags};
    use ssbh_lib::formats::anim::Anim;
    use ssbh_lib::SsbhFile;
    use std::io::Cursor;

    fn field_table(value: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 56];
        bytes[0..4].copy_from_slice(&FIELD_TABLE_MAGIC.to_le_bytes());
        bytes[8..12].copy_from_slice(&56u32.to_le_bytes());
        bytes[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x18..0x1C].copy_from_slice(&4u32.to_le_bytes());
        bytes[0x20..0x24].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x2C..0x30].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x30..0x34].copy_from_slice(&1u32.to_le_bytes());
        bytes[0x34..0x38].copy_from_slice(&value.to_le_bytes());
        bytes
    }

    fn clip_bytes(frame: f32) -> Vec<u8> {
        let anim = AnimData {
            major_version: 2,
            minor_version: 0,
            name: None,
            final_frame_index: frame,
            groups: vec![GroupData {
                group_type: GroupType::Transform,
                nodes: vec![NodeData {
                    name: "Hip".to_string(),
                    tracks: vec![TrackData {
                        name: "Transform".to_string(),
                        compensate_scale: false,
                        values: TrackValues::Transform(vec![Transform {
                            translation: Vec3::new(0.0, 0.0, 0.0),
                            rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 1.0),
                            scale: Vec3::new(1.0, 1.0, 1.0),
                        }]),
                        transform_flags: TransformFlags::default(),
                    }],
                }],
            }],
        };
        write_anim(&anim).unwrap()
    }

    #[test]
    fn fixed_motion_header_agrees_with_track_decoder_for_both_supported_families() {
        let dir = tempfile::tempdir().unwrap();
        for (index, bytes) in [clip_bytes(12.5), rotate_only_v12()].into_iter().enumerate() {
            let path = dir.path().join(format!("{index}.nuanmb"));
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(
                motion_end_frame(&path).unwrap(),
                read_anim(&bytes).unwrap().final_frame_index
            );
        }
    }

    #[test]
    fn invalid_motion_end_frames_do_not_change_any_package_member() {
        let dir = tempfile::tempdir().unwrap();
        let (package, _) = extract_fixture(dir.path());
        let motion = partition(&package)
            .unwrap()
            .group(MemberGroup::Motion)
            .next()
            .unwrap()
            .index;
        let before = snapshot(&package);
        for value in [f32::NAN, f32::INFINITY, -1.0] {
            assert!(write_motion_clip(&package, motion, value).is_err());
        }
        assert_eq!(before, snapshot(&package));
    }

    fn extract_fixture(dir: &Path) -> (PathBuf, Vec<u8>) {
        let mut draft = ArchiveDraft::empty(ArchiveHeader {
            kind: 10,
            ..ArchiveHeader::default()
        });
        let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
        draft
            .add_file(
                &[folder],
                0x0E,
                NodeFields::default(),
                DataSource::bytes(b"mesh-bytes".to_vec()),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x00,
                NodeFields::default(),
                DataSource::bytes(field_table(7)),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x11,
                NodeFields::default(),
                DataSource::bytes(clip_bytes(1.0)),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x00,
                NodeFields::default(),
                DataSource::bytes(b"EFXBother-member".to_vec()),
            )
            .unwrap();
        let source = dir.join("bundle.bin");
        draft.write_path(&source).unwrap();
        let original = fs::read(&source).unwrap();
        let package = dir.join("package");
        package::extract_package(&source, &package, false).unwrap();
        (package, original)
    }

    fn snapshot(package: &Path) -> Vec<(usize, Vec<u8>)> {
        let bundle = partition(package).unwrap();
        bundle
            .members
            .iter()
            .map(|member| (member.index, read_member(package, member.index).unwrap()))
            .collect()
    }

    fn assert_only_index_changed(before: &[(usize, Vec<u8>)], after: &[(usize, Vec<u8>)], changed: usize) {
        assert_eq!(before.len(), after.len());
        for ((left_index, left), (right_index, right)) in before.iter().zip(after) {
            assert_eq!(left_index, right_index);
            if *left_index == changed {
                assert_ne!(left, right);
            } else {
                assert_eq!(left, right);
            }
        }
    }

    #[test]
    fn groups_are_disjoint_and_edits_stay_inside_one_group() {
        let dir = tempfile::tempdir().unwrap();
        let (package, original) = extract_fixture(dir.path());
        assert_eq!(package::build_package_bytes(&package).unwrap(), original);

        let bundle = partition(&package).unwrap();
        assert!(bundle.counts.model > 0);
        assert!(bundle.counts.param > 0);
        assert!(bundle.counts.motion > 0);
        assert!(bundle.counts.other > 0);
        let mut seen = std::collections::HashSet::new();
        for member in &bundle.members {
            assert!(seen.insert(member.index));
        }
        let other = bundle.group(MemberGroup::Other).next().unwrap();
        let other_bytes = read_member(&package, other.index).unwrap();
        assert_eq!(other_bytes, b"EFXBother-member");
        assert!(bundle
            .group(MemberGroup::Model)
            .all(|member| member.path.ends_with(".numshb")));
        assert!(bundle
            .group(MemberGroup::Param)
            .all(|member| member.param_field.is_some()));
        assert!(bundle
            .group(MemberGroup::Motion)
            .all(|member| member.path.ends_with(".nuanmb")));

        let model = bundle.group(MemberGroup::Model).next().unwrap().index;
        let param = bundle.group(MemberGroup::Param).next().unwrap().index;
        let motion = bundle.group(MemberGroup::Motion).next().unwrap().index;

        let before_model = snapshot(&package);
        let replaced = replace_model_member(&package, model, b"replaced-model-member").unwrap();
        assert_eq!(read_member(&package, model).unwrap(), replaced);
        assert_eq!(replaced, b"replaced-model-member");
        assert_only_index_changed(&before_model, &snapshot(&package), model);
        assert!(replace_model_member(&package, param, b"nope").is_err());

        let before_param = snapshot(&package);
        let saved = save_param_field(&package, param, 1, 0, &Value::from(99)).unwrap();
        assert_eq!(read_member(&package, param).unwrap(), saved);
        let document = table::read_table(&saved, &[]).unwrap();
        assert_eq!(document.rows[0].cells[0], Value::from(99));
        assert_only_index_changed(&before_param, &snapshot(&package), param);
        assert!(save_param_field(&package, motion, 1, 0, &Value::from(1)).is_err());

        let before_motion = snapshot(&package);
        let written = write_motion_clip(&package, motion, 12.5).unwrap();
        assert_eq!(read_member(&package, motion).unwrap(), written);
        assert_eq!(read_anim(&written).unwrap().final_frame_index, 12.5);
        assert_only_index_changed(&before_motion, &snapshot(&package), motion);
        assert!(write_motion_clip(&package, other.index, 3.0).is_err());
        assert_eq!(read_member(&package, other.index).unwrap(), other_bytes);

        if let Ok(output) = std::env::var("GVS_MODEL_BUNDLE_OUT") {
            let output = PathBuf::from(output);
            let _ = fs::remove_dir_all(&output);
            copy_dir(&package, &output);
        }
    }

    fn rotate_only_v12() -> Vec<u8> {
        let anim = AnimData {
            major_version: 1,
            minor_version: 2,
            name: None,
            final_frame_index: 39.0,
            groups: vec![GroupData {
                group_type: GroupType::Transform,
                nodes: vec![NodeData {
                    name: "Hip".to_string(),
                    tracks: vec![TrackData {
                        name: "Transform".to_string(),
                        compensate_scale: false,
                        transform_flags: TransformFlags {
                            override_translation: true,
                            override_rotation: false,
                            override_scale: true,
                            override_compensate_scale: false,
                        },
                        values: TrackValues::Transform(vec![Transform {
                            translation: Vec3::ZERO,
                            rotation: Quat::from_xyzw(0.0, 0.1, 0.0, 0.995),
                            scale: Vec3::ONE,
                        }]),
                    }],
                }],
            }],
        };
        write_anim(&anim).unwrap()
    }

    fn property_names(bytes: &[u8]) -> Vec<String> {
        let ssbh = SsbhFile::read(&mut Cursor::new(bytes)).unwrap();
        let ssbh_lib::Ssbh::Anim(anim) = ssbh.data else {
            panic!("expected an anim");
        };
        let Anim::V12 { tracks, .. } = anim.data else {
            panic!("expected anim v1.2");
        };
        tracks
            .elements
            .iter()
            .flat_map(|track| track.properties.elements.iter())
            .map(|property| property.name.to_string_lossy())
            .collect()
    }

    #[test]
    fn v12_rotate_only_write_omits_overridden_translate_and_scale() {
        let dir = tempfile::tempdir().unwrap();
        let source = rotate_only_v12();
        let names = property_names(&source);
        assert!(names.iter().any(|name| name == "Rotate"), "{names:?}");
        assert!(
            !names.iter().any(|name| name == "Translate" || name == "Scale"),
            "{names:?}"
        );

        let mut draft = ArchiveDraft::empty(ArchiveHeader {
            kind: 10,
            ..ArchiveHeader::default()
        });
        draft
            .add_file(&[], 0x11, NodeFields::default(), DataSource::bytes(source))
            .unwrap();
        let archive = dir.path().join("clip.bin");
        draft.write_path(&archive).unwrap();
        let package = dir.path().join("package");
        package::extract_package(&archive, &package, false).unwrap();

        let written = write_motion_clip(&package, 0, 40.0).unwrap();
        let again = read_anim(&written).unwrap();
        assert_eq!(again.final_frame_index, 40.0);
        let track = &again.groups[0].nodes[0].tracks[0];
        assert!(track.transform_flags.override_translation);
        assert!(track.transform_flags.override_scale);
        assert!(!track.transform_flags.override_rotation);
        let names = property_names(&written);
        assert!(names.iter().any(|name| name == "Rotate"), "{names:?}");
        assert!(
            !names.iter().any(|name| name == "Translate" || name == "Scale"),
            "{names:?}"
        );
    }

    fn msc_bytes(entries: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x30];
        bytes[..8].copy_from_slice(&[0xB2, 0xAC, 0xBC, 0xBA, 0xE6, 0x90, 0x32, 0x01]);
        bytes[0x18..0x1C].copy_from_slice(&entries.to_le_bytes());
        bytes
    }

    #[test]
    fn other_feature_replace_leaves_model_param_and_motion() {
        let dir = tempfile::tempdir().unwrap();
        let mut draft = ArchiveDraft::empty(ArchiveHeader {
            kind: 10,
            ..ArchiveHeader::default()
        });
        let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
        draft
            .add_file(
                &[folder],
                0x0E,
                NodeFields::default(),
                DataSource::bytes(b"mesh-bytes".to_vec()),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x00,
                NodeFields::default(),
                DataSource::bytes(field_table(7)),
            )
            .unwrap();
        draft
            .add_file(
                &[folder],
                0x11,
                NodeFields::default(),
                DataSource::bytes(clip_bytes(1.0)),
            )
            .unwrap();
        draft
            .add_file(&[folder], 0x00, NodeFields::default(), DataSource::bytes(msc_bytes(4)))
            .unwrap();
        let source = dir.path().join("bundle.bin");
        draft.write_path(&source).unwrap();
        let package = dir.path().join("package");
        package::extract_package(&source, &package, false).unwrap();
        let bundle = partition(&package).unwrap();
        let features = other_features(&package, &bundle).unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].role, FeatureRole::Msc);
        assert_eq!(features[0].summary, "4 entries");
        let before = snapshot(&package);
        let replaced = replace_other_member(&package, features[0].index, &msc_bytes(9)).unwrap();
        assert_eq!(read_member(&package, features[0].index).unwrap(), replaced);
        assert_eq!(
            other_features(&package, &partition(&package).unwrap()).unwrap()[0].summary,
            "9 entries"
        );
        assert_only_index_changed(&before, &snapshot(&package), features[0].index);
        let model = bundle.group(MemberGroup::Model).next().unwrap().index;
        assert!(replace_other_member(&package, model, b"nope").is_err());
    }

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
}
