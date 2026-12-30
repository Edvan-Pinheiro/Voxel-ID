//! Chunked greedy meshing with ambient occlusion.

use glam::IVec3;
use vxid_core::math::{Axis, Face};
use vxid_core::voxel::{ColorIndex, PartId, VoxelModel, CHUNK_SIZE};

/// Which voxels to mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PartFilter {
    /// Every voxel; any solid neighbour hides a face.
    #[default]
    All,
    /// Only voxels of one part; only neighbours of the *same* part hide faces.
    Only(PartId),
}

impl PartFilter {
    #[inline]
    fn accepts(self, part: PartId) -> bool {
        match self {
            PartFilter::All => true,
            PartFilter::Only(p) => p == part,
        }
    }
}

/// Meshing options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshOptions {
    /// Compute per-vertex ambient occlusion.
    pub ambient_occlusion: bool,
    /// Merge coplanar faces into larger quads.
    pub greedy: bool,
}

impl Default for MeshOptions {
    fn default() -> Self {
        Self {
            ambient_occlusion: true,
            greedy: true,
        }
    }
}

/// An axis-aligned quad in voxel space.
///
/// Corners are counter-clockwise when looking at the face from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Quad {
    /// Facing direction.
    pub face: Face,
    /// Palette index.
    pub color: ColorIndex,
    /// Corner positions (integer voxel-grid coordinates).
    pub corners: [IVec3; 4],
    /// Ambient occlusion per corner: `0` = fully occluded … `3` = open.
    pub ao: [u8; 4],
}

impl Quad {
    /// `true` if the quad should be split along the 1–3 diagonal instead of
    /// 0–2 to avoid AO interpolation artifacts.
    #[inline]
    pub fn flip_diagonal(&self) -> bool {
        (self.ao[0] as u16 + self.ao[2] as u16) < (self.ao[1] as u16 + self.ao[3] as u16)
    }

    /// Triangle indices (relative to the 4 corners).
    #[inline]
    pub fn triangle_indices(&self) -> [u32; 6] {
        if self.flip_diagonal() {
            [1, 2, 3, 1, 3, 0]
        } else {
            [0, 1, 2, 0, 2, 3]
        }
    }
}

const PAD: i32 = CHUNK_SIZE + 2;
const PAD_USIZE: usize = PAD as usize;
const PAD_VOL: usize = PAD_USIZE * PAD_USIZE * PAD_USIZE;

/// Reusable scratch state for zero-allocation chunk meshing across frames and parts.
#[derive(Debug)]
pub struct ChunkMesher {
    cells: Vec<(ColorIndex, PartId)>,
    mask: Vec<Option<(ColorIndex, [u8; 4])>>,
    origin: IVec3,
}

impl Default for ChunkMesher {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkMesher {
    /// Allocates reusable scratch buffers for chunk meshing.
    pub fn new() -> Self {
        let n = CHUNK_SIZE as usize;
        Self {
            cells: vec![(0u8, 0u16); PAD_VOL],
            mask: vec![None; n * n],
            origin: IVec3::ZERO,
        }
    }

