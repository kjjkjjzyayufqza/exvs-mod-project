//
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
//   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Coding agents: read the Agent contract at the top of AGENTS.md before editing.
//

//! Package labels for the three character-id archives.
//!
//! The spelled form is `gvs_chara`, `gvs_effect`, and `gvs_sound`, optionally
//! followed by the archive hash (`gvs_chara_7C45E54C` or `gvs_chara7C45E54C`).
//! `gvs_chate` is a misspelling of `gvs_chara` and is recognized only so it
//! can be rewritten.

use std::path::Path;

use exvs_ps4_common::names::{hash_name, NameBook};
use exvs_ps4_common::packages::{suggest_name, NameSuggestion};

use crate::names;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GvsArchiveRole {
    Chara,
    Effect,
    Sound,
}

impl GvsArchiveRole {
    pub fn route(self) -> &'static str {
        match self {
            Self::Chara => "002chara",
            Self::Effect => "006effect",
            Self::Sound => "090sound",
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::Chara => "gvs_chara",
            Self::Effect => "gvs_effect",
            Self::Sound => "gvs_sound",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GvsArchiveLabel {
    pub role: GvsArchiveRole,
    pub hash: Option<u32>,
}

impl GvsArchiveLabel {
    /// Corrected label. A `gvs_chate` input is returned as `gvs_chara`.
    pub fn canonical(&self) -> String {
        match self.hash {
            Some(hash) => format!("{}_{}", self.role.token(), hash_name(hash)),
            None => self.role.token().to_string(),
        }
    }
}

/// Rewrite the `gvs_chate` misspelling to `gvs_chara`. Other text is unchanged.
pub fn correct_gvs_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    match lower.find("gvs_chate") {
        Some(at) => {
            let mut out = String::with_capacity(name.len());
            out.push_str(&name[..at]);
            out.push_str("gvs_chara");
            out.push_str(&name[at + "gvs_chate".len()..]);
            out
        }
        None => name.to_string(),
    }
}

fn stem_of(text: &str) -> String {
    let file = text.rsplit(['/', '\\']).next().unwrap_or(text).trim();
    let stem = file.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(file);
    correct_gvs_name(stem).to_ascii_lowercase()
}

fn role_of(token: &str) -> Option<GvsArchiveRole> {
    match token {
        "gvs_chara" | "gvs_character" | "chara" | "character" | "002chara" => Some(GvsArchiveRole::Chara),
        "gvs_effect" | "effect" | "006effect" => Some(GvsArchiveRole::Effect),
        "gvs_sound" | "sound" | "090sound" => Some(GvsArchiveRole::Sound),
        _ => None,
    }
}

fn hash_suffix(rest: &str) -> Option<u32> {
    let digits = rest.strip_prefix('_').unwrap_or(rest);
    if digits.len() == 8 && digits.chars().all(|ch| ch.is_ascii_hexdigit()) && (rest.len() == 8 || rest.starts_with('_')) {
        return u32::from_str_radix(digits, 16).ok();
    }
    None
}

fn split_hash(token: &str) -> (&str, Option<u32>) {
    const PREFIXES: &[&str] = &[
        "gvs_character",
        "gvs_chara",
        "gvs_effect",
        "gvs_sound",
        "002chara",
        "006effect",
        "090sound",
        "character",
        "chara",
        "effect",
        "sound",
    ];
    for prefix in PREFIXES {
        if token == *prefix {
            return (prefix, None);
        }
        if let Some(rest) = token.strip_prefix(prefix) {
            if let Some(hash) = hash_suffix(rest) {
                return (prefix, Some(hash));
            }
        }
    }
    (token, None)
}

/// Read a character-id archive label. `None` when `text` is not one of the three.
pub fn parse_gvs_archive_label(text: &str) -> Option<GvsArchiveLabel> {
    let stem = stem_of(text);
    let (token, hash) = split_hash(&stem);
    let role = role_of(token)?;
    Some(GvsArchiveLabel { role, hash })
}

/// Folder suggestion for one archive. Misspelled `gvs_chate` labels resolve as `gvs_chara`.
pub fn suggest_gvs_name(book: &NameBook, source: &Path) -> NameSuggestion {
    let stem = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(label) = parse_gvs_archive_label(&stem) else {
        return suggest_name(book, source);
    };
    if let Some(hash) = label.hash {
        if let Some(found) = book.get(hash) {
            return NameSuggestion {
                hash: Some(found.hash_name()),
                stem,
                route: found.route.clone(),
                name: found.name.clone(),
                relative_dir: found.relative_dir(),
                title: found.title.clone(),
                known: true,
            };
        }
        let hash_text = hash_name(hash);
        return NameSuggestion {
            hash: Some(hash_text.clone()),
            stem,
            route: label.role.route().to_string(),
            name: hash_text.clone(),
            relative_dir: format!("{}/{hash_text}", label.role.route()),
            title: None,
            known: false,
        };
    }
    NameSuggestion {
        hash: None,
        stem,
        route: label.role.route().to_string(),
        name: label.role.token().to_string(),
        relative_dir: format!("{}/{}", label.role.route(), label.role.token()),
        title: None,
        known: false,
    }
}

/// Suggest a package folder using the GVS name table.
pub fn suggest_from_source(source: &Path) -> NameSuggestion {
    suggest_gvs_name(names::book(), source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chate_is_recognized_as_chara_and_does_not_survive() {
        let label = parse_gvs_archive_label("gvs_chate7C45E54C.bin").unwrap();
        assert_eq!(label.role, GvsArchiveRole::Chara);
        assert_eq!(label.hash, Some(0x7C45_E54C));
        assert_eq!(label.canonical(), "gvs_chara_7C45E54C");
        assert!(!label.canonical().contains("chate"));
        assert_eq!(correct_gvs_name("GVS_CHATE_idle"), "gvs_chara_idle");
    }

    #[test]
    fn known_chara_hash_uses_the_name_table() {
        let suggestion = suggest_from_source(Path::new("gvs_chate_7C45E54C.bin"));
        assert_eq!(suggestion.relative_dir, "002chara/001gundam_001gundam_001");
        assert!(suggestion.known);
        assert!(!suggestion.relative_dir.contains("chate"));
        assert!(!suggestion.name.contains("chate"));
    }

    #[test]
    fn effect_and_sound_labels_keep_their_routes() {
        let effect = parse_gvs_archive_label("gvs_effect871E708B").unwrap();
        assert_eq!(effect.role, GvsArchiveRole::Effect);
        assert_eq!(effect.hash, Some(0x871E_708B));
        let sound = parse_gvs_archive_label("gvs_sound_BC0158D5.bin").unwrap();
        assert_eq!(sound.role, GvsArchiveRole::Sound);
        assert_eq!(sound.canonical(), "gvs_sound_BC0158D5");
    }
}
