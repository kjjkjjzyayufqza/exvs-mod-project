//! Render one glyph from an outline font in the style of an OB font atlas.
//!
//! An OB atlas texel stores the glyph fill as grey in RGB and the outline
//! (plus, for some fonts, a soft drop shadow) in alpha. The outline is drawn
//! on a supersampled grid: the outline shape is optionally emboldened, then
//! dilated by the outline radius with a Euclidean distance transform, and
//! box-filtered down to one texel. The shadow is the outline coverage moved
//! down, blurred and scaled. Fill grey follows a per-baseline-row gradient
//! measured from the font's own ideographs.

use ab_glyph::{point, Font, FontVec, PxScale};

use super::spec::GlyphStyle;

pub const SUPERSAMPLE: usize = 4;

/// Fill grey per row relative to the baseline (negative rows are above it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillGradient {
    pub first_row: i32,
    pub values: Vec<u8>,
}

impl FillGradient {
    pub fn value(&self, row: i32) -> u8 {
        let last = self.first_row + self.values.len() as i32 - 1;
        self.values[(row.clamp(self.first_row, last) - self.first_row) as usize]
    }
}

/// A rendered glyph tile, ready to be placed in the atlas.
#[derive(Debug, Clone)]
pub struct RenderedGlyph {
    pub code: u16,
    pub width: u8,
    pub height: u8,
    /// RGBA8 rows, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
    /// Tile left edge relative to the pen origin, in texels.
    pub left: i32,
    /// Tile top edge relative to the baseline (down is positive), in texels.
    pub top: i32,
    /// Pen advance in texels.
    pub advance: f32,
}

