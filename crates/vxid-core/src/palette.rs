//! 256-entry color palette with per-entry materials.
//!
//! Index `0` is reserved for *empty* (it is never rendered). This mirrors the
//! MagicaVoxel model where voxels store a palette index instead of a color.

use serde::{Deserialize, Serialize};

/// 8-bit sRGB color with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

impl Rgba {
    /// Opaque color.
    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Color with alpha.
    #[inline]
    #[allow(clippy::self_named_constructors)]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Builds from a MagicaVoxel `0xAABBGGRR` word.
    #[inline]
    pub const fn from_abgr(v: u32) -> Self {
        Self {
            r: (v & 0xff) as u8,
            g: ((v >> 8) & 0xff) as u8,
            b: ((v >> 16) & 0xff) as u8,
            a: ((v >> 24) & 0xff) as u8,
        }
    }

    /// As `[r, g, b, a]`.
    #[inline]
    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Linear-ish float color in `[0,1]` (sRGB values, not linearized).
    #[inline]
    pub fn to_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// sRGB → linear conversion of the RGB channels.
    pub fn to_linear(self) -> [f32; 4] {
        fn lin(c: u8) -> f32 {
            let c = c as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        [lin(self.r), lin(self.g), lin(self.b), self.a as f32 / 255.0]
    }

    /// Builds an opaque color from HSV (`h` in degrees, `s`/`v` in `[0,1]`).
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(360.0) / 60.0;
        let c = v * s;
        let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        let q = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Self::rgb(q(r), q(g), q(b))
    }

    /// Converts to HSV (`h` in degrees, `s`/`v` in `[0,1]`).
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let [r, g, b, _] = self.to_f32();
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        let s = if max == 0.0 { 0.0 } else { d / max };
        (h, s, max)
    }

    /// Squared euclidean distance in RGB space (for nearest-color search).
    #[inline]
    pub fn dist2(self, o: Rgba) -> u32 {
        let dr = self.r as i32 - o.r as i32;
        let dg = self.g as i32 - o.g as i32;
        let db = self.b as i32 - o.b as i32;
        (dr * dr * 3 + dg * dg * 4 + db * db * 2) as u32
    }
}

/// Rendering behaviour of a palette entry (subset of MagicaVoxel's `MATL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MaterialKind {
    /// Plain lambertian surface.
    #[default]
    Diffuse,
    /// Metallic surface.
    Metal,
    /// Transparent / refractive.
    Glass,
    /// Light emitting.
    Emissive,
}

/// Material parameters of a palette entry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Kind.
    pub kind: MaterialKind,
    /// Roughness `[0,1]`.
    pub roughness: f32,
    /// Metalness `[0,1]`.
    pub metalness: f32,
    /// Emission strength `[0, ∞)`.
    pub emission: f32,
    /// Transparency `[0,1]`.
    pub transparency: f32,
    /// Index of refraction (glass).
    pub ior: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            kind: MaterialKind::Diffuse,
            roughness: 0.8,
            metalness: 0.0,
            emission: 0.0,
            transparency: 0.0,
            ior: 1.3,
        }
    }
}

/// A 256-color palette plus materials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    colors: Vec<Rgba>,
    materials: Vec<Material>,
    /// Optional per-entry names (e.g. "skin", "metal").
    #[serde(default)]
    pub names: Vec<String>,
}

impl Default for Palette {
    fn default() -> Self {
        Self::voxel_id_default()
    }
}

impl Palette {
    /// Number of entries.
    pub const LEN: usize = 256;

    /// Builds a palette from 256 colors (index 0 is forced transparent).
    pub fn from_colors(mut colors: Vec<Rgba>) -> Self {
        colors.resize(Self::LEN, Rgba::rgb(0, 0, 0));
        colors[0] = Rgba::rgba(0, 0, 0, 0);
        Self {
            colors,
            materials: vec![Material::default(); Self::LEN],
            names: Vec::new(),
        }
    }