    /// Loads chunk `key` and its 1-voxel border directly from allocated chunks
    /// (at most 27 chunk lookups instead of 5,832 per-voxel HashMap lookups).
    pub fn load_chunk(&mut self, model: &VoxelModel, key: IVec3) -> bool {
        let Some(center) = model.chunk(key) else {
            return false;
        };
        if center.is_empty() {
            return false;
        }
        self.origin = key * CHUNK_SIZE - IVec3::ONE;
        self.cells.fill((0u8, 0u16));

        // 1. Fast bulk copy of the center 16x16x16 chunk.
        let colors = center.colors();
        let parts = center.parts();
        let s = CHUNK_SIZE as usize;
        for z in 0..s {
            let z_src = z << 8;
            let z_dst = (z + 1) * PAD_USIZE * PAD_USIZE;
            for y in 0..s {
                let row_src = z_src | (y << 4);
                let row_dst = z_dst + (y + 1) * PAD_USIZE + 1;
                if let Some(p_slice) = parts {
                    for x in 0..s {
                        let c = colors[row_src + x];
                        if c != 0 {
                            self.cells[row_dst + x] = (c, p_slice[row_src + x]);
                        }
                    }
                } else {
                    for x in 0..s {
                        let c = colors[row_src + x];
                        if c != 0 {
                            self.cells[row_dst + x] = (c, 0);
                        }
                    }
                }
            }
        }

        // 2. Copy only the 1-voxel border from allocated neighbour chunks.
        for dz in -1..=1i32 {
            let (z_src_range, z_dst_base): (std::ops::Range<usize>, usize) = match dz {
                -1 => (s - 1..s, 0),
                0 => (0..s, 1),
                _ => (0..1, s + 1),
            };
            for dy in -1..=1i32 {
                let (y_src_range, y_dst_base): (std::ops::Range<usize>, usize) = match dy {
                    -1 => (s - 1..s, 0),
                    0 => (0..s, 1),
                    _ => (0..1, s + 1),
                };
                for dx in -1..=1i32 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let Some(nb) = model.chunk(key + IVec3::new(dx, dy, dz)) else {
                        continue;
                    };
                    if nb.is_empty() {
                        continue;
                    }
                    let (x_src_range, x_dst_base): (std::ops::Range<usize>, usize) = match dx {
                        -1 => (s - 1..s, 0),
                        0 => (0..s, 1),
                        _ => (0..1, s + 1),
                    };
                    let nb_colors = nb.colors();
                    let nb_parts = nb.parts();
                    for (zi, sz) in z_src_range.clone().enumerate() {
                        let z_off = (z_dst_base + zi) * PAD_USIZE * PAD_USIZE;
                        let sz_off = sz << 8;
                        for (yi, sy) in y_src_range.clone().enumerate() {
                            let y_off = z_off + (y_dst_base + yi) * PAD_USIZE;
                            let sy_off = sz_off | (sy << 4);
                            for (xi, sx) in x_src_range.clone().enumerate() {
                                let idx = sy_off + sx;
                                let c = nb_colors[idx];
                                if c != 0 {
                                    let p = nb_parts.map_or(0, |ps| ps[idx]);
                                    self.cells[y_off + x_dst_base + xi] = (c, p);
                                }
                            }
                        }
                    }
                }
            }
        }
        true
    }

    /// Meshes the currently loaded chunk for `filter` into `out` (appending).
    pub fn mesh_loaded(&mut self, filter: PartFilter, opts: MeshOptions, out: &mut Vec<Quad>) {
        let base = self.origin + IVec3::ONE;
        let cells = &self.cells;
        let solid_for = |l: IVec3, part: PartId| -> bool {
            let p = l + IVec3::ONE;
            let (c, pt) = cells[(p.x + PAD * (p.y + PAD * p.z)) as usize];
            c != 0
                && match filter {
                    PartFilter::All => true,
                    PartFilter::Only(_) => pt == part,
                }
        };

        let n = CHUNK_SIZE as usize;
        for face in Face::ALL {
            let d = face.axis();
            let (ua, va) = d.others();
            let normal = face.normal();
            for slice in 0..CHUNK_SIZE {
                // 1. Build the face mask for this slice.
                let mut any = false;
                for v in 0..CHUNK_SIZE {
                    for u in 0..CHUNK_SIZE {
                        let l = compose(d, ua, va, slice, u, v);
                        let p_idx = l + IVec3::ONE;
                        let (c, part) =
                            cells[(p_idx.x + PAD * (p_idx.y + PAD * p_idx.z)) as usize];
                        let entry =
                            if c != 0 && filter.accepts(part) && !solid_for(l + normal, part) {
                                let ao = if opts.ambient_occlusion {
                                    corner_ao(&solid_for, l + normal, ua, va, part)
                                } else {
                                    [3; 4]
                                };
                                any = true;
                                Some((c, ao))
                            } else {
                                None
                            };
                        self.mask[(u + v * CHUNK_SIZE) as usize] = entry;
                    }
                }
                if !any {
                    continue;
                }
                // 2. Greedy merge into rectangles.
                for v in 0..n {
                    let mut u = 0;
                    while u < n {
                        let Some(entry) = self.mask[u + v * n] else {
                            u += 1;
                            continue;
                        };
                        let mut w = 1;
                        if opts.greedy {
                            while u + w < n && self.mask[u + w + v * n] == Some(entry) {
                                w += 1;
                            }
                        }
                        let mut h = 1;
                        if opts.greedy {
                            'grow: while v + h < n {
                                for k in 0..w {
                                    if self.mask[u + k + (v + h) * n] != Some(entry) {
                                        break 'grow;
                                    }
                                }
                                h += 1;
                            }
                        }
                        for dv in 0..h {
                            for du in 0..w {
                                self.mask[u + du + (v + dv) * n] = None;
                            }
                        }
                        out.push(make_quad(
                            face, base, d, ua, va, slice, u as i32, v as i32, w as i32, h as i32,
                            entry.0, entry.1,
                        ));
                        u += w;
                    }
                }
            }
        }
    }
}

