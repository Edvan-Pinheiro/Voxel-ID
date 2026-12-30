//! # vxid-io
//!
//! Import / export for **Voxel-ID**. A pure, headless library with a
//! **byte-based API** — it never touches the filesystem, so it works the same
//! natively and in the browser (WASM). Callers (native file dialogs, web
//! downloads…) only move bytes around.
//!
//! | Format | Import | Export | Animation | Module |
//! |---|:-:|:-:|:-:|---|
//! | `.vxid` native project (zlib + bincode, versioned) | ✔ | ✔ | ✔ | [`project`] |
//! | `.vox` MagicaVoxel (scene graph, materials, layers) | ✔ | ✔ | baked frames | [`vox`] |
//! | `.png` image → voxels / heightmap / palette; palette export | ✔ | ✔ | | [`png`] |
//! | `.glb` / `.gltf` glTF 2.0 (nodes per bone, animation per clip) | | ✔ | ✔ | [`gltf`] |
//! | `.usda` OpenUSD ASCII (xform time samples) | | ✔ | ✔ | [`usd`] |
//! | `.obj` + `.mtl` + palette PNG | | ✔ | | [`obj`] |
//! | `.ply` binary / ASCII | | ✔ | | [`ply`] |
//!
//! ## Design
//!
//! * **Registry** — [`formats()`] lists every [`FormatInfo`] (drives menus and
//!   file dialogs); [`format_for_extension`] maps extensions to [`FormatId`]s.
//! * **Strategy** — each format implements internal `Importer` / `Exporter`
//!   traits; [`import`] and [`export`] dispatch on the [`FormatId`].
//! * **Builder** — [`ImportOptions`] / [`ExportOptions`] with `with_*` methods.
//!
//! ```
//! use vxid_io::{export, import, ExportOptions, FormatId, ImportOptions};
//! use vxid_doc::Document;
//!
//! let mut doc = Document::default();
//! doc.model.set(glam::IVec3::new(1, 2, 3), vxid_core::voxel::Voxel::new(7));
//! let files = export(FormatId::Vox, &doc, &ExportOptions::default()).unwrap();
//! assert_eq!(files[0].name, "model.vox");
//! let back = import(FormatId::Vox, &files[0].bytes, &ImportOptions::default()).unwrap();
//! assert_eq!(back.model.get(glam::IVec3::new(1, 2, 3)).color, 7);
//! ```
//!
//! Coordinates are Z-up voxel units everywhere inside Voxel-ID; exporters
//! convert to the target conventions (glTF Y-up meters, USD `metersPerUnit`…).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod anim_util;
mod bin;
mod error;
mod options;
mod registry;
mod scene;

pub mod bake;
pub mod gltf;
pub mod obj;
pub mod ply;
pub mod png;
pub mod project;
pub mod quantize;
pub mod usd;
pub mod vox;

pub use error::{IoError, IoResult};
pub use options::{
    AnimationSelection, ColorMapping, ExportOptions, ImportOptions, MaterialMode, PivotMode,
    PngMode, PngPlane,
};
pub use png::{palette_from_png, palette_to_png};
pub use project::{load_project, save_project, PROJECT_MAGIC, PROJECT_VERSION};
pub use registry::{
    export, format_for_extension, format_for_file_name, formats, import, ExportFile, FormatId,
    FormatInfo,
};
