//! Importing PNG images in `PngMode::Flat` (Front and Floor planes, thickness, color mapping).

use glam::{IVec3, UVec3};
use image::{ImageEncoder, RgbaImage};
use vxid_core::palette::{Palette, Rgba};
use vxid_io::{import, ColorMapping, FormatId, ImportOptions, PngMode, PngPlane};

fn encode_png(w: u32, h: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    assert_eq!(pixels.len(), (w * h) as usize);
    let raw: Vec<u8> = pixels.iter().flat_map(|p| *p).collect();
    let img = RgbaImage::from_raw(w, h, raw).unwrap();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

#[test]
fn flat_front_extrudes_along_y_and_flips_image_rows_to_z_up() {
    // 2x2 image:
    // top-left (0,0) = red, top-right (1,0) = transparent
    // bottom-left (0,1) = transparent, bottom-right (1,1) = blue
    let png = encode_png(
        2,
        2,
        &[
            [255, 0, 0, 255],
            [0, 0, 0, 0],
            [0, 0, 0, 64],
            [0, 0, 255, 255],
        ],
    );
    let opts = ImportOptions::default().with_png_mode(PngMode::Flat {
        plane: PngPlane::Front,
        thickness: 3,
    });
    let doc = import(FormatId::Png, &png, &opts).unwrap();
    assert_eq!(doc.model.size(), UVec3::new(2, 3, 2));
    assert_eq!(doc.model.len(), 6);

    // Top-left (x=0, y_img=0 -> z=1) extruded along y=0..3.
    let c_top_left = doc.model.get(IVec3::new(0, 0, 1)).color;
    assert_ne!(c_top_left, 0);
    assert_eq!(doc.palette.color(c_top_left), Rgba::rgb(255, 0, 0));
    for y in 0..3 {
        assert_eq!(doc.model.get(IVec3::new(0, y, 1)).color, c_top_left);
    }

    // Bottom-right (x=1, y_img=1 -> z=0) extruded along y=0..3.
    let c_bot_right = doc.model.get(IVec3::new(1, 0, 0)).color;
    assert_eq!(doc.palette.color(c_bot_right), Rgba::rgb(0, 0, 255));
    for y in 0..3 {
        assert_eq!(doc.model.get(IVec3::new(1, y, 0)).color, c_bot_right);
    }
}

#[test]
fn flat_floor_extrudes_along_z() {
    let png = encode_png(3, 2, &[[10, 200, 30, 255]; 6]);
    let opts = ImportOptions::default().with_png_mode(PngMode::Flat {
        plane: PngPlane::Floor,
        thickness: 4,
    });
    let doc = import(FormatId::Png, &png, &opts).unwrap();
    assert_eq!(doc.model.size(), UVec3::new(3, 2, 4));
    assert_eq!(doc.model.len(), 3 * 2 * 4);
}

#[test]
fn exact_and_nearest_color_mapping_against_custom_palette() {
    let mut pal = Palette::from_colors(vec![Rgba::rgba(0, 0, 0, 0); 256]);
    pal.set_color(5, Rgba::rgb(100, 100, 100));
    pal.set_color(9, Rgba::rgb(200, 10, 10));

    let png = encode_png(2, 1, &[[100, 100, 100, 255], [198, 12, 9, 255]]);

    // Exact: only the first pixel matches.
    let exact = import(
        FormatId::Png,
        &png,
        &ImportOptions::default()
            .with_png_color_mapping(ColorMapping::Exact)
            .with_png_palette(pal.clone()),
    )
    .unwrap();
    assert_eq!(exact.model.get(IVec3::new(0, 0, 0)).color, 5);
    assert!(exact.model.get(IVec3::new(1, 0, 0)).is_empty());

    // Nearest: second pixel snaps to entry 9.
    let nearest = import(
        FormatId::Png,
        &png,
        &ImportOptions::default()
            .with_png_color_mapping(ColorMapping::Nearest)
            .with_png_palette(pal),
    )
    .unwrap();
    assert_eq!(nearest.model.get(IVec3::new(0, 0, 0)).color, 5);
    assert_eq!(nearest.model.get(IVec3::new(1, 0, 0)).color, 9);
}
