//! The document aggregate.

use crate::event::DocEvent;
use glam::UVec3;
use serde::{Deserialize, Serialize};
use vxid_anim::library::AnimationLibrary;
use vxid_anim::pose::Pose;
use vxid_anim::rig::Rig;
use vxid_core::event::EventBus;
use vxid_core::palette::Palette;
use vxid_core::selection::Selection;
use vxid_core::voxel::VoxelModel;

/// Descriptive metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentMeta {
    /// Project name.
    pub name: String,
    /// Free text notes.
    #[serde(default)]
    pub notes: String,
    /// Version of Voxel-ID that last saved the file.
    #[serde(default)]
    pub app_version: String,
}

impl Default for DocumentMeta {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            notes: String::new(),
            app_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

/// A complete Voxel-ID project.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    /// Metadata.
    pub meta: DocumentMeta,
    /// The voxel volume.
    pub model: VoxelModel,
    /// Color palette.
    pub palette: Palette,
    /// Current selection (persisted like Blender does).
    #[serde(default)]
    pub selection: Selection,
    /// Bones / animated parts.
    #[serde(default)]
    pub rig: Rig,
    /// Animation clips & groups.
    #[serde(default)]
    pub library: AnimationLibrary,
    /// Pending change notifications (not persisted).
    #[serde(skip)]
    pub events: EventBus<DocEvent>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new(UVec3::splat(vxid_core::voxel::DEFAULT_DIMENSION))
    }
}

impl PartialEq for Document {
    fn eq(&self, o: &Self) -> bool {
        self.meta == o.meta
            && self.model == o.model
            && self.palette == o.palette
            && self.selection == o.selection
            && self.rig == o.rig
            && self.library == o.library
    }
}

impl Document {
    /// Empty document with the given volume size (clamped to valid bounds).
    pub fn new(size: UVec3) -> Self {
        let size = size.clamp(UVec3::ONE, UVec3::splat(vxid_core::voxel::MAX_DIMENSION));
        Self {
            meta: DocumentMeta::default(),
            model: VoxelModel::new(size).expect("size clamped"),
            palette: Palette::default(),
            selection: Selection::default(),
            rig: Rig::default(),
            library: AnimationLibrary::default(),
            events: EventBus::default(),
        }
    }

    /// Builds a document around an existing model / palette (importers).
    pub fn from_model(model: VoxelModel, palette: Palette) -> Self {
        let mut d = Self::new(model.size());
        d.model = model;
        d.palette = palette;
        d
    }

    /// Emits an event.
    #[inline]
    pub fn emit(&mut self, e: DocEvent) {
        self.events.emit(e);
    }

    /// Emits "everything changed" notifications (after load).
    pub fn notify_all(&mut self) {
        self.emit(DocEvent::ModelReplaced);
        self.emit(DocEvent::PaletteChanged);
        self.emit(DocEvent::SelectionChanged);
        self.emit(DocEvent::RigChanged);
        self.emit(DocEvent::AnimationChanged);
        self.emit(DocEvent::MetaChanged);
    }

    /// Pose of the active clip at `frame` (rest pose when no clip).
    pub fn pose_at(&self, frame: f32) -> Pose {
        self.library
            .active_clip()
            .map(|c| c.evaluate(&self.rig, frame))
            .unwrap_or_default()
    }
}
