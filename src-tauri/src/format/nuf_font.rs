//! OB bitmap font glyph table (`NUF\0`) and kerning table (`KERN`).
//!
//! A font pack (FHM2D magic 40) holds `0.nutexb` (one BC7 atlas), `1.bin`
//! (this glyph table) and `2.bin` (kerning pairs).
//!
//! NUF layout (little endian): `NUF\0`, i32 line height, u32 glyph count,
//! u8 ascent, u8 descent, u8 ascent + descent, u8 em size, 32-byte name,
//! 28-byte style, u32 font-name CRC32 (header ends at 0x50), then a 256-entry
//! i32 page table and one 32-byte record per glyph sorted by code unit.
//! `page[hi] + lo` is where the lookup starts for code unit `hi << 8 | lo`:
//! the page's first glyph index minus that glyph's low byte, or
//! [`EMPTY_PAGE`] when no glyph has that high byte. Each record also stores
//! its position inside its page and how many page glyphs follow it, which
//! bound the in-page binary search. Only UTF-16 single code units exist.

use std::collections::BTreeSet;

pub const NUF_MAGIC: &[u8; 4] = b"NUF\0";
pub const KERN_MAGIC: &[u8; 4] = b"KERN";
pub const HEADER_LEN: usize = 0x50;
pub const PAGE_TABLE_LEN: usize = 256 * 4;
pub const RECORDS_OFFSET: usize = HEADER_LEN + PAGE_TABLE_LEN;
pub const RECORD_LEN: usize = 32;
pub const EMPTY_PAGE: i32 = 0xF800_0001_u32 as i32;

/// One glyph record. Fields the engine does not interpret are kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NufGlyph {
    pub code: u16,
    /// Atlas page; every OB font has one atlas, so this is 0.
    pub page: u32,
    pub atlas_x: u16,
    pub atlas_y: u16,
    /// Pen origin to bitmap left edge, 26.6 fixed point.
    pub bearing_x: i16,
    /// Baseline to bitmap top edge (up is positive), 26.6 fixed point.
    pub bearing_y: i16,
    /// Pen advance, 26.6 fixed point.
    pub advance: i16,
    pub pad_0e: [u8; 2],
    pub unk_10: i16,
    pub unk_12: i16,
    pub width: u8,
    pub height: u8,
    /// Bytes 0x1A..0x20: font tool leftovers, identical in every record of a font.
    pub tail: [u8; 6],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NufFont {
    /// The 0x50-byte header; its glyph count is rewritten on save.
    pub header: [u8; HEADER_LEN],
    pub glyphs: Vec<NufGlyph>,
}

impl NufFont {
    pub fn line_height(&self) -> i32 {
        i32::from_le_bytes(self.header[4..8].try_into().unwrap())
    }

    pub fn ascent(&self) -> u8 {
        self.header[0x0C]
    }

    pub fn descent(&self) -> u8 {
        self.header[0x0D]
    }

    pub fn em(&self) -> u8 {
        self.header[0x0F]
    }

    pub fn name(&self) -> String {
        c_string(&self.header[0x10..0x30])
    }

    pub fn style(&self) -> String {
        c_string(&self.header[0x30..0x4C])
    }

    pub fn name_hash(&self) -> u32 {
        u32::from_le_bytes(self.header[0x4C..0x50].try_into().unwrap())
    }

    pub fn code_points(&self) -> BTreeSet<u16> {
        self.glyphs.iter().map(|glyph| glyph.code).collect()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < RECORDS_OFFSET || &bytes[0..4] != NUF_MAGIC {
            return Err("Not a NUF glyph table (magic NUF\\0 missing or file too short)".to_string());
        }
        let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let expected = RECORDS_OFFSET + count * RECORD_LEN;
        if bytes.len() != expected {
            return Err(format!(
                "NUF size {} does not match {count} glyph records ({expected} bytes)",
                bytes.len()
            ));
        }
        let mut glyphs = Vec::with_capacity(count);
        for index in 0..count {
            let r = &bytes[RECORDS_OFFSET + index * RECORD_LEN..RECORDS_OFFSET + (index + 1) * RECORD_LEN];
            glyphs.push(NufGlyph {
                code: u16::from_be_bytes([r[0x16], r[0x17]]),
                page: u32::from_le_bytes(r[0..4].try_into().unwrap()),
                atlas_x: u16::from_le_bytes([r[4], r[5]]),
                atlas_y: u16::from_le_bytes([r[6], r[7]]),
                bearing_x: i16::from_le_bytes([r[8], r[9]]),
                bearing_y: i16::from_le_bytes([r[0x0A], r[0x0B]]),
                advance: i16::from_le_bytes([r[0x0C], r[0x0D]]),
                pad_0e: [r[0x0E], r[0x0F]],
                unk_10: i16::from_le_bytes([r[0x10], r[0x11]]),
                unk_12: i16::from_le_bytes([r[0x12], r[0x13]]),
                width: r[0x14],
                height: r[0x15],
                tail: r[0x1A..0x20].try_into().unwrap(),
            });
        }
        for pair in glyphs.windows(2) {
            if pair[0].code >= pair[1].code {
                return Err(format!(
                    "NUF records are not strictly sorted: U+{:04X} before U+{:04X}",
                    pair[0].code, pair[1].code
                ));
            }
        }
        let font = NufFont { header: bytes[..HEADER_LEN].try_into().unwrap(), glyphs };
        let page_table = &bytes[HEADER_LEN..RECORDS_OFFSET];
        if page_table != font.page_table_bytes().as_slice() {
            return Err("NUF page table does not match its records".to_string());
        }
        Ok(font)
    }

