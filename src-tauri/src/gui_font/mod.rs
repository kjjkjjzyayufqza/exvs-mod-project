//! OB GUI font packs: inspection and glyph extension.
//!
//! A font pack (FHM2D magic 40) holds one BC7 atlas, a `NUF` glyph table and
//! a `KERN` table. Extension draws the requested code points that the pack
//! lacks with a source outline font, in the pack's own style, appends them
//! below the atlas and merges their records into the glyph table. Existing
//! glyphs and their atlas texels are kept byte for byte, and kerning is not
//! touched.
//!
//! The first extension keeps the pack's atlas and glyph table as
//! `<file>.orig`; every later run rebuilds from those copies, so a run with a
//! changed spec gives the same result as a first run with that spec.

pub mod atlas;
pub mod charset;
pub mod raster;
pub mod spec;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use ab_glyph::{FontVec, VariableFont};
use rayon::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::format::gui_pack_lookup::{resolve_pack_member, structure_type_field};
use crate::format::nuf_font::{KernTable, NufFont, NufGlyph, KERN_MAGIC, NUF_MAGIC};
use crate::format::raw_path_id::backup_orig;
use atlas::FontAtlas;
use raster::{render_glyph, FillGradient, RenderedGlyph};
use spec::{resolve, FontExtensionSpec, GlyphStyle};

/// FHM2D structure type of font packs.
pub const FONT_PACK_TYPE: u32 = 40;

#[derive(Debug, Clone)]
pub struct FontPackMembers {
    pub atlas: PathBuf,
    pub glyphs: PathBuf,
    pub kerning: PathBuf,
}

/// Find the atlas, glyph table and kerning table of an extracted font pack.
pub fn font_pack_members(structure_json_path: &Path) -> Result<FontPackMembers, String> {
    let type_field = structure_type_field(structure_json_path)?;
    if type_field != FONT_PACK_TYPE {
        return Err(format!(
            "{} is FHM2D type {type_field}, not a font pack ({FONT_PACK_TYPE})",
            structure_json_path.display()
        ));
    }
    let text = fs::read_to_string(structure_json_path)
        .map_err(|e| format!("Read {} failed: {e}", structure_json_path.display()))?;
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Parse {} failed: {e}", structure_json_path.display()))?;
    let indexes: Vec<u32> = json
        .get("SubFileData")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{} has no SubFileData", structure_json_path.display()))?
        .iter()
        .map(|entry| entry.get("fileIndex").and_then(Value::as_u64).map(|v| v as u32))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{} has a SubFileData entry without fileIndex", structure_json_path.display()))?;
    let (mut atlas, mut glyphs, mut kerning) = (None, None, None);
    for index in indexes {
        let path = resolve_pack_member(structure_json_path, index)?;
        let is_nutexb = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("nutexb"));
        let slot = if is_nutexb {
            &mut atlas
        } else {
            let mut magic = [0u8; 4];
            fs::File::open(&path)
                .and_then(|mut file| file.read_exact(&mut magic))
                .map_err(|e| format!("Read {} failed: {e}", path.display()))?;
            match &magic {
                m if m == NUF_MAGIC => &mut glyphs,
                m if m == KERN_MAGIC => &mut kerning,
                _ => return Err(format!("{} is not an atlas, NUF or KERN member", path.display())),
            }
        };
        if slot.replace(path.clone()).is_some() {
            return Err(format!("{} lists two members of the kind of {}", structure_json_path.display(), path.display()));
        }
    }
    match (atlas, glyphs, kerning) {
        (Some(atlas), Some(glyphs), Some(kerning)) => Ok(FontPackMembers { atlas, glyphs, kerning }),
        _ => Err(format!("{} needs one nutexb, one NUF and one KERN member", structure_json_path.display())),
    }
}

fn orig_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.orig", path.display()))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("Read {} failed: {e}", path.display()))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharsetCoverage {
    pub name: String,
    pub total: usize,
    pub present: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontPackInfo {
    pub structure_json_path: String,
    pub name: String,
    pub style: String,
    pub name_hash: String,
    pub em: u8,
    pub line_height: i32,
    pub ascent: u8,
    pub descent: u8,
    pub glyph_count: usize,
    pub kern_pairs: usize,
    pub atlas_width: u32,
    pub atlas_height: u32,
    /// Glyph count of the kept original, when the pack has been extended.
    pub original_glyph_count: Option<usize>,
    pub coverage: Vec<CharsetCoverage>,
}

