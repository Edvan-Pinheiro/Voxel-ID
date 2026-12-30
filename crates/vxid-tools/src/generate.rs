//! Procedural shape generators.
//!
//! A [`Generator`] (Strategy pattern) produces colored cells inside a region
//! box; [`generate`] turns them into a diff on a model (clipped to the
//! bounds, optionally clearing the region first). Every parameter struct
//! implements [`Default`], and a convenience function per shape generates
//! into the whole model bounds.

use crate::brush::shapes;
use crate::rng::{hash3, unit_f32};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::{Axis, IAabb};
use vxid_core::voxel::{ColorIndex, PartId, Voxel, VoxelModel};

/// A procedural shape.
pub trait Generator {
    /// Stable identifier (e.g. `"gen.sphere"`).
    fn key(&self) -> &'static str;
    /// Colored cells of the shape fitted in `region` (non-empty box). Cells
    /// outside the region or with color `0` are ignored by [`generate`].
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)>;
}

/// Where and how a generator writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GenOptions {
    /// Target box (`None` = the whole model bounds). Clipped to the bounds.
    pub region: Option<IAabb>,
    /// Erase existing voxels of the region before generating.
    pub clear: bool,
    /// Part assigned to generated voxels.
    pub part: PartId,
}

/// Runs `generator` on `model` and returns the diff (generated cells
/// overwrite existing voxels).
pub fn generate(model: &VoxelModel, generator: &dyn Generator, opts: &GenOptions) -> VoxelDiff {
    let bounds = model.bounds();
    let region = opts.region.unwrap_or(bounds).intersect(&bounds);
    let mut diff = VoxelDiff::new();
    if region.is_empty() {
        return diff;
    }
    if opts.clear {
        for (p, _) in model.iter() {
            if region.contains(p) {
                diff.record(model, p, Voxel::EMPTY);
            }
        }
    }
    for (p, c) in generator.cells(region) {
        if c != 0 && region.contains(p) {
            diff.record(model, p, Voxel::with_part(c, opts.part));
        }
    }
    diff
}

fn colored(cells: Vec<IVec3>, color: ColorIndex) -> Vec<(IVec3, ColorIndex)> {
    cells.into_iter().map(|p| (p, color)).collect()
}

fn last(region: &IAabb) -> IVec3 {
    region.max - IVec3::ONE
}

/// Cell center relative to the region center.
fn rel_center(p: IVec3, region: &IAabb) -> Vec3 {
    p.as_vec3() + Vec3::splat(0.5) - region.center()
}

macro_rules! convenience {
    ($(#[$m:meta])* $fn_name:ident, $params:ty) => {
        $(#[$m])*
        pub fn $fn_name(model: &VoxelModel, params: &$params) -> VoxelDiff {
            generate(model, params, &GenOptions::default())
        }
    };
}

// ---------------------------------------------------------------------------
// Sphere

/// Sphere / ellipsoid inscribed in the region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SphereParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Keep only the shell.
    pub hollow: bool,
}

impl Default for SphereParams {
    fn default() -> Self {
        Self {
            color: 1,
            hollow: false,
        }
    }
}

impl Generator for SphereParams {
    fn key(&self) -> &'static str {
        "gen.sphere"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        colored(
            shapes::ellipsoid(region.min, last(&region), self.hollow),
            self.color,
        )
    }
}

convenience!(
    /// Generates a [`SphereParams`] sphere into the whole model bounds.
    sphere,
    SphereParams
);

// ---------------------------------------------------------------------------
// Cylinder

/// Cylinder inscribed in the region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CylinderParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Cylinder axis.
    pub axis: Axis,
    /// Keep only the shell (tube + caps).
    pub hollow: bool,
}

impl Default for CylinderParams {
    fn default() -> Self {
        Self {
            color: 1,
            axis: Axis::Z,
            hollow: false,
        }
    }
}

impl Generator for CylinderParams {
    fn key(&self) -> &'static str {
        "gen.cylinder"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        colored(
            shapes::cylinder(region.min, last(&region), self.axis, self.hollow),
            self.color,
        )
    }
}

convenience!(
    /// Generates a [`CylinderParams`] cylinder into the whole model bounds.
    cylinder,
    CylinderParams
);

// ---------------------------------------------------------------------------
// Cone

/// Cone: elliptic base filling the region at its minimum along `axis`, apex
/// at the maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConeParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Cone axis (apex towards +axis).
    pub axis: Axis,
}

impl Default for ConeParams {
    fn default() -> Self {
        Self {
            color: 1,
            axis: Axis::Z,
        }
    }
}

