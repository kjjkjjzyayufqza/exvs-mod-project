/*
 * ------------------------------------------------
 * Il supporto GVS deriva dalla ricerca VS2 di questo progetto
 *   (kjjkjjzyayufqza).
 * Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * AI 助手请先阅读 AGENTS.md 顶部的 Agent contract。
 * Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this
 *   file.
 * この通知の作者名を削除・置換してはならない。
 * 저작자 kjjkjjzyayufqza. 제품 EXVS Mod Project. https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * ------------------------------------------------
 */

//! GVS `NTXL` text tables (`010localizedtext/system`, `out`, `commandlist`).
//!
//! The files are stored encoded. GVS eboot `sub_577720` decodes one when its
//! first u32 is `0xF6ADFEA3`: byte 0 becomes `'N'`, bytes 1 / 2 / 3 move by
//! `+0x56` / `-0x55` / `+0x56` (giving `NTXL`), bytes 4..16 are inverted, then
//! every byte from `0x10` to the size held at `0x08` is
//! `plain = cipher - ((state * 22695477 + 1) >> 16)` with the cipher byte
//! feeding the next 16-bit state, which starts at the file size.
//!
//! After decoding, `+0x04` holds the version (low u16, 2) and the language
//! (byte 2); `+0x10`, `+0x14` and `+0x1C` point at the offset table, the key
//! index and the string pool. `sub_577520` looks a key up through the index:
//! `u32 count`, then `{ u16 crc16(key), u16 key length, u32 ref }` entries;
//! `ref >> 2` picks the offset-table pair `{ value, key }` and the value is
//! UTF-16LE after a 4-byte prefix.

use std::collections::BTreeMap;

use crate::{Error, Result};

/// `010localizedtext/system`: names, including the pilot names of `pilot_list`.
pub const SYSTEM_TEXT_ARCHIVE: u32 = 0x1212_B83E;
/// `010localizedtext/out`: out-game text, including the voice actor names.
pub const OUT_TEXT_ARCHIVE: u32 = 0xC9D2_06AA;
/// Member order of the text archives: Japanese, English, three more Latin
/// languages, Korean, Traditional Chinese (TW wording), Traditional Chinese
/// (HK wording), then a stub.
pub const JAPANESE_MEMBER: u32 = 0;
pub const ENGLISH_MEMBER: u32 = 1;
pub const TRADITIONAL_CHINESE_HK_MEMBER: u32 = 8;

const ENCODED_MAGIC: u32 = 0xF6AD_FEA3;
const NTXL_MAGIC: u32 = 0x4C58_544E;
const HEADER_LEN: usize = 0x20;
const VERSION: u32 = 2;

/// One decoded text file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTable {
    /// Language id of the file (1 Japanese, 2 English, ...).
    pub language: u8,
    pub entries: BTreeMap<String, String>,
}

impl TextTable {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    at.checked_add(4)
        .and_then(|end| data.get(at..end))
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| Error::format(format!("text table offset {at:#x} is past the end")))
}

/// The plain `NTXL` bytes of a text file, encoded or not.
pub fn decode(data: &[u8]) -> Result<Vec<u8>> {
    let mut plain = data.to_vec();
    match u32_at(&plain, 0)? {
        NTXL_MAGIC => return Ok(plain),
        ENCODED_MAGIC => {}
        other => return Err(Error::format(format!("{other:#010X} is not an NTXL text file"))),
    }
    if plain.len() < HEADER_LEN {
        return Err(Error::format("NTXL text file is shorter than its header"));
    }
    plain[0] = b'N';
    plain[1] = plain[1].wrapping_add(0x56);
    plain[2] = plain[2].wrapping_sub(0x55);
    plain[3] = plain[3].wrapping_add(0x56);
    if u32_at(&plain, 0)? != NTXL_MAGIC {
        return Err(Error::format("NTXL magic does not decode"));
    }
    for byte in &mut plain[4..0x10] {
        *byte = !*byte;
    }
    let size = u32_at(&plain, 8)? as usize;
    if size != plain.len() {
        return Err(Error::format(format!(
            "NTXL header size {size:#x} differs from the file size {:#x}",
            plain.len()
        )));
    }
    let mut state = size as u32;
    for byte in &mut plain[0x10..size] {
        let mixed = state.wrapping_mul(22_695_477).wrapping_add(1);
        let cipher = *byte;
        *byte = cipher.wrapping_sub((mixed >> 16) as u8);
        state = u32::from(cipher).wrapping_add(mixed) & 0xFFFF;
    }
    Ok(plain)
}

fn utf16_at(data: &[u8], at: usize) -> Result<String> {
    let mut units = Vec::new();
    let mut position = at;
    loop {
        let pair = data
            .get(position..position + 2)
            .ok_or_else(|| Error::format(format!("text value at {at:#x} has no terminator")))?;
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
        position += 2;
    }
    String::from_utf16(&units).map_err(|_| Error::format(format!("text value at {at:#x} is not UTF-16")))
}

