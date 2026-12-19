//! R22 media probe: MP4 / PNG / JPEG files written to disk and read back through `probe_media_file`, the function
//! `fhm2d_tool story media` and `validate --media-dir` use.

use app_lib::story_pack::model::MediaKind;
use app_lib::story_pack::{probe_media_file, MediaProbe};
use std::fs;
use std::path::PathBuf;

const AAC_OBJECT_TYPE: u8 = 0x40;
const AAC_LC: u16 = 2;

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

fn full(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut inner = vec![0, 0, 0, 0];
    inner.extend_from_slice(body);
    boxed(kind, &inner)
}

fn time_header(kind: &[u8; 4], timescale: u32, duration: u32) -> Vec<u8> {
    let mut body = vec![0; 8];
    body.extend_from_slice(&timescale.to_be_bytes());
    body.extend_from_slice(&duration.to_be_bytes());
    body.extend_from_slice(&[0; 8]);
    full(kind, &body)
}

fn hdlr(handler: &[u8; 4]) -> Vec<u8> {
    let mut body = vec![0; 4];
    body.extend_from_slice(handler);
    body.extend_from_slice(&[0; 13]);
    full(b"hdlr", &body)
}

fn stts(samples: u32, delta: u32) -> Vec<u8> {
    let mut body = 1u32.to_be_bytes().to_vec();
    body.extend_from_slice(&samples.to_be_bytes());
    body.extend_from_slice(&delta.to_be_bytes());
    full(b"stts", &body)
}

fn track(handler: &[u8; 4], entry: Vec<u8>, timescale: u32, duration: u32, table: Vec<u8>) -> Vec<u8> {
    let mut stsd_body = 1u32.to_be_bytes().to_vec();
    stsd_body.extend(entry);
    let mut stbl = full(b"stsd", &stsd_body);
    stbl.extend(table);
    let minf = boxed(b"minf", &boxed(b"stbl", &stbl));
    let mut mdia = time_header(b"mdhd", timescale, duration);
    mdia.extend(hdlr(handler));
    mdia.extend(minf);
    boxed(b"trak", &boxed(b"mdia", &mdia))
}

fn avc1(codec: &[u8; 4], width: u16, height: u16, profile: u8) -> Vec<u8> {
    let mut body = vec![0; 24];
    body.extend_from_slice(&width.to_be_bytes());
    body.extend_from_slice(&height.to_be_bytes());
    body.extend_from_slice(&[0; 50]);
    body.extend(boxed(b"avcC", &[1, profile, 0, 40, 0xFF, 0xE0]));
    boxed(codec, &body)
}

fn mp4a(rate_index: u16, channels: u16) -> Vec<u8> {
    let config = (AAC_LC << 11) | (rate_index << 7) | (channels << 3);
    let mut esds = vec![0x03, 25, 0, 1, 0];
    esds.extend_from_slice(&[0x04, 17, AAC_OBJECT_TYPE, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    esds.extend_from_slice(&[0x05, 2]);
    esds.extend_from_slice(&config.to_be_bytes());
    let mut body = vec![0; 28];
    body.extend(full(b"esds", &esds));
    boxed(b"mp4a", &body)
}

/// A 10-second movie: 300 frames at 30 fps and, when given, 48 kHz sound.
fn movie(video: Vec<u8>, sound: Option<Vec<u8>>, faststart: bool) -> Vec<u8> {
    let mut moov = time_header(b"mvhd", 1000, 10_000);
    moov.extend(track(b"vide", video, 30_000, 300_000, stts(300, 1000)));
    if let Some(sound) = sound {
        moov.extend(track(b"soun", sound, 48_000, 480_000, stts(469, 1024)));
    }
    let moov = boxed(b"moov", &moov);
    let mdat = boxed(b"mdat", &[0; 16]);
    let mut out = boxed(b"ftyp", b"isom\0\0\x02\0isomavc1");
    if faststart {
        out.extend(moov);
        out.extend(mdat);
    } else {
        out.extend(mdat);
        out.extend(moov);
    }
    out
}

struct Dir(tempfile::TempDir);

impl Dir {
    fn new() -> Dir {
        Dir(tempfile::tempdir().expect("temp dir"))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).expect("write");
        path
    }
}

fn probe(name: &str, bytes: &[u8], kind: MediaKind) -> Result<MediaProbe, String> {
    let dir = Dir::new();
    probe_media_file(&dir.write(name, bytes), kind)
}

#[test]
fn reads_a_faststart_h264_aac_movie() {
    let facts = probe("a.mp4", &movie(avc1(b"avc1", 1920, 1080, 100), Some(mp4a(3, 2)), true), MediaKind::Movie).unwrap();
    assert_eq!(facts, MediaProbe { width: 1920, height: 1080, frames: 600, audio: true });
}

#[test]
fn reads_a_silent_main_profile_movie() {
    let facts = probe("a.mp4", &movie(avc1(b"avc1", 1280, 720, 77), None, true), MediaKind::Movie).unwrap();
    assert_eq!(facts, MediaProbe { width: 1280, height: 720, frames: 600, audio: false });
}

#[test]
fn refuses_a_movie_without_faststart() {
    let error = probe("a.mp4", &movie(avc1(b"avc1", 1920, 1080, 100), None, false), MediaKind::Movie).unwrap_err();
    assert!(error.contains("faststart"), "{error}");
}

#[test]
fn refuses_hevc_and_high10() {
    let error = probe("a.mp4", &movie(avc1(b"hvc1", 1920, 1080, 100), None, true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("only H.264"), "{error}");
    let error = probe("a.mp4", &movie(avc1(b"avc1", 1920, 1080, 110), None, true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("profile 110"), "{error}");
}

#[test]
fn refuses_a_44khz_or_mono_sound_track() {
    let error = probe("a.mp4", &movie(avc1(b"avc1", 1920, 1080, 100), Some(mp4a(4, 2)), true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("44100"), "{error}");
    let error = probe("a.mp4", &movie(avc1(b"avc1", 1920, 1080, 100), Some(mp4a(3, 1)), true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("1 channels"), "{error}");
}

#[test]
fn refuses_a_movie_above_1080p_and_a_wrong_extension() {
    let error = probe("a.mp4", &movie(avc1(b"avc1", 2560, 1440, 100), None, true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("2560x1440"), "{error}");
    let error = probe("a.mov", &movie(avc1(b"avc1", 1920, 1080, 100), None, true), MediaKind::Movie).unwrap_err();
    assert!(error.contains("a movie is an .mp4 file"), "{error}");
}

#[test]
fn reads_png_and_jpeg_sizes() {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&1920u32.to_be_bytes());
    png.extend_from_slice(&1080u32.to_be_bytes());
    assert_eq!(probe("a.png", &png, MediaKind::Image).unwrap(), MediaProbe { width: 1920, height: 1080, frames: 0, audio: false });
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0x04, 0x38, 0x07, 0x80, 3];
    assert_eq!(probe("a.jpg", &jpeg, MediaKind::Image).unwrap().width, 1920);
    let lossless = [0xFF, 0xD8, 0xFF, 0xC3, 0, 11, 8, 0, 1, 0, 1, 1];
    assert!(probe("a.jpg", &lossless, MediaKind::Image).unwrap_err().contains("baseline JPEG"));
}

#[test]
fn refuses_a_picture_above_4096() {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&8192u32.to_be_bytes());
    png.extend_from_slice(&1080u32.to_be_bytes());
    assert!(probe("a.png", &png, MediaKind::Image).unwrap_err().contains("8192x1080"));
}
