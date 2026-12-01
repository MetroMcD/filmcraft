//! Analysis behind Easy Mode's one-click tools: picture statistics for Auto Enhance, silence
//! detection for Remove Silence and the region grower behind Magnetic Mask. Pure functions of
//! pixels and samples: no session, no project, no I/O.
//!
//! Magnetic Mask goes through the [`Segmenter`] trait so a better model (a neural network that
//! finds a person or an object from one click) can replace the colour-based grower without
//! touching the command; see `docs/easy/magnetic-mask.md`.

use std::collections::{HashMap, VecDeque};

use filmcraft_frame::{PixelData, VideoFrame};

// ---------------------------------------------------------------------------------------------
// Picture statistics → Auto Enhance
// ---------------------------------------------------------------------------------------------

/// What Auto Enhance measures in one frame. Luma is the encoded (display) value in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStats {
    /// Darkest and brightest 1 % of the picture.
    pub p1: f32,
    pub p99: f32,
    pub median: f32,
    /// Mean red, green and blue, 0..1.
    pub mean: [f32; 3],
}

/// The Lumetri basic-correction values Auto Enhance sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corrections {
    pub exposure: f64,
    pub contrast: f64,
    pub temperature: f64,
    pub tint: f64,
}

/// Most pixels one analysis looks at; the picture is sampled on a regular grid.
const MAX_SAMPLES: usize = 40_000;

/// Read an 8-bit frame (RGBA or planar YUV) at pixel `(x, y)` as encoded RGB in 0..1.
fn rgb_at(f: &VideoFrame, x: usize, y: usize) -> Option<[f32; 3]> {
    let (w, h) = (f.width as usize, f.height as usize);
    if x >= w || y >= h {
        return None;
    }
    match &f.data {
        PixelData::Rgba8(d) => {
            let i = (y * w + x) * 4;
            let px = d.get(i..i + 3)?;
            Some([px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0])
        }
        PixelData::Yuv8 { planes, chroma, .. } => {
            let (sx, sy) = chroma.shifts();
            let cw = w.div_ceil(1 << sx);
            let yv = *planes[0].get(y * w + x)? as f32;
            let ci = (y >> sy) * cw + (x >> sx);
            let cb = *planes[1].get(ci)? as f32;
            let cr = *planes[2].get(ci)? as f32;
            let (y, cb, cr) = (((yv - 16.0) / 219.0).clamp(0.0, 1.0), (cb - 128.0) / 224.0, (cr - 128.0) / 224.0);
            Some([(y + 1.5748 * cr).clamp(0.0, 1.0), (y - 0.1873 * cb - 0.4681 * cr).clamp(0.0, 1.0), (y + 1.8556 * cb).clamp(0.0, 1.0)])
        }
        _ => None,
    }
}

/// Whether [`frame_stats`] and [`ColorRegionSegmenter`] can read this frame's pixel format.
pub fn supported(f: &VideoFrame) -> bool {
    matches!(f.data, PixelData::Rgba8(_) | PixelData::Yuv8 { .. })
}

/// Measure a frame; `None` for an empty frame or a pixel format that is not read (16-bit, float).
pub fn frame_stats(f: &VideoFrame) -> Option<FrameStats> {
    let (w, h) = (f.width as usize, f.height as usize);
    if w == 0 || h == 0 || !supported(f) {
        return None;
    }
    let step = ((w * h) as f64 / MAX_SAMPLES as f64).sqrt().ceil().max(1.0) as usize;
    let mut luma = Vec::new();
    let mut sum = [0.0f64; 3];
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            let Some(c) = rgb_at(f, x, y) else { continue };
            luma.push(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]);
            for (s, v) in sum.iter_mut().zip(c) {
                *s += v as f64;
            }
        }
    }
    if luma.is_empty() {
        return None;
    }
    luma.sort_by(f32::total_cmp);
    let at = |q: f64| luma.get(((luma.len() - 1) as f64 * q).round() as usize).copied().unwrap_or(0.0);
    let n = luma.len() as f64;
    Some(FrameStats { p1: at(0.01), p99: at(0.99), median: at(0.5), mean: [(sum[0] / n) as f32, (sum[1] / n) as f32, (sum[2] / n) as f32] })
}

