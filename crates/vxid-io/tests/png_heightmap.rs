//! Importing PNG images in `PngMode::Heightmap`.

use glam::{IVec3, UVec3};
use image::{ImageEncoder, RgbaImage};
use vxid_io::{import, FormatId, ImportOptions, PngMode};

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
fn heightmap_columns_scale_with_luminance() {
    // 4x1 strip: black (opaque), mid-gray, white, transparent.
    let png = encode_png(
        4,
        1,
        &[
            [0, 0, 0, 255],
            [128, 128, 128, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 0],
        ],
    );
    let opts = ImportOptions::default().with_png_mode(PngMode::Heightmap { max_height: 10 });
    let doc = import(FormatId::Png, &png, &opts).unwrap();
    assert_eq!(doc.model.size(), UVec3::new(4, 1, 10));

    let col_height = |x: i32| {
        (0..10)
            .filter(|&z| !doc.model.get(IVec3::new(x, 0, z)).is_empty())
            .count()
    };
    // Opaque black pixel still gets at least 1 voxel.
    assert_eq!(col_height(0), 1);
    // Mid-gray (~50% luminance) -> 5 voxels.
    assert_eq!(col_height(1), 5);
    // White -> full 10 voxels.
    assert_eq!(col_height(2), 10);
    // Transparent -> 0 voxels.
    assert_eq!(col_height(3), 0);
}
