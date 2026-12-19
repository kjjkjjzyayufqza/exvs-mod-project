//! Named source tree <-> numbered pack (folder layout, `_structure.json`, `.fhm2d`).

use super::model::*;
use super::validate::{check_story_audio, validate_pack, Problem};
use super::{member_id, pack_id, EffectFile, StoryPack};
use crate::format::effect_binary::{parse_efxbn_bytes, EXTRA_FLAG_FULL_BRIGHTNESS};
use crate::format::fhm2d::extract_fhm2d_to_memory_impl;
use crate::format::fhm2d::SubFileStructureEntry;
use crate::format::fhm2d_pack::repack_fhm2d_from_structure;
use crate::format::pilot_voice_bank::read_native_audio_tracks;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const HEADER_FILE: &str = "story.json";

/// One member of the numbered pack.
struct PlannedMember {
    index: u32,
    kind: MemberKind,
    key: String,
    id: u32,
    path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackReport {
    pub pack_key: String,
    pub pack_id: String,
    pub members: usize,
    pub chapters: usize,
    pub voice_lines: usize,
    pub folder: String,
    pub structure: String,
    pub fhm2d: String,
    pub fhm2d_size: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnpackReport {
    pub pack_key: String,
    pub pack_id: String,
    pub members: usize,
    pub source: String,
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_json(&path.display().to_string(), &text)
}

fn to_json_text<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|text| text + "\n")
        .map_err(|e| e.to_string())
}

/// One JSON member file of a source tree: its path relative to the tree (`story.json` or `<folder>/<key>.json`,
/// forward slashes) and its text. The editor validates unsaved buffers in this shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceText {
    pub path: String,
    pub text: String,
}

fn parse_json<T: DeserializeOwned>(label: &str, text: &str) -> Result<T, String> {
    if text.starts_with('\u{feff}') {
        return Err(format!("{label}: remove the UTF-8 BOM"));
    }
    serde_json::from_str(text).map_err(|e| format!("{label}: {e}"))
}

/// The JSON members of one kind among `files` (`<folder>/<key>.json`); the file name must be the member key.
fn parse_members<T: DeserializeOwned>(
    root: &Path,
    files: &[SourceText],
    kind: MemberKind,
    key_of: impl Fn(&T) -> &str,
) -> Result<Vec<T>, String> {
    let prefix = format!("{}/", kind.source_dir());
    let mut members = Vec::new();
    for file in files.iter().filter(|file| file.path.starts_with(&prefix)) {
        let label = root.join(&file.path).display().to_string();
        let member: T = parse_json(&label, &file.text)?;
        let stem = file.path[prefix.len()..].strip_suffix(".json").unwrap_or_default();
        if stem != key_of(&member) {
            return Err(format!("{label}: the file name must be the member key {:?}", key_of(&member)));
        }
        members.push(member);
    }
    Ok(members)
}

/// The JSON member files of a source tree on disk, in path order; any entry outside the tree's layout is an error.
pub fn read_source_texts(root: &Path) -> Result<Vec<SourceText>, String> {
    let allowed: BTreeSet<&str> = MemberKind::CONTENT
        .iter()
        .map(|kind| kind.source_dir())
        .chain([HEADER_FILE])
        .collect();
    for entry in fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let name = name.to_string_lossy();
        if !allowed.contains(name.as_ref()) {
            return Err(format!("{}: unexpected entry {name:?} in the source tree", root.display()));
        }
    }
    let header = root.join(HEADER_FILE);
    let mut files = vec![SourceText {
        path: HEADER_FILE.to_string(),
        text: fs::read_to_string(&header).map_err(|e| format!("{}: {e}", header.display()))?,
    }];
    for kind in MemberKind::CONTENT.into_iter().filter(|kind| *kind != MemberKind::Effect) {
        let dir = root.join(kind.source_dir());
        if !dir.exists() {
            continue;
        }
        let mut paths: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("json") {
                return Err(format!("{}: only .json member files belong here", path.display()));
            }
            paths.push(path);
        }
        paths.sort();
        for path in paths {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            files.push(SourceText {
                path: format!("{}/{name}", kind.source_dir()),
                text: fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            });
        }
    }
    Ok(files)
}

