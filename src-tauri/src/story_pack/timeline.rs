//! `fhm2d_tool story timeline`: the tempo of one played chapter, from the game log
//! (story mode game design, EXVS2-POC `docs/agent-sessions/story-mode/game-design.md` section 9.3).
//!
//! The director writes one line per beat, `[Story] beat <frame> <kind> <words>`: `go`, `state
//! enemies=<n> allies=<n> hp=<player HP %> at=<x>,<z> | at=-` once a second, `phase`, `spawn`, `down`, `escape`, `line`,
//! `sfx`, `message`, `objective <key> <state>`, `end <result> <reason>`, `cutscene <key> begin|end|skip`,
//! `media <key> image|movie|end`. The last battle of the log (from its last `go`) becomes one self-contained HTML
//! page: enemies alive and player HP over time, every beat on the time axis, dead time (no enemy alive, no line
//! playing and no cutscene running) shaded.

use serde::Serialize;
use std::fs;
use std::path::Path;

const FPS: f64 = 60.0;
const MARKER: &str = "[Story] beat ";
/// Seconds without an enemy or a line before the span counts as dead time.
const DEAD_SECONDS: u32 = 3;
const WIDTH: f64 = 1200.0;
const PLOT_HEIGHT: f64 = 260.0;
const MARGIN: f64 = 40.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineReport {
    pub output: String,
    pub seconds: f64,
    pub beats: usize,
    pub dead_seconds: u32,
    pub longest_dead_seconds: u32,
    pub result: String,
}

#[derive(Debug, Clone)]
struct Beat {
    frame: u32,
    kind: String,
    words: String,
}

#[derive(Debug, Clone, Copy)]
struct State {
    second: u32,
    enemies: u32,
    hp: u32,
}

fn parse_beats(log: &str) -> Result<Vec<Beat>, String> {
    let mut beats = Vec::new();
    for line in log.lines() {
        let Some(start) = line.find(MARKER) else { continue };
        let rest = &line[start + MARKER.len()..];
        let mut parts = rest.splitn(3, ' ');
        let frame = parts
            .next()
            .and_then(|f| f.parse::<u32>().ok())
            .ok_or_else(|| format!("beat line without a frame: {line}"))?;
        let kind = parts.next().ok_or_else(|| format!("beat line without a kind: {line}"))?.to_string();
        let words = parts.next().unwrap_or_default().trim().to_string();
        beats.push(Beat { frame, kind, words });
    }
    let last_go = beats
        .iter()
        .rposition(|beat| beat.kind == "go")
        .ok_or("the log has no story battle (no beat 'go')")?;
    Ok(beats.split_off(last_go))
}

fn field(words: &str, name: &str) -> Result<u32, String> {
    words
        .split_whitespace()
        .find_map(|word| word.strip_prefix(name).and_then(|w| w.strip_prefix('=')))
        .ok_or_else(|| format!("state beat without {name}: {words}"))?
        .parse()
        .map_err(|e| format!("state beat {name}: {e}"))
}

fn states(beats: &[Beat]) -> Result<Vec<State>, String> {
    beats
        .iter()
        .filter(|beat| beat.kind == "state")
        .map(|beat| {
            Ok(State { second: beat.frame / 60, enemies: field(&beat.words, "enemies")?, hp: field(&beat.words, "hp")? })
        })
        .collect()
}

/// The seconds cutscenes ran, as (first, last) pairs: from a `cutscene <key> begin` beat to the next `end` / `skip`.
fn cutscene_seconds(beats: &[Beat]) -> Vec<(u32, u32)> {
    let mut spans = Vec::new();
    let mut begun: Option<u32> = None;
    for beat in beats.iter().filter(|b| b.kind == "cutscene") {
        let state = beat.words.split_whitespace().nth(1).unwrap_or_default();
        match (state, begun) {
            ("begin", _) => begun = Some(beat.frame / 60),
            ("end" | "skip", Some(first)) => {
                spans.push((first, beat.frame / 60));
                begun = None;
            }
            _ => {}
        }
    }
    if let (Some(first), Some(last)) = (begun, beats.last()) {
        spans.push((first, last.frame / 60));
    }
    spans
}

