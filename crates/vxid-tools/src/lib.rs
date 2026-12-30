//! # vxid-tools
//!
//! Editing tools of **Voxel-ID**, modelled after MagicaVoxel's brush and edit
//! panels. The crate is a pure, headless library (no GUI / GPU dependency).
//!
//! **Tools never mutate the document.** They read a [`VoxelModel`] (plus
//! parameters) and return:
//!
//! * a [`VoxelDiff`] (brushes, generators, clipboard paste / cut), or
//! * a [`VoxelMask`] (selection tools), or
//! * an [`ops::OpResult`] (edit operations, which may also resize the model
//!   or move the selection).
//!
//! The document layer applies the result through an undoable command, so every
//! tool is undoable for free (`diff.revert(model)` restores the original).
//!
//! | Module        | Responsibility                                                    |
//! |---------------|-------------------------------------------------------------------|
//! | [`brush`]     | brush modes / shapes, rasterizers, mirror, face brush, flood fill |
//! | [`select`]    | box select, magic wand, by color / part, grow / shrink            |
//! | [`ops`]       | "Edit" panel operations (flip, rotate, shift, scale, hollow…)     |
//! | [`generate`]  | procedural shape generators (sphere, torus, Menger, terrain…)     |
//! | [`clipboard`] | copy / cut / paste with flip & rotate                             |
//! | [`flood`]     | generic bounded flood-fill (BFS) used by several tools            |
//! | [`geom`]      | integer geometry helpers (90° rotations, flips, neighbourhoods)   |
//! | [`rng`]       | tiny deterministic PRNG / hashing (no `rand` dependency)          |
//!
//! Coordinate convention: **Z is up**, model bounds are `[0, size)`.
//!
//! [`VoxelModel`]: vxid_core::voxel::VoxelModel
//! [`VoxelDiff`]: vxid_core::diff::VoxelDiff
//! [`VoxelMask`]: vxid_core::voxel::VoxelMask

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod brush;
pub mod clipboard;
pub mod flood;
pub mod generate;
pub mod geom;
pub mod ops;
pub mod rng;
pub mod select;

/// Convenient glob import: `use vxid_tools::prelude::*;`.
pub mod prelude {
    pub use crate::brush::shapes;
    pub use crate::brush::{
        face_brush, face_region, fill_region, flood_fill, stroke, stroke_into, Brush, BrushHit,
        BrushMode, BrushShape, FaceAction, FaceOptions, FillOptions, Mirror,
    };
    pub use crate::clipboard::{Clipboard, PasteMode};
    pub use crate::flood::{Connectivity, FloodRegion, DEFAULT_MAX_VOXELS};
    pub use crate::generate::{
        ConeParams, CylinderParams, GenOptions, Generator, MengerParams, PyramidParams,
        SphereParams, TerrainBand, TerrainParams, TorusParams,
    };
    pub use crate::geom::Rotation;
    pub use crate::ops::{EditOp, NoiseParams, OpResult, ScaleFactor, Scope};
    pub use crate::select::{SelectTool, WandOptions};
}
