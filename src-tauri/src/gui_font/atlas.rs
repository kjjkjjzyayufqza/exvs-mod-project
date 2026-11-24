//! The single BC7 atlas of an OB font pack (`0.nutexb`).
//!
//! OB font atlases are unswizzled BC7 with one mip and one layer, so the
//! texel data is block rows in order. Extension appends new block rows and
//! patches the height and size fields of the 0xB0-byte trailer; every
//! existing byte of the atlas stays as it was.

use image_dds::{ImageFormat, Mipmaps, Quality, Surface, SurfaceRgba8};

const TRAILER_LEN: usize = 0xB0;
const MIP0_SIZE: usize = 0x00;
const WIDTH: usize = 0x84;
const HEIGHT: usize = 0x88;
const DEPTH: usize = 0x8C;
const FORMAT: usize = 0x90;
const MIPMAPS: usize = 0x98;
const SWIZZLE: usize = 0x9C;
const LAYERS: usize = 0xA0;
const DATA_SIZE: usize = 0xA4;
const TEX_MAGIC: usize = 0xA8;
const BC7_UNORM: u8 = 0xE0;
/// D3D11 texture size limit.
pub const MAX_ATLAS_HEIGHT: u32 = 16384;

#[derive(Debug, Clone)]
pub struct FontAtlas {
    pub width: u32,
    pub height: u32,
    data: Vec<u8>,
    trailer: [u8; TRAILER_LEN],
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn bc7_size(width: u32, height: u32) -> usize {
    (width as usize / 4) * (height as usize / 4) * 16
}

impl FontAtlas {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < TRAILER_LEN {
            return Err("Font atlas nutexb is too short".to_string());
        }
        let trailer: [u8; TRAILER_LEN] = bytes[bytes.len() - TRAILER_LEN..].try_into().unwrap();
        if &trailer[TEX_MAGIC..TEX_MAGIC + 4] != b" XET" {
            return Err("Font atlas nutexb has no \" XET\" footer".to_string());
        }
        let (width, height) = (u32_at(&trailer, WIDTH), u32_at(&trailer, HEIGHT));
        let checks = [
            (trailer[FORMAT] == BC7_UNORM, "format is not BC7 Unorm"),
            (u32_at(&trailer, DEPTH) == 1, "depth is not 1"),
            (u32_at(&trailer, MIPMAPS) == 1, "mip count is not 1"),
            (u32_at(&trailer, SWIZZLE) == 0, "texture is swizzled"),
            (u32_at(&trailer, LAYERS) == 1, "layer count is not 1"),
            (width % 4 == 0 && height % 4 == 0, "size is not a multiple of 4"),
        ];
        if let Some((_, reason)) = checks.iter().find(|(ok, _)| !ok) {
            return Err(format!("Unsupported font atlas: {reason}"));
        }
        let data_size = u32_at(&trailer, DATA_SIZE) as usize;
        if data_size != bc7_size(width, height)
            || data_size + TRAILER_LEN != bytes.len()
            || u32_at(&trailer, MIP0_SIZE) as usize != data_size
        {
            return Err(format!(
                "Font atlas sizes disagree: {width}x{height}, data {data_size}, file {}",
                bytes.len()
            ));
        }
        Ok(FontAtlas { width, height, data: bytes[..data_size].to_vec(), trailer })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        [self.data.as_slice(), &self.trailer].concat()
    }

    pub fn decode_rgba(&self) -> Result<Vec<u8>, String> {
        let surface = Surface {
            width: self.width,
            height: self.height,
            depth: 1,
            layers: 1,
            mipmaps: 1,
            image_format: ImageFormat::BC7RgbaUnorm,
            data: self.data.as_slice(),
        };
        Ok(surface.decode_rgba8().map_err(|e| format!("BC7 decode failed: {e}"))?.data)
    }

    /// Append `rgba` (full atlas width, `rows` texel rows, multiple of 4) below the atlas.
    pub fn append_rows(&self, rgba: &[u8], rows: u32) -> Result<Vec<u8>, String> {
        if rows == 0 || rows % 4 != 0 || rgba.len() != (self.width * rows * 4) as usize {
            return Err(format!("Atlas extension of {rows} rows has the wrong shape"));
        }
        let height = self.height + rows;
        if height > MAX_ATLAS_HEIGHT {
            return Err(format!("Extended atlas would be {height} texels high (max {MAX_ATLAS_HEIGHT})"));
        }
        let surface = SurfaceRgba8 { width: self.width, height: rows, depth: 1, layers: 1, mipmaps: 1, data: rgba };
        let encoded = surface
            .encode(ImageFormat::BC7RgbaUnorm, Quality::Slow, Mipmaps::Disabled)
            .map_err(|e| format!("BC7 encode failed: {e}"))?;
        let data_size = self.data.len() + encoded.data.len();
        if data_size != bc7_size(self.width, height) {
            return Err(format!("BC7 encoder returned {} bytes for {rows} rows", encoded.data.len()));
        }
        let mut trailer = self.trailer;
        trailer[MIP0_SIZE..MIP0_SIZE + 4].copy_from_slice(&(data_size as u32).to_le_bytes());
        trailer[HEIGHT..HEIGHT + 4].copy_from_slice(&height.to_le_bytes());
        trailer[DATA_SIZE..DATA_SIZE + 4].copy_from_slice(&(data_size as u32).to_le_bytes());
        let mut out = Vec::with_capacity(data_size + TRAILER_LEN);
        out.extend_from_slice(&self.data);
        out.extend_from_slice(&encoded.data);
        out.extend_from_slice(&trailer);
        Ok(out)
    }
}
