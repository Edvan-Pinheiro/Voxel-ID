//! Color quantization (median cut) and palette building.
//!
//! Used by the PNG importer when an image has more distinct colors than the
//! 255 usable palette entries.

use rustc_hash::FxHashMap;
use vxid_core::palette::{Palette, Rgba};

/// Number of usable palette entries (index 0 is reserved for *empty*).
pub const MAX_PALETTE_COLORS: usize = 255;

/// Reduces a color histogram to at most `max_colors` representative colors
/// with the median-cut algorithm.
///
/// * If the histogram already has ≤ `max_colors` entries, the colors are
///   returned unchanged (in input order).
/// * Otherwise the box with the widest channel range is repeatedly split at
///   its population-weighted median; each final box contributes its
///   population-weighted average color.
///
/// The result is deterministic for a given input order. Alpha is ignored
/// (output colors are opaque).
pub fn median_cut(histogram: &[(Rgba, u32)], max_colors: usize) -> Vec<Rgba> {
    let max_colors = max_colors.max(1);
    let entries: Vec<(Rgba, u32)> = histogram.iter().filter(|(_, n)| *n > 0).copied().collect();
    if entries.len() <= max_colors {
        return entries
            .into_iter()
            .map(|(c, _)| Rgba::rgb(c.r, c.g, c.b))
            .collect();
    }
    let mut boxes: Vec<Vec<(Rgba, u32)>> = vec![entries];
    while boxes.len() < max_colors {
        // Pick the splittable box with the widest range (ties: larger population).
        let mut best: Option<(usize, usize, u64)> = None; // (box, channel, score)
        for (i, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            let (ch, range) = widest_channel(b);
            if range == 0 {
                continue;
            }
            let pop: u64 = b.iter().map(|(_, n)| *n as u64).sum();
            let score = (range as u64) << 40 | pop.min((1 << 40) - 1);
            if best.is_none_or(|(_, _, s)| score > s) {
                best = Some((i, ch, score));
            }
        }
        let Some((i, ch, _)) = best else { break };
        let mut b = boxes.swap_remove(i);
        b.sort_by_key(|(c, _)| channel(*c, ch));
        let total: u64 = b.iter().map(|(_, n)| *n as u64).sum();
        let mut acc = 0u64;
        let mut cut = 1;
        for (k, (_, n)) in b.iter().enumerate() {
            acc += *n as u64;
            if acc * 2 >= total {
                cut = (k + 1).clamp(1, b.len() - 1);
                break;
            }
        }
        let hi = b.split_off(cut);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes.iter().map(|b| average(b)).collect()
}

fn channel(c: Rgba, ch: usize) -> u8 {
    match ch {
        0 => c.r,
        1 => c.g,
        _ => c.b,
    }
}

fn widest_channel(b: &[(Rgba, u32)]) -> (usize, u8) {
    let mut best = (0, 0u8);
    for ch in 0..3 {
        let (mut lo, mut hi) = (255u8, 0u8);
        for (c, _) in b {
            let v = channel(*c, ch);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let r = hi.saturating_sub(lo);
        if r > best.1 {
            best = (ch, r);
        }
    }
    best
}

fn average(b: &[(Rgba, u32)]) -> Rgba {
    let (mut r, mut g, mut bl, mut n) = (0u64, 0u64, 0u64, 0u64);
    for (c, w) in b {
        let w = *w as u64;
        r += c.r as u64 * w;
        g += c.g as u64 * w;
        bl += c.b as u64 * w;
        n += w;
    }
    let n = n.max(1);
    let q = |v: u64| ((v + n / 2) / n).min(255) as u8;
    Rgba::rgb(q(r), q(g), q(bl))
}

/// Index of the color of `colors` closest to `c` (perceptually weighted RGB distance).
pub fn nearest_index(colors: &[Rgba], c: Rgba) -> Option<usize> {
    colors
        .iter()
        .enumerate()
        .min_by_key(|(_, p)| p.dist2(c))
        .map(|(i, _)| i)
}

/// Histogram of opaque RGB colors in first-appearance order.
pub fn histogram(colors: impl IntoIterator<Item = Rgba>) -> Vec<(Rgba, u32)> {
    let mut index: FxHashMap<[u8; 3], usize> = FxHashMap::default();
    let mut out: Vec<(Rgba, u32)> = Vec::new();
    for c in colors {
        let key = [c.r, c.g, c.b];
        match index.get(&key) {
            Some(&i) => out[i].1 += 1,
            None => {
                index.insert(key, out.len());
                out.push((Rgba::rgb(c.r, c.g, c.b), 1));
            }
        }
    }
    out
}

/// A palette built from image colors plus the color → index lookup.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltPalette {
    /// The palette (entries after the built colors are black).
    pub palette: Palette,
    /// Number of entries used (`1..=count`).
    pub count: usize,
    /// RGB → palette index for every input color.
    pub lookup: FxHashMap<[u8; 3], u8>,
}

/// Builds a palette from colors: exact when there are ≤ 255 distinct colors,
/// median-cut quantized otherwise. Every input color is mapped in `lookup`.
pub fn build_palette(colors: impl IntoIterator<Item = Rgba>) -> BuiltPalette {
    let hist = histogram(colors);
    let reps = median_cut(&hist, MAX_PALETTE_COLORS);
    let mut all = Vec::with_capacity(256);
    all.push(Rgba::rgba(0, 0, 0, 0));
    all.extend(reps.iter().copied());
    let palette = Palette::from_colors(all);
    let mut lookup = FxHashMap::default();
    for (c, _) in &hist {
        let i = nearest_index(&reps, *c).unwrap_or(0);
        lookup.insert([c.r, c.g, c.b], (i + 1) as u8);
    }
    BuiltPalette {
        palette,
        count: reps.len(),
        lookup,
    }
}