pub fn render_glyph(
    font: &FontVec,
    code: u16,
    style: &GlyphStyle,
    em: f32,
    gradient: &FillGradient,
) -> Result<RenderedGlyph, String> {
    let ch = char::from_u32(code as u32).ok_or_else(|| format!("U+{code:04X} is not a character"))?;
    let id = font.glyph_id(ch);
    if id.0 == 0 {
        return Err(format!("U+{code:04X} {ch} is missing from the source font"));
    }
    let units_per_em = font.units_per_em().ok_or("Source font has no units per em")?;
    let ss = SUPERSAMPLE as f32;
    let advance_em = font.h_advance_unscaled(id) / units_per_em;
    // Keep the pack's advance and centre the (possibly resized) outline in it.
    let pen_x = advance_em * (em - style.pixel_size) / 2.0;
    let scale = PxScale::from(style.pixel_size * ss * font.height_unscaled() / units_per_em);
    let glyph = id.with_scale_and_position(scale, point(pen_x * ss, style.baseline_shift * ss));
    let outlined = font
        .outline_glyph(glyph)
        .ok_or_else(|| format!("U+{code:04X} {ch} has no outline in the source font"))?;
    let bounds = outlined.px_bounds();

    let shadow_reach = style.shadow.as_ref().map_or(0.0, |s| s.offset_y + 3.0 * s.sigma);
    let margin = (style.embolden + style.outline_radius + shadow_reach).ceil() as i32 + 1;
    let left = (bounds.min.x / ss).floor() as i32 - margin;
    let top = (bounds.min.y / ss).floor() as i32 - margin;
    let right = (bounds.max.x / ss).ceil() as i32 + margin;
    let bottom = (bounds.max.y / ss).ceil() as i32 + margin;
    let (w1, h1) = ((right - left) as usize, (bottom - top) as usize);
    let (wh, hh) = (w1 * SUPERSAMPLE, h1 * SUPERSAMPLE);

    let mut coverage = vec![0f32; wh * hh];
    let ox = bounds.min.x as i32 - left * SUPERSAMPLE as i32;
    let oy = bounds.min.y as i32 - top * SUPERSAMPLE as i32;
    outlined.draw(|x, y, c| {
        let (px, py) = (ox + x as i32, oy + y as i32);
        if px >= 0 && py >= 0 && (px as usize) < wh && (py as usize) < hh {
            coverage[py as usize * wh + px as usize] = c.min(1.0);
        }
    });

    let shape: Vec<bool> = coverage.iter().map(|&c| c >= 0.5).collect();
    let distance2 = squared_distance_transform(&shape, wh, hh);
    let fill_reach = style.embolden * ss;
    let outline_reach = (style.embolden + style.outline_radius) * ss;
    let fill_hr: Vec<f32> = if style.embolden > 0.0 {
        distance2.iter().map(|&d| f32::from(d <= fill_reach * fill_reach)).collect()
    } else {
        coverage
    };
    let outline_hr: Vec<f32> =
        distance2.iter().map(|&d| f32::from(d <= outline_reach * outline_reach)).collect();
    let fill = box_downsample(&fill_hr, w1, h1);
    let outline = box_downsample(&outline_hr, w1, h1);
    let alpha = match &style.shadow {
        Some(shadow) => {
            let moved = shift_down(&outline, w1, h1, shadow.offset_y);
            let blurred = gaussian_blur(&moved, w1, h1, shadow.sigma);
            outline
                .iter()
                .zip(&blurred)
                .map(|(&o, &s)| o.max(s * shadow.strength))
                .collect()
        }
        None => outline,
    };

    let mut texels = vec![0u8; w1 * h1 * 4];
    for row in 0..h1 {
        let grey = f32::from(gradient.value(top + row as i32));
        for col in 0..w1 {
            let i = row * w1 + col;
            let value = to_u8(fill[i] * grey / 255.0);
            texels[i * 4..i * 4 + 3].fill(value);
            texels[i * 4 + 3] = to_u8(alpha[i]);
        }
    }
    crop_with_border(code, &texels, w1, h1, left, top, advance_em * em)
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Crop to the non-empty texels plus a one-texel empty border, as OB tiles are.
fn crop_with_border(
    code: u16,
    texels: &[u8],
    width: usize,
    height: usize,
    left: i32,
    top: i32,
    advance: f32,
) -> Result<RenderedGlyph, String> {
    let used = |i: usize| texels[i * 4] != 0 || texels[i * 4 + 3] != 0;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for y in 0..height {
        for x in 0..width {
            if used(y * width + x) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 == usize::MAX {
        return Err(format!("U+{code:04X} renders no ink"));
    }
    if x0 == 0 || y0 == 0 || x1 + 1 >= width || y1 + 1 >= height {
        return Err(format!("U+{code:04X} ink reaches the render margin"));
    }
    let (x0, y0, x1, y1) = (x0 - 1, y0 - 1, x1 + 1, y1 + 1);
    let (tile_w, tile_h) = (x1 - x0 + 1, y1 - y0 + 1);
    let width_u8 = u8::try_from(tile_w).map_err(|_| format!("U+{code:04X} tile is {tile_w} texels wide (max 255)"))?;
    let height_u8 = u8::try_from(tile_h).map_err(|_| format!("U+{code:04X} tile is {tile_h} texels high (max 255)"))?;
    let mut rgba = Vec::with_capacity(tile_w * tile_h * 4);
    for y in y0..=y1 {
        rgba.extend_from_slice(&texels[(y * width + x0) * 4..(y * width + x1 + 1) * 4]);
    }
    Ok(RenderedGlyph {
        code,
        width: width_u8,
        height: height_u8,
        rgba,
        left: left + x0 as i32,
        top: top + y0 as i32,
        advance,
    })
}

fn box_downsample(values: &[f32], w1: usize, h1: usize) -> Vec<f32> {
    let wh = w1 * SUPERSAMPLE;
    let norm = 1.0 / (SUPERSAMPLE * SUPERSAMPLE) as f32;
    let mut out = vec![0f32; w1 * h1];
    for y in 0..h1 {
        for x in 0..w1 {
            let mut sum = 0f32;
            for sy in 0..SUPERSAMPLE {
                let row = (y * SUPERSAMPLE + sy) * wh + x * SUPERSAMPLE;
                sum += values[row..row + SUPERSAMPLE].iter().sum::<f32>();
            }
            out[y * w1 + x] = sum * norm;
        }
    }
    out
}

/// Move rows down by a fractional number of texels (linear interpolation).
fn shift_down(values: &[f32], width: usize, height: usize, offset: f32) -> Vec<f32> {
    let whole = offset.floor() as isize;
    let frac = offset - offset.floor();
    let sample = |y: isize, x: usize| -> f32 {
        if y < 0 || y >= height as isize { 0.0 } else { values[y as usize * width + x] }
    };
    let mut out = vec![0f32; width * height];
    for y in 0..height as isize {
        for x in 0..width {
            out[y as usize * width + x] =
                (1.0 - frac) * sample(y - whole, x) + frac * sample(y - whole - 1, x);
        }
    }
    out
}

fn gaussian_blur(values: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    let radius = (3.0 * sigma).ceil() as isize;
    let kernel: Vec<f32> = (-radius..=radius)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    let kernel: Vec<f32> = kernel.iter().map(|k| k / total).collect();
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0f32; width * height];
        for y in 0..height as isize {
            for x in 0..width as isize {
                let mut sum = 0f32;
                for (k, weight) in kernel.iter().enumerate() {
                    let offset = k as isize - radius;
                    let (sx, sy) = if horizontal { (x + offset, y) } else { (x, y + offset) };
                    if sx >= 0 && sy >= 0 && sx < width as isize && sy < height as isize {
                        sum += weight * src[sy as usize * width + sx as usize];
                    }
                }
                out[y as usize * width + x as usize] = sum;
            }
        }
        out
    };
    pass(&pass(values, true), false)
}

/// Squared Euclidean distance from each pixel centre to the nearest set pixel
/// (Felzenszwalb and Huttenlocher, separable lower envelope of parabolas).
pub fn squared_distance_transform(shape: &[bool], width: usize, height: usize) -> Vec<f32> {
    const FAR: f32 = 1.0e20;
    let mut grid: Vec<f32> = shape.iter().map(|&set| if set { 0.0 } else { FAR }).collect();
    let longest = width.max(height);
    let mut f = vec![0f32; longest];
    let mut d = vec![0f32; longest];
    let mut v = vec![0usize; longest];
    let mut z = vec![0f32; longest + 1];
    for x in 0..width {
        for y in 0..height {
            f[y] = grid[y * width + x];
        }
        distance_1d(&f[..height], &mut d[..height], &mut v, &mut z);
        for y in 0..height {
            grid[y * width + x] = d[y];
        }
    }
    for y in 0..height {
        f[..width].copy_from_slice(&grid[y * width..(y + 1) * width]);
        distance_1d(&f[..width], &mut d[..width], &mut v, &mut z);
        grid[y * width..(y + 1) * width].copy_from_slice(&d[..width]);
    }
    grid
}

fn distance_1d(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    let intersect = |q: usize, p: usize| -> f32 {
        ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * q as f32 - 2.0 * p as f32)
    };
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let mut s = intersect(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = intersect(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let dq = q as f32 - v[k] as f32;
        *out = dq * dq + f[v[k]];
    }
}
