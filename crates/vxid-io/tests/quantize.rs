//! Color quantization (median cut) and palette building.

use vxid_core::palette::Rgba;
use vxid_io::quantize::{build_palette, histogram, median_cut, nearest_index, MAX_PALETTE_COLORS};

#[test]
fn exact_when_within_max_palette_colors() {
    let colors: Vec<Rgba> = (0..100u8).map(|i| Rgba::rgb(i * 2, i, 255 - i)).collect();
    let built = build_palette(colors.iter().copied());
    assert_eq!(built.count, 100);
    for (i, c) in colors.iter().enumerate() {
        let idx = built.lookup[&[c.r, c.g, c.b]];
        assert_eq!(idx, (i + 1) as u8);
        assert_eq!(built.palette.color(idx), *c);
    }
}

#[test]
fn median_cut_reduces_large_color_set_to_255_entries() {
    // 1000 distinct RGB colors across the cube.
    let mut colors = Vec::with_capacity(1000);
    for r in 0..10u8 {
        for g in 0..10u8 {
            for b in 0..10u8 {
                colors.push(Rgba::rgb(r * 25, g * 25, b * 25));
            }
        }
    }
    let built = build_palette(colors.iter().copied());
    assert_eq!(built.count, MAX_PALETTE_COLORS);
    assert_eq!(built.lookup.len(), 1000);
    for c in &colors {
        let idx = built.lookup[&[c.r, c.g, c.b]];
        assert!((1..=255).contains(&idx));
    }
}

#[test]
fn median_cut_separates_distant_color_clusters() {
    let mut input = Vec::new();
    for i in 0..20u8 {
        input.push((Rgba::rgb(240 + (i % 10), i % 5, i % 5), 20));
        input.push((Rgba::rgb(i % 5, 240 + (i % 10), i % 5), 10));
        input.push((Rgba::rgb(i % 5, i % 5, 240 + (i % 10)), 10));
    }
    let reps = median_cut(&input, 3);
    assert_eq!(reps.len(), 3);
    // One representative near red, one near green, one near blue.
    assert!(reps.iter().any(|c| c.r > 230 && c.g < 20 && c.b < 20));
    assert!(reps.iter().any(|c| c.g > 230 && c.r < 20 && c.b < 20));
    assert!(reps.iter().any(|c| c.b > 230 && c.r < 20 && c.g < 20));

    let hist = histogram([Rgba::rgb(1, 2, 3), Rgba::rgb(1, 2, 3), Rgba::rgb(9, 8, 7)]);
    assert_eq!(hist, vec![(Rgba::rgb(1, 2, 3), 2), (Rgba::rgb(9, 8, 7), 1)]);
    assert_eq!(
        nearest_index(&reps, Rgba::rgb(255, 0, 0)).map(|i| reps[i].r > 230),
        Some(true)
    );
}