/// Parses a source tree from its JSON member texts (the files on disk, or the editor's unsaved buffers); the effects
/// are read from `root`. A text whose path is not a member file of the tree is an error.
pub fn read_source_from(root: &Path, files: &[SourceText]) -> Result<StoryPack, String> {
    let json_dirs: Vec<String> = MemberKind::CONTENT
        .into_iter()
        .filter(|kind| *kind != MemberKind::Effect)
        .map(|kind| format!("{}/", kind.source_dir()))
        .collect();
    for file in files {
        let member = file.path.ends_with(".json")
            && json_dirs.iter().any(|dir| file.path.starts_with(dir.as_str()) && !file.path[dir.len()..].contains('/'));
        if file.path != HEADER_FILE && !member {
            return Err(format!("{}: not a member file of the source tree", root.join(&file.path).display()));
        }
    }
    let header = files
        .iter()
        .find(|file| file.path == HEADER_FILE)
        .ok_or_else(|| format!("{}: {HEADER_FILE} is missing", root.display()))?;
    let mut pack = StoryPack {
        header: parse_json(&root.join(HEADER_FILE).display().to_string(), &header.text)?,
        series: parse_members(root, files, MemberKind::Series, |m: &Series| &m.key)?,
        stories: parse_members(root, files, MemberKind::Story, |m: &Story| &m.key)?,
        chapters: parse_members(root, files, MemberKind::Chapter, |m: &Chapter| &m.key)?,
        texts: parse_members(root, files, MemberKind::Text, |m: &TextTable| &m.key)?,
        voices: parse_members(root, files, MemberKind::Voice, |m: &VoiceBank| &m.key)?,
        effects: read_effects(root)?,
        media: parse_members(root, files, MemberKind::Media, |m: &MediaBank| &m.key)?,
    };
    sort_members(&mut pack);
    Ok(pack)
}

const EFFECT_EXTENSION: &str = "efxbn";
/// The effect folder's own description (written by the effect authoring work), checked against the files.
const EFFECTS_INDEX: &str = "effects.json";
const EFFECTS_INDEX_FORMAT: &str = "exvs2.story-effects/1";
/// The director's re-emission contract for persistent markers (game-design.md section 3.2).
const PERSISTENT_LIFE_FRAMES: u64 = 48;

/// Reads `effects/<stem>.efxbn` (and checks `effects/effects.json` when it is there).
fn read_effects(root: &Path) -> Result<Vec<EffectFile>, String> {
    let dir = root.join(MemberKind::Effect.source_dir());
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut effects = Vec::new();
    let mut index: Option<serde_json::Value> = None;
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if name == EFFECTS_INDEX {
            index = Some(read_json(&path)?);
            continue;
        }
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some(EFFECT_EXTENSION) {
            return Err(format!("{}: only .efxbn files and {EFFECTS_INDEX} belong here", path.display()));
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        check_effect_draw_scheme(&path, &bytes)?;
        effects.push(EffectFile { stem, bytes });
    }
    effects.sort_by(|a, b| a.stem.cmp(&b.stem));
    if let Some(index) = index {
        check_effects_index(&dir.join(EFFECTS_INDEX), &index, &effects)?;
    }
    Ok(effects)
}

/// A story effect stays on the native draw scheme (`EXTRA_FLAG_FULL_BRIGHTNESS` blacks out the battle).
fn check_effect_draw_scheme(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let at = path.display().to_string();
    let summary = parse_efxbn_bytes(bytes, &at)?;
    match summary.effects.iter().find(|block| block.extra_flags & EXTRA_FLAG_FULL_BRIGHTNESS != 0) {
        Some(block) => Err(format!(
            "{at}: block {} sets extraFlags 0x2000 (full brightness): no shipped OB effect uses it and it \
             blacks out the battle in game",
            block.index
        )),
        None => Ok(()),
    }
}