/// The corrections that bring a frame to a usual look: midtones near 46 % (exposure), the picture
/// using most of the range (contrast) and a neutral average colour (temperature and tint). Each
/// is damped (a correction that is too strong looks worse than none) and a small one is dropped.
pub fn corrections(s: &FrameStats) -> Corrections {
    let median = (s.median as f64).clamp(0.02, 0.98);
    let exposure = (2.2 * (0.46 / median).log2() * 0.8).clamp(-1.5, 1.5);
    let spread = (s.p99 - s.p1) as f64;
    let contrast = ((0.88 - spread) * 100.0 * 0.8).clamp(-30.0, 40.0);
    let [r, g, b] = s.mean;
    let m = (((r + g + b) / 3.0) as f64).max(0.02);
    // too warm (red above blue) is cooled with a negative temperature; too green is pushed to magenta
    let temperature = (-((r - b) as f64) / m * 100.0 * 0.8).clamp(-40.0, 40.0);
    let tint = ((g - (r + b) / 2.0) as f64 / m * 100.0 * 0.8).clamp(-40.0, 40.0);
    let tidy = |v: f64, dead: f64| if v.abs() < dead { 0.0 } else { (v * 10.0).round() / 10.0 };
    Corrections { exposure: tidy(exposure, 0.05), contrast: tidy(contrast, 3.0), temperature: tidy(temperature, 3.0), tint: tidy(tint, 3.0) }
}

// ---------------------------------------------------------------------------------------------
// Silence detection → Remove Silence
// ---------------------------------------------------------------------------------------------

