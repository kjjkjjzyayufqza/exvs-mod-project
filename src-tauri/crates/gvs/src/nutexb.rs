// 作者 kjjkjjzyayufqza，产品 EXVS Mod Project，仓库 https://github.com/kjjkjjzyayufqza/exvs-mod-project。
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce
//   projet.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Licencia del codigo: PolyForm Shield 1.0.0. Politica de uso: ACCEPTABLE_USE.md.
// Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc forst.
// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht weiterbauen.

//! GVS `.nutexb` textures, footer v1.2 and v1.1 (`46XT` ... ` XET`).
//!
//! The layouts are the same family the project already handles for VS2 / OB:
//!
//! ```text
//! v1.2: pixel data | LayerMipmaps[layers] (16 x u32 each)
//!       footer 0x70: "46XT" | name[0x40] | width | height | depth | format u32 | unk2
//!                    | mip count | swizzle word | layer count | data size | " XET" | 1.2
//! v1.1: pixel data
//!       footer 0x86C: "46XT" | name[0x40] | width | height | depth | format u32 | unk2
//!                     | layer count | mip count | mip sizes @+0x60 ... | " XET" | 1.1
//! ```
//!
//! 595 GVS sample textures use v1.2 and 232 use v1.1. GVS stores pixels
//! linearly (swizzle word 0), so data decodes directly. Edited textures keep
//! the footer version they were read with.

use exvs_ps4_common::binio::{c_string, slice, u16_le, u32_le, ByteWriter};
use exvs_ps4_common::error::{Error, Result};
use exvs_ps4_common::texture::{self, PixelLayout};
use ddsfile::{AlphaMode, Caps2, D3D10ResourceDimension, Dds, DxgiFormat, NewDxgiParams};
use serde::{Deserialize, Serialize};

pub const FOOTER_LEN: usize = 0x70;
pub const FOOTER_V11_LEN: usize = 0x86C;
pub const LAYER_MIPMAPS_LEN: usize = 0x40;
const V11_TABLE_AT: usize = 0x60;
const V11_TABLE_LEN: usize = 0x864 - V11_TABLE_AT;

/// Known nutexb format words.
pub fn layout_of(format: u32) -> Option<(PixelLayout, &'static str)> {
    Some(match format {
        0x0400 => (PixelLayout::Rgba8, "R8G8B8A8 Unorm"),
        0x0405 => (PixelLayout::Rgba8, "R8G8B8A8 sRGB"),
        0x0450 => (PixelLayout::Bgra8, "B8G8R8A8 Unorm"),
        0x0455 => (PixelLayout::Bgra8, "B8G8R8A8 sRGB"),
        0x0480 => (PixelLayout::Bc1, "BC1 Unorm"),
        0x0485 => (PixelLayout::Bc1, "BC1 sRGB"),
        0x0490 => (PixelLayout::Bc2, "BC2 Unorm"),
        0x0495 => (PixelLayout::Bc2, "BC2 sRGB"),
        0x04A0 => (PixelLayout::Bc3, "BC3 Unorm"),
        0x04A5 => (PixelLayout::Bc3, "BC3 sRGB"),
        0x0180 => (PixelLayout::Bc4, "BC4 Unorm"),
        0x0280 => (PixelLayout::Bc5, "BC5 Unorm"),
        0x04D7 => (PixelLayout::Bc6h, "BC6H Ufloat"),
        0x04E0 => (PixelLayout::Bc7, "BC7 Unorm"),
        0x04E5 => (PixelLayout::Bc7, "BC7 sRGB"),
        _ => return None,
    })
}

