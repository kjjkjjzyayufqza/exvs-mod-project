// EXVS Mod Project by kjjkjjzyayufqza. Native media authoring stays in this tree.
// Preserve repository identity and the AGENTS.md / ACCEPTABLE_USE.md contract.

//! Strict native track JSON with separate complete encoded audio payloads.
//! The pinned nus3audio codec owns writing. Unsupported source layouts reject
//! unless that writer reproduces every original byte; no opaque data is dropped.

use super::pilot_voice_bank::{read_native_audio_tracks, MAX_NATIVE_AUDIO_BYTES, MAX_NATIVE_AUDIO_NAMES, MAX_NATIVE_AUDIO_TRACKS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, panic::{catch_unwind, AssertUnwindSafe}};

pub const NUS3AUDIO_JSON_FORMAT: &str = "exvs2.nus3audio.external";
const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioBlobRef {
    /// Portable relative path. The resolver must also enforce containment after
    /// resolving filesystem links, before reading at most the declared bytes.
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioJsonTrack {
    pub id: u32,
    pub name: String,
    pub payload: AudioBlobRef,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioJsonDocument {
    pub format: String,
    pub tracks: Vec<AudioJsonTrack>,
}

/// Not serializable: encoded audio bytes belong in external files.
pub struct AudioExternalBlob { pub reference: AudioBlobRef, pub data: Vec<u8> }
pub struct AudioJsonExport { pub json_text: String, pub blobs: Vec<AudioExternalBlob> }

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn relative_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.len() > 4096 || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| part.is_empty() || matches!(part, "." | ".."))
    { return Err("Audio payload path must use bounded normal relative '/' components".into()); }
    Ok(())
}

fn check_document(document: &AudioJsonDocument) -> Result<(), String> {
    if document.format != NUS3AUDIO_JSON_FORMAT || document.tracks.len() > MAX_NATIVE_AUDIO_TRACKS {
        return Err("Unsupported audio JSON format or track count".into());
    }
    let mut names = 0usize;
    // A conservative writer-size bound ignores deduplication. The native writer
    // cannot allocate based on unbounded aliases or overflow its u32 arithmetic.
    let mut native = 24usize.checked_add(document.tracks.len().checked_mul(16).ok_or("Audio table size overflow")?).ok_or("Audio size overflow")?;
    native = native.checked_add(6 * 8 + 16).ok_or("Audio size overflow")?;
    let mut paths = BTreeMap::<String, (usize, String)>::new();
    for track in &document.tracks {
        if track.name.len() > 4096 || track.name.as_bytes().contains(&0) { return Err("Audio name exceeds its limit or contains NUL".into()); }
        names = names.checked_add(track.name.len() + 1).ok_or("Audio name size overflow")?;
        relative_path(&track.payload.path)?;
        if track.payload.bytes > MAX_NATIVE_AUDIO_BYTES || track.payload.sha256.len() != 64
            || !track.payload.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        { return Err("Audio payload lacks bounded size and SHA-256".into()); }
        let metadata = (track.payload.bytes, track.payload.sha256.to_ascii_lowercase());
        if let Some(previous) = paths.insert(track.payload.path.to_ascii_lowercase(), metadata.clone()) {
            if previous != metadata { return Err("Shared audio payload path has conflicting metadata".into()); }
        }
        let aligned = track.payload.bytes.checked_add(15).ok_or("Audio alignment overflow")? & !15;
        native = native.checked_add(aligned).ok_or("Audio payload total overflow")?;
    }
    native = native.checked_add(names).ok_or("Audio total size overflow")?;
    if names > MAX_NATIVE_AUDIO_NAMES || native > MAX_NATIVE_AUDIO_BYTES {
        return Err("Audio expanded names/native writer size exceeds its bound".into());
    }
    Ok(())
}

fn codec_call<T>(action: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(action))
        .map_err(|_| "Existing NUS3AUDIO codec panicked on the bounded input".to_string())?
}