/// `effects.json` must describe exactly the EFXBN files, with their effect ids and the marker contract.
fn check_effects_index(path: &Path, index: &serde_json::Value, effects: &[EffectFile]) -> Result<(), String> {
    let at = path.display();
    if index.get("format").and_then(|v| v.as_str()) != Some(EFFECTS_INDEX_FORMAT) {
        return Err(format!("{at}: format must be {EFFECTS_INDEX_FORMAT:?}"));
    }
    let entries = index
        .get("effects")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("{at}: effects must be a list"))?;
    let mut described = BTreeSet::new();
    for entry in entries {
        let stem = entry.get("stem").and_then(|v| v.as_str()).ok_or_else(|| format!("{at}: an entry has no stem"))?;
        if !described.insert(stem.to_string()) {
            return Err(format!("{at}: {stem} is described twice"));
        }
        let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or_default();
        let expected = format!("0x{:08X}", effect_id(stem));
        if id != expected {
            return Err(format!("{at}: {stem} has id {id:?}, its effect id is {expected}"));
        }
        let life = entry.get("lifeFrames").and_then(|v| v.as_u64());
        match entry.get("kind").and_then(|v| v.as_str()) {
            Some("persistent") if life != Some(PERSISTENT_LIFE_FRAMES) => {
                return Err(format!("{at}: persistent {stem} must live {PERSISTENT_LIFE_FRAMES} frames"))
            }
            Some("persistent") | Some("oneShot") if life.is_some_and(|life| life > 0) => {}
            _ => return Err(format!("{at}: {stem} needs kind persistent / oneShot and lifeFrames above 0")),
        }
    }
    let files: BTreeSet<String> = effects.iter().map(|e| e.stem.clone()).collect();
    if files != described {
        return Err(format!("{at}: describes {described:?}, the folder holds {files:?}"));
    }
    Ok(())
}

/// Parses a named source tree (no validation).
pub fn read_source(root: &Path) -> Result<StoryPack, String> {
    read_source_from(root, &read_source_texts(root)?)
}

fn sort_members(pack: &mut StoryPack) {
    pack.series.sort_by(|a, b| a.key.cmp(&b.key));
    pack.stories.sort_by(|a, b| a.key.cmp(&b.key));
    pack.chapters.sort_by(|a, b| a.key.cmp(&b.key));
    pack.texts.sort_by(|a, b| a.key.cmp(&b.key));
    pack.voices.sort_by(|a, b| a.key.cmp(&b.key));
    pack.effects.sort_by(|a, b| a.stem.cmp(&b.stem));
    pack.media.sort_by(|a, b| a.key.cmp(&b.key));
}

/// The member file extension: EFXBN members keep theirs, JSON members are `.bin`.
fn member_extension(kind: MemberKind) -> &'static str {
    match kind {
        MemberKind::Effect => EFFECT_EXTENSION,
        _ => "bin",
    }
}

/// Flat order: manifest, then folder 1..7, keys sorted inside each folder.
fn plan_members(pack: &StoryPack) -> Vec<PlannedMember> {
    let mut members = Vec::new();
    let kinds = [MemberKind::Manifest]
        .into_iter()
        .chain(MemberKind::CONTENT)
        .filter(|kind| !pack.keys(*kind).is_empty());
    for kind in kinds {
        for key in pack.keys(kind) {
            let index = members.len() as u32;
            members.push(PlannedMember {
                index,
                kind,
                id: member_id(kind, &key),
                path: format!("{}/{index}.{}", kind.folder(), member_extension(kind)),
                key,
            });
        }
    }
    members
}

fn plan_problems(pack: &StoryPack, plan: &[PlannedMember]) -> Vec<Problem> {
    let paths: HashMap<(MemberKind, String), String> = plan
        .iter()
        .map(|m| ((m.kind, m.key.clone()), m.path.clone()))
        .collect();
    validate_pack(pack, &paths).into_list()
}

fn validate_with_plan(pack: &StoryPack, plan: &[PlannedMember]) -> Result<(), String> {
    let paths: HashMap<(MemberKind, String), String> = plan
        .iter()
        .map(|m| ((m.kind, m.key.clone()), m.path.clone()))
        .collect();
    validate_pack(pack, &paths).into_result()
}

/// Validates a source tree given as member texts (the effects are read from `root`) and lists every problem; an
/// empty list is a valid tree. A text that does not parse, or a pack key without a pack id, is a problem too.
pub fn validate_texts(root: &Path, files: &[SourceText]) -> Vec<Problem> {
    let pack = match read_source_from(root, files) {
        Ok(pack) => pack,
        Err(message) => return vec![Problem { at: String::new(), message }],
    };
    let mut problems = plan_problems(&pack, &plan_members(&pack));
    if let Err(message) = pack_id(&pack.header.key) {
        problems.push(Problem { at: "story.json".to_string(), message });
    }
    problems
}

