//! Face brush (MagicaVoxel's "Face" shape): operates on the connected,
//! coplanar region of exposed faces around a hit voxel.

use crate::flood::{flood, Connectivity, FloodRegion, DEFAULT_MAX_VOXELS};
use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Face;
use vxid_core::voxel::{ColorIndex, Voxel, VoxelModel};

/// Options of the face region search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceOptions {
    /// Only grow through voxels of the same color as the hit voxel.
    pub same_color: bool,
    /// Safety limit on the region size.
    pub max_voxels: usize,
}

impl Default for FaceOptions {
    fn default() -> Self {
        Self {
            same_color: false,
            max_voxels: DEFAULT_MAX_VOXELS,
        }
    }
}

/// What to do with the face region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FaceAction {
    /// Attach `depth` layers on top of the region (stops per column at the
    /// first solid cell or at the bounds). `voxel = None` copies each source
    /// voxel (color and part).
    Extrude {
        /// Number of layers (0 is treated as 1).
        depth: u32,
        /// Voxel written in the new layers, `None` to copy the source voxel.
        voxel: Option<Voxel>,
    },
    /// Remove the region and `depth - 1` layers beneath it (stops per column
    /// at the first empty cell).
    Erase {
        /// Number of layers (0 is treated as 1).
        depth: u32,
    },
    /// Recolor the region (parts are kept). Color `0` is a no-op.
    Paint {
        /// New palette index.
        color: ColorIndex,
    },
}

/// Connected coplanar region of exposed `face`s containing `voxel`.
///
/// A voxel belongs to the region when it is solid, inside the model bounds,
/// lies in the same plane as `voxel` (perpendicular to the face normal), has
/// its `face` exposed (the cell in front is empty) and — with
/// [`FaceOptions::same_color`] — has the hit voxel's color. Connectivity is
/// 4-neighbour in that plane. Empty if the hit voxel itself does not qualify.
pub fn face_region(
    model: &VoxelModel,
    voxel: IVec3,
    face: Face,
    opts: &FaceOptions,
) -> FloodRegion {
    let n = face.normal();
    let seed_color = model.color(voxel);
    flood(
        voxel,
        Connectivity::Plane(face.axis()),
        opts.max_voxels,
        |q| {
            model.in_bounds(q)
                && model.is_solid(q)
                && !model.is_solid(q + n)
                && (!opts.same_color || model.color(q) == seed_color)
        },
    )
}

/// Applies `action` to the face region of (`voxel`, `face`) and returns the diff.
pub fn face_brush(
    model: &VoxelModel,
    voxel: IVec3,
    face: Face,
    action: FaceAction,
    opts: &FaceOptions,
) -> VoxelDiff {
    let region = face_region(model, voxel, face, opts);
    let n = face.normal();
    let mut diff = VoxelDiff::new();
    for &p in &region.cells {
        match action {
            FaceAction::Extrude { depth, voxel } => {
                let v = voxel.unwrap_or_else(|| model.get(p));
                if v.is_empty() {
                    continue;
                }
                for d in 1..=depth.max(1) as i32 {
                    let c = p + n * d;
                    if !model.in_bounds(c) || model.is_solid(c) {
                        break;
                    }
                    diff.record(model, c, v);
                }
            }
            FaceAction::Erase { depth } => {
                for k in 0..depth.max(1) as i32 {
                    let c = p - n * k;
                    if !model.in_bounds(c) || !model.is_solid(c) {
                        break;
                    }
                    diff.record(model, c, Voxel::EMPTY);
                }
            }
            FaceAction::Paint { color } => {
                if color != 0 {
                    diff.record(model, p, Voxel::with_part(color, model.get(p).part));
                }
            }
        }
    }
    diff
}
