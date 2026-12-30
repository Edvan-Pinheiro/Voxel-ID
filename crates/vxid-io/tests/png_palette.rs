//! Importing a PNG as a palette and exporting a 256×1 palette PNG.

use image::{ImageEncoder, RgbaImage};
use vxid_core::palette::{Palette, Rgba};
use vxid_doc::Document;
use vxid_io::{
    export, import, palette_from_png, palette_to_png, ExportOptions, FormatId, ImportOptions,
    PngMode,
};

fn encode_png(w: u32, h: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let raw: Vec<u8> = pixels.iter().flat_map(|p| *p).collect();
    let img = RgbaImage::from_raw(w, h, raw).unwrap();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

#[test]
fn palette_to_png_is_256x1_and_roundtrips() {
    let mut pal = Palette::default();
    for i in 1..=255u8 {
        pal.set_color(i, Rgba::rgba(i, 255 - i, i.wrapping_mul(3), 255));
    }
    let bytes = palette_to_png(&pal).unwrap();
    let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
    assert_eq!((img.width(), img.height()), (256, 1));
    assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 0]);

    let back = palette_from_png(&bytes).unwrap();
    assert_eq!(back.colors(), pal.colors());
}

#[test]
fn export_and_import_png_palette_mode() {
    let mut doc = Document::default();
    doc.palette.set_color(1, Rgba::rgb(12, 34, 56));
    doc.palette.set_color(200, Rgba::rgb(210, 110, 10));

    let files = export(
        FormatId::Png,
        &doc,
        &ExportOptions::default().with_base_name("pal"),
    )
    .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "pal.png");

    let imported = import(
        FormatId::Png,
        &files[0].bytes,
        &ImportOptions::default().with_png_mode(PngMode::Palette),
    )
    .unwrap();
    assert!(imported.model.is_empty());
    assert_eq!(imported.palette.color(1), Rgba::rgb(12, 34, 56));
    assert_eq!(imported.palette.color(200), Rgba::rgb(210, 110, 10));
}

#[test]
fn magicavoxel_256px_strip_with_opaque_pixel_zero_shifts_by_one() {
    let mut px = [[0u8, 0, 0, 255]; 256];
    px[0] = [11, 22, 33, 255];
    px[254] = [44, 55, 66, 255];
    let png = encode_png(16, 16, &px);
    let pal = palette_from_png(&png).unwrap();
    assert_eq!(pal.color(0), Rgba::rgba(0, 0, 0, 0));
    assert_eq!(pal.color(1), Rgba::rgb(11, 22, 33));
    assert_eq!(pal.color(255), Rgba::rgb(44, 55, 66));
}

#[test]
fn arbitrary_image_extracts_distinct_colors_into_palette() {
    let png = encode_png(
        3,
        1,
        &[[250, 10, 20, 255], [10, 250, 20, 255], [250, 10, 20, 255]],
    );
    let pal = palette_from_png(&png).unwrap();
    assert_eq!(pal.color(1), Rgba::rgb(250, 10, 20));
    assert_eq!(pal.color(2), Rgba::rgb(10, 250, 20));
}
