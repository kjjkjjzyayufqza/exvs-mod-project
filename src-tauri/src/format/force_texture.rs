//! Force NTVI body textures adapted to the existing VS2 DDS/Nutexb writers.
//! The observed BC3/2D source container and Y-low Morton block order are ported
//! from the existing Force texture exporter; no block codec is implemented here.

use super::force_effect_resources::ForceTextureColorSpace;
use exvs_ps4_common::texture::{from_dds, to_dds, PixelLayout};
use nutexb::{NutexbFile, NutexbFormat, Surface};
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::Cursor;

const MAX_BANK_BYTES: usize = 256 * 1024 * 1024;
const MAX_TEXTURES: usize = 4096;
const MAX_DIMENSION: u32 = 16_384;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNtviMip {
    pub width: u32,
    pub height: u32,
    pub source_offset: usize,
    pub stored_bytes: usize,
    pub block_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNtviTexture {
    pub index: usize,
    pub texture_id: u32,
    pub record_offset: usize,
    pub record_bytes: usize,
    pub width: u32,
    pub height: u32,
    pub layout_word: u32,
    pub mips: Vec<ForceNtviMip>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNtviBank {
    pub source_bytes: usize,
    pub textures: Vec<ForceNtviTexture>,
}

#[derive(Clone, Debug)]
pub struct ForceLinearNtviTexture {
    pub texture_id: u32,
    pub width: u32,
    pub height: u32,
    /// Intact linear BC3 blocks for each authored mip, without source padding.
    pub mips: Vec<Vec<u8>>,
}

fn span(bytes: &[u8], offset: usize, size: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(size)
        .ok_or("Force NTVI range overflow")?;
    bytes
        .get(offset..end)
        .ok_or_else(|| "Force NTVI range outside input".into())
}

fn word(bytes: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        span(bytes, offset, 4)?.try_into().unwrap(),
    ))
}

fn short(bytes: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        span(bytes, offset, 2)?.try_into().unwrap(),
    ))
}

fn bc3_bytes(width: u32, height: u32) -> Result<usize, String> {
    (width.div_ceil(4) as usize)
        .checked_mul(height.div_ceil(4) as usize)
        .and_then(|blocks| blocks.checked_mul(16))
        .ok_or_else(|| "Force NTVI mip size overflow".into())
}

