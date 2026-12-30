//! Palette tests.

use vxid_core::palette::{Palette, Rgba};

#[test]
fn magicavoxel_default_layout() {
    let p = Palette::magicavoxel_default();
    assert_eq!(p.colors().len(), 256);
    assert_eq!(p.color(0).a, 0);
    // Values from the official spec's default_palette (ABGR words).
    assert_eq!(p.color(1), Rgba::from_abgr(0xffffffff));
    assert_eq!(p.color(2), Rgba::from_abgr(0xffccffff));
    assert_eq!(p.color(7), Rgba::from_abgr(0xffffccff));
    assert_eq!(p.color(216), Rgba::from_abgr(0xff0000ee));
    assert_eq!(p.color(255), Rgba::from_abgr(0xff111111));
}

#[test]
fn voxel_id_default_is_full() {
    let p = Palette::voxel_id_default();
    assert_eq!(p.colors().len(), 256);
    assert!(p.colors()[1..].iter().all(|c| c.a == 255));
}

#[test]
fn hsv_roundtrip() {
    for &(h, s, v) in &[
        (0.0, 1.0, 1.0),
        (120.0, 0.5, 0.8),
        (240.0, 0.25, 0.4),
        (300.0, 1.0, 0.5),
    ] {
        let c = Rgba::from_hsv(h, s, v);
        let (h2, s2, v2) = c.to_hsv();
        assert!((h - h2).abs() < 2.0, "{h} vs {h2}");
        assert!((s - s2).abs() < 0.02);
        assert!((v - v2).abs() < 0.02);
    }
}

#[test]
fn nearest_and_exact() {
    let mut p = Palette::magicavoxel_default();
    p.set_color(10, Rgba::rgb(12, 34, 56));
    assert_eq!(p.find_exact(Rgba::rgb(12, 34, 56)), Some(10));
    assert_eq!(p.nearest(Rgba::rgb(13, 34, 55)), 10);
    p.set_color(0, Rgba::rgb(1, 1, 1));
    assert_eq!(p.color(0).a, 0, "entry 0 is immutable");
}

#[test]
fn rgba8_upload_size() {
    assert_eq!(Palette::default().to_rgba8().len(), 1024);
}