/// Validates a source tree; with `audio`, also checks the voice lines against the `.nus3audio` tracks.
pub fn validate_source(root: &Path, audio: Option<&Path>) -> Result<StoryPack, String> {
    let pack = read_source(root)?;
    validate_with_plan(&pack, &plan_members(&pack))?;
    pack_id(&pack.header.key)?;
    if let Some(audio) = audio {
        let voice = pack
            .voices
            .first()
            .ok_or("--audio given but the pack has no voice member")?;
        let bytes = fs::read(audio).map_err(|e| format!("{}: {e}", audio.display()))?;
        let names: Vec<String> = read_native_audio_tracks(&bytes)?
            .iter()
            .map(|track| track.name.to_string())
            .collect();
        check_story_audio(voice, &names)?;
    }
    Ok(pack)
}

/// Member bytes: the JSON text with its id and path filled in, or the EFXBN file as it is.
fn member_bytes(pack: &StoryPack, member: &PlannedMember, plan: &[PlannedMember]) -> Result<Vec<u8>, String> {
    if member.kind == MemberKind::Effect {
        return pack
            .effects
            .iter()
            .find(|effect| effect.stem == member.key)
            .map(|effect| effect.bytes.clone())
            .ok_or_else(|| format!("internal: effect {} not found", member.key));
    }
    member_text(pack, member, plan).map(String::into_bytes)
}

/// Member JSON text with its id and path filled in.
fn member_text(pack: &StoryPack, member: &PlannedMember, plan: &[PlannedMember]) -> Result<String, String> {
    let id = Some(member.id);
    let path = Some(member.path.clone());
    let find = |kind: MemberKind| pack.keys(kind).iter().position(|k| *k == member.key);
    let missing = || format!("internal: member {} {} not found", member.kind.name(), member.key);
    match member.kind {
        MemberKind::Manifest => to_json_text(&Manifest {
            format: FORMAT.to_string(),
            kind: MemberKind::Manifest,
            key: pack.header.key.clone(),
            id: member.id,
            path: member.path.clone(),
            pack_id: HexU32(pack_id(&pack.header.key)?),
            languages: pack.header.languages.clone(),
            members: plan
                .iter()
                .map(|m| ManifestMember {
                    index: m.index,
                    path: m.path.clone(),
                    kind: m.kind,
                    key: m.key.clone(),
                    id: m.id,
                })
                .collect(),
        }),
        MemberKind::Series => {
            let source = &pack.series[find(MemberKind::Series).ok_or_else(missing)?];
            to_json_text(&Series { id, path, ..source.clone() })
        }
        MemberKind::Story => {
            let source = &pack.stories[find(MemberKind::Story).ok_or_else(missing)?];
            to_json_text(&Story { id, path, ..source.clone() })
        }
        MemberKind::Chapter => {
            let source = &pack.chapters[find(MemberKind::Chapter).ok_or_else(missing)?];
            to_json_text(&Chapter { id, path, ..source.clone() })
        }
        MemberKind::Text => {
            let source = &pack.texts[find(MemberKind::Text).ok_or_else(missing)?];
            to_json_text(&TextTable { id, path, ..source.clone() })
        }
        MemberKind::Voice => {
            let source = &pack.voices[find(MemberKind::Voice).ok_or_else(missing)?];
            to_json_text(&VoiceBank { id, path, ..source.clone() })
        }
        MemberKind::Media => {
            let source = &pack.media[find(MemberKind::Media).ok_or_else(missing)?];
            to_json_text(&MediaBank { id, path, ..source.clone() })
        }
        MemberKind::Effect => Err(format!("internal: effect {} is not a JSON member", member.key)),
    }
}

/// Rewrites the source tree's media member (`fhm2d_tool story media --write`).
pub(crate) fn write_media_bank(root: &Path, bank: &MediaBank) -> Result<(), String> {
    let path = root.join(MemberKind::Media.source_dir()).join(format!("{}.json", bank.key));
    write_file(&path, &format!("{}\n", to_json_text(bank)?))
}