    /// The classic MagicaVoxel default palette (as documented in the `.vox` spec).
    ///
    /// Layout: index 0 empty, 1..=215 a 6×6×6 color cube (without black),
    /// then 10-step ramps of red, green, blue and gray.
    pub fn magicavoxel_default() -> Self {
        const STEPS: [u8; 6] = [0xff, 0xcc, 0x99, 0x66, 0x33, 0x00];
        const RAMP: [u8; 10] = [0xee, 0xdd, 0xbb, 0xaa, 0x88, 0x77, 0x55, 0x44, 0x22, 0x11];
        let mut c = Vec::with_capacity(256);
        c.push(Rgba::rgba(0, 0, 0, 0));
        for r in STEPS {
            for g in STEPS {
                for b in STEPS {
                    if (r, g, b) != (0, 0, 0) {
                        c.push(Rgba::rgb(r, g, b));
                    }
                }
            }
        }
        for v in RAMP {
            c.push(Rgba::rgb(v, 0, 0));
        }
        for v in RAMP {
            c.push(Rgba::rgb(0, v, 0));
        }
        for v in RAMP {
            c.push(Rgba::rgb(0, 0, v));
        }
        for v in RAMP {
            c.push(Rgba::rgb(v, v, v));
        }
        Self::from_colors(c)
    }

    /// Voxel-ID's default palette: 8 columns × 32 rows arranged for the UI grid.
    ///
    /// * Row 0: empty + 7 grays (white → dark)
    /// * Rows 1..=26: hue rows, each from light to dark
    /// * Rows 27..=29: skin / earth tones
    /// * Rows 30..=31: extra grays + accent colors (cyan / orange)
    pub fn voxel_id_default() -> Self {
        let mut c = Vec::with_capacity(256);
        c.push(Rgba::rgba(0, 0, 0, 0));
        for i in 0..7 {
            let v = 1.0 - i as f32 / 6.0 * 0.85;
            c.push(Rgba::from_hsv(0.0, 0.0, v));
        }
        for row in 0..26 {
            let hue = row as f32 / 26.0 * 360.0;
            for col in 0..8 {
                let t = col as f32 / 7.0;
                let s = 0.25 + 0.65 * t.min(0.6) / 0.6;
                let v = 1.0 - 0.7 * t;
                c.push(Rgba::from_hsv(hue, s.min(0.95), v));
            }
        }
        // Skin & earth tones.
        let earth = [(25.0, 0.25), (28.0, 0.45), (22.0, 0.65)];
        for (h, s) in earth {
            for col in 0..8 {
                let v = 1.0 - 0.75 * col as f32 / 7.0;
                c.push(Rgba::from_hsv(h, s, v));
            }
        }
        // Extra neutral grays.
        for i in 0..8 {
            let v = 0.95 - i as f32 / 7.0 * 0.9;
            c.push(Rgba::from_hsv(210.0, 0.06, v));
        }
        // Accents: cyan & orange ramps (brand colors).
        for i in 0..4 {
            c.push(Rgba::from_hsv(190.0, 0.75, 1.0 - i as f32 * 0.2));
        }
        for i in 0..4 {
            c.push(Rgba::from_hsv(30.0, 0.82, 1.0 - i as f32 * 0.2));
        }
        Self::from_colors(c)
    }

    /// Color of entry `i`.
    #[inline]
    pub fn color(&self, i: u8) -> Rgba {
        self.colors[i as usize]
    }

    /// Replaces the color of entry `i` (entry 0 is immutable).
    pub fn set_color(&mut self, i: u8, c: Rgba) {
        if i != 0 {
            self.colors[i as usize] = c;
        }
    }

    /// Material of entry `i`.
    #[inline]
    pub fn material(&self, i: u8) -> &Material {
        &self.materials[i as usize]
    }

    /// Mutable material of entry `i`.
    #[inline]
    pub fn material_mut(&mut self, i: u8) -> &mut Material {
        &mut self.materials[i as usize]
    }

    /// All 256 colors.
    #[inline]
    pub fn colors(&self) -> &[Rgba] {
        &self.colors
    }

    /// All 256 materials.
    #[inline]
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Colors as a tightly packed RGBA8 byte array (for GPU upload).
    pub fn to_rgba8(&self) -> Vec<u8> {
        self.colors.iter().flat_map(|c| c.to_array()).collect()
    }

    /// Finds the closest non-empty entry to `c`.
    pub fn nearest(&self, c: Rgba) -> u8 {
        (1..=255u8)
            .min_by_key(|&i| self.colors[i as usize].dist2(c))
            .unwrap_or(1)
    }

    /// Exact match lookup (ignores entry 0).
    pub fn find_exact(&self, c: Rgba) -> Option<u8> {
        (1..=255u8).find(|&i| {
            let p = self.colors[i as usize];
            p.r == c.r && p.g == c.g && p.b == c.b
        })
    }

    /// Swaps two entries (used by palette reordering).
    pub fn swap(&mut self, a: u8, b: u8) {
        if a != 0 && b != 0 {
            self.colors.swap(a as usize, b as usize);
            self.materials.swap(a as usize, b as usize);
        }
    }
}
