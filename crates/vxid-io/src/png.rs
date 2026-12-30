//! PNG import (image → voxels, heightmaps, palettes) and palette PNG export.

use crate::error::{IoError, IoResult};
use crate::options::{ColorMapping, ExportOptions, ImportOptions, PngMode, PngPlane};
use crate::quantize::{build_palette, histogram, median_cut, MAX_PALETTE_COLORS};
use crate::registry::{ExportFile, Exporter, Importer};
use glam::{IVec3, UVec3};
use image::{ImageEncoder, RgbaImage};
use rustc_hash::FxHashMap;
use vxid_core::palette::{Palette, Rgba};
use vxid_core::voxel::{Voxel, VoxelModel, MAX_DIMENSION};
use vxid_doc::Document;

const FMT: &str = "png";

fn decode(bytes: &[u8]) -> IoResult<RgbaImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?;
    let img = img.to_rgba8();
    if img.width() == 0 || img.height() == 0 {
        return Err(IoError::invalid(FMT, "empty image"));
    }
    Ok(img)
}

/// Encodes RGBA8 pixels as PNG.
pub(crate) fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> IoResult<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out).write_image(
        rgba,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(out)
}

/// Encodes a palette as a 256×1 RGBA PNG: pixel `i` = palette entry `i`
/// (pixel 0 is the transparent *empty* entry). This is also the texture used
/// by the glTF / OBJ palette-texture exports.
pub fn palette_to_png(palette: &Palette) -> IoResult<Vec<u8>> {
    let mut rgba = palette.to_rgba8();
    rgba.resize(256 * 4, 0);
    encode_rgba(256, 1, &rgba)
}

/// Reads a palette from a PNG.
///
/// * Images with exactly 256 pixels are read entry by entry in row-major
///   order. If pixel 0 is fully transparent the layout of
///   [`palette_to_png`] is assumed (pixel `i` → index `i`); otherwise the
///   MagicaVoxel layout (pixel `i` → index `i + 1`).
/// * Any other image is reduced to its distinct opaque colors (alpha ≥ 128),
///   in first-appearance order, median-cut quantized to 255 if needed.
///   Unused entries are black.
pub fn palette_from_png(bytes: &[u8]) -> IoResult<Palette> {
    palette_from_image(&decode(bytes)?, 128)
}

fn palette_from_image(img: &RgbaImage, alpha_threshold: u8) -> IoResult<Palette> {
    let px: Vec<Rgba> = img
        .pixels()
        .map(|p| Rgba::rgba(p[0], p[1], p[2], p[3]))
        .collect();
    if px.len() == 256 {
        let colors = if px[0].a == 0 {
            px
        } else {
            let mut c = Vec::with_capacity(256);
            c.push(Rgba::rgba(0, 0, 0, 0));
            c.extend_from_slice(&px[..255]);
            c
        };
        return Ok(Palette::from_colors(colors));
    }
    let hist = histogram(px.into_iter().filter(|c| c.a >= alpha_threshold.max(1)));
    if hist.is_empty() {
        return Err(IoError::invalid(FMT, "image has no opaque pixel"));
    }
    let mut colors = vec![Rgba::rgba(0, 0, 0, 0)];
    colors.extend(median_cut(&hist, MAX_PALETTE_COLORS));
    Ok(Palette::from_colors(colors))
}

/// Maps pixel colors to palette indices according to a [`ColorMapping`].
struct Mapper {
    palette: Palette,
    mode: ColorMapping,
    cache: FxHashMap<[u8; 3], Option<u8>>,
}