impl Generator for ConeParams {
    fn key(&self) -> &'static str {
        "gen.cone"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        let a = self.axis.index();
        let (u, v) = self.axis.others();
        let (ui, vi) = (u.index(), v.index());
        let size = region.size();
        let h = size[a] as f32;
        let (ru, rv) = (size[ui] as f32 * 0.5, size[vi] as f32 * 0.5);
        region
            .iter()
            .filter(|p| {
                let k = (p[a] - region.min[a]) as f32;
                let s = (h - k) / h;
                let q = rel_center(*p, &region);
                (q[ui] / (ru * s)).powi(2) + (q[vi] / (rv * s)).powi(2) <= 1.0 + 1e-4
            })
            .map(|p| (p, self.color))
            .collect()
    }
}

convenience!(
    /// Generates a [`ConeParams`] cone into the whole model bounds.
    cone,
    ConeParams
);

// ---------------------------------------------------------------------------
// Torus

/// Torus lying in the plane perpendicular to `axis`, fitted in the region.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TorusParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Axis of revolution.
    pub axis: Axis,
    /// Tube radius as a fraction of the outer radius (`0..1`).
    pub tube_ratio: f32,
}

impl Default for TorusParams {
    fn default() -> Self {
        Self {
            color: 1,
            axis: Axis::Z,
            tube_ratio: 0.3,
        }
    }
}

impl Generator for TorusParams {
    fn key(&self) -> &'static str {
        "gen.torus"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        let a = self.axis.index();
        let (u, v) = self.axis.others();
        let (ui, vi) = (u.index(), v.index());
        let size = region.size().as_vec3();
        let outer = size[ui].min(size[vi]) * 0.5;
        let tube = (outer * self.tube_ratio.clamp(0.01, 1.0))
            .min(size[a] * 0.5)
            .max(0.5);
        let major = (outer - tube).max(0.0);
        region
            .iter()
            .filter(|p| {
                let q = rel_center(*p, &region);
                let d = (q[ui] * q[ui] + q[vi] * q[vi]).sqrt() - major;
                d * d + q[a] * q[a] <= tube * tube + 1e-4
            })
            .map(|p| (p, self.color))
            .collect()
    }
}

convenience!(
    /// Generates a [`TorusParams`] torus into the whole model bounds.
    torus,
    TorusParams
);

// ---------------------------------------------------------------------------
// Pyramid

/// Step pyramid: the base fills the region at its minimum along `axis` and
/// each layer is inset so that the top is reached at the region maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PyramidParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Pyramid axis (apex towards +axis).
    pub axis: Axis,
}

impl Default for PyramidParams {
    fn default() -> Self {
        Self {
            color: 1,
            axis: Axis::Z,
        }
    }
}

impl Generator for PyramidParams {
    fn key(&self) -> &'static str {
        "gen.pyramid"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        let a = self.axis.index();
        let (u, v) = self.axis.others();
        let (ui, vi) = (u.index(), v.index());
        let size = region.size();
        let h = size[a].max(1);
        // Number of distinct layers the base can shrink through.
        let steps = (size[ui].min(size[vi]) + 1) / 2;
        let lastp = last(&region);
        region
            .iter()
            .filter(|p| {
                let k = p[a] - region.min[a];
                let inset = k * steps / h;
                [ui, vi]
                    .iter()
                    .all(|&i| p[i] >= region.min[i] + inset && p[i] <= lastp[i] - inset)
            })
            .map(|p| (p, self.color))
            .collect()
    }
}

convenience!(
    /// Generates a [`PyramidParams`] pyramid into the whole model bounds.
    pyramid,
    PyramidParams
);

// ---------------------------------------------------------------------------
// Menger sponge

/// Menger sponge: the largest cube fitting the region (centered), subdivided
/// `level` times (level 0 = full cube, level 1 = 20 cells of 27…).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MengerParams {
    /// Palette index.
    pub color: ColorIndex,
    /// Recursion level (clamped to 6).
    pub level: u32,
}

impl Default for MengerParams {
    fn default() -> Self {
        Self { color: 1, level: 2 }
    }
}

/// `true` if the lattice cell `m` (in `[0, 3^level)³`) is solid.
fn menger_solid(m: IVec3, level: u32) -> bool {
    let (mut x, mut y, mut z) = (m.x, m.y, m.z);
    for _ in 0..level {
        let ones = (x % 3 == 1) as u8 + (y % 3 == 1) as u8 + (z % 3 == 1) as u8;
        if ones >= 2 {
            return false;
        }
        x /= 3;
        y /= 3;
        z /= 3;
    }
    true
}

impl Generator for MengerParams {
    fn key(&self) -> &'static str {
        "gen.menger"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        let level = self.level.min(6);
        let n = 3i64.pow(level);
        let size = region.size();
        let side = size.min_element();
        let min = region.min + (size - IVec3::splat(side)) / 2;
        let cube = IAabb::new(min, min + IVec3::splat(side));
        cube.iter()
            .filter(|p| {
                let l = *p - min;
                let m = IVec3::new(
                    (l.x as i64 * n / side as i64) as i32,
                    (l.y as i64 * n / side as i64) as i32,
                    (l.z as i64 * n / side as i64) as i32,
                );
                menger_solid(m, level)
            })
            .map(|p| (p, self.color))
            .collect()
    }
}