/// Where the sound stays below `threshold_db` for at least `min_seconds`: sample ranges
/// `(start, end)`, each shortened by `keep_seconds` at both ends so the cut leaves a breath of
/// room. Level is measured over 10 ms windows, the mean power of all channels. A trailing partial
/// window counts.
pub fn silent_ranges(channels: &[Vec<f32>], rate: u32, threshold_db: f64, min_seconds: f64, keep_seconds: f64) -> Vec<(usize, usize)> {
    let frames = channels.iter().map(Vec::len).min().unwrap_or(0);
    if frames == 0 || rate == 0 || channels.is_empty() {
        return Vec::new();
    }
    let win = (rate as usize / 100).max(1);
    let limit = 10f64.powf(threshold_db / 10.0);
    let mut out = Vec::new();
    let mut run: Option<usize> = None;
    let keep = (keep_seconds.max(0.0) * rate as f64) as usize;
    let min = (min_seconds.max(0.0) * rate as f64) as usize;
    let flush = |start: usize, end: usize, out: &mut Vec<(usize, usize)>| {
        if end.saturating_sub(start) >= min.max(1) && end.saturating_sub(start) > 2 * keep {
            out.push((start + keep, end - keep));
        }
    };
    let mut pos = 0;
    while pos < frames {
        let end = (pos + win).min(frames);
        let power = channels.iter().map(|c| c[pos..end].iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / (end - pos) as f64).sum::<f64>() / channels.len() as f64;
        if power < limit {
            run.get_or_insert(pos);
        } else if let Some(start) = run.take() {
            flush(start, pos, &mut out);
        }
        pos = end;
    }
    if let Some(start) = run {
        flush(start, frames, &mut out);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Region growing → Magnetic Mask
// ---------------------------------------------------------------------------------------------

/// Finds the outline of what is under a click. The answer is a closed polygon in pixels of the
/// frame, or `None` when nothing stands out there.
pub trait Segmenter: Send + Sync {
    /// `seed` is the click as fractions of the frame width and height (0..1).
    fn segment(&self, frame: &VideoFrame, seed: (f64, f64)) -> Option<Vec<[f64; 2]>>;
}

/// The built-in segmenter: grows a region from the click over pixels of a similar colour, on a
/// coarse grid, and traces its outline. It needs no model and no download, and it works best on a
/// subject that differs in colour from its background; it does not know what a person is.
#[derive(Clone, Copy, Debug)]
pub struct ColorRegionSegmenter {
    /// How far a pixel's colour may be from the click's, on a 0..255 scale (Euclidean in RGB).
    pub tolerance: f32,
}

impl Default for ColorRegionSegmenter {
    fn default() -> Self {
        Self { tolerance: 46.0 }
    }
}

/// Cells across the working grid.
const GRID_W: usize = 96;

impl Segmenter for ColorRegionSegmenter {
    fn segment(&self, frame: &VideoFrame, seed: (f64, f64)) -> Option<Vec<[f64; 2]>> {
        let (w, h) = (frame.width as usize, frame.height as usize);
        if w < 8 || h < 8 || !supported(frame) || !(0.0..=1.0).contains(&seed.0) || !(0.0..=1.0).contains(&seed.1) {
            return None;
        }
        let gw = GRID_W.min(w);
        let gh = ((h * gw) / w).clamp(1, GRID_W * 4);
        let cell = |gx: usize, gy: usize| rgb_at(frame, (gx * w + w / 2) / gw.max(1), (gy * h + h / 2) / gh.max(1));
        let grid: Vec<Option<[f32; 3]>> = (0..gh).flat_map(|gy| (0..gw).map(move |gx| (gx, gy))).map(|(gx, gy)| cell(gx, gy)).collect();
        let sx = ((seed.0 * gw as f64) as usize).min(gw - 1);
        let sy = ((seed.1 * gh as f64) as usize).min(gh - 1);
        // the click's colour: the mean of the cells around it, so one noisy pixel does not decide
        let mut sum = [0.0f32; 3];
        let mut n = 0.0;
        for y in sy.saturating_sub(1)..=(sy + 1).min(gh - 1) {
            for x in sx.saturating_sub(1)..=(sx + 1).min(gw - 1) {
                if let Some(c) = grid[y * gw + x] {
                    sum.iter_mut().zip(c).for_each(|(s, v)| *s += v * 255.0);
                    n += 1.0;
                }
            }
        }
        if n == 0.0 {
            return None;
        }
        let target = [sum[0] / n, sum[1] / n, sum[2] / n];
        let near = |c: [f32; 3]| {
            let d: f32 = (0..3).map(|i| (c[i] * 255.0 - target[i]).powi(2)).sum();
            d.sqrt() <= self.tolerance
        };
        let mut inside = vec![false; gw * gh];
        let mut queue = VecDeque::from([(sx, sy)]);
        inside[sy * gw + sx] = true;
        let mut area = 1usize;
        while let Some((x, y)) = queue.pop_front() {
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= gw || ny >= gh || inside[ny * gw + nx] {
                    continue;
                }
                if grid[ny * gw + nx].is_some_and(near) {
                    inside[ny * gw + nx] = true;
                    area += 1;
                    queue.push_back((nx, ny));
                }
            }
        }
        // a click on something the size of a speck, or on (nearly) the whole picture, found nothing
        // that stands out
        if area < 6 || area * 100 > gw * gh * 85 {
            return None;
        }
        let outline = outline(&inside, gw, gh)?;
        let outline = simplify_closed(&outline, 0.9);
        (outline.len() >= 3).then(|| outline.iter().map(|p| [p[0] / gw as f64 * w as f64, p[1] / gh as f64 * h as f64]).collect())
    }
}

/// The longest outer outline of the cells set in `inside`, as corner points (x, y) of the grid.
fn outline(inside: &[bool], gw: usize, gh: usize) -> Option<Vec<[f64; 2]>> {
    let is_in = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < gw && (y as usize) < gh && inside[y as usize * gw + x as usize];
    // directed edges with the region on their right (clockwise on screen), keyed by start corner
    let mut from: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for y in 0..gh {
        for x in 0..gw {
            if !inside[y * gw + x] {
                continue;
            }
            let (xi, yi) = (x as isize, y as isize);
            if !is_in(xi, yi - 1) {
                from.entry((x, y)).or_default().push((x + 1, y));
            }
            if !is_in(xi + 1, yi) {
                from.entry((x + 1, y)).or_default().push((x + 1, y + 1));
            }
            if !is_in(xi, yi + 1) {
                from.entry((x + 1, y + 1)).or_default().push((x, y + 1));
            }
            if !is_in(xi - 1, yi) {
                from.entry((x, y + 1)).or_default().push((x, y));
            }
        }
    }
    let mut best: Vec<(usize, usize)> = Vec::new();
    let starts: Vec<(usize, usize)> = from.keys().copied().collect();
    for start in starts {
        let mut loop_pts = Vec::new();
        let mut at = start;
        loop {
            let Some(next) = from.get_mut(&at).and_then(|v| v.pop()) else { break };
            loop_pts.push(at);
            at = next;
            if at == start {
                break;
            }
            if loop_pts.len() > gw * gh * 4 {
                break;
            }
        }
        if at == start && loop_pts.len() > best.len() {
            best = loop_pts;
        }
    }
    (best.len() >= 4).then(|| best.into_iter().map(|(x, y)| [x as f64, y as f64]).collect())
}

/// Douglas-Peucker on a closed polygon: split at the two points farthest apart, simplify both
/// halves.
fn simplify_closed(pts: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> {
    let n = pts.len();
    if n < 4 {
        return pts.to_vec();
    }
    let d2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let far = (1..n).max_by(|&i, &j| d2(pts[0], pts[i]).total_cmp(&d2(pts[0], pts[j]))).unwrap_or(n / 2);
    let mut a = simplify_open(&pts[..=far], eps);
    let mut tail: Vec<[f64; 2]> = pts[far..].to_vec();
    tail.push(pts[0]);
    let b = simplify_open(&tail, eps);
    a.pop();
    a.extend(b);
    a.pop();
    a
}

fn simplify_open(pts: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let dist = |p: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len == 0.0 { ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)).sqrt() } else { ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / len }
    };
    let mut worst = (0usize, 0.0f64);
    for (i, p) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d = dist(*p);
        if d > worst.1 {
            worst = (i, d);
        }
    }
    if worst.1 <= eps {
        return vec![a, b];
    }
    let mut left = simplify_open(&pts[..=worst.0], eps);
    let right = simplify_open(&pts[worst.0..], eps);
    left.pop();
    left.extend(right);
    left
}

#[cfg(test)]
#[path = "easy_analysis_tests.rs"]
mod tests;