fn item_entry(index: u32, id: u32) -> serde_json::Value {
    let bytes = id.to_le_bytes();
    json!({
        "type": "Item",
        "unk1": format!("{:02x}{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2], bytes[3]),
        "fileIndex": index,
        "unk2": "00000000",
        "unk2_1": 0,
        "unk3": 0,
        "unk4": 0,
        "originalFileIndex": index
    })
}

fn folder_entry(count: usize) -> serde_json::Value {
    json!({
        "type": "Folder",
        "unk1": "00000000",
        "folderCount": count,
        "unk2": "00000000",
        "unk2_1": 0,
        "unk3": 0,
        "unk4": 0,
        "unk5": 0,
        "unk6": 0
    })
}

/// The deepest folder nesting of a `SubFileStructure` list: the game's FHM2D loader
/// (`DplLoader_ThreadLoad` sub_14011E5F0) sizes its folder stack from the header's `UnkCount`,
/// which every shipped pack sets to this depth (a smaller value overruns the stack and the loader
/// thread crashes writing the first item of the deeper folder).
fn folder_depth(entries: &[serde_json::Value]) -> Result<u32, String> {
    let mut depth: u32 = 0;
    let mut deepest: u32 = 0;
    for entry in entries {
        match entry["type"].as_str() {
            Some("Folder") => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            Some("EndMark") => {
                let closes = entry["endMarkCount"]
                    .as_u64()
                    .ok_or("structure EndMark without endMarkCount")?;
                depth = u32::try_from(closes)
                    .ok()
                    .and_then(|closes| depth.checked_sub(closes))
                    .ok_or("structure EndMark closes more folders than are open")?;
            }
            Some("Item") => {}
            other => return Err(format!("structure entry of unknown type {other:?}")),
        }
    }
    if depth != 0 {
        return Err(format!("structure leaves {depth} folders open"));
    }
    Ok(deepest)
}

/// `_structure.json` for the project packer: top folder "0" with one folder per member kind.
fn structure_json(
    name: &str,
    hash_name: u32,
    plan: &[PlannedMember],
) -> Result<serde_json::Value, String> {
    let folders: Vec<u32> = plan
        .iter()
        .map(|m| m.kind.folder())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut entries = vec![folder_entry(folders.len())];
    for (position, folder) in folders.iter().enumerate() {
        let items: Vec<&PlannedMember> = plan.iter().filter(|m| m.kind.folder() == *folder).collect();
        entries.push(folder_entry(items.len()));
        entries.extend(items.iter().map(|m| item_entry(m.index, m.id)));
        let closes = if position + 1 == folders.len() { 2 } else { 1 };
        entries.push(json!({ "type": "EndMark", "endMarkCount": closes }));
    }
    let data: Vec<serde_json::Value> = plan
        .iter()
        .map(|m| {
            let extension = member_extension(m.kind);
            json!({
                "index": m.index,
                "fileType": format!(".{extension}"),
                "fileIndex": m.index,
                "fileUrl": format!(".\\{name}\\0\\{}\\{}.{extension}", m.kind.folder(), m.index)
            })
        })
        .collect();
    let depth = folder_depth(&entries)?;
    Ok(json!({
        "Name": name,
        "HashName": format!("0x{hash_name:08X}"),
        "Magic": 0,
        "Fhm2dTotalCount": plan.len(),
        "UnkCount": depth,
        "SubFileData": data,
        "SubFileStructure": entries
    }))
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    write_bytes(path, text.as_bytes())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Validates `source`, writes `<output>/<pack key>/` (folder layout), `<pack key>_structure.json`
/// and `0x<pack id>.fhm2d`. With `replace`, an earlier build of the same pack in `output` is removed first.
pub fn pack_source(
    source: &Path,
    output: &Path,
    audio: Option<&Path>,
    replace: bool,
) -> Result<PackReport, String> {
    let pack = validate_source(source, audio)?;
    let plan = plan_members(&pack);
    let key = pack.header.key.clone();
    let id = pack_id(&key)?;
    let folder = output.join(&key);
    let structure = output.join(format!("{key}_structure.json"));
    let fhm2d = output.join(format!("0x{id:08X}.fhm2d"));
    for existing in [&folder, &structure, &fhm2d] {
        if existing.exists() && !replace {
            return Err(format!("{} exists; pass --replace to rebuild it", existing.display()));
        }
    }
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    for member in &plan {
        let path = folder
            .join("0")
            .join(member.kind.folder().to_string())
            .join(format!("{}.{}", member.index, member_extension(member.kind)));
        write_bytes(&path, &member_bytes(&pack, member, &plan)?)?;
    }
    write_file(&structure, &to_json_text(&structure_json(&key, id, &plan)?)?)?;
    let structure_text = structure.to_str().ok_or("output path is not UTF-8")?;
    let fhm2d_text = fhm2d.to_str().ok_or("output path is not UTF-8")?;
    let result = repack_fhm2d_from_structure(structure_text, fhm2d_text, true, None)?;
    // Read the packed file back: every member must come out byte for byte, under its item id.
    let unpacked = read_packed(&fs::read(&result.output_path).map_err(|e| e.to_string())?, &key)?;
    if unpacked.len() != plan.len() {
        return Err(format!("read-back: {} members, expected {}", unpacked.len(), plan.len()));
    }
    for (member, packed) in plan.iter().zip(&unpacked) {
        if packed.bytes != member_bytes(&pack, member, &plan)? {
            return Err(format!("read-back: member {} differs after packing", member.path));
        }
        if packed.item_id != member.id {
            return Err(format!("read-back: member {} has item id {}, expected {}", member.path, packed.item_id, member.id));
        }
    }
    Ok(PackReport {
        pack_key: key,
        pack_id: format!("0x{id:08X}"),
        members: plan.len(),
        chapters: pack.chapters.len(),
        voice_lines: pack.voices.iter().map(|v| v.lines.len()).sum(),
        folder: folder.display().to_string(),
        structure: structure.display().to_string(),
        fhm2d: result.output_path,
        fhm2d_size: result.output_size,
    })
}

/// One member of a packed file: its bytes and its FHM2D item id.
struct PackedMember {
    bytes: Vec<u8>,
    item_id: u32,
}

/// Member bytes and item ids in flat order.
fn read_packed(bytes: &[u8], name: &str) -> Result<Vec<PackedMember>, String> {
    let extraction = extract_fhm2d_to_memory_impl(bytes, name, None)?;
    let mut item_ids: HashMap<i32, u32> = HashMap::new();
    for entry in &extraction.sub_file_structure {
        if let SubFileStructureEntry::Item { unk1, file_index, .. } = entry {
            let raw = u32::from_str_radix(unk1, 16).map_err(|e| format!("item id {unk1:?}: {e}"))?;
            item_ids.insert(*file_index, raw.swap_bytes());
        }
    }
    let mut members = Vec::with_capacity(extraction.files.len());
    for (position, file) in extraction.files.iter().enumerate() {
        if file.file_index != position as i32 {
            return Err(format!("member {position}: file index {} out of order", file.file_index));
        }
        let item_id = *item_ids
            .get(&file.file_index)
            .ok_or_else(|| format!("member {position}: no FHM2D item lists it"))?;
        members.push(PackedMember { bytes: file.data.clone(), item_id });
    }
    Ok(members)
}

/// A JSON member's envelope id must be its item id.
fn check_envelope_id(member: &PackedMember, path: &str) -> Result<(), String> {
    let envelope: serde_json::Value =
        serde_json::from_slice(&member.bytes).map_err(|e| format!("member {path} is not JSON: {e}"))?;
    let id = envelope
        .get("id")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| format!("member {path} has no id"))?;
    if id != u64::from(member.item_id) {
        return Err(format!("member {path}: FHM2D item id {} differs from the member id {id}", member.item_id));
    }
    Ok(())
}

fn parse_member<T: DeserializeOwned>(bytes: &[u8], path: &str) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("member {path}: {e}"))
}

