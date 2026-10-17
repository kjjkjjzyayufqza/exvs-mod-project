//! Texture members of an extracted GUI pack, and strict PNG replacement.
//!
//! Members are listed from the structure JSON in `fileIndex` order. nutexb
//! members report their size and format; LMB members are listed by name and
//! byte size only and are never opened beyond their magic. A replacement keeps
//! the texture's width, height, format and mip count; anything else is an error
//! and the original file is restored.

use std::fs;
use std::io::Read;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::format::gui_pack_lookup::{resolve_pack_member, structure_type_field};
use crate::format::raw_path_id::backup_orig;
use crate::nutexb_lib::{card_icon_replace_from_png, read_nutexb_info, NutexbInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GuiPackMemberKind {
    Nutexb,
    Lmb,
    Other,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiPackMember {
    pub file_index: u32,
    pub file_path: String,
    pub file_name: String,
    pub kind: GuiPackMemberKind,
    pub byte_len: u64,
    pub texture: Option<NutexbInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiPackMembers {
    pub type_field: u32,
    pub members: Vec<GuiPackMember>,
}

fn member_kind(path: &Path) -> Result<GuiPackMemberKind, String> {
    let is_nutexb = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nutexb"));
    if is_nutexb {
        return Ok(GuiPackMemberKind::Nutexb);
    }
    let mut magic = [0u8; 4];
    let mut file = fs::File::open(path).map_err(|e| format!("Open {} failed: {e}", path.display()))?;
    let read = file
        .read(&mut magic)
        .map_err(|e| format!("Read {} failed: {e}", path.display()))?;
    Ok(if read == 4 && &magic == b"LMB\0" {
        GuiPackMemberKind::Lmb
    } else {
        GuiPackMemberKind::Other
    })
}

pub fn list_gui_pack_members(structure_json_path: &str) -> Result<GuiPackMembers, String> {
    let json_path = Path::new(structure_json_path);
    let type_field = structure_type_field(json_path)?;
    let text = fs::read_to_string(json_path)
        .map_err(|e| format!("Read {} failed: {e}", json_path.display()))?;
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Parse {} failed: {e}", json_path.display()))?;
    let mut indices: Vec<u32> = json
        .get("SubFileData")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{} has no SubFileData", json_path.display()))?
        .iter()
        .map(|entry| {
            entry
                .get("fileIndex")
                .and_then(Value::as_u64)
                .map(|index| index as u32)
                .ok_or_else(|| "SubFileData entry has no fileIndex".to_string())
        })
        .collect::<Result<_, _>>()?;
    indices.sort_unstable();

    let mut members = Vec::with_capacity(indices.len());
    for file_index in indices {
        let path = resolve_pack_member(json_path, file_index)?;
        let kind = member_kind(&path)?;
        let texture = match kind {
            GuiPackMemberKind::Nutexb => Some(read_nutexb_info(&path.display().to_string())?),
            _ => None,
        };
        members.push(GuiPackMember {
            file_index,
            file_name: path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_string(),
            byte_len: fs::metadata(&path)
                .map_err(|e| format!("Stat {} failed: {e}", path.display()))?
                .len(),
            file_path: path.display().to_string(),
            kind,
            texture,
        });
    }
    Ok(GuiPackMembers {
        type_field,
        members,
    })
}

fn same_shape(before: &NutexbInfo, after: &NutexbInfo) -> bool {
    before.width == after.width
        && before.height == after.height
        && before.image_format == after.image_format
        && before.mipmap_count == after.mipmap_count
        && before.layer_count == after.layer_count
}

/// Replace one nutexb with a PNG of exactly the same size. The nutexb keeps its
/// name, format and mip count; the first original is kept as `<file>.orig`.
pub fn replace_gui_texture_from_png(
    nutexb_path: &str,
    png_path: &str,
    convert_dir: &str,
) -> Result<NutexbInfo, String> {
    let target = Path::new(nutexb_path);
    if !target.is_file() {
        return Err(format!("Texture not found: {nutexb_path}"));
    }
    let before = read_nutexb_info(nutexb_path)?;
    let (png_width, png_height) =
        image::image_dimensions(png_path).map_err(|e| format!("Read {png_path} failed: {e}"))?;
    if (png_width, png_height) != (before.width, before.height) {
        return Err(format!(
            "PNG is {png_width}x{png_height}; the texture is {}x{}. Use an image of the same size.",
            before.width, before.height
        ));
    }
    backup_orig(target)?;
    let original = fs::read(target).map_err(|e| format!("Read {nutexb_path} failed: {e}"))?;
    let restore = |reason: String| -> String {
        match fs::write(target, &original) {
            Ok(()) => reason,
            Err(e) => format!("{reason}; restoring the original also failed: {e}"),
        }
    };
    card_icon_replace_from_png(nutexb_path, convert_dir, png_path).map_err(&restore)?;
    let after = read_nutexb_info(nutexb_path).map_err(&restore)?;
    if !same_shape(&before, &after) {
        return Err(restore(format!(
            "Replacement changed the texture ({}x{} {} mips {} -> {}x{} {} mips {})",
            before.width,
            before.height,
            before.image_format,
            before.mipmap_count,
            after.width,
            after.height,
            after.image_format,
            after.mipmap_count
        )));
    }
    Ok(after)
}