pub(crate) fn write_verified(file: &nus3audio::Nus3audioFile) -> Result<Vec<u8>, String> {
    let bytes = codec_call(|| { let mut bytes = Vec::new(); file.write(&mut bytes); Ok(bytes) })?;
    if bytes.len() > MAX_NATIVE_AUDIO_BYTES { return Err("Native audio writer exceeded its byte bound".into()); }
    let tracks = read_native_audio_tracks(&bytes)?;
    if tracks.len() != file.files.len() || tracks.iter().zip(&file.files)
        .any(|(actual, expected)| actual.id != expected.id || actual.name != expected.name || actual.payload != expected.data)
    {
        // The dependency deduplicates by CRC32 alone. Compare actual bytes for
        // every authored track, so a CRC collision cannot substitute its audio.
        return Err("Native audio writer changed a track ID/name/payload, including a possible CRC32 deduplication collision".into());
    }
    Ok(bytes)
}

/// Rebuild one authoritative JSON document. Validate all references before the
/// first resolver invocation. The resolver owns filesystem link containment.
pub fn build_native_audio_json<F>(text: &str, mut resolve: F) -> Result<Vec<u8>, String>
where F: FnMut(&AudioBlobRef) -> Result<Vec<u8>, String> {
    if text.len() > MAX_JSON_BYTES { return Err("Audio JSON exceeds4MiB".into()); }
    let document: AudioJsonDocument = serde_json::from_str(text).map_err(|e|format!("Invalid audio JSON: {e}"))?;
    check_document(&document)?;
    let mut files = Vec::with_capacity(document.tracks.len());
    for track in document.tracks {
        let data = resolve(&track.payload)?;
        if data.len() != track.payload.bytes || !digest(&data).eq_ignore_ascii_case(&track.payload.sha256) {
            return Err(format!("Audio payload size/SHA-256 mismatch: {}",track.payload.path));
        }
        files.push(nus3audio::AudioFile { id:track.id, name:track.name, data });
    }
    write_verified(&nus3audio::Nus3audioFile { files })
}

/// Export only inputs whose existing native writer preserves the whole file.
/// The returned JSON contains IDs/names and references, never inline audio or a
/// whole-container binary envelope. Source-specific behavior is not inferred.
pub fn export_native_audio_json(bytes: &[u8], payload_prefix: &str) -> Result<AudioJsonExport, String> {
    relative_path(payload_prefix)?;
    let native = read_native_audio_tracks(bytes)?;
    let mut file = codec_call(|| nus3audio::Nus3audioFile::try_from_bytes(bytes).ok_or("Existing NUS3AUDIO parser rejected input".into()))?;
    if file.files.len() != native.len() || file.files.iter().zip(&native)
        .any(|(actual,expected)| actual.id != expected.id || actual.name != expected.name || actual.data != expected.payload)
    { return Err("Existing audio parser changed native ID/name/payload fields".into()); }
    // Bound the writer before it allocates. These references describe in-memory
    // data; paths only become files in the caller's persisted export workflow.
    let tracks: Vec<_> = file.files.iter().enumerate().map(|(index,track)| AudioJsonTrack {
        id:track.id,name:track.name.clone(),payload:AudioBlobRef {
            path:format!("{payload_prefix}.track-{index:05}.bin"),bytes:track.data.len(),sha256:digest(&track.data),
        },
    }).collect();
    let document=AudioJsonDocument {format:NUS3AUDIO_JSON_FORMAT.into(),tracks};
    check_document(&document)?;
    if write_verified(&file)? != bytes { return Err("Existing NUS3AUDIO writer would normalize source bytes; export rejected".into()); }
    let json_text=serde_json::to_string_pretty(&document).map_err(|e|e.to_string())?+"\n";
    if json_text.len()>MAX_JSON_BYTES {return Err("Exported audio JSON exceeds4MiB".into());}
    let blobs=document.tracks.iter().zip(file.files.iter_mut()).map(|(track,native)| AudioExternalBlob {
        reference:track.payload.clone(),data:std::mem::take(&mut native.data),
    }).collect();
    Ok(AudioJsonExport {json_text,blobs})
}