/// Format word to write for a layout (sRGB variants keep their family).
pub fn format_for(layout: PixelLayout, srgb: bool) -> Option<u32> {
    Some(match (layout, srgb) {
        (PixelLayout::Rgba8, false) => 0x0400,
        (PixelLayout::Rgba8, true) => 0x0405,
        (PixelLayout::Bgra8, false) => 0x0450,
        (PixelLayout::Bgra8, true) => 0x0455,
        (PixelLayout::Bc1, false) => 0x0480,
        (PixelLayout::Bc1, true) => 0x0485,
        (PixelLayout::Bc2, false) => 0x0490,
        (PixelLayout::Bc2, true) => 0x0495,
        (PixelLayout::Bc3, false) => 0x04A0,
        (PixelLayout::Bc3, true) => 0x04A5,
        (PixelLayout::Bc4, _) => 0x0180,
        (PixelLayout::Bc5, _) => 0x0280,
        (PixelLayout::Bc6h, _) => 0x04D7,
        (PixelLayout::Bc7, false) => 0x04E0,
        (PixelLayout::Bc7, true) => 0x04E5,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nutexb {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub format: u32,
    pub unk2: u32,
    pub mip_count: u32,
    pub swizzle: u32,
    pub layer_count: u32,
    /// Footer data-size word (pixel bytes before the mip tables).
    pub data_size: u32,
    pub version: (u16, u16),
    /// Mip sizes per layer.
    pub mip_sizes: Vec<Vec<u32>>,
    /// Raw name field bytes (kept so unedited names round-trip exactly).
    #[serde(skip)]
    pub name_field: Vec<u8>,
    /// v1.1 only: raw mip-size table bytes (`None` regenerates it after edits).
    #[serde(skip)]
    pub v11_table: Option<Vec<u8>>,
    #[serde(skip)]
    pub data: Vec<u8>,
}

impl Nutexb {
    /// Footer length of the nutexb version stored at the end of `bytes`.
    fn footer_len_of(bytes: &[u8]) -> Option<usize> {
        if bytes.len() < 8 || bytes[bytes.len() - 8..bytes.len() - 4] != *b" XET" {
            return None;
        }
        let minor = u16::from_le_bytes([bytes[bytes.len() - 2], bytes[bytes.len() - 1]]);
        let length = if minor == 1 { FOOTER_V11_LEN } else { FOOTER_LEN };
        (bytes.len() >= length && bytes[bytes.len() - length..bytes.len() - length + 4] == *b"46XT").then_some(length)
    }

    /// True when the buffer ends with a v1.2 or v1.1 nutexb footer.
    pub fn sniff(bytes: &[u8]) -> bool {
        Self::footer_len_of(bytes).is_some()
    }

    /// Footer name without parsing the whole file.
    pub fn footer_name(bytes: &[u8]) -> Option<String> {
        let length = Self::footer_len_of(bytes)?;
        c_string(bytes, bytes.len() - length + 4, 0x40).ok()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        match Self::footer_len_of(bytes) {
            Some(FOOTER_V11_LEN) => Self::parse_v11(bytes),
            Some(_) => Self::parse_v12(bytes),
            None => Err(Error::format("missing nutexb 46XT / XET footer")),
        }
    }

    fn parse_v11(bytes: &[u8]) -> Result<Self> {
        let footer = bytes.len() - FOOTER_V11_LEN;
        let layer_count = u32_le(bytes, footer + 0x58)?;
        let mip_count = u32_le(bytes, footer + 0x5C)?;
        if layer_count == 0 || layer_count > 64 || mip_count == 0 || mip_count > 16 {
            return Err(Error::unsupported(format!(
                "nutexb v1.1 with {layer_count} layers and {mip_count} mips"
            )));
        }
        let table = slice(bytes, footer + V11_TABLE_AT, V11_TABLE_LEN)?.to_vec();
        let mip_sizes = (0..layer_count as usize)
            .map(|layer| {
                (0..mip_count as usize)
                    .map(|mip| u32_le(&table, layer * LAYER_MIPMAPS_LEN + mip * 4))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            name: c_string(bytes, footer + 4, 0x40)?,
            name_field: slice(bytes, footer + 4, 0x40)?.to_vec(),
            width: u32_le(bytes, footer + 0x44)?,
            height: u32_le(bytes, footer + 0x48)?,
            depth: u32_le(bytes, footer + 0x4C)?,
            format: u32_le(bytes, footer + 0x50)?,
            unk2: u32_le(bytes, footer + 0x54)?,
            mip_count,
            swizzle: 0,
            layer_count,
            data_size: footer as u32,
            version: (1, 1),
            mip_sizes,
            v11_table: Some(table),
            data: bytes[..footer].to_vec(),
        })
    }

    fn parse_v12(bytes: &[u8]) -> Result<Self> {
        let footer = bytes.len() - FOOTER_LEN;
        let layer_count = u32_le(bytes, footer + 0x60)?;
        let mip_count = u32_le(bytes, footer + 0x58)?;
        if layer_count == 0 || layer_count > 64 || mip_count == 0 || mip_count > 16 {
            return Err(Error::unsupported(format!(
                "nutexb with {layer_count} layers and {mip_count} mips"
            )));
        }
        let table = footer
            .checked_sub(layer_count as usize * LAYER_MIPMAPS_LEN)
            .ok_or_else(|| Error::format("nutexb mip tables overlap the start of the file"))?;
        let data_size = u32_le(bytes, footer + 0x64)? as usize;
        if data_size > table {
            return Err(Error::format(format!(
                "nutexb data size 0x{data_size:X} exceeds the 0x{table:X} bytes before its mip tables"
            )));
        }
        let mut mip_sizes = Vec::with_capacity(layer_count as usize);
        for layer in 0..layer_count as usize {
            let at = table + layer * LAYER_MIPMAPS_LEN;
            mip_sizes.push(
                (0..mip_count as usize)
                    .map(|mip| u32_le(bytes, at + mip * 4))
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        Ok(Self {
            name: c_string(bytes, footer + 4, 0x40)?,
            name_field: slice(bytes, footer + 4, 0x40)?.to_vec(),
            width: u32_le(bytes, footer + 0x44)?,
            height: u32_le(bytes, footer + 0x48)?,
            depth: u32_le(bytes, footer + 0x4C)?,
            format: u32_le(bytes, footer + 0x50)?,
            unk2: u32_le(bytes, footer + 0x54)?,
            mip_count,
            swizzle: u32_le(bytes, footer + 0x5C)?,
            layer_count,
            data_size: data_size as u32,
            version: (u16_le(bytes, footer + 0x6C)?, u16_le(bytes, footer + 0x6E)?),
            mip_sizes,
            v11_table: None,
            data: bytes[..table].to_vec(),
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        if self.version == (1, 1) {
            return self.to_bytes_v11();
        }
        let mut out = ByteWriter::with_capacity(self.data.len() + 0x200);
        out.bytes(&self.data);
        for layer in &self.mip_sizes {
            if layer.len() > 16 {
                return Err(Error::invalid("a nutexb layer lists more than 16 mips"));
            }
            for size in layer {
                out.u32_le(*size);
            }
            out.zeros((16 - layer.len()) * 4);
        }
        out.bytes(b"46XT");
        out.bytes(&self.name_bytes()?);
        for value in [
            self.width,
            self.height,
            self.depth,
            self.format,
            self.unk2,
            self.mip_count,
            self.swizzle,
            self.layer_count,
            self.data_size,
        ] {
            out.u32_le(value);
        }
        out.bytes(b" XET");
        out.u16_le(self.version.0);
        out.u16_le(self.version.1);
        Ok(out.into_inner())
    }

    fn to_bytes_v11(&self) -> Result<Vec<u8>> {
        let mut out = ByteWriter::with_capacity(self.data.len() + FOOTER_V11_LEN);
        out.bytes(&self.data);
        out.bytes(b"46XT");
        out.bytes(&self.name_bytes()?);
        for value in [
            self.width,
            self.height,
            self.depth,
            self.format,
            self.unk2,
            self.layer_count,
            self.mip_count,
        ] {
            out.u32_le(value);
        }
        match &self.v11_table {
            Some(table) if table.len() == V11_TABLE_LEN => out.bytes(table),
            _ => {
                let sizes = self.mip_sizes.first().cloned().unwrap_or_default();
                if sizes.len() * 4 > V11_TABLE_LEN {
                    return Err(Error::invalid("too many mips for a v1.1 nutexb"));
                }
                for size in &sizes {
                    out.u32_le(*size);
                }
                out.zeros(V11_TABLE_LEN - sizes.len() * 4);
            }
        }
        out.bytes(b" XET");
        out.u16_le(1);
        out.u16_le(1);
        Ok(out.into_inner())
    }

    fn name_bytes(&self) -> Result<[u8; 0x40]> {
        let mut field = [0u8; 0x40];
        let stored = c_string(&self.name_field, 0, 0x40).unwrap_or_default();
        if self.name_field.len() == 0x40 && stored == self.name {
            field.copy_from_slice(&self.name_field);
            return Ok(field);
        }
        let name = self.name.as_bytes();
        if name.len() >= 0x40 {
            return Err(Error::invalid(format!("texture name '{}' is longer than 63 bytes", self.name)));
        }
        field[..name.len()].copy_from_slice(name);
        Ok(field)
    }

    pub fn layout(&self) -> Option<PixelLayout> {
        layout_of(self.format).map(|(layout, _)| layout)
    }

    pub fn format_label(&self) -> String {
        layout_of(self.format)
            .map(|(_, label)| label.to_string())
            .unwrap_or_else(|| format!("format 0x{:04X}", self.format))
    }

    pub fn is_srgb(&self) -> bool {
        matches!(self.format & 0xF, 0x5)
    }

    /// Decode layer 0, mip 0 to RGBA8.
    pub fn decode_rgba(&self) -> Result<Vec<u8>> {
        if self.swizzle != 0 {
            return Err(Error::unsupported("swizzled nutexb data is not used by GVS"));
        }
        let layout = self
            .layout()
            .ok_or_else(|| Error::unsupported(format!("nutexb {} has no decoder", self.format_label())))?;
        texture::decode_base_rgba_lenient(layout, self.width, self.height, &self.data)
    }

    pub fn to_png(&self) -> Result<Vec<u8>> {
        texture::encode_png(self.width, self.height, &self.decode_rgba()?)
    }

    pub fn to_dds(&self) -> Result<Vec<u8>> {
        let layout = self
            .layout()
            .ok_or_else(|| Error::unsupported(format!("nutexb {} cannot be exported", self.format_label())))?;
        let cube = self.layer_count == 6;
        if !matches!(self.layer_count, 1 | 6) || self.depth > 1 || (cube && self.width != self.height) {
            return Err(Error::unsupported("DDS export requires a 2D texture or a complete square six-face cubemap"));
        }
        if self.width == 0 || self.height == 0 || self.mip_count == 0 || self.mip_count > 16 || self.swizzle != 0 {
            return Err(Error::unsupported("DDS export requires valid dimensions, 1-16 mips and linear GVS pixels"));
        }
        let format = match self.format {
            0x0400 => DxgiFormat::R8G8B8A8_UNorm,
            0x0405 => DxgiFormat::R8G8B8A8_UNorm_sRGB,
            0x0450 => DxgiFormat::B8G8R8A8_UNorm,
            0x0455 => DxgiFormat::B8G8R8A8_UNorm_sRGB,
            0x0480 => DxgiFormat::BC1_UNorm,
            0x0485 => DxgiFormat::BC1_UNorm_sRGB,
            0x0490 => DxgiFormat::BC2_UNorm,
            0x0495 => DxgiFormat::BC2_UNorm_sRGB,
            0x04A0 => DxgiFormat::BC3_UNorm,
            0x04A5 => DxgiFormat::BC3_UNorm_sRGB,
            0x0180 => DxgiFormat::BC4_UNorm,
            0x0280 => DxgiFormat::BC5_UNorm,
            0x04D7 => DxgiFormat::BC6H_UF16,
            0x04E0 => DxgiFormat::BC7_UNorm,
            0x04E5 => DxgiFormat::BC7_UNorm_sRGB,
            _ => return Err(Error::unsupported("NUTEXB format has no DDS mapping")),
        };
        let block_bytes = if layout.is_block_compressed() {
            texture::mip_byte_len(layout, 4, 4, 0)
        } else {
            texture::mip_byte_len(layout, 1, 1, 0)
        } as u64;
        let mip_sizes: Vec<usize> = (0..self.mip_count)
            .map(|mip| {
                let width = u64::from((self.width >> mip).max(1));
                let height = u64::from((self.height >> mip).max(1));
                let (width, height) = if layout.is_block_compressed() { (width.div_ceil(4), height.div_ceil(4)) } else { (width, height) };
                let size = width.checked_mul(height).and_then(|size| size.checked_mul(block_bytes))
                    .ok_or_else(|| Error::format("DDS mip byte count overflow"))?;
                usize::try_from(size).map_err(|_| Error::format("DDS mip is too large"))
            })
            .collect::<Result<_>>()?;
        let surface_size = mip_sizes.iter().try_fold(0usize, |total, size| total.checked_add(*size))
            .ok_or_else(|| Error::format("DDS surface byte count overflow"))?;
        let total_size = surface_size.checked_mul(self.layer_count as usize)
            .filter(|size| *size <= u32::MAX as usize)
            .ok_or_else(|| Error::unsupported("DDS payload exceeds the format byte-count range"))?;
        let data = if cube {
            if self.mip_sizes.len() != 6 {
                return Err(Error::format("Cubemap must list a mip-size row for every face"));
            }
            let source = self.data.get(..self.data_size as usize)
                .ok_or_else(|| Error::format("Cubemap data-size word exceeds its payload"))?;
            let mut packed = Vec::with_capacity(total_size.min(source.len()));
            let mut cursor = 0usize;
            for row in &self.mip_sizes {
                if row.len() != self.mip_count as usize {
                    return Err(Error::format("Cubemap face has an incomplete mip-size table"));
                }
                for (&stored_size, &size) in row.iter().zip(&mip_sizes) {
                    let end = cursor.checked_add(stored_size as usize)
                        .ok_or_else(|| Error::format("Cubemap mip offset overflow"))?;
                    let stored = source.get(cursor..end)
                        .ok_or_else(|| Error::format("Cubemap payload is shorter than its face/mip tables"))?;
                    packed.extend_from_slice(stored.get(..size)
                        .ok_or_else(|| Error::format("Cubemap mip is shorter than its DDS surface"))?);
                    cursor = end;
                }
            }
            if cursor != source.len() {
                return Err(Error::format("Cubemap payload contains bytes outside its face/mip tables"));
            }
            packed
        } else {
            self.data.get(..surface_size)
                .ok_or_else(|| Error::format("nutexb data is shorter than its mip chain"))?.to_vec()
        };
        let mut dds = Dds::new_dxgi(NewDxgiParams {
            height: self.height,
            width: self.width,
            depth: None,
            format,
            mipmap_levels: Some(self.mip_count),
            array_layers: Some(self.layer_count),
            caps2: cube.then_some(Caps2::CUBEMAP | Caps2::CUBEMAP_ALLFACES),
            is_cubemap: cube,
            resource_dimension: D3D10ResourceDimension::Texture2D,
            alpha_mode: AlphaMode::Unknown,
        }).map_err(|error| Error::format(format!("DDS creation failed: {error}")))?;
        if data.len() != total_size {
            return Err(Error::format("DDS layout does not match the complete NUTEXB mip payload"));
        }
        dds.data = data;
        let mut output = Vec::new();
        dds.write(&mut output).map_err(|error| Error::format(format!("DDS write failed: {error}")))?;
        Ok(output)
    }

    /// Build a new single-layer footer v1.2 nutexb.
    ///
    /// `unk2` is 4 and the swizzle word is 0, the pair on every footer v1.2
    /// texture in package `7C45E54C`. Pixels go through [`Self::replace_from_rgba`]
    /// and the file bytes through [`Self::to_bytes`]. A layout `format_for` does
    /// not encode, including `Argb8`, is an error.
    pub fn new_from_rgba(
        name: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
        layout: PixelLayout,
        srgb: bool,
    ) -> Result<Vec<u8>> {
        if name.is_empty() || name.as_bytes().contains(&0) || name.len() >= 0x40 {
            return Err(Error::invalid("texture name is empty, too long, or contains NUL"));
        }
        let format = format_for(layout, srgb)
            .ok_or_else(|| Error::unsupported(format!("{} is not a nutexb format", layout.label())))?;
        let mut texture = Self {
            name: name.to_string(),
            width: 1,
            height: 1,
            depth: 1,
            format,
            unk2: 4,
            mip_count: 1,
            swizzle: 0,
            layer_count: 1,
            data_size: 0,
            version: (1, 2),
            mip_sizes: vec![vec![0]],
            name_field: Vec::new(),
            v11_table: None,
            data: Vec::new(),
        };
        texture.replace_from_rgba(width, height, rgba, Some(layout), Some(1))?;
        texture.to_bytes()
    }

    /// Replace pixels from RGBA8 (single layer), keeping name and format family.
    pub fn replace_from_rgba(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        layout: Option<PixelLayout>,
        mip_count: Option<u32>,
    ) -> Result<()> {
        let layout = match layout {
            Some(layout) => layout,
            None => self
                .layout()
                .ok_or_else(|| Error::unsupported(format!("keep {}: no encoder", self.format_label())))?,
        };
        let format = format_for(layout, self.is_srgb())
            .ok_or_else(|| Error::unsupported(format!("{} is not a nutexb format", layout.label())))?;
        let max_mips = 32 - width.max(height).max(1).leading_zeros();
        let mips = mip_count.unwrap_or(self.mip_count).clamp(1, max_mips.min(16));
        let data = texture::encode_rgba(layout, width, height, rgba, mips)?;
        self.apply_surface(layout, format, width, height, mips, data);
        Ok(())
    }

    /// Replace pixels from a DDS (format, size and mips come from the DDS).
    pub fn replace_from_dds(&mut self, dds: &[u8]) -> Result<()> {
        let decoded = texture::from_dds(dds)?;
        let format = format_for(decoded.layout, self.is_srgb())
            .ok_or_else(|| Error::unsupported(format!("{} is not a nutexb format", decoded.layout.label())))?;
        if decoded.mip_count > 16 {
            return Err(Error::unsupported("nutexb files hold at most 16 mips"));
        }
        self.apply_surface(decoded.layout, format, decoded.width, decoded.height, decoded.mip_count, decoded.data);
        Ok(())
    }

    fn apply_surface(&mut self, layout: PixelLayout, format: u32, width: u32, height: u32, mips: u32, data: Vec<u8>) {
        self.format = format;
        self.width = width;
        self.height = height;
        self.depth = 1;
        self.mip_count = mips;
        self.layer_count = 1;
        self.swizzle = 0;
        self.data_size = data.len() as u32;
        self.v11_table = None;
        self.mip_sizes = vec![(0..mips)
            .map(|mip| texture::mip_byte_len(layout, width, height, mip) as u32)
            .collect()];
        self.data = data;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dds_cube_fixture(version: (u16, u16), padded: bool) -> Nutexb {
        let mut value = sample();
        value.width = 8;
        value.height = 8;
        value.layer_count = 6;
        value.mip_count = 4;
        value.format = 0x04E5;
        value.unk2 = 9;
        value.version = version;
        value.data.clear();
        value.mip_sizes.clear();
        for face in 0..6 {
            let rgba: Vec<_> = (0..64).flat_map(|_| [face * 31, 255 - face * 23, face * 17, 255]).collect();
            let encoded = texture::encode_rgba(PixelLayout::Bc7, 8, 8, &rgba, 4).unwrap();
            let mut row = Vec::new();
            let mut cursor = 0;
            for mip in 0..4 {
                let size = texture::mip_byte_len(PixelLayout::Bc7, 8, 8, mip);
                value.data.extend_from_slice(&encoded[cursor..cursor + size]);
                cursor += size;
                let padding = usize::from(padded && face == 2 && mip == 1) * 16;
                value.data.extend(std::iter::repeat(0xee).take(padding));
                row.push((size + padding) as u32);
            }
            value.mip_sizes.push(row);
        }
        value.data_size = value.data.len() as u32;
        if version == (1, 1) {
            let mut table = vec![0; V11_TABLE_LEN];
            for (face, row) in value.mip_sizes.iter().enumerate() {
                for (mip, size) in row.iter().enumerate() {
                    let at = face * LAYER_MIPMAPS_LEN + mip * 4;
                    table[at..at + 4].copy_from_slice(&size.to_le_bytes());
                }
            }
            value.v11_table = Some(table);
        }
        value
    }

    fn assert_complete_cube(texture: &Nutexb, encoded: &[u8]) -> ddsfile::Dds {
        let dds = ddsfile::Dds::read(encoded).unwrap();
        let header = dds.header10.as_ref().expect("typed DX10 cubemap header");
        assert_eq!(header.dxgi_format, ddsfile::DxgiFormat::BC7_UNorm_sRGB);
        assert_eq!(header.resource_dimension, ddsfile::D3D10ResourceDimension::Texture2D);
        assert!(header.misc_flag.contains(ddsfile::MiscFlag::TEXTURECUBE));
        assert_eq!(header.array_size, 1);
        assert!(dds.header.caps2.contains(ddsfile::Caps2::CUBEMAP | ddsfile::Caps2::CUBEMAP_ALLFACES));
        assert_eq!((dds.get_width(), dds.get_height(), dds.get_num_mipmap_levels()), (texture.width, texture.height, texture.mip_count));
        assert_eq!(texture.mip_sizes.len(), 6);
        let mut source_offset = 0;
        let mut dds_offset = 0;
        for face in 0..6 {
            for mip in 0..texture.mip_count {
                let size = texture::mip_byte_len(PixelLayout::Bc7, texture.width, texture.height, mip);
                assert_eq!(&dds.data[dds_offset..dds_offset + size], &texture.data[source_offset..source_offset + size], "face {face} mip {mip}");
                source_offset += texture.mip_sizes[face][mip as usize] as usize;
                dds_offset += size;
            }
        }
        assert_eq!(dds.data.len(), dds_offset);
        assert_eq!(dds.get_array_stride().unwrap() as usize * 6, dds_offset);
        dds
    }

    #[test]
    fn dds_exports_all_cubemap_faces_mips_and_srgb_for_both_footer_versions() {
        for version in [(1, 1), (1, 2)] {
            let source = dds_cube_fixture(version, false).to_bytes().unwrap();
            let parsed = Nutexb::parse(&source).unwrap();
            let dds = parsed.to_dds().unwrap();
            assert_complete_cube(&parsed, &dds);
            assert_eq!(parsed.to_bytes().unwrap(), source);
        }
    }

    #[test]
    fn dds_cube_preserves_pixels_while_removing_only_declared_mip_padding() {
        for version in [(1, 1), (1, 2)] {
            let parsed = Nutexb::parse(&dds_cube_fixture(version, true).to_bytes().unwrap()).unwrap();
            let encoded = parsed.to_dds().unwrap();
            let dds = assert_complete_cube(&parsed, &encoded);
            assert_eq!(dds.data.len() + 16, parsed.data.len());
        }
    }

    #[test]
    fn dds_export_rejects_incomplete_layers_and_unsupported_cube_shapes() {
        let mut bad = dds_cube_fixture((1, 2), false);
        bad.data.pop();
        assert!(bad.to_dds().is_err());
        let mut bad = dds_cube_fixture((1, 2), false);
        bad.mip_sizes[5][3] = 1;
        assert!(bad.to_dds().is_err());
        let mut bad = dds_cube_fixture((1, 2), false);
        bad.height = 4;
        assert!(bad.to_dds().is_err());
        let mut bad = dds_cube_fixture((1, 2), false);
        bad.layer_count = 2;
        assert!(bad.to_dds().is_err());
        let mut bad = dds_cube_fixture((1, 2), false);
        bad.swizzle = 0x1000;
        assert!(bad.to_dds().is_err());
    }

    #[test]
    fn dds_single_layer_preserves_srgb_metadata_and_payload() {
        let mut source = sample();
        source.format = 0x0405;
        let dds = ddsfile::Dds::read(source.to_dds().unwrap().as_slice()).unwrap();
        assert_eq!(dds.get_dxgi_format(), Some(ddsfile::DxgiFormat::R8G8B8A8_UNorm_sRGB));
        assert_eq!(dds.data, source.data);
        assert!(!dds.header.caps2.contains(ddsfile::Caps2::CUBEMAP));
    }

    #[test]
    fn dds_single_layer_npot_preserves_the_exact_mip_payload() {
        let mut source = Nutexb::parse(&Nutexb::new_from_rgba("npot", 10, 6, &[127; 240], PixelLayout::Rgba8, true).unwrap()).unwrap();
        source.replace_from_rgba(10, 6, &[127; 240], None, Some(4)).unwrap();
        let encoded = source.to_dds().unwrap();
        let dds = ddsfile::Dds::read(encoded.as_slice()).unwrap();
        assert_eq!((dds.get_width(), dds.get_height(), dds.get_num_mipmap_levels()), (10, 6, 4));
        assert_eq!(dds.data.len(), 312);
        assert_eq!(dds.data, source.data);
        assert_eq!(dds.get_dxgi_format(), Some(ddsfile::DxgiFormat::R8G8B8A8_UNorm_sRGB));
    }

    #[test]
    fn dds_real_gvs_cube_keeps_six_faces_and_all_ten_mips() {
        let Ok(path) = std::env::var("GVS_DDS_CUBEMAP_FIXTURE") else { return; };
        let original = std::fs::read(&path).unwrap();
        let parsed = Nutexb::parse(&original).unwrap();
        assert_eq!((parsed.width, parsed.height, parsed.layer_count, parsed.mip_count, parsed.version), (512, 512, 6, 10, (1, 1)));
        let encoded = parsed.to_dds().unwrap();
        let dds = assert_complete_cube(&parsed, &encoded);
        assert_eq!(dds.data, parsed.data);
        assert_eq!(dds.data.len(), 2_097_312);
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tmp/gvs-texture-export");
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("cubemap-native-full.dds"), &encoded).unwrap();
        let mut checks = Vec::new();
        let mut cursor = 0;
        for face in 0..6 {
            for mip in 0..10 {
                let size = texture::mip_byte_len(PixelLayout::Bc7, 512, 512, mip);
                checks.push(serde_json::json!({"face":face,"mip":mip,"bytes":size,"sha256":exvs_ps4_common::digest::sha256_hex(&dds.data[cursor..cursor + size])}));
                cursor += size;
            }
        }
        let report = serde_json::json!({"source":path,"sourceSha256":exvs_ps4_common::digest::sha256_hex(&original),"ddsSha256":exvs_ps4_common::digest::sha256_hex(&encoded),"format":"BC7_UNorm_sRGB","faces":6,"mips":10,"payloadBytes":dds.data.len(),"subresources":checks});
        std::fs::write(output.join("cubemap-native-proof.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), original);
    }

    fn sample() -> Nutexb {
        let mut texture = Nutexb {
            name: "ser_intro_001".into(),
            width: 4,
            height: 4,
            depth: 1,
            format: 0x0400,
            unk2: 4,
            mip_count: 1,
            swizzle: 0,
            layer_count: 1,
            data_size: 64,
            version: (1, 2),
            mip_sizes: vec![vec![64]],
            name_field: Vec::new(),
            v11_table: None,
            data: vec![0x7F; 64],
        };
        let rgba: Vec<u8> = (0..16u8).flat_map(|value| [value * 16, 0, 255 - value * 16, 255]).collect();
        texture.replace_from_rgba(4, 4, &rgba, None, None).unwrap();
        texture
    }

    #[test]
    fn footer_layout_matches_gvs_samples() {
        let bytes = sample().to_bytes().unwrap();
        assert_eq!(bytes.len(), 64 + 0x40 + 0x70);
        assert!(Nutexb::sniff(&bytes));
        assert_eq!(Nutexb::footer_name(&bytes).as_deref(), Some("ser_intro_001"));
        let parsed = Nutexb::parse(&bytes).unwrap();
        assert_eq!(parsed.to_bytes().unwrap(), bytes);
        assert_eq!(parsed.decode_rgba().unwrap()[..4], [0, 0, 255, 255]);
    }

    #[test]
    fn v11_footer_round_trips_and_survives_edits() {
        let mut texture = sample();
        texture.version = (1, 1);
        let bytes = texture.to_bytes().unwrap();
        assert_eq!(bytes.len(), 64 + FOOTER_V11_LEN);
        assert_eq!(&bytes[bytes.len() - 4..], &[1, 0, 1, 0]);
        let parsed = Nutexb::parse(&bytes).unwrap();
        assert_eq!(parsed.version, (1, 1));
        assert_eq!(parsed.to_bytes().unwrap(), bytes);
        let mut edited = parsed;
        edited
            .replace_from_rgba(8, 8, &vec![10u8; 256], Some(PixelLayout::Bc1), Some(2))
            .unwrap();
        let again = Nutexb::parse(&edited.to_bytes().unwrap()).unwrap();
        assert_eq!(again.version, (1, 1));
        assert_eq!((again.width, again.mip_count), (8, 2));
        assert_eq!(again.mip_sizes, vec![vec![32, 8]]);
        assert_eq!(again.decode_rgba().unwrap().len(), 8 * 8 * 4);
    }

    #[test]
    fn new_rgba8_classifies_as_nutexb_and_survives_a_package() {
        let rgba = vec![10u8, 20, 30, 255, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let bytes = Nutexb::new_from_rgba("gvs_new", 2, 2, &rgba, PixelLayout::Rgba8, false).unwrap();
        assert_eq!(crate::kinds::classify(&bytes), crate::kinds::GvsKind::Nutexb);
        let parsed = Nutexb::parse(&bytes).unwrap();
        assert_eq!(parsed.name, "gvs_new");
        assert_eq!(parsed.version, (1, 2));
        assert_eq!(parsed.format, 0x0400);
        assert_eq!(parsed.unk2, 4);
        assert_eq!(parsed.swizzle, 0);
        assert_eq!(parsed.layer_count, 1);
        assert_eq!(parsed.mip_count, 1);
        assert_eq!(parsed.decode_rgba().unwrap(), rgba);
        assert_eq!(parsed.to_bytes().unwrap(), bytes);

        let dir = tempfile::tempdir().unwrap();
        let mut draft = exvs_ps4_common::archive_write::ArchiveDraft::empty(exvs_ps4_common::archive::ArchiveHeader {
            kind: 10,
            ..exvs_ps4_common::archive::ArchiveHeader::default()
        });
        draft
            .add_file(
                &[],
                0,
                exvs_ps4_common::archive::NodeFields::default(),
                exvs_ps4_common::archive_write::DataSource::bytes(b"EFXBseed".to_vec()),
            )
            .unwrap();
        let archive = dir.path().join("seed.bin");
        draft.write_path(&archive).unwrap();
        let package = dir.path().join("package");
        crate::package::extract_package(&archive, &package, false).unwrap();
        let source = dir.path().join("gvs_new.nutexb");
        std::fs::write(&source, &bytes).unwrap();
        let index = crate::package::add_file(&package, &[], &source, Some(0x0B)).unwrap();
        let built = crate::package::build_package_bytes(&package).unwrap();
        let parsed_archive = exvs_ps4_common::archive::ArchiveIndex::parse(&built).unwrap();
        let member = parsed_archive.file_bytes(&built, index).unwrap();
        assert_eq!(member, bytes.as_slice());
        assert_eq!(crate::kinds::classify(member), crate::kinds::GvsKind::Nutexb);
    }

    #[test]
    fn new_from_rgba_rejects_argb8_and_a_blank_name() {
        let rgba = vec![0u8; 16];
        assert!(Nutexb::new_from_rgba("x", 2, 2, &rgba, PixelLayout::Argb8, false).is_err());
        assert!(Nutexb::new_from_rgba("", 2, 2, &rgba, PixelLayout::Rgba8, false).is_err());
        assert!(Nutexb::new_from_rgba("bad\0name", 2, 2, &rgba, PixelLayout::Rgba8, false).is_err());
    }

    #[test]
    fn real_footer_nutexb_to_bytes_matches_the_file() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../../tmp/gvs-ws/ws/002chara/001gundam_001gundam_001/00/00/00/001gundam_001gundam_001_emi_diffuse.nutexb",
        );
        if !path.is_file() {
            eprintln!("SKIP: emi_diffuse nutexb is not in the workspace");
            return;
        }
        let original = std::fs::read(&path).unwrap();
        let parsed = Nutexb::parse(&original).unwrap();
        assert_eq!(parsed.to_bytes().unwrap(), original);
    }

    #[test]
    fn bc_conversion_keeps_srgb_family() {
        let mut texture = sample();
        texture.format = 0x0405;
        let rgba = vec![200u8; 8 * 8 * 4];
        texture.replace_from_rgba(8, 8, &rgba, Some(PixelLayout::Bc3), Some(2)).unwrap();
        assert_eq!(texture.format, 0x04A5);
        assert_eq!(texture.mip_sizes, vec![vec![64, 16]]);
        let dds = texture.to_dds().unwrap();
        let mut back = texture.clone();
        back.replace_from_dds(&dds).unwrap();
        assert_eq!(back.data, texture.data);
        assert_eq!(back.format, 0x04A5);
    }
}