/// Read the observed NTVI v1 BC3/2D records, mip tables and GIDX namespace.
/// Unobserved formats, cube layouts and ambiguous IDs reject explicitly.
pub fn parse_force_ntvi(bytes: &[u8]) -> Result<ForceNtviBank, String> {
    if bytes.len() > MAX_BANK_BYTES || span(bytes, 0, 16)?[..4] != *b"NTVI" {
        return Err("Missing or oversized Force NTVI bank".into());
    }
    if short(bytes, 4)? != 1 {
        return Err("Unsupported Force NTVI version".into());
    }
    let count = usize::from(short(bytes, 6)?);
    if count == 0 || count > MAX_TEXTURES || count > (bytes.len() - 16) / 80 {
        return Err("Invalid Force NTVI texture count".into());
    }
    let mut textures = Vec::with_capacity(count);
    let mut ids = BTreeSet::new();
    let mut cursor = 16usize;
    for index in 0..count {
        let total = word(bytes, cursor)? as usize;
        let payload_bytes = word(bytes, cursor + 8)? as usize;
        let header_bytes = word(bytes, cursor + 12)? as usize;
        if header_bytes < 80 || header_bytes.checked_add(payload_bytes) != Some(total) {
            return Err("Inconsistent Force NTVI record/header/payload size".into());
        }
        span(bytes, cursor, total)?;
        let header = span(bytes, cursor, header_bytes)?;
        if header[19] != 2 || word(header, 28)? != 0 {
            return Err("Force NTVI adapter supports observed BC3/2D textures only".into());
        }
        let mip_count = u32::from(header[17]);
        let width = u32::from(short(header, 20)?);
        let height = u32::from(short(header, 22)?);
        let layout_word = word(header, 24)?;
        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || mip_count == 0
            || mip_count > 15
            || mip_count > 32 - width.max(height).leading_zeros()
        {
            return Err("Invalid Force NTVI dimensions or mip count".into());
        }
        if !matches!(layout_word, 0 | 2) {
            return Err("Unknown Force NTVI block layout".into());
        }
        let extension = header[48..]
            .windows(4)
            .position(|value| value == b"eXt\0")
            .map(|offset| offset + 48)
            .ok_or("Missing Force NTVI eXt section")?;
        let gidx = extension
            .checked_add(16)
            .ok_or("Force NTVI extension overflow")?;
        if word(header, extension + 4)? != 32
            || span(header, gidx, 16)?[..4] != *b"GIDX"
            || word(header, gidx + 4)? != 16
        {
            return Err("Unsupported Force NTVI eXt/GIDX layout".into());
        }
        if mip_count > 1 && 48 + mip_count as usize * 4 > extension {
            return Err("Force NTVI mip table overlaps extension".into());
        }
        let texture_id = word(header, gidx + 8)?;
        if !ids.insert(texture_id) {
            return Err("Duplicate Force NTVI texture ID".into());
        }
        let mut mip_offset = cursor + header_bytes;
        let payload_end = cursor + total;
        let mut mips = Vec::with_capacity(mip_count as usize);
        for mip in 0..mip_count {
            let w = (width >> mip).max(1);
            let h = (height >> mip).max(1);
            let block_bytes = bc3_bytes(w, h)?;
            let stored_bytes = if mip_count > 1 {
                word(header, 48 + mip as usize * 4)? as usize
            } else {
                block_bytes
            };
            if stored_bytes < block_bytes
                || mip_offset
                    .checked_add(stored_bytes)
                    .filter(|end| *end <= payload_end)
                    .is_none()
            {
                return Err("Force NTVI mip exceeds its declared payload".into());
            }
            if layout_word == 2
                && (!w.div_ceil(4).is_power_of_two() || !h.div_ceil(4).is_power_of_two())
            {
                return Err("Force NTVI Morton layout needs power-of-two block grids".into());
            }
            mips.push(ForceNtviMip {
                width: w,
                height: h,
                source_offset: mip_offset,
                stored_bytes,
                block_bytes,
            });
            mip_offset += stored_bytes;
        }
        if mip_offset != payload_end {
            return Err("Force NTVI mip chain does not partition its payload".into());
        }
        textures.push(ForceNtviTexture {
            index,
            texture_id,
            record_offset: cursor,
            record_bytes: total,
            width,
            height,
            layout_word,
            mips,
        });
        cursor += total;
    }
    if cursor != bytes.len() {
        return Err("Force NTVI record walk does not consume the bank".into());
    }
    Ok(ForceNtviBank {
        source_bytes: bytes.len(),
        textures,
    })
}

/// Reorder whole BC3 blocks using the existing Force exporter's Y-low Morton
/// convention. No pixel decode, mip generation or recompression is performed.
pub fn linearize_force_ntvi_texture(
    bytes: &[u8],
    index: usize,
) -> Result<ForceLinearNtviTexture, String> {
    let bank = parse_force_ntvi(bytes)?;
    let texture = bank
        .textures
        .get(index)
        .ok_or("Force NTVI texture index out of range")?;
    let mut mips = Vec::with_capacity(texture.mips.len());
    for mip in &texture.mips {
        let source = span(bytes, mip.source_offset, mip.block_bytes)?;
        if texture.layout_word == 0 {
            mips.push(source.to_vec());
            continue;
        }
        let blocks_x = mip.width.div_ceil(4) as usize;
        let blocks_y = mip.height.div_ceil(4) as usize;
        let x_bits = blocks_x.trailing_zeros();
        let y_bits = blocks_y.trailing_zeros();
        let mut linear = vec![0; source.len()];
        for y in 0..blocks_y {
            for x in 0..blocks_x {
                let mut morton = 0;
                let mut position = 0;
                for bit in 0..x_bits.max(y_bits) {
                    if bit < y_bits {
                        morton |= ((y >> bit) & 1) << position;
                        position += 1;
                    }
                    if bit < x_bits {
                        morton |= ((x >> bit) & 1) << position;
                        position += 1;
                    }
                }
                let destination = (y * blocks_x + x) * 16;
                linear[destination..destination + 16].copy_from_slice(span(
                    source,
                    morton * 16,
                    16,
                )?);
            }
        }
        mips.push(linear);
    }
    Ok(ForceLinearNtviTexture {
        texture_id: texture.texture_id,
        width: texture.width,
        height: texture.height,
        mips,
    })
}