/// Meshes one chunk into `out` (appending).
pub fn mesh_chunk(
    model: &VoxelModel,
    key: IVec3,
    filter: PartFilter,
    opts: MeshOptions,
    out: &mut Vec<Quad>,
) {
    let mut mesher = ChunkMesher::new();
    if mesher.load_chunk(model, key) {
        mesher.mesh_loaded(filter, opts, out);
    }
}

/// Meshes every chunk of the model.
pub fn mesh_model(model: &VoxelModel, filter: PartFilter, opts: MeshOptions) -> Vec<Quad> {
    let mut keys: Vec<IVec3> = model.chunk_keys().collect();
    keys.sort_by_key(|k| (k.z, k.y, k.x)); // deterministic output
    let mut out = Vec::new();
    let mut mesher = ChunkMesher::new();
    for k in keys {
        if mesher.load_chunk(model, k) {
            mesher.mesh_loaded(filter, opts, &mut out);
        }
    }
    out
}

#[inline]
fn compose(d: Axis, ua: Axis, va: Axis, s: i32, u: i32, v: i32) -> IVec3 {
    let mut p = IVec3::ZERO;
    p[d.index()] = s;
    p[ua.index()] = u;
    p[va.index()] = v;
    p
}

/// AO of the 4 corners of a face whose outside neighbour cell is `out_cell`.
/// Corner order matches [`make_quad`]: (u0,v0) (u1,v0) (u1,v1) (u0,v1).
fn corner_ao(
    solid: &impl Fn(IVec3, PartId) -> bool,
    out_cell: IVec3,
    ua: Axis,
    va: Axis,
    part: PartId,
) -> [u8; 4] {
    let du = ua.unit();
    let dv = va.unit();
    let s = |o: IVec3| solid(out_cell + o, part) as u8;
    let ao = |side1: u8, side2: u8, corner: u8| -> u8 {
        if side1 == 1 && side2 == 1 {
            0
        } else {
            3 - (side1 + side2 + corner)
        }
    };
    let (um, up, vm, vp) = (s(-du), s(du), s(-dv), s(dv));
    [
        ao(um, vm, s(-du - dv)),
        ao(up, vm, s(du - dv)),
        ao(up, vp, s(du + dv)),
        ao(um, vp, s(-du + dv)),
    ]
}

#[allow(clippy::too_many_arguments)]
fn make_quad(
    face: Face,
    base: IVec3,
    d: Axis,
    ua: Axis,
    va: Axis,
    slice: i32,
    u: i32,
    v: i32,
    w: i32,
    h: i32,
    color: ColorIndex,
    ao: [u8; 4],
) -> Quad {
    let plane = if face.is_positive() { slice + 1 } else { slice };
    let c = |uu: i32, vv: i32| base + compose(d, ua, va, plane, uu, vv);
    let mut corners = [c(u, v), c(u + w, v), c(u + w, v + h), c(u, v + h)];
    let mut ao = ao;
    if !face.is_positive() {
        // Reverse winding so the quad faces outward.
        corners.swap(1, 3);
        ao.swap(1, 3);
    }
    Quad {
        face,
        color,
        corners,
        ao,
    }
}