/// Restores the named source tree from a packed `.fhm2d`, after the same checks as `pack`.
pub fn unpack_pack(fhm2d: &Path, output: &Path) -> Result<UnpackReport, String> {
    if output.exists()
        && fs::read_dir(output)
            .map_err(|e| format!("{}: {e}", output.display()))?
            .next()
            .is_some()
    {
        return Err(format!("{} is not empty", output.display()));
    }
    let bytes = fs::read(fhm2d).map_err(|e| format!("{}: {e}", fhm2d.display()))?;
    let name = fhm2d.file_stem().and_then(|s| s.to_str()).unwrap_or("story_pack");
    let members = read_packed(&bytes, name)?;
    let first = members.first().ok_or("the pack has no members")?;
    check_envelope_id(first, "0/0.bin")?;
    let manifest: Manifest = parse_member(&first.bytes, "0/0.bin")?;
    if manifest.format != FORMAT || manifest.kind != MemberKind::Manifest {
        return Err("member 0 is not a story manifest".to_string());
    }
    if manifest.members.len() != members.len() {
        return Err(format!(
            "the manifest lists {} members, the pack holds {}",
            manifest.members.len(),
            members.len()
        ));
    }
    let mut pack = StoryPack {
        header: PackHeader {
            format: FORMAT.to_string(),
            kind: "pack".to_string(),
            key: manifest.key.clone(),
            languages: manifest.languages.clone(),
        },
        series: Vec::new(),
        stories: Vec::new(),
        chapters: Vec::new(),
        texts: Vec::new(),
        voices: Vec::new(),
        effects: Vec::new(),
        media: Vec::new(),
    };
    for (entry, member) in manifest.members.iter().zip(&members).skip(1) {
        if entry.kind == MemberKind::Effect {
            if member.item_id != effect_id(&entry.key) {
                return Err(format!("member {}: item id is not the effect id of {}", entry.path, entry.key));
            }
            pack.effects.push(EffectFile { stem: entry.key.clone(), bytes: member.bytes.clone() });
            continue;
        }
        check_envelope_id(member, &entry.path)?;
        let bytes = &member.bytes;
        let envelope: serde_json::Value = parse_member(bytes, &entry.path)?;
        if envelope.get("path").and_then(|v| v.as_str()) != Some(entry.path.as_str())
            || envelope.get("key").and_then(|v| v.as_str()) != Some(entry.key.as_str())
        {
            return Err(format!("member {}: envelope disagrees with the manifest", entry.path));
        }
        match entry.kind {
            MemberKind::Manifest => return Err(format!("member {}: a second manifest", entry.path)),
            MemberKind::Series => pack.series.push(parse_member(bytes, &entry.path)?),
            MemberKind::Story => pack.stories.push(parse_member(bytes, &entry.path)?),
            MemberKind::Chapter => pack.chapters.push(parse_member(bytes, &entry.path)?),
            MemberKind::Text => pack.texts.push(parse_member(bytes, &entry.path)?),
            MemberKind::Voice => pack.voices.push(parse_member(bytes, &entry.path)?),
            MemberKind::Media => pack.media.push(parse_member(bytes, &entry.path)?),
            MemberKind::Effect => return Err(format!("member {}: internal: effect member read as JSON", entry.path)),
        }
    }
    sort_members(&mut pack);
    let plan = plan_members(&pack);
    validate_with_plan(&pack, &plan)?;
    if manifest.pack_id.0 != pack_id(&manifest.key)? {
        return Err(format!("manifest packId {:?} is not the pack key's id", manifest.pack_id));
    }
    for (entry, planned) in manifest.members.iter().zip(&plan) {
        if entry.path != planned.path || entry.id != planned.id || entry.kind != planned.kind {
            return Err(format!("member {}: manifest order differs from the pack plan", entry.path));
        }
    }
    write_file(
        &output.join(HEADER_FILE),
        &to_json_text(&pack.header)?,
    )?;
    let write_kind = |kind: MemberKind, key: &str, text: String| {
        write_file(&output.join(kind.source_dir()).join(format!("{key}.json")), &text)
    };
    for member in &pack.series {
        write_kind(MemberKind::Series, &member.key, to_json_text(member)?)?;
    }
    for member in &pack.stories {
        write_kind(MemberKind::Story, &member.key, to_json_text(member)?)?;
    }
    for member in &pack.chapters {
        write_kind(MemberKind::Chapter, &member.key, to_json_text(member)?)?;
    }
    for member in &pack.texts {
        write_kind(MemberKind::Text, &member.key, to_json_text(member)?)?;
    }
    for member in &pack.voices {
        write_kind(MemberKind::Voice, &member.key, to_json_text(member)?)?;
    }
    for member in &pack.media {
        write_kind(MemberKind::Media, &member.key, to_json_text(member)?)?;
    }
    for effect in &pack.effects {
        write_bytes(
            &output
                .join(MemberKind::Effect.source_dir())
                .join(format!("{}.{EFFECT_EXTENSION}", effect.stem)),
            &effect.bytes,
        )?;
    }
    Ok(UnpackReport {
        pack_key: manifest.key,
        pack_id: format!("0x{:08X}", manifest.pack_id.0),
        members: members.len(),
        source: output.display().to_string(),
    })
}
