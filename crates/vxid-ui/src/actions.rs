//! Unidirectional UI commands ([`Action`]) emitted by panels, menus, viewport
//! interactions, and keyboard shortcuts.

use glam::{UVec3, Vec3};
use vxid_anim::channel::ChannelGroup;
use vxid_anim::easing::{Easing, Interpolation};
use vxid_anim::fcurve::HandleType;
use vxid_anim::player::LoopMode;
use vxid_anim::pose::BonePose;
use vxid_anim::{BoneId, ClipId, GroupId};
use vxid_core::math::Axis;
use vxid_core::palette::{Material, Rgba};
use vxid_core::voxel::PartId;
use vxid_i18n::Language;
use vxid_io::FormatId;
use vxid_render::ViewPreset;
use vxid_tools::brush::{BrushMode, BrushShape};
use vxid_tools::ops::EditOp;
use vxid_widgets::Accent;

use crate::demo::ExampleModel;
use crate::state::{GeneratorKind, MobileDrawer, NavPreset, PoseGizmoMode, ToolKind, Workspace};

/// An intention emitted by the UI and dispatched centrally on [`crate::EditorState`].
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    // --- Project & Files ---
    /// Creates a new empty project of the given volume dimensions.
    NewProject {
        /// Volume dimensions (`X`, `Y`, `Z`).
        size: UVec3,
    },
    /// Loads the built-in rigged robot demo scene (`"Bot-01"`).
    LoadDemoScene,
    /// Loads one of the 6 built-in rigged & animated example models and starts playback.
    LoadExample(ExampleModel),
    /// Exports a studio-rendered PBR PNG image (or multi-frame animated sprite-sheet PNG).
    ExportRenderedPng {
        /// If `true`, renders every frame of the active animation clip into a horizontal sprite-sheet PNG.
        sprite_sheet: bool,
    },
    /// Opens a file dialog (or web import modal) to open a `.vxid` project.
    OpenProjectDialog,
    /// Saves the current project (or opens Save As if untitled).
    SaveProject,
    /// Opens a Save As dialog for `.vxid`.
    SaveProjectAsDialog,
    /// Opens an import file dialog for `format`.
    ImportDialog(FormatId),
    /// Opens an export file dialog for `format`.
    ExportDialog(FormatId),
    /// Imports raw bytes of `format` into the current session.
    ImportBytes {
        /// File format.
        format: FormatId,
        /// Display name or file stem.
        name: String,
        /// Raw file payload.
        bytes: Vec<u8>,
    },
    /// Exports the current document into `EditorState::last_exported_files` in memory.
    ExportToMemory(FormatId),

    // --- History & Clipboard ---
    /// Reverts the last undoable command.
    Undo,
    /// Re-applies the last undone command.
    Redo,
    /// Copies the selection (or whole model if empty) to the clipboard.
    Copy,
    /// Cuts the selection (or whole model if empty) to the clipboard.
    Cut,
    /// Pastes the clipboard contents into the model.
    Paste,
    /// Deletes the selected voxels (or active keyframe in Animate workspace).
    DeleteSelection,

    // --- Workspace & Preferences ---
    /// Switches the active workspace (`Model` / `Animate`).
    SetWorkspace(Workspace),
    /// Selects the active viewport tool.
    SetTool(ToolKind),
    /// Sets the brush mode (`Attach` / `Erase` / `Paint`).
    SetBrushMode(BrushMode),
    /// Sets the brush shape (`Voxel`, `Line`, `Box`, `Sphere`, `Circle`, `Face`, `Fill`).
    SetBrushShape(BrushShape),
    /// Toggles real-time brush mirroring along `axis`.
    ToggleMirror(Axis),
    /// Sets whether geometric brushes create hollow shells.
    SetBrushHollow(bool),
    /// Selects the active palette color index (`1..=255`).
    SetActiveColor(u8),
    /// Modifies the RGBA color of palette slot `index`.
    SetColorRgba {
        /// Palette slot (`1..=255`).
        index: u8,
        /// New RGBA color.
        color: Rgba,
        /// Whether continuous drags should merge into one undo step.
        mergeable: bool,
    },
    /// Modifies the PBR material of palette slot `index`.
    SetMaterial {
        /// Palette slot (`1..=255`).
        index: u8,
        /// New material parameters.
        material: Material,
        /// Whether continuous slider drags should merge into one undo step.
        mergeable: bool,
    },
    /// Resets the palette to the default 256-color Voxel-ID palette.
    ResetPalette,
    /// Sorts the palette entries by hue and luminance.
    SortPalette,
    /// Changes the interface language immediately.
    SetLanguage(Language),
    /// Changes the interface accent color (`Cyan` or `Orange`).
    SetAccent(Accent),
    /// Changes the 3D viewport mouse navigation preset (`Blender` or `MagicaVoxel`).
    SetNavPreset(NavPreset),
    /// Toggles the Preferences / Settings window.
    ToggleSettingsWindow,
    /// Toggles the Keyboard Shortcuts reference window.
    ToggleShortcutsWindow,
    /// Toggles the About Voxel-ID window.
    ToggleAboutWindow,
    /// Restores all user preferences to their defaults.
    RestoreDefaultSettings,
    /// Selects the active bottom drawer in compact (`Phone` / `Tablet`) layout.
    SetMobileDrawer(MobileDrawer),

    // --- Viewport & Camera ---
    /// Smoothly orbits the camera to a preset angle.
    SetViewPreset(ViewPreset),
    /// Toggles perspective / orthographic camera projection.
    ToggleOrtho,
    /// Frames the entire model volume in the viewport.
    FrameAll,
    /// Resets the camera to its default isometric angle and distance.
    ResetCamera,
    /// Toggles the infinite ground grid (`Z = 0`).
    ToggleGrid,
    /// Toggles the `[0, size)` volume bounds wireframe box.
    ToggleBounds,
    /// Toggles per-voxel wireframe edges.
    ToggleWireframe,
    /// Toggles bone & pivot overlays in the viewport.
    ToggleShowBones,
    /// Toggles per-vertex ambient occlusion.
    ToggleAmbientOcclusion,

    // --- Selection ---
    /// Selects all solid voxels in bounds.
    SelectAll,
    /// Clears the voxel selection.
    SelectNone,
    /// Inverts the voxel selection within solid voxels.
    SelectInvert,
    /// Grows the selection by one 6-connected ring.
    SelectGrow,
    /// Shrinks the selection by one 6-connected ring.
    SelectShrink,
    /// Selects all voxels matching the given palette index.
    SelectByColor(u8),
    /// Selects all voxels belonging to the given part id.
    SelectByPart(PartId),

    // --- Volume Edit Operations & Procedural Generators ---
    /// Resizes the editable voxel volume without scaling voxels.
    ResizeModel(UVec3),
    /// Executes a MagicaVoxel-style volume or selection edit operation.
    RunEditOp(EditOp),
    /// Runs a procedural shape generator using the current generator settings.
    RunGenerator(GeneratorKind),

    // --- Rig & Bones ---
    /// Selects a bone in the rig (or `None` to select the static body).
    SelectBone(Option<BoneId>),
    /// Turns the currently selected voxels into a new animated part (`BoneKind::Part`).
    CreatePartFromSelection,
    /// Assigns the currently selected voxels to `part` (`0` = static body).
    AssignSelectionToPart(PartId),
    /// Adds a helper control point bone (`BoneKind::Helper`).
    AddHelperBone,
    /// Deletes a bone and returns its voxels to its parent / static body.
    DeleteBone(BoneId),
    /// Automatically computes bone hierarchy and contact-surface pivots.
    AutoRig,
    /// Renames a bone.
    RenameBone(BoneId, String),
    /// Changes the parent of a bone (checked against cycles).
    SetBoneParent(BoneId, Option<BoneId>),
    /// Sets the anchor pivot point of a bone in model voxel space.
    SetBonePivot {
        /// Target bone.
        bone: BoneId,
        /// New pivot coordinates.
        pivot: Vec3,
        /// Merge continuous drags in history.
        mergeable: bool,
    },
    /// Toggles visibility of a bone's voxels.
    ToggleBoneVisible(BoneId),
    /// Toggles pose lock on a bone.
    ToggleBoneLocked(BoneId),
    /// Resets the current interactive pose back to rest.
    ResetPose,
    /// Sets the active pose transform gizmo mode (`Translate`, `Rotate`, `Scale`).
    SetPoseGizmoMode(PoseGizmoMode),
    /// Updates the local pose of `bone` (and auto-keys if `auto_key` or `key_group` is set).
    SetBonePose {
        /// Target bone.
        bone: BoneId,
        /// New bone local pose.
        pose: BonePose,
        /// Optional channel group to key immediately.
        key_group: Option<ChannelGroup>,
    },

    // --- Animation Timeline & Library ---
    /// Toggles playback of the active clip or group.
    PlayPause,
    /// Stops playback and rewinds to the start frame.
    StopPlayback,
    /// Steps forward or backward by whole frames.
    StepFrame(i32),
    /// Jumps to the start frame of the active clip.
    JumpToStart,
    /// Jumps to the end frame of the active clip.
    JumpToEnd,
    /// Scrubs the playhead to `frame`.
    SeekFrame(f32),
    /// Sets the playback loop mode (`ClipDefault`, `Once`, `Loop`, `PingPong`).
    SetLoopMode(LoopMode),
    /// Sets the playback speed multiplier.
    SetPlaybackSpeed(f32),
    /// Inserts keyframes for `Location`, `Rotation`, and `Scale` on the selected bone at the current frame.
    InsertKeyframe,
    /// Inserts keyframes for a single [`ChannelGroup`] on `bone` at the current frame.
    InsertChannelGroupKey(BoneId, ChannelGroup),
    /// Deletes keyframes at the current frame for the selected bone (or all bones if none selected).
    DeleteKeyframe,
    /// Deletes all currently selected keyframes in the timeline dope sheet.
    DeleteSelectedKeyframes,
    /// Moves keyframes on `bone` (`None` = all bones) from `from_frame` to `to_frame`.
    MoveKeyframes {
        /// Restricted bone, or `None` for all bones.
        bone: Option<BoneId>,
        /// Original frame.
        from_frame: f32,
        /// Destination frame.
        to_frame: f32,
    },
    /// Moves a batch of selected `(bone, frame)` keyframes by `delta_frames`.
    MoveSelectedKeyframes {
        /// Frame offset to apply.
        delta_frames: i32,
    },
    /// Sets the interpolation mode on keys at the current frame (and as default for new keys).
    SetKeyInterpolation(Interpolation),
    /// Sets the easing mode on keys at the current frame (and as default for new keys).
    SetKeyEasing(Easing),
    /// Sets the Bézier handle type on keys at the current frame (and as default for new keys).
    SetKeyHandleType(HandleType),
    /// Creates a new animation clip in the library.
    CreateClip,
    /// Duplicates an existing animation clip.
    DuplicateClip(ClipId),
    /// Deletes an animation clip.
    DeleteClip(ClipId),
    /// Renames an animation clip.
    RenameClip(ClipId, String),
    /// Makes `clip` the active clip in the timeline.
    SelectClip(ClipId),
    /// Selects `clip` and starts playing it immediately.
    PlayClip(ClipId),
    /// Assigns `clip` to `group` (`None` = ungrouped).
    MoveClipToGroup(ClipId, Option<GroupId>),
    /// Updates playback settings (`start`, `end`, `fps`, `looping`) of `clip`.
    SetClipSettings {
        /// Target clip.
        clip: ClipId,
        /// Start frame.
        start: i32,
        /// End frame.
        end: i32,
        /// Frames per second.
        fps: f32,
        /// Default looping flag.
        looping: bool,
    },
    /// Creates a new animation group (folder / playlist).
    CreateGroup,
    /// Renames an animation group.
    RenameGroup(GroupId, String),
    /// Deletes an animation group (keeping its clips ungrouped).
    DeleteGroup(GroupId),
    /// Plays all clips in `group` sequentially as a playlist.
    PlayGroup(GroupId),
}
