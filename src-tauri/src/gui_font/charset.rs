//! Code point sets for font extension: named legacy charsets and text files.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use encoding_rs::{Encoding, BIG5, GBK};
use serde_json::Value;

/// Names accepted by [`named_charset`].
pub const CHARSET_NAMES: &[&str] = &["gb2312", "big5-common", "cjk-punctuation"];

const PRIVATE_USE: std::ops::RangeInclusive<u32> = 0xE000..=0xF8FF;

/// Chinese punctuation that both scripts use in running text.
const CJK_PUNCTUATION: &str =
    "，。、！？：；“”‘’（）《》〈〉【】〔〕「」『』—…·～﹏￥％＋－×÷＝";

/// GB2312: symbol rows 0xA1-0xA9 and both hanzi levels (0xB0-0xF7).
/// Big5 common: symbols 0xA140-0xA3BF and the frequent hanzi 0xA440-0xC67E.
pub fn named_charset(name: &str) -> Result<BTreeSet<u16>, String> {
    match name {
        "gb2312" => {
            let mut set = decode_double_bytes(GBK, 0xA1..=0xA9, &[(0xA1, 0xFE)], None)?;
            set.extend(decode_double_bytes(GBK, 0xB0..=0xF7, &[(0xA1, 0xFE)], None)?);
            Ok(set)
        }
        "big5-common" => {
            let trails = [(0x40, 0x7E), (0xA1, 0xFE)];
            let mut set = decode_double_bytes(BIG5, 0xA1..=0xA3, &trails, Some(0xA3BF))?;
            set.extend(decode_double_bytes(BIG5, 0xA4..=0xC6, &trails, Some(0xC67E))?);
            Ok(set)
        }
        "cjk-punctuation" => CJK_PUNCTUATION.chars().map(bmp_unit).collect(),
        other => Err(format!(
            "Unknown charset \"{other}\" (expected one of {})",
            CHARSET_NAMES.join(", ")
        )),
    }
}

/// Every printable character of a text file. A `.json` file contributes the
/// characters of all its string values (keys are ignored).
pub fn text_file_chars(path: &Path) -> Result<BTreeSet<u16>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Read {} failed: {e}", path.display()))?;
    let is_json = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
    let mut strings = Vec::new();
    if is_json {
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| format!("Parse {} failed: {e}", path.display()))?;
        collect_strings(&value, &mut strings);
    } else {
        strings.push(text);
    }
    let mut set = BTreeSet::new();
    for string in &strings {
        for ch in string.chars().filter(|ch| !ch.is_control()) {
            set.insert(bmp_unit(ch).map_err(|e| format!("{}: {e}", path.display()))?);
        }
    }
    Ok(set)
}

fn collect_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| collect_strings(item, out)),
        Value::Object(map) => map.values().for_each(|item| collect_strings(item, out)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn bmp_unit(ch: char) -> Result<u16, String> {
    u16::try_from(ch as u32).map_err(|_| {
        format!("U+{:X} is outside the BMP; OB fonts index UTF-16 single code units only", ch as u32)
    })
}

/// Decode every assigned double-byte code in `leads` x `trails` (up to `last`).
fn decode_double_bytes(
    encoding: &'static Encoding,
    leads: std::ops::RangeInclusive<u8>,
    trails: &[(u8, u8)],
    last: Option<u16>,
) -> Result<BTreeSet<u16>, String> {
    let mut set = BTreeSet::new();
    for lead in leads {
        for &(from, to) in trails {
            for trail in from..=to {
                if last.is_some_and(|last| u16::from_be_bytes([lead, trail]) > last) {
                    continue;
                }
                let bytes = [lead, trail];
                let (text, had_errors) = encoding.decode_without_bom_handling(&bytes);
                let mut chars = text.chars();
                // Unassigned cells decode to the Private Use Area; they are not characters.
                if let (false, Some(ch), None) = (had_errors, chars.next(), chars.next()) {
                    if !PRIVATE_USE.contains(&(ch as u32)) {
                        set.insert(bmp_unit(ch)?);
                    }
                }
            }
        }
    }
    Ok(set)
}