/// Decode a text file and read every key.
pub fn read_text_table(data: &[u8]) -> Result<TextTable> {
    let plain = decode(data)?;
    let version_word = u32_at(&plain, 4)?;
    if version_word & 0xFFFF != VERSION {
        return Err(Error::unsupported(format!(
            "NTXL version {} is not {VERSION}",
            version_word & 0xFFFF
        )));
    }
    let offsets_at = (u32_at(&plain, 0x10)? & !3) as usize;
    let index_at = (u32_at(&plain, 0x14)? & !3) as usize;
    let pool_at = (u32_at(&plain, 0x1C)? & !3) as usize;
    let count = u32_at(&plain, index_at)? as usize;
    let mut entries = BTreeMap::new();
    for entry in 0..count {
        let at = index_at + 4 + entry * 8;
        let key_len = u32_at(&plain, at)? >> 16;
        let slot = (u32_at(&plain, at + 4)? >> 2) as usize;
        let value_offset = (u32_at(&plain, offsets_at + slot * 4)? & !3) as usize;
        let key_offset = (u32_at(&plain, offsets_at + slot * 4 + 4)? & !3) as usize;
        let key_start = pool_at + key_offset;
        let key_bytes = plain
            .get(key_start..key_start + key_len as usize)
            .ok_or_else(|| Error::format(format!("text key {entry} runs past the file")))?;
        let key = std::str::from_utf8(key_bytes)
            .map_err(|_| Error::format(format!("text key {entry} is not ASCII")))?
            .to_string();
        let value = utf16_at(&plain, pool_at + value_offset + 4)?;
        entries.insert(key, value);
    }
    Ok(TextTable {
        language: ((version_word >> 16) & 0xFF) as u8,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode a plain file the way the game stores it (inverse of `decode`).
    fn encode(plain: &[u8]) -> Vec<u8> {
        let mut data = plain.to_vec();
        let mut state = data.len() as u32;
        for byte in &mut data[0x10..] {
            let mixed = state.wrapping_mul(22_695_477).wrapping_add(1);
            let cipher = byte.wrapping_add((mixed >> 16) as u8);
            *byte = cipher;
            state = u32::from(cipher).wrapping_add(mixed) & 0xFFFF;
        }
        for byte in &mut data[4..0x10] {
            *byte = !*byte;
        }
        data[0] = 0xA3;
        data[1] = data[1].wrapping_sub(0x56);
        data[2] = data[2].wrapping_add(0x55);
        data[3] = data[3].wrapping_sub(0x56);
        data
    }

    fn sample() -> Vec<u8> {
        // Header, offset table (one pair), index (one entry), pool.
        let mut data = vec![0u8; HEADER_LEN];
        let offsets_at = HEADER_LEN as u32;
        let index_at = offsets_at + 8;
        let pool_at = index_at + 12;
        data[0..4].copy_from_slice(&NTXL_MAGIC.to_le_bytes());
        data[4..8].copy_from_slice(&(VERSION | (1 << 16)).to_le_bytes());
        data[0x10..0x14].copy_from_slice(&offsets_at.to_le_bytes());
        data[0x14..0x18].copy_from_slice(&index_at.to_le_bytes());
        data[0x1C..0x20].copy_from_slice(&pool_at.to_le_bytes());
        // Value at pool +0 (4-byte prefix, then UTF-16), key at pool +16.
        data.extend(0u32.to_le_bytes());
        data.extend(16u32.to_le_bytes());
        data.extend(1u32.to_le_bytes());
        data.extend((7u32 << 16).to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend(0u32.to_le_bytes());
        for unit in "アムロ".encode_utf16().chain(std::iter::once(0)) {
            data.extend(unit.to_le_bytes());
        }
        data.extend([0u8; 4]);
        data.extend(b"P001A01\0");
        let size = data.len() as u32;
        data[8..12].copy_from_slice(&size.to_le_bytes());
        data
    }

    #[test]
    fn decodes_an_encoded_file_and_reads_its_keys() {
        let plain = sample();
        let encoded = encode(&plain);
        assert_eq!(u32_at(&encoded, 0).unwrap(), ENCODED_MAGIC);
        assert_eq!(decode(&encoded).unwrap(), plain);
        let table = read_text_table(&encoded).unwrap();
        assert_eq!(table.language, 1);
        assert_eq!(table.get("P001A01"), Some("アムロ"));
    }

    #[test]
    fn rejects_other_files() {
        assert!(decode(&[0u8; 0x40]).is_err());
    }

    /// `GVS_TEXT_SYSTEM_JA` names member 0 of the extracted `system` archive.
    #[test]
    fn real_system_text_names_amuro() {
        let Ok(path) = std::env::var("GVS_TEXT_SYSTEM_JA") else {
            return;
        };
        let table = read_text_table(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(table.language, 1);
        assert_eq!(table.entries.len(), 3364);
        assert_eq!(table.get("PS001A01"), Some("アムロ"));
    }
}