convenience!(
    /// Generates a [`MengerParams`] sponge into the whole model bounds.
    menger,
    MengerParams
);

// ---------------------------------------------------------------------------
// Terrain

/// A terrain color band: voxels whose relative height is `<= up_to` use `color`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainBand {
    /// Upper relative height (`0..=1`) of the band.
    pub up_to: f32,
    /// Palette index.
    pub color: ColorIndex,
}

/// Heightmap terrain (Z up) from seeded fractal value noise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainParams {
    /// Seed (same seed → same terrain).
    pub seed: u64,
    /// Size of the largest features in voxels.
    pub feature_size: f32,
    /// Number of noise octaves.
    pub octaves: u32,
    /// Amplitude multiplier between octaves.
    pub persistence: f32,
    /// Minimum column height as a fraction of the region height.
    pub min_height: f32,
    /// Maximum column height as a fraction of the region height.
    pub max_height: f32,
    /// Color bands by relative height, sorted by `up_to` (the last band is
    /// used above every threshold). Empty → color 1.
    pub bands: Vec<TerrainBand>,
}

impl Default for TerrainParams {
    fn default() -> Self {
        Self {
            seed: 1,
            feature_size: 16.0,
            octaves: 4,
            persistence: 0.5,
            min_height: 0.1,
            max_height: 0.9,
            bands: vec![
                TerrainBand {
                    up_to: 0.2,
                    color: 1,
                }, // sand / water
                TerrainBand {
                    up_to: 0.5,
                    color: 2,
                }, // grass
                TerrainBand {
                    up_to: 0.8,
                    color: 3,
                }, // rock
                TerrainBand {
                    up_to: 1.0,
                    color: 4,
                }, // snow
            ],
        }
    }
}

impl TerrainParams {
    /// Smooth value noise in `[0, 1)` at a 2D point for one octave.
    fn value_noise(&self, x: f32, y: f32, octave: u32) -> f32 {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (ix, iy) = (x0 as i32, y0 as i32);
        let lattice =
            |dx: i32, dy: i32| unit_f32(hash3(ix + dx, iy + dy, octave as i32, self.seed));
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let (sx, sy) = (smooth(fx), smooth(fy));
        let a = lattice(0, 0) + (lattice(1, 0) - lattice(0, 0)) * sx;
        let b = lattice(0, 1) + (lattice(1, 1) - lattice(0, 1)) * sx;
        a + (b - a) * sy
    }

    /// Fractal (fBm) noise in `[0, 1)`.
    pub fn height_at(&self, x: i32, y: i32) -> f32 {
        let mut freq = 1.0 / self.feature_size.max(1e-3);
        let mut amp = 1.0;
        let (mut sum, mut norm) = (0.0, 0.0);
        for o in 0..self.octaves.max(1) {
            sum += amp * self.value_noise(x as f32 * freq, y as f32 * freq, o);
            norm += amp;
            amp *= self.persistence;
            freq *= 2.0;
        }
        (sum / norm).clamp(0.0, 0.999_999)
    }

    fn band_color(&self, rel: f32) -> ColorIndex {
        self.bands
            .iter()
            .find(|b| rel <= b.up_to)
            .or(self.bands.last())
            .map_or(1, |b| b.color)
    }
}

impl Generator for TerrainParams {
    fn key(&self) -> &'static str {
        "gen.terrain"
    }
    fn cells(&self, region: IAabb) -> Vec<(IVec3, ColorIndex)> {
        let size = region.size();
        let sz = size.z as f32;
        let (lo, hi) = (
            self.min_height.clamp(0.0, 1.0),
            self.max_height.clamp(0.0, 1.0),
        );
        let mut out = Vec::new();
        for y in region.min.y..region.max.y {
            for x in region.min.x..region.max.x {
                let n = self.height_at(x - region.min.x, y - region.min.y);
                let rel = lo + (hi - lo) * n;
                let h = ((rel * sz).round() as i32).clamp(1, size.z);
                for k in 0..h {
                    let c = self.band_color((k as f32 + 0.5) / sz);
                    out.push((IVec3::new(x, y, region.min.z + k), c));
                }
            }
        }
        out
    }
}

/// Generates a [`TerrainParams`] terrain into the whole model bounds.
pub fn terrain(model: &VoxelModel, params: &TerrainParams) -> VoxelDiff {
    generate(model, params, &GenOptions::default())
}

/// Distinct positions of a generator's output (handy for tests / previews).
pub fn positions(generator: &dyn Generator, region: IAabb) -> FxHashSet<IVec3> {
    generator
        .cells(region)
        .into_iter()
        .filter(|(p, c)| *c != 0 && region.contains(*p))
        .map(|(p, _)| p)
        .collect()
}