fn build_nutexb(
    width: u32,
    height: u32,
    mips: &[Vec<u8>],
    name: &str,
    color_space: ForceTextureColorSpace,
) -> Result<Vec<u8>, String> {
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || mips.is_empty()
        || mips.len() > 15
        || mips.len() > (32 - width.max(height).leading_zeros()) as usize
    {
        return Err("Invalid Force texture dimensions or mip chain".into());
    }
    for (index, mip) in mips.iter().enumerate() {
        if mip.len() != bc3_bytes((width >> index).max(1), (height >> index).max(1))? {
            return Err("Force texture mip does not match its BC3 dimensions".into());
        }
    }
    if name.is_empty()
        || name.len() > 63
        || !name
            .bytes()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, b'_' | b'-'))
    {
        return Err("Force texture name must be 1..63 ASCII letters, digits, '_' or '-'".into());
    }
    let linear = mips.concat();
    let format = match color_space {
        ForceTextureColorSpace::Linear => NutexbFormat::BC3Unorm,
        ForceTextureColorSpace::Srgb => NutexbFormat::BC3Srgb,
    };
    let texture = NutexbFile::from_surface(
        Surface {
            width,
            height,
            depth: 1,
            layer_count: 1,
            mipmap_count: mips.len() as u32,
            image_format: format,
            image_data: &linear,
        },
        name.to_string(),
    )
    .map_err(|error| error.to_string())?;
    let mut output = Cursor::new(Vec::new());
    texture
        .write(&mut output)
        .map_err(|error| error.to_string())?;
    let reopened =
        NutexbFile::read(&mut Cursor::new(output.get_ref())).map_err(|error| error.to_string())?;
    // This repository's writer emits VS2v1.2 with linear BC blocks, not Tegra data.
    if reopened.footer.version != (1, 2)
        || reopened.footer.width != width
        || reopened.footer.height != height
        || reopened.footer.depth != 1
        || reopened.footer.layer_count != 1
        || reopened.footer.mipmap_count != mips.len() as u32
        || reopened.footer.image_format != format
        || reopened.footer.string.to_string() != name
        || reopened.data != linear
    {
        return Err("Force VS2 Nutexb write/read changed payload or metadata".into());
    }
    Ok(output.into_inner())
}

pub fn ntvi_texture_to_nutexb_bytes(
    bytes: &[u8],
    index: usize,
    name: &str,
    color_space: ForceTextureColorSpace,
) -> Result<Vec<u8>, String> {
    let texture = linearize_force_ntvi_texture(bytes, index)?;
    build_nutexb(
        texture.width,
        texture.height,
        &texture.mips,
        name,
        color_space,
    )
}

pub fn ntvi_texture_to_dds(bytes: &[u8], index: usize) -> Result<Vec<u8>, String> {
    let texture = linearize_force_ntvi_texture(bytes, index)?;
    to_dds(
        PixelLayout::Bc3,
        texture.width,
        texture.height,
        texture.mips.len() as u32,
        &texture.mips.concat(),
    )
    .map_err(|error| error.to_string())
}

/// Reuse the existing DDS reader and VS2 writer without losing authored mips.
pub fn dds_to_nutexb_bytes(
    bytes: &[u8],
    name: &str,
    color_space: ForceTextureColorSpace,
) -> Result<Vec<u8>, String> {
    if bytes.len() > MAX_BANK_BYTES || span(bytes, 0, 128)?[..4] != *b"DDS " {
        return Err("Missing or oversized Force DDS input".into());
    }
    let width = word(bytes, 16)?;
    let height = word(bytes, 12)?;
    let mip_count = word(bytes, 28)?.max(1);
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || mip_count > 15
        || mip_count > 32 - width.max(height).leading_zeros()
    {
        return Err("Invalid Force DDS dimensions or mip count".into());
    }
    let source = from_dds(bytes).map_err(|error| error.to_string())?;
    if source.layout != PixelLayout::Bc3 {
        return Err("Force body DDS adapter supports BC3 only".into());
    }
    let mut offset = 0;
    let mut mips = Vec::new();
    for mip in 0..source.mip_count {
        let size = bc3_bytes((source.width >> mip).max(1), (source.height >> mip).max(1))?;
        mips.push(span(&source.data, offset, size)?.to_vec());
        offset += size;
    }
    build_nutexb(source.width, source.height, &mips, name, color_space)
}