/// Seconds with no enemy alive, no line or sound playing and no cutscene running, as (start, length) spans.
fn dead_spans(states: &[State], beats: &[Beat]) -> Vec<(u32, u32)> {
    let voiced: Vec<u32> =
        beats.iter().filter(|b| b.kind == "line" || b.kind == "sfx").map(|b| b.frame / 60).collect();
    let scenes = cutscene_seconds(beats);
    let mut spans = Vec::new();
    let mut start: Option<u32> = None;
    for state in states {
        let in_scene = scenes.iter().any(|(first, last)| (*first..=*last).contains(&state.second));
        let quiet = state.enemies == 0 && !in_scene && !voiced.iter().any(|s| state.second.abs_diff(*s) <= 1);
        match (quiet, start) {
            (true, None) => start = Some(state.second),
            (false, Some(begin)) => {
                if state.second - begin >= DEAD_SECONDS {
                    spans.push((begin, state.second - begin));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let (Some(begin), Some(last)) = (start, states.last()) {
        if last.second + 1 - begin >= DEAD_SECONDS {
            spans.push((begin, last.second + 1 - begin));
        }
    }
    spans
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn colour(kind: &str) -> &'static str {
    match kind {
        "phase" | "objective" => "#3fd36b",
        "spawn" | "down" | "escape" => "#ff5a4a",
        "line" | "sfx" => "#5fa0ff",
        "message" => "#f0c040",
        "cutscene" | "media" => "#c77dff",
        "end" | "go" => "#ffffff",
        _ => "#9aa4b2",
    }
}

/// Reads `log`, writes the HTML page to `output`.
pub fn timeline_report(log: &Path, output: &Path) -> Result<TimelineReport, String> {
    let text = fs::read(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let beats = parse_beats(&String::from_utf8_lossy(&text))?;
    let states = states(&beats)?;
    let last_frame = beats.iter().map(|b| b.frame).max().unwrap_or(0).max(60);
    let seconds = f64::from(last_frame) / FPS;
    let x = |frame: f64| MARGIN + frame / f64::from(last_frame) * (WIDTH - 2.0 * MARGIN);
    let max_enemies = states.iter().map(|s| s.enemies).max().unwrap_or(1).max(1);
    let y_enemies = |n: u32| MARGIN + PLOT_HEIGHT - f64::from(n) / f64::from(max_enemies) * PLOT_HEIGHT;
    let y_hp = |hp: u32| MARGIN + PLOT_HEIGHT - f64::from(hp.min(100)) / 100.0 * PLOT_HEIGHT;
    let polyline = |points: Vec<(f64, f64)>, stroke: &str| {
        let list: Vec<String> = points.iter().map(|(px, py)| format!("{px:.1},{py:.1}")).collect();
        format!("<polyline fill=\"none\" stroke=\"{stroke}\" stroke-width=\"2\" points=\"{}\"/>", list.join(" "))
    };
    let spans = dead_spans(&states, &beats);
    let mut svg = String::new();
    for (start, length) in &spans {
        let left = x(f64::from(*start) * FPS);
        let right = x(f64::from(start + length) * FPS);
        svg += &format!(
            "<rect x=\"{left:.1}\" y=\"{MARGIN}\" width=\"{:.1}\" height=\"{PLOT_HEIGHT}\" fill=\"#ff5a4a\" opacity=\"0.15\"/>",
            right - left
        );
    }
    svg += &polyline(states.iter().map(|s| (x(f64::from(s.second) * FPS), y_enemies(s.enemies))).collect(), "#ff5a4a");
    svg += &polyline(states.iter().map(|s| (x(f64::from(s.second) * FPS), y_hp(s.hp))).collect(), "#3fd36b");
    let events: Vec<&Beat> = beats.iter().filter(|b| b.kind != "state").collect();
    for (i, beat) in events.iter().enumerate() {
        let bx = x(f64::from(beat.frame));
        let label_y = MARGIN + PLOT_HEIGHT + 18.0 + (i % 6) as f64 * 14.0;
        svg += &format!(
            "<line x1=\"{bx:.1}\" y1=\"{MARGIN}\" x2=\"{bx:.1}\" y2=\"{label_y:.1}\" stroke=\"{c}\" opacity=\"0.5\"/><text x=\"{bx:.1}\" y=\"{label_y:.1}\" fill=\"{c}\" font-size=\"10\">{k} {w}</text>",
            c = colour(&beat.kind),
            k = escape(&beat.kind),
            w = escape(&beat.words)
        );
    }
    for tick in (0..=seconds as u32).step_by(10) {
        let tx = x(f64::from(tick) * FPS);
        svg += &format!(
            "<text x=\"{tx:.1}\" y=\"{:.1}\" fill=\"#9aa4b2\" font-size=\"10\">{tick}s</text>",
            MARGIN - 8.0
        );
    }
    let result = beats.iter().rev().find(|b| b.kind == "end").map(|b| b.words.clone()).unwrap_or_else(|| "running".into());
    let rows: String = events
        .iter()
        .map(|b| {
            format!(
                "<tr><td>{:.1}</td><td style=\"color:{}\">{}</td><td>{}</td></tr>",
                f64::from(b.frame) / FPS,
                colour(&b.kind),
                escape(&b.kind),
                escape(&b.words)
            )
        })
        .collect();
    let dead_seconds: u32 = spans.iter().map(|(_, length)| length).sum();
    let longest = spans.iter().map(|(_, length)| *length).max().unwrap_or(0);
    let height = MARGIN * 2.0 + PLOT_HEIGHT + 100.0;
    let page = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Story chapter timeline</title><style>body{{background:#14181f;color:#dfe5ee;font-family:sans-serif;margin:20px}}table{{border-collapse:collapse;font-size:12px}}td{{padding:2px 10px;border-bottom:1px solid #2a313c}}</style></head><body><h2>Chapter timeline: {s:.1} s, {result}</h2><p>red line: enemies alive (max {max_enemies}); green line: player HP %; shaded: dead time ({dead_seconds} s, longest {longest} s)</p><svg width=\"{WIDTH}\" height=\"{height}\" style=\"background:#1b212b\">{svg}</svg><table>{rows}</table></body></html>",
        s = seconds,
        result = escape(&result)
    );
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(output, page).map_err(|e| format!("{}: {e}", output.display()))?;
    Ok(TimelineReport {
        output: output.display().to_string(),
        seconds,
        beats: beats.len(),
        dead_seconds,
        longest_dead_seconds: longest,
        result,
    })
}