    /// Page table derived from the sorted records.
    fn page_table_bytes(&self) -> Vec<u8> {
        let mut table = [EMPTY_PAGE; 256];
        for (index, glyph) in self.glyphs.iter().enumerate().rev() {
            table[(glyph.code >> 8) as usize] = index as i32 - (glyph.code & 0xFF) as i32;
        }
        table.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    /// Serialise; records must be strictly sorted by code unit.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        for pair in self.glyphs.windows(2) {
            if pair[0].code >= pair[1].code {
                return Err(format!(
                    "Glyph U+{:04X} is listed twice or out of order",
                    pair[1].code
                ));
            }
        }
        let mut out = Vec::with_capacity(RECORDS_OFFSET + self.glyphs.len() * RECORD_LEN);
        out.extend_from_slice(&self.header);
        out[8..12].copy_from_slice(&(self.glyphs.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.page_table_bytes());
        let mut page_start = 0usize;
        while page_start < self.glyphs.len() {
            let hi = self.glyphs[page_start].code >> 8;
            let page_end = self.glyphs[page_start..]
                .iter()
                .position(|glyph| glyph.code >> 8 != hi)
                .map_or(self.glyphs.len(), |offset| page_start + offset);
            let page_len = page_end - page_start;
            for (rank, glyph) in self.glyphs[page_start..page_end].iter().enumerate() {
                out.extend_from_slice(&glyph.page.to_le_bytes());
                out.extend_from_slice(&glyph.atlas_x.to_le_bytes());
                out.extend_from_slice(&glyph.atlas_y.to_le_bytes());
                out.extend_from_slice(&glyph.bearing_x.to_le_bytes());
                out.extend_from_slice(&glyph.bearing_y.to_le_bytes());
                out.extend_from_slice(&glyph.advance.to_le_bytes());
                out.extend_from_slice(&glyph.pad_0e);
                out.extend_from_slice(&glyph.unk_10.to_le_bytes());
                out.extend_from_slice(&glyph.unk_12.to_le_bytes());
                out.push(glyph.width);
                out.push(glyph.height);
                out.extend_from_slice(&glyph.code.to_be_bytes());
                out.push(rank as u8);
                out.push((page_len - 1 - rank) as u8);
                out.extend_from_slice(&glyph.tail);
            }
            page_start = page_end;
        }
        Ok(out)
    }

    pub fn glyph(&self, code: u16) -> Option<&NufGlyph> {
        self.glyphs
            .binary_search_by_key(&code, |glyph| glyph.code)
            .ok()
            .map(|index| &self.glyphs[index])
    }
}

/// Kerning pairs: `KERN`, u32 count, then `{u16 left, u16 right, i32 value}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernTable {
    pub pairs: Vec<(u16, u16, i32)>,
}

impl KernTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 8 || &bytes[0..4] != KERN_MAGIC {
            return Err("Not a KERN table (magic KERN missing)".to_string());
        }
        let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if bytes.len() != 8 + count * 8 {
            return Err(format!("KERN size {} does not match {count} pairs", bytes.len()));
        }
        let pairs = (0..count)
            .map(|i| {
                let r = &bytes[8 + i * 8..16 + i * 8];
                (
                    u16::from_le_bytes([r[0], r[1]]),
                    u16::from_le_bytes([r[2], r[3]]),
                    i32::from_le_bytes(r[4..8].try_into().unwrap()),
                )
            })
            .collect();
        Ok(KernTable { pairs })
    }
}

fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}
