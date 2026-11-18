//! Linear key reduction for stage clips. EXVS Mod Project, kjjkjjzyayufqza.
//!
//! Over Boost blends u16-keyed curves (`0x2200` UV, `0x3200` vec3, `0x4200` quaternion)
//! linearly per component between the stored keys: the key lookup (0x140055E80, `flags & 0xF00 ==
//! 0x200`) finds the two keys around the frame and their blend factor, and
//! `nu::DecompressCurve::Decompress` (0x140055C20) mixes the raw floats when the low nibble is
//! zero. A curve sampled at every clip frame therefore keeps only the keys that interpolation
//! needs. Every curve also has to fit the room the converter's buffer leaves for it
//! (`format::ob_anim_converter::ConverterBudget`).

/// Halvings of the tolerance interval when a curve has to be coarsened to fit.
const COARSEN_STEPS: usize = 24;

/// Bytes of a u16-keyed curve: codec, key count, frame scale, u16 frames padded to four bytes,
/// then `components` f32 per key.
pub fn keyed_curve_len(keys: usize, components: usize) -> usize {
    (12 + 2 * keys).next_multiple_of(4) + 4 * components * keys
}

/// A u16-keyed curve buffer (frame scale 1.0).
pub fn keyed_curve<const N: usize>(codec: u32, keys: &[(u16, [f32; N])]) -> Vec<u8> {
    let mut data = Vec::with_capacity(keyed_curve_len(keys.len(), N));
    data.extend_from_slice(&codec.to_le_bytes());
    data.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    data.extend_from_slice(&1.0f32.to_le_bytes());
    for (frame, _) in keys {
        data.extend_from_slice(&frame.to_le_bytes());
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    for (_, value) in keys {
        for component in value {
            data.extend_from_slice(&component.to_le_bytes());
        }
    }
    data
}

/// Frames a linear interpolation of `samples` (one per clip frame) needs. Greedy from frame 0:
/// a segment grows while every frame inside it stays within `tolerance` of the line between its
/// end frames, per component. The slope window of the frames inside the segment makes each step
/// O(N). The first and the last frame are always kept.
pub fn reduce<const N: usize>(samples: &[[f32; N]], tolerance: f32) -> Result<Vec<usize>, String> {
    if samples.len() < 2 {
        return Err(format!("a keyed curve needs two frames, found {}", samples.len()));
    }
    if !(tolerance.is_finite() && tolerance >= 0.0) {
        return Err(format!("invalid key tolerance {tolerance}"));
    }
    if samples.iter().flatten().any(|value| !value.is_finite()) {
        return Err("a keyed curve holds a non-finite value".into());
    }
    let tolerance = f64::from(tolerance);
    let last = samples.len() - 1;
    let mut keys = vec![0];
    let mut anchor = 0;
    let mut low = [f64::NEG_INFINITY; N];
    let mut high = [f64::INFINITY; N];
    let mut frame = 1;
    while frame <= last {
        let span = (frame - anchor) as f64;
        let slope = |c: usize| (f64::from(samples[frame][c]) - f64::from(samples[anchor][c])) / span;
        if !(0..N).all(|c| (low[c]..=high[c]).contains(&slope(c))) {
            // The frame before ends the segment; `frame` is tested again from there, where no
            // frame lies inside the segment yet.
            anchor = frame - 1;
            keys.push(anchor);
            low = [f64::NEG_INFINITY; N];
            high = [f64::INFINITY; N];
            continue;
        }
        // `frame` lies inside every longer segment from this anchor.
        for c in 0..N {
            let rise = f64::from(samples[frame][c]) - f64::from(samples[anchor][c]);
            low[c] = low[c].max((rise - tolerance) / span);
            high[c] = high[c].min((rise + tolerance) / span);
        }
        frame += 1;
    }
    keys.push(last);
    Ok(keys)
}

/// [`reduce`] at `tolerance`; when the curve would be longer than `max_bytes`, the smallest
/// coarser tolerance (to [`COARSEN_STEPS`] halvings) whose curve fits. Returns the frames and the
/// tolerance used.
pub fn reduce_within_limit<const N: usize>(samples: &[[f32; N]], tolerance: f32, max_bytes: usize) -> Result<(Vec<usize>, f32), String> {
    let fits = |keys: &[usize]| keyed_curve_len(keys.len(), N) <= max_bytes;
    let keys = reduce(samples, tolerance)?;
    if fits(&keys) {
        return Ok((keys, tolerance));
    }
    // At the largest component range the line from the first to the last frame is within range
    // of every frame, so two keys always fit.
    let range = (0..N)
        .map(|c| {
            let (min, max) = samples.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), v| (min.min(v[c]), max.max(v[c])));
            max - min
        })
        .fold(tolerance, f32::max);
    let (mut low, mut high) = (tolerance, range);
    let mut best = reduce(samples, high)?;
    if !fits(&best) {
        return Err(format!("a keyed curve of {} frames needs {} keys at tolerance {high}", samples.len(), best.len()));
    }
    for _ in 0..COARSEN_STEPS {
        let middle = 0.5 * (low + high);
        let keys = reduce(samples, middle)?;
        if fits(&keys) {
            high = middle;
            best = keys;
        } else {
            low = middle;
        }
    }
    Ok((best, high))
}