pub fn inspect_font_pack(structure_json_path: &Path) -> Result<FontPackInfo, String> {
    let members = font_pack_members(structure_json_path)?;
    let font = NufFont::parse(&read(&members.glyphs)?)?;
    let kern = KernTable::parse(&read(&members.kerning)?)?;
    let atlas = FontAtlas::parse(&read(&members.atlas)?)?;
    let original = orig_path(&members.glyphs);
    let original_glyph_count = if original.is_file() {
        Some(NufFont::parse(&read(&original)?)?.glyphs.len())
    } else {
        None
    };
    let codes = font.code_points();
    let coverage = charset::CHARSET_NAMES
        .iter()
        .map(|name| {
            let set = charset::named_charset(name)?;
            Ok(CharsetCoverage {
                name: name.to_string(),
                total: set.len(),
                present: set.iter().filter(|code| codes.contains(code)).count(),
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(FontPackInfo {
        structure_json_path: structure_json_path.display().to_string(),
        name: font.name(),
        style: font.style(),
        name_hash: format!("0x{:08X}", font.name_hash()),
        em: font.em(),
        line_height: font.line_height(),
        ascent: font.ascent(),
        descent: font.descent(),
        glyph_count: font.glyphs.len(),
        kern_pairs: kern.pairs.len(),
        atlas_width: atlas.width,
        atlas_height: atlas.height,
        original_glyph_count,
        coverage,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCount {
    pub font: String,
    pub glyphs: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontExtensionResult {
    pub structure_json_path: String,
    pub original_glyphs: usize,
    pub glyphs: usize,
    pub added_by_source: Vec<SourceCount>,
    pub original_atlas_height: u32,
    pub atlas_height: u32,
    pub gradient_first_row: i32,
    pub gradient: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontExtensionReport {
    pub spec_path: String,
    pub requested_code_points: usize,
    pub fonts: Vec<FontExtensionResult>,
}

struct LoadedSource {
    label: String,
    font: FontVec,
}

/// Extend every font pack named by the spec. Packs are rebuilt from their kept originals.
pub fn extend_font_packs(spec_path: &Path) -> Result<FontExtensionReport, String> {
    let spec = FontExtensionSpec::load(spec_path)?;
    let excluded: BTreeSet<u16> = spec.exclude.encode_utf16().collect();
    let mut owner: BTreeMap<u16, usize> = BTreeMap::new();
    let mut sources = Vec::with_capacity(spec.sources.len());
    for (index, source) in spec.sources.iter().enumerate() {
        let font_path = resolve(spec_path, &source.font);
        let font = FontVec::try_from_vec(read(&font_path)?)
            .map_err(|e| format!("{} is not a usable font: {e}", font_path.display()))?;
        let mut codes = BTreeSet::new();
        for name in &source.charsets {
            codes.extend(charset::named_charset(name)?);
        }
        for text in &source.text_files {
            codes.extend(charset::text_file_chars(&resolve(spec_path, text))?);
        }
        for code in codes.difference(&excluded) {
            owner.entry(*code).or_insert(index);
        }
        let label = font_path.file_name().map_or_else(|| source.font.clone(), |n| n.to_string_lossy().into_owned());
        sources.push(LoadedSource { label, font });
    }
    let fonts = spec
        .fonts
        .iter()
        .map(|target| extend_one(&resolve(spec_path, &target.structure), &target.style, &owner, &mut sources))
        .collect::<Result<_, String>>()?;
    Ok(FontExtensionReport {
        spec_path: spec_path.display().to_string(),
        requested_code_points: owner.len(),
        fonts,
    })
}

/// Read a member from its kept original, keeping one first if there is none.
fn base_bytes(path: &Path) -> Result<Vec<u8>, String> {
    backup_orig(path)?;
    read(&orig_path(path))
}

fn extend_one(
    structure_json_path: &Path,
    style: &GlyphStyle,
    owner: &BTreeMap<u16, usize>,
    sources: &mut [LoadedSource],
) -> Result<FontExtensionResult, String> {
    let members = font_pack_members(structure_json_path)?;
    let base_font = NufFont::parse(&base_bytes(&members.glyphs)?)?;
    let base_atlas = FontAtlas::parse(&base_bytes(&members.atlas)?)?;
    let gradient = measure_fill_gradient(&base_font, &base_atlas)?;
    let em = f32::from(base_font.em());
    let existing = base_font.code_points();

    let mut by_source: Vec<Vec<u16>> = vec![Vec::new(); sources.len()];
    for (&code, &source) in owner {
        if !existing.contains(&code) {
            by_source[source].push(code);
        }
    }
    let mut rendered: Vec<RenderedGlyph> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for (source, codes) in sources.iter_mut().zip(&by_source) {
        if let Some(weight) = style.weight {
            if !source.font.set_variation(b"wght", weight) {
                return Err(format!("{} has no wght axis for weight {weight}", source.label));
            }
        }
        let font = &source.font;
        let results: Vec<Result<RenderedGlyph, String>> =
            codes.par_iter().map(|&code| render_glyph(font, code, style, em, &gradient)).collect();
        for result in results {
            match result {
                Ok(glyph) => rendered.push(glyph),
                Err(error) => errors.push(format!("{}: {error}", source.label)),
            }
        }
    }
    if !errors.is_empty() {
        let shown: Vec<&str> = errors.iter().take(20).map(String::as_str).collect();
        return Err(format!("{} glyphs failed to render:\n{}", errors.len(), shown.join("\n")));
    }

    let (records, atlas_bytes) = place_glyphs(&base_font, &base_atlas, &rendered)?;
    let mut glyphs = base_font.glyphs.clone();
    glyphs.extend(records);
    glyphs.sort_by_key(|glyph| glyph.code);
    let font = NufFont { header: base_font.header, glyphs };
    let nuf_bytes = font.to_bytes()?;
    let check = NufFont::parse(&nuf_bytes)?;
    let atlas = FontAtlas::parse(&atlas_bytes)?;
    for glyph in &rendered {
        let record = check.glyph(glyph.code).ok_or_else(|| format!("U+{:04X} is missing after the rebuild", glyph.code))?;
        if u32::from(record.atlas_y) + u32::from(record.height) > atlas.height {
            return Err(format!("U+{:04X} lies outside the rebuilt atlas", glyph.code));
        }
    }
    fs::write(&members.glyphs, &nuf_bytes).map_err(|e| format!("Write {} failed: {e}", members.glyphs.display()))?;
    fs::write(&members.atlas, &atlas_bytes).map_err(|e| format!("Write {} failed: {e}", members.atlas.display()))?;

    Ok(FontExtensionResult {
        structure_json_path: structure_json_path.display().to_string(),
        original_glyphs: base_font.glyphs.len(),
        glyphs: check.glyphs.len(),
        added_by_source: sources
            .iter()
            .zip(&by_source)
            .map(|(source, codes)| SourceCount { font: source.label.clone(), glyphs: codes.len() })
            .collect(),
        original_atlas_height: base_atlas.height,
        atlas_height: atlas.height,
        gradient_first_row: gradient.first_row,
        gradient: gradient.values,
    })
}

/// Shelf-pack the new tiles below the atlas and build their glyph records.
fn place_glyphs(
    base_font: &NufFont,
    base_atlas: &FontAtlas,
    rendered: &[RenderedGlyph],
) -> Result<(Vec<NufGlyph>, Vec<u8>), String> {
    if rendered.is_empty() {
        return Ok((Vec::new(), base_atlas.to_bytes()));
    }
    let template = most_common_template(base_font)?;
    let width = base_atlas.width as usize;
    let mut order: Vec<&RenderedGlyph> = rendered.iter().collect();
    order.sort_by_key(|glyph| (std::cmp::Reverse(glyph.height), glyph.code));
    let mut positions: HashMap<u16, (usize, usize)> = HashMap::new();
    let (mut x, mut y, mut shelf) = (0usize, 0usize, 0usize);
    for glyph in &order {
        let (w, h) = (glyph.width as usize, glyph.height as usize);
        if x + w > width {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        positions.insert(glyph.code, (x, y));
        x += w;
        shelf = shelf.max(h);
    }
    let rows = (y + shelf).div_ceil(4) * 4;
    let mut region = vec![0u8; width * rows * 4];
    let mut records = Vec::with_capacity(rendered.len());
    for glyph in rendered {
        let (gx, gy) = positions[&glyph.code];
        let w = glyph.width as usize;
        for row in 0..glyph.height as usize {
            let dst = ((gy + row) * width + gx) * 4;
            region[dst..dst + w * 4].copy_from_slice(&glyph.rgba[row * w * 4..(row + 1) * w * 4]);
        }
        let atlas_y = base_atlas.height as usize + gy;
        records.push(NufGlyph {
            code: glyph.code,
            page: template.page,
            atlas_x: gx as u16,
            atlas_y: u16::try_from(atlas_y).map_err(|_| format!("Atlas row {atlas_y} does not fit 16 bits"))?,
            bearing_x: fixed_26_6(glyph.left as f32)?,
            bearing_y: fixed_26_6(-glyph.top as f32)?,
            advance: fixed_26_6(glyph.advance)?,
            pad_0e: template.pad_0e,
            unk_10: template.unk_10,
            unk_12: template.unk_12,
            width: glyph.width,
            height: glyph.height,
            tail: template.tail,
        });
    }
    Ok((records, base_atlas.append_rows(&region, rows as u32)?))
}

fn fixed_26_6(texels: f32) -> Result<i16, String> {
    let value = (texels * 64.0).round();
    if value < f32::from(i16::MIN) || value > f32::from(i16::MAX) {
        return Err(format!("{texels} texels does not fit a 26.6 i16"));
    }
    Ok(value as i16)
}

/// The record fields the engine does not read, as most glyphs of the pack have them.
fn most_common_template(font: &NufFont) -> Result<NufGlyph, String> {
    let mut counts: HashMap<(u32, [u8; 2], i16, i16, [u8; 6]), usize> = HashMap::new();
    for g in &font.glyphs {
        *counts.entry((g.page, g.pad_0e, g.unk_10, g.unk_12, g.tail)).or_default() += 1;
    }
    let ((page, pad_0e, unk_10, unk_12, tail), _) =
        counts.into_iter().max_by_key(|(_, count)| *count).ok_or("Font pack has no glyphs")?;
    Ok(NufGlyph {
        code: 0,
        page,
        atlas_x: 0,
        atlas_y: 0,
        bearing_x: 0,
        bearing_y: 0,
        advance: 0,
        pad_0e,
        unk_10,
        unk_12,
        width: 0,
        height: 0,
        tail,
    })
}

/// Fill grey per baseline row, from the interior texels of the pack's ideographs.
/// A texel is interior when it and both vertical neighbours are at least half
/// filled, which leaves out the anti-aliased top and bottom edges of strokes.
fn measure_fill_gradient(font: &NufFont, atlas: &FontAtlas) -> Result<FillGradient, String> {
    const SOLID: u8 = 128;
    let rgba = atlas.decode_rgba()?;
    let width = atlas.width as usize;
    let fill = |x: usize, y: usize| rgba[(y * width + x) * 4];
    let ideographs: Vec<&NufGlyph> = font.glyphs.iter().filter(|g| (0x4E00..=0x9FFF).contains(&g.code)).collect();
    if ideographs.is_empty() {
        return Err("Font pack has no CJK ideographs to measure its fill from".to_string());
    }
    let mut rows: BTreeMap<i32, Vec<u8>> = BTreeMap::new();
    for glyph in &ideographs {
        let (x0, y0) = (glyph.atlas_x as usize, glyph.atlas_y as usize);
        let top = -((f32::from(glyph.bearing_y) / 64.0).round() as i32);
        for row in 1..(glyph.height as usize).saturating_sub(1) {
            let y = y0 + row;
            let interior = (x0..x0 + glyph.width as usize)
                .filter(|&x| fill(x, y - 1) >= SOLID && fill(x, y) >= SOLID && fill(x, y + 1) >= SOLID)
                .map(|x| fill(x, y))
                .max();
            if let Some(value) = interior {
                rows.entry(top + row as i32).or_default().push(value);
            }
        }
    }
    let threshold = ideographs.len() / 10;
    let kept: Vec<(i32, u8)> = rows
        .into_iter()
        .filter(|(_, values)| values.len() >= threshold)
        .map(|(row, mut values)| {
            values.sort_unstable();
            (row, values[values.len() / 2])
        })
        .collect();
    let (first_row, last_row) = match (kept.first(), kept.last()) {
        (Some(first), Some(last)) => (first.0, last.0),
        _ => return Err("No ideograph rows to measure the fill gradient from".to_string()),
    };
    if kept.len() as i32 != last_row - first_row + 1 {
        return Err(format!("Fill gradient rows {first_row}..{last_row} have gaps"));
    }
    Ok(FillGradient { first_row, values: kept.into_iter().map(|(_, value)| value).collect() })
}
