//! ALE key arrays → EFX curves.
//!
//! ALE: keys in frames, linear between keys, clamped before the first and after the last key; one
//! key is a constant (`aleo-format.md` §5.1). EFX: keys in percent of the life (0..100), at most 16
//! (`aleo-to-efxbn.md` §2a). A converted curve keeps the ALE keys that fall inside the life plus
//! both ends; when that exceeds 16 points the curve is resampled at 16 evenly spaced points.

use super::aleo::Key;
use super::efx::{Curve, MAX_CURVE_KEYS};

/// Values closer than this are written as a constant.
const CONSTANT_EPSILON: f32 = 1e-6;

/// ALE evaluation of a float key array at `frame`; `None` when the array is empty.
pub fn sample(keys: &[Key<f32>], frame: f32) -> Option<f32> {
    sample_with(keys, frame, |value| *value)
}

pub fn sample_with<T>(keys: &[Key<T>], frame: f32, value: impl Fn(&T) -> f32) -> Option<f32> {
    let first = keys.first()?;
    if keys.len() == 1 || frame <= first.frame as f32 {
        return Some(value(&first.value));
    }
    let last = keys.last().expect("non-empty");
    if frame >= last.frame as f32 {
        return Some(value(&last.value));
    }
    let next = keys.iter().position(|key| key.frame as f32 > frame).expect("frame below the last key");
    let (a, b) = (&keys[next - 1], &keys[next]);
    let span = (b.frame - a.frame) as f32;
    let ratio = if span > 0.0 { (frame - a.frame as f32) / span } else { 0.0 };
    Some(value(&a.value) + ratio * (value(&b.value) - value(&a.value)))
}

/// Sample points (percent of life) for curves authored over `life` frames: both ends plus every
/// key frame strictly inside the life, merged over all `frames`, or 16 even points when more.
pub fn grid(life: f32, frames: &[&[u32]]) -> Vec<f32> {
    let mut points = vec![0.0f32, 100.0];
    if life > 0.0 {
        for list in frames {
            for frame in list.iter() {
                let percent = 100.0 * *frame as f32 / life;
                if percent > 0.0 && percent < 100.0 {
                    points.push(percent);
                }
            }
        }
    }
    points.sort_by(|a, b| a.total_cmp(b));
    points.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    if points.len() <= MAX_CURVE_KEYS {
        return points;
    }
    even_points()
}

/// The densest key spacing an EFX curve can hold: 16 even points over the life.
pub fn even_points() -> Vec<f32> {
    (0..MAX_CURVE_KEYS).map(|index| 100.0 * index as f32 / (MAX_CURVE_KEYS - 1) as f32).collect()
}

pub fn frames<T>(keys: &[Key<T>]) -> Vec<u32> {
    keys.iter().map(|key| key.frame).collect()
}

/// Build a curve from `value(percent)` sampled on `points`; equal samples become a constant.
pub fn build(points: &[f32], mut value: impl FnMut(f32) -> f32) -> Curve {
    let keys: Vec<(f32, f32)> = points.iter().map(|percent| (*percent, value(*percent))).collect();
    let first = keys[0].1;
    if keys.iter().all(|(_, sample)| (sample - first).abs() <= CONSTANT_EPSILON * first.abs().max(1.0)) {
        return Curve::Const(first);
    }
    Curve::Keys(keys)
}

/// Frame at `percent` of a `life`-frame life.
pub fn frame_at(percent: f32, life: f32) -> f32 {
    percent * life / 100.0
}

/// A float key array over `life` frames as an EFX curve; `empty` when it has no keys.
pub fn convert(keys: &[Key<f32>], life: f32, scale: f32, empty: f32) -> Curve {
    if keys.is_empty() {
        return Curve::Const(empty);
    }
    let points = grid(life, &[&frames(keys)]);
    build(&points, |percent| scale * sample(keys, frame_at(percent, life)).expect("keys present"))
}

/// The value of an EFX curve at `percent` (linear, clamped), as the CPU evaluator does.
pub fn evaluate(curve: &Curve, percent: f32) -> f32 {
    match curve {
        Curve::Const(value) => *value,
        Curve::Keys(keys) => {
            if percent <= keys[0].0 {
                return keys[0].1;
            }
            let last = keys[keys.len() - 1];
            if percent >= last.0 {
                return last.1;
            }
            let next = keys.iter().position(|key| key.0 > percent).expect("percent below the last key");
            let (a, b) = (keys[next - 1], keys[next]);
            a.1 + (percent - a.0) / (b.0 - a.0) * (b.1 - a.1)
        }
    }
}

/// Key positions of a curve (both ends for a constant).
pub fn points_of(curve: &Curve) -> Vec<f32> {
    match curve {
        Curve::Const(_) => vec![0.0, 100.0],
        Curve::Keys(keys) => keys.iter().map(|key| key.0).collect(),
    }
}

/// Merge key positions; 16 even points when the union is larger.
pub fn merge_points(lists: &[Vec<f32>]) -> Vec<f32> {
    let mut points: Vec<f32> = lists.iter().flatten().copied().collect();
    points.sort_by(|a, b| a.total_cmp(b));
    points.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    if points.len() <= MAX_CURVE_KEYS {
        return points;
    }
    even_points()
}

