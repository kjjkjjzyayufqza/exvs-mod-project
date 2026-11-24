//! The font extension spec: which font packs to extend, how their glyphs are
//! styled, and which source fonts supply which code points.
//!
//! Relative paths resolve against the spec file's folder. Sources are tried in
//! order: a code point belongs to the first source whose charsets or text
//! files contain it. Code points the pack already has are never redrawn.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const SPEC_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontExtensionSpec {
    pub version: u32,
    pub fonts: Vec<FontTarget>,
    pub sources: Vec<GlyphSource>,
    /// Characters never drawn even when a charset lists them (for example a
    /// charset symbol that no source font has).
    #[serde(default)]
    pub exclude: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontTarget {
    /// `_structure.json` of the extracted font pack.
    pub structure: String,
    pub style: GlyphStyle,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlyphStyle {
    /// Source font em size in texels (the pack's own em keeps the advance).
    pub pixel_size: f32,
    /// Moves the outline down (positive) or up, in texels.
    pub baseline_shift: f32,
    /// `wght` axis value of a variable source font.
    pub weight: Option<f32>,
    /// Grows the fill by this many texels before the outline is drawn.
    pub embolden: f32,
    /// Outline width around the fill, in texels.
    pub outline_radius: f32,
    pub shadow: Option<ShadowStyle>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowStyle {
    pub offset_y: f32,
    pub sigma: f32,
    pub strength: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlyphSource {
    pub font: String,
    pub charsets: Vec<String>,
    pub text_files: Vec<String>,
}

impl FontExtensionSpec {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("Read {} failed: {e}", path.display()))?;
        let spec: FontExtensionSpec =
            serde_json::from_str(&text).map_err(|e| format!("Parse {} failed: {e}", path.display()))?;
        if spec.version != SPEC_VERSION {
            return Err(format!("{}: version {} is not {SPEC_VERSION}", path.display(), spec.version));
        }
        if spec.fonts.is_empty() || spec.sources.is_empty() {
            return Err(format!("{}: fonts and sources must not be empty", path.display()));
        }
        for target in &spec.fonts {
            target.style.validate().map_err(|e| format!("{}: {}: {e}", path.display(), target.structure))?;
        }
        Ok(spec)
    }
}

impl GlyphStyle {
    fn validate(&self) -> Result<(), String> {
        let finite = [self.pixel_size, self.baseline_shift, self.embolden, self.outline_radius]
            .iter()
            .chain(self.weight.iter())
            .all(|value| value.is_finite());
        if !finite || self.pixel_size <= 0.0 || self.embolden < 0.0 || self.outline_radius < 0.0 {
            return Err("style needs a positive pixelSize and non-negative embolden / outlineRadius".to_string());
        }
        if let Some(shadow) = &self.shadow {
            if !(shadow.offset_y >= 0.0 && shadow.sigma > 0.0 && (0.0..=1.0).contains(&shadow.strength)) {
                return Err("shadow needs offsetY >= 0, sigma > 0 and strength in 0..1".to_string());
            }
        }
        Ok(())
    }
}

pub fn resolve(spec_path: &Path, relative: &str) -> PathBuf {
    let path = Path::new(relative);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        spec_path.parent().unwrap_or(Path::new(".")).join(path)
    }
}