impl Mapper {
    fn new(img: &RgbaImage, opts: &ImportOptions) -> Self {
        let threshold = opts.png_alpha_threshold;
        let (palette, cache) = match opts.png_color_mapping {
            ColorMapping::BuildPalette => {
                let built = build_palette(
                    img.pixels()
                        .filter(|p| p[3] >= threshold && p[3] > 0)
                        .map(|p| Rgba::rgb(p[0], p[1], p[2])),
                );
                let cache = built
                    .lookup
                    .into_iter()
                    .map(|(k, v)| (k, Some(v)))
                    .collect();
                (built.palette, cache)
            }
            _ => (
                opts.png_palette.clone().unwrap_or_default(),
                FxHashMap::default(),
            ),
        };
        Self {
            palette,
            mode: opts.png_color_mapping,
            cache,
        }
    }

    fn map(&mut self, c: Rgba) -> Option<u8> {
        let key = [c.r, c.g, c.b];
        if let Some(v) = self.cache.get(&key) {
            return *v;
        }
        let v = match self.mode {
            ColorMapping::Exact => self.palette.find_exact(c),
            ColorMapping::Nearest | ColorMapping::BuildPalette => Some(self.palette.nearest(c)),
        };
        self.cache.insert(key, v);
        v
    }
}

/// Builds a document from PNG bytes (see [`ImportOptions::png_mode`]).
pub fn import_png(bytes: &[u8], opts: &ImportOptions) -> IoResult<Document> {
    let img = decode(bytes)?;
    let w = img.width().min(MAX_DIMENSION);
    let h = img.height().min(MAX_DIMENSION);
    let clamp = |v: u32| v.clamp(1, MAX_DIMENSION);
    let size = match opts.png_mode {
        PngMode::Flat {
            plane: PngPlane::Front,
            thickness,
        } => UVec3::new(w, clamp(thickness), h),
        PngMode::Flat {
            plane: PngPlane::Floor,
            thickness,
        } => UVec3::new(w, h, clamp(thickness)),
        PngMode::Heightmap { max_height } => UVec3::new(w, h, clamp(max_height)),
        PngMode::Palette => {
            return Ok(Document {
                palette: palette_from_image(&img, opts.png_alpha_threshold)?,
                ..Document::default()
            });
        }
    };
    if img.width() > MAX_DIMENSION || img.height() > MAX_DIMENSION {
        log::warn!("png: image larger than {MAX_DIMENSION}px, cropping");
    }
    let mut mapper = Mapper::new(&img, opts);
    let mut model = VoxelModel::new(size).map_err(|e| IoError::invalid(FMT, e.to_string()))?;
    let threshold = opts.png_alpha_threshold;
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            if p[3] < threshold || p[3] == 0 {
                continue;
            }
            let c = Rgba::rgb(p[0], p[1], p[2]);
            let Some(index) = mapper.map(c) else { continue };
            let (xi, row_up) = (x as i32, (h - 1 - y) as i32);
            match opts.png_mode {
                PngMode::Flat { plane, .. } => {
                    let depth = match plane {
                        PngPlane::Front => size.y,
                        PngPlane::Floor => size.z,
                    } as i32;
                    for d in 0..depth {
                        let pos = match plane {
                            PngPlane::Front => IVec3::new(xi, d, row_up),
                            PngPlane::Floor => IVec3::new(xi, row_up, d),
                        };
                        model.set(pos, Voxel::new(index));
                    }
                }
                PngMode::Heightmap { .. } => {
                    let lum =
                        (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
                    let height = ((lum * size.z as f32).round() as u32).clamp(1, size.z) as i32;
                    for z in 0..height {
                        model.set(IVec3::new(xi, row_up, z), Voxel::new(index));
                    }
                }
                PngMode::Palette => {}
            }
        }
    }
    Ok(Document::from_model(model, mapper.palette))
}

/// Strategy object registered for [`crate::FormatId::Png`].
pub(crate) struct PngFormat;

impl Importer for PngFormat {
    fn import(&self, bytes: &[u8], opts: &ImportOptions) -> IoResult<Document> {
        import_png(bytes, opts)
    }
}

impl Exporter for PngFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.png", opts.file_stem()),
            palette_to_png(&doc.palette)?,
            "image/png",
        )])
    }
}
