//! Central editor state ([`EditorState`]), user preferences ([`Settings`]),
//! tool definitions ([`ToolKind`]), and action dispatch.

use std::path::PathBuf;

use glam::{IVec3, UVec3, Vec3};
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use vxid_anim::channel::{Channel, ChannelGroup};
use vxid_anim::easing::{Easing, Interpolation};
use vxid_anim::fcurve::HandleType;
use vxid_anim::player::{PlaybackTarget, Player};
use vxid_anim::pose::{BonePose, Pose};
use vxid_anim::rig::BoneKind;
use vxid_anim::{BoneId, ClipId, GroupId};
use vxid_core::command::HistoryConfig;
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Axis;
use vxid_core::palette::Palette;
use vxid_core::selection::{SelectMode, Selection};
use vxid_core::voxel::raycast::RayHit;
use vxid_core::voxel::PartId;
use vxid_doc::{DocEvent, Document, Session};
use vxid_i18n::{set_language, t, Language};
use vxid_io::{
    export, import, load_project, save_project, ExportFile, ExportOptions, FormatId, ImportOptions,
};
use vxid_render::{OrbitCamera, RenderStats, ViewPreset};
use vxid_tools::brush::{Brush, BrushHit, BrushMode, BrushShape};
use vxid_tools::clipboard::{Clipboard, PasteMode};
use vxid_tools::generate::{
    self, ConeParams, CylinderParams, GenOptions, MengerParams, PyramidParams, SphereParams,
    TerrainParams, TorusParams,
};
use vxid_tools::ops::NoiseParams;
use vxid_tools::select::{self, WandOptions};
use vxid_widgets::{Accent, Icon};

use crate::actions::Action;
use crate::demo::{build_default_cube_document, build_demo_document, build_example_document};

/// Top-level editor workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Workspace {
    /// Voxel sculpting, painting, edit operations, and shape generation.
    #[default]
    Model,
    /// Part rigging, pivot placement, posing, timeline dope sheet, and animation library.
    Animate,
    /// Studio PBR rendering with emission glow, metallic reflections, glass, and rendered exports.
    Render,
}

impl Workspace {
    /// All workspaces in top-bar order.
    pub const ALL: [Workspace; 3] = [Workspace::Model, Workspace::Animate, Workspace::Render];

    /// Vector icon for the workspace tab.
    pub const fn icon(self) -> Icon {
        match self {
            Workspace::Model => Icon::WorkspaceModel,
            Workspace::Animate => Icon::WorkspaceAnimate,
            Workspace::Render => Icon::WorkspaceRender,
        }
    }

    /// Localization key for the workspace label and `.tip`.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Workspace::Model => "workspace.model",
            Workspace::Animate => "workspace.animate",
            Workspace::Render => "workspace.render",
        }
    }
}

/// Mouse navigation mapping for the 3D viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NavPreset {
    /// Blender preset: MMB orbits, Shift+MMB pans, Wheel zooms, Numpad selects views.
    #[default]
    Blender,
    /// MagicaVoxel preset: RMB orbits, MMB pans, Wheel zooms.
    MagicaVoxel,
}

impl NavPreset {
    /// All navigation presets.
    pub const ALL: [NavPreset; 2] = [NavPreset::Blender, NavPreset::MagicaVoxel];

    /// Localization key.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            NavPreset::Blender => "settings.nav.blender",
            NavPreset::MagicaVoxel => "settings.nav.magicavoxel",
        }
    }
}

/// Active bottom drawer on compact (`Phone` / `Tablet`) screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MobileDrawer {
    /// No drawer open (full-screen 3D viewport).
    #[default]
    None,
    /// Tools & brush settings drawer.
    Tools,
    /// 256-color palette & material drawer.
    Palette,
    /// Outliner & properties drawer.
    Properties,
    /// Animation timeline & library drawer.
    Timeline,
}

/// Interactive viewport tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ToolKind {
    /// Drag a 3D box between two clicked/dragged voxels to select.
    SelectBox,
    /// Click a voxel to flood-select connected voxels.
    MagicWand,
    /// Click a voxel to select all voxels of the same palette color.
    SelectColor,
    /// Click a voxel to select all voxels belonging to its animated part.
    SelectPart,
    /// Add voxels with the active brush shape and color.
    #[default]
    Attach,
    /// Erase voxels with the active brush shape.
    Erase,
    /// Recolor existing voxels with the active brush shape and color.
    Paint,
    /// Eyedropper: pick palette color (and part) from the clicked voxel.
    Picker,
    /// Drag selected voxels (or the whole model) to translate them.
    MoveVoxels,
    /// Select and pose bones in the 3D viewport (Translate / Rotate / Scale).
    PoseBone,
    /// Place or drag the anchor pivot of the selected bone in the 3D viewport.
    MovePivot,
}

impl ToolKind {
    /// Tools shown in the left toolbar during `Workspace::Model`.
    pub const MODEL_TOOLS: [ToolKind; 9] = [
        ToolKind::SelectBox,
        ToolKind::MagicWand,
        ToolKind::SelectColor,
        ToolKind::SelectPart,
        ToolKind::Attach,
        ToolKind::Erase,
        ToolKind::Paint,
        ToolKind::Picker,
        ToolKind::MoveVoxels,
    ];

    /// Tools shown in the left toolbar during `Workspace::Animate`.
    pub const ANIMATE_TOOLS: [ToolKind; 7] = [
        ToolKind::PoseBone,
        ToolKind::MovePivot,
        ToolKind::SelectBox,
        ToolKind::MagicWand,
        ToolKind::Attach,
        ToolKind::Erase,
        ToolKind::Paint,
    ];

    /// Vector icon representing this tool.
    pub const fn icon(self) -> Icon {
        match self {
            ToolKind::SelectBox => Icon::SelectBox,
            ToolKind::MagicWand => Icon::MagicWand,
            ToolKind::SelectColor => Icon::Palette,
            ToolKind::SelectPart => Icon::Bone,
            ToolKind::Attach => Icon::Attach,
            ToolKind::Erase => Icon::Erase,
            ToolKind::Paint => Icon::Paint,
            ToolKind::Picker => Icon::Picker,
            ToolKind::MoveVoxels => Icon::Move,
            ToolKind::PoseBone => Icon::Rotate,
            ToolKind::MovePivot => Icon::Pivot,
        }
    }

    /// Localization key for the tool's title and `.tip` description.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            ToolKind::SelectBox => "tool.select_box",
            ToolKind::MagicWand => "tool.magic_wand",
            ToolKind::SelectColor => "menu.select.by_color",
            ToolKind::SelectPart => "rig.select_voxels",
            ToolKind::Attach => "tool.attach",
            ToolKind::Erase => "tool.erase",
            ToolKind::Paint => "tool.paint",
            ToolKind::Picker => "tool.picker",
            ToolKind::MoveVoxels => "tool.move",
            ToolKind::PoseBone => "tool.rotate",
            ToolKind::MovePivot => "tool.pivot",
        }
    }

    /// Keyboard shortcut string displayed in tooltips.
    pub const fn shortcut(self) -> Option<&'static str> {
        match self {
            ToolKind::SelectBox => Some("B"),
            ToolKind::MagicWand => Some("W"),
            ToolKind::SelectColor => None,
            ToolKind::SelectPart => None,
            ToolKind::Attach => Some("A"),
            ToolKind::Erase => Some("E"),
            ToolKind::Paint => Some("G"),
            ToolKind::Picker => Some("K"),
            ToolKind::MoveVoxels => Some("M"),
            ToolKind::PoseBone => Some("R"),
            ToolKind::MovePivot => Some("P"),
        }
    }

    /// Corresponding [`BrushMode`] if this tool is a voxel brush.
    pub const fn brush_mode(self) -> Option<BrushMode> {
        match self {
            ToolKind::Attach => Some(BrushMode::Attach),
            ToolKind::Erase => Some(BrushMode::Erase),
            ToolKind::Paint => Some(BrushMode::Paint),
            _ => None,
        }
    }
}

/// Transform mode when posing a bone in `Workspace::Animate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PoseGizmoMode {
    /// Translate bone location (`LocX`, `LocY`, `LocZ`).
    Translate,
    /// Rotate bone Euler angles (`RotX`, `RotY`, `RotZ`).
    #[default]
    Rotate,
    /// Scale bone (`ScaleX`, `ScaleY`, `ScaleZ`).
    Scale,
}

impl PoseGizmoMode {
    /// All gizmo modes.
    pub const ALL: [PoseGizmoMode; 3] = [
        PoseGizmoMode::Translate,
        PoseGizmoMode::Rotate,
        PoseGizmoMode::Scale,
    ];

    /// Icon for this mode.
    pub const fn icon(self) -> Icon {
        match self {
            PoseGizmoMode::Translate => Icon::Move,
            PoseGizmoMode::Rotate => Icon::Rotate,
            PoseGizmoMode::Scale => Icon::Scale,
        }
    }

    /// Localization key.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            PoseGizmoMode::Translate => "tool.move",
            PoseGizmoMode::Rotate => "tool.rotate",
            PoseGizmoMode::Scale => "tool.scale",
        }
    }

    /// Associated [`ChannelGroup`].
    pub const fn channel_group(self) -> ChannelGroup {
        match self {
            PoseGizmoMode::Translate => ChannelGroup::Location,
            PoseGizmoMode::Rotate => ChannelGroup::Rotation,
            PoseGizmoMode::Scale => ChannelGroup::Scale,
        }
    }
}

/// Procedural shape generator kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GeneratorKind {
    /// Solid or hollow sphere/ellipsoid.
    #[default]
    Sphere,
    /// Solid or hollow cylinder along X/Y/Z.
    Cylinder,
    /// Cone narrowing along X/Y/Z.
    Cone,
    /// Torus (ring) around X/Y/Z.
    Torus,
    /// Stepped pyramid along X/Y/Z.
    Pyramid,
    /// Fractal Menger sponge cube.
    Menger,
    /// Multi-octave fractal heightmap terrain.
    Terrain,
}

impl GeneratorKind {
    /// All generators in UI order.
    pub const ALL: [GeneratorKind; 7] = [
        GeneratorKind::Sphere,
        GeneratorKind::Cylinder,
        GeneratorKind::Cone,
        GeneratorKind::Torus,
        GeneratorKind::Pyramid,
        GeneratorKind::Menger,
        GeneratorKind::Terrain,
    ];

    /// Vector icon.
    pub const fn icon(self) -> Icon {
        match self {
            GeneratorKind::Sphere => Icon::Sphere,
            GeneratorKind::Cylinder => Icon::Cylinder,
            GeneratorKind::Cone => Icon::Cone,
            GeneratorKind::Torus => Icon::Torus,
            GeneratorKind::Pyramid => Icon::Pyramid,
            GeneratorKind::Menger => Icon::Menger,
            GeneratorKind::Terrain => Icon::Terrain,
        }
    }

    /// Localization key.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            GeneratorKind::Sphere => "gen.sphere",
            GeneratorKind::Cylinder => "gen.cylinder",
            GeneratorKind::Cone => "gen.cone",
            GeneratorKind::Torus => "gen.torus",
            GeneratorKind::Pyramid => "gen.pyramid",
            GeneratorKind::Menger => "gen.menger",
            GeneratorKind::Terrain => "gen.terrain",
        }
    }
}

/// Configurable parameters for procedural shape generators.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneratorSettings {
    /// Erase existing voxels in the target region before generating.
    pub clear_existing: bool,
    /// Shared axis for Cylinder / Cone / Torus / Pyramid.
    pub axis: Axis,
    /// Hollow toggle for Sphere / Cylinder.
    pub hollow: bool,
    /// Tube ratio for Torus (`0.05..=0.95`).
    pub torus_tube_ratio: f32,
    /// Recursion level for Menger sponge (`0..=4`).
    pub menger_level: u32,
    /// Terrain generator parameters.
    pub terrain: TerrainParams,
}

impl Default for GeneratorSettings {
    fn default() -> Self {
        Self {
            clear_existing: true,
            axis: Axis::Z,
            hollow: false,
            torus_tube_ratio: 0.32,
            menger_level: 2,
            terrain: TerrainParams::default(),
        }
    }
}

/// User-configurable editor preferences.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Interface language.
    pub language: Language,
    /// Highlight accent color (`Cyan` or `Orange`).
    pub accent: Accent,
    /// UI zoom scale (`0.75..=2.0`).
    pub ui_scale: f32,
    /// Touch mode override (`None` = auto-detect from screen width).
    pub touch_mode: Option<bool>,
    /// 3D viewport mouse mapping preset.
    pub nav_preset: NavPreset,
    /// Reverse mouse wheel zoom direction.
    pub invert_zoom: bool,
    /// Camera orbit sensitivity multiplier (`0.2..=3.0`).
    pub orbit_sensitivity: f32,
    /// Draw the infinite `Z = 0` ground grid.
    pub show_grid: bool,
    /// Draw the `[0, size)` volume bounds wireframe box.
    pub show_bounds: bool,
    /// Draw voxel wireframe edges on top of shaded faces.
    pub wireframe: bool,
    /// Draw bone links and pivot handles in the viewport.
    pub show_bones: bool,
    /// Enable per-vertex ambient occlusion.
    pub ambient_occlusion: bool,
    /// Ambient occlusion shading strength (`0.0..=1.0`).
    pub ao_strength: f32,
    /// Merge coplanar faces when meshing chunks.
    pub greedy_meshing: bool,
    /// Display FPS counter in the status bar.
    pub show_fps: bool,
    /// Maximum undo history steps.
    pub undo_steps: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::detect(),
            accent: Accent::Cyan,
            ui_scale: 1.0,
            touch_mode: None,
            nav_preset: NavPreset::Blender,
            invert_zoom: false,
            orbit_sensitivity: 1.0,
            show_grid: true,
            show_bounds: true,
            wireframe: false,
            show_bones: true,
            ambient_occlusion: true,
            ao_strength: 1.0,
            greedy_meshing: true,
            show_fps: true,
            undo_steps: 100,
        }
    }
}

/// Ephemeral status notification shown in the bottom-right corner and status bar.
#[derive(Debug, Clone)]
pub struct Toast {
    /// Notification text.
    pub message: String,
    /// Whether this toast reports an error.
    pub is_error: bool,
    /// Remaining lifetime in seconds.
    pub ttl: f32,
}

/// Dirty flags accumulated from [`DocEvent`]s for the next GPU viewport frame.
#[derive(Debug, Clone, Default)]
pub struct DirtyFlags {
    /// Whole model must be re-meshed.
    pub model_all: bool,
    /// Specific chunk keys that changed.
    pub dirty_chunks: FxHashSet<IVec3>,
    /// Palette texture needs re-upload.
    pub palette_dirty: bool,
    /// Selection overlay mesh needs rebuild.
    pub selection_dirty: bool,
}

impl DirtyFlags {
    /// Marks everything dirty (initial frame or document replacement).
    pub fn mark_all(&mut self) {
        self.model_all = true;
        self.dirty_chunks.clear();
        self.palette_dirty = true;
        self.selection_dirty = true;
    }
}

/// Active interactive drag operation in the viewport or timeline.
#[derive(Debug, Clone, Default)]
pub enum StrokeState {
    /// No active drag.
    #[default]
    None,
    /// Freehand voxel brush stroke (`BrushShape::Voxel`).
    FreehandBrush {
        /// Accumulated stroke diff.
        diff: VoxelDiff,
        /// Last hit voxel/face.
        last_hit: BrushHit,
    },
    /// 2-point drag brush (`Line`, `Box`, `Sphere`, `Circle`).
    ShapeBrush {
        /// Hit where the pointer was pressed.
        start: BrushHit,
        /// Current hit under the pointer.
        current: BrushHit,
        /// Live preview diff.
        preview_diff: VoxelDiff,
    },
    /// 3D box selection drag.
    BoxSelect {
        /// Start voxel coordinate.
        start: IVec3,
        /// Current voxel coordinate.
        current: IVec3,
        /// Selection combination mode (`Replace`, `Add`, `Subtract`).
        mode: SelectMode,
    },
    /// Dragging voxels to translate them (`ToolKind::MoveVoxels`).
    MoveVoxels {
        /// Hit where the drag started.
        start_hit: BrushHit,
        /// Current integer translation offset.
        offset: IVec3,
        /// Preview diff.
        preview_diff: VoxelDiff,
    },
    /// Dragging a bone's anchor pivot in 3D space (`ToolKind::MovePivot`).
    DragPivot {
        /// Bone being edited.
        bone: BoneId,
        /// Pivot position when drag started.
        start_pivot: Vec3,
    },
    /// Dragging a bone's pose in the viewport (`ToolKind::PoseBone`).
    DragPose {
        /// Bone being posed.
        bone: BoneId,
        /// Bone pose when drag started.
        start_pose: BonePose,
        /// Pointer screen position when drag started.
        start_screen: egui::Pos2,
    },
    /// Dragging a keyframe diamond along the timeline dope sheet.
    DragKeyframe {
        /// Bone row (`None` = summary row moving all bones).
        bone: Option<BoneId>,
        /// Original frame of the keyframe.
        from_frame: f32,
        /// Current dragged frame.
        current_frame: f32,
    },
    /// Dragging a marquee box in the timeline dope sheet to select multiple keyframes.
    BoxSelectKeyframes {
        /// Pointer start screen position.
        start_pos: egui::Pos2,
        /// Pointer current screen position.
        current_pos: egui::Pos2,
    },
}

/// Target of the inline rename modal dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameTarget {
    /// Rename a rig bone.
    Bone(BoneId),
    /// Rename an animation clip.
    Clip(ClipId),
    /// Rename an animation group.
    Group(GroupId),
}

/// Modal state for renaming a bone, clip, or group.
#[derive(Debug, Clone)]
pub struct RenameModal {
    /// Entity being renamed.
    pub target: RenameTarget,
    /// Edited text buffer.
    pub buffer: String,
}

/// Complete headless-testable state of the Voxel-ID editor.
pub struct EditorState {
    /// Document and undo/redo history session.
    pub session: Session,
    /// Active workspace (`Model` / `Animate` / `Render`).
    pub workspace: Workspace,
    /// User preferences.
    pub settings: Settings,
    /// 3D turntable orbit camera.
    pub camera: OrbitCamera,
    /// Active viewport tool.
    pub tool: ToolKind,
    /// Brush configuration (mode, shape, color, part, mirror, hollow, face/fill options).
    pub brush: Brush,
    /// Magic wand options.
    pub wand_options: WandOptions,
    /// Currently selected palette color index (`1..=255`).
    pub active_color: u8,
    /// Target color index for the `ReplaceColor` operation.
    pub replace_color_to: u8,
    /// Step size (in voxels) for Shift / Loop operations.
    pub shift_step: i32,
    /// Wrap around volume bounds when shifting voxels.
    pub shift_wrap: bool,
    /// Parameters for the `Noise` edit operation.
    pub noise_params: NoiseParams,
    /// Selected procedural shape generator.
    pub generator_kind: GeneratorKind,
    /// Parameters for procedural shape generators.
    pub generator_settings: GeneratorSettings,
    /// Voxel clipboard for Copy / Cut / Paste.
    pub clipboard: Clipboard,
    /// Paste mode (`Overwrite` or `Attach`).
    pub paste_mode: PasteMode,
    /// Currently selected bone in the outliner / viewport.
    pub selected_bone: Option<BoneId>,
    /// Currently hovered bone handle in the viewport (displays bone zone of influence).
    pub hovered_bone: Option<BoneId>,
    /// Currently selected animation group in the library.
    pub selected_group: Option<GroupId>,
    /// Selected keyframe diamonds `(bone, frame)` in the dope sheet.
    pub selected_keyframes: Vec<(Option<BoneId>, i32)>,
    /// Animation playback state machine.
    pub player: Player,
    /// Interactive pose edits applied on top of the evaluated clip.
    pub pose_override: Pose,
    /// Active transform mode for posing bones (`Translate`, `Rotate`, `Scale`).
    pub pose_gizmo_mode: PoseGizmoMode,
    /// Automatically insert keyframes when transforming a bone in `Animate` workspace.
    pub auto_key: bool,
    /// Default interpolation for newly inserted or edited keyframes.
    pub default_interpolation: Interpolation,
    /// Default easing for dynamic interpolation modes.
    pub default_easing: Easing,
    /// Default Bézier handle type.
    pub default_handle_type: HandleType,
    /// Most recent raycast hit under the viewport cursor.
    pub hovered_hit: Option<RayHit>,
    /// Active viewport or timeline drag state.
    pub stroke: StrokeState,
    /// Pending GPU sync flags from document events.
    pub dirty: DirtyFlags,
    /// Cached per-part voxel bounding boxes (rebuilt lazily only when chunks or rig change).
    pub cached_part_bounds: rustc_hash::FxHashMap<PartId, vxid_core::math::IAabb>,
    part_bounds_dirty: bool,
    /// Most recent GPU render statistics.
    pub last_stats: RenderStats,
    /// Smoothed frames per second estimate.
    pub fps_estimate: f32,
    /// Active mobile drawer on compact layouts.
    pub mobile_drawer: MobileDrawer,
    /// Single-finger orbit toggle for touch screens.
    pub touch_orbit_mode: bool,
    /// Show the startup Splash Screen modal featuring the official Voxel-ID artwork.
    pub show_splash_window: bool,
    /// Cached GPU texture for the official Voxel-ID icon artwork.
    pub splash_texture: Option<egui::TextureHandle>,
    /// Show the Preferences / Settings floating window.
    pub show_settings_window: bool,
    /// Show the Keyboard Shortcuts floating window.
    pub show_shortcuts_window: bool,
    /// Show the About floating window.
    pub show_about_window: bool,
    /// Active rename modal dialog.
    pub rename_modal: Option<RenameModal>,
    /// Draft volume dimensions (`[X, Y, Z]`) in the Model properties panel.
    pub resize_draft: [i32; 3],
    /// Auto-rotate turntable camera in `Workspace::Render`.
    pub render_turntable: bool,
    /// Studio sun azimuth angle in degrees (`0.0..=360.0`).
    pub render_sun_yaw: f32,
    /// Studio sun elevation angle in degrees (`10.0..=85.0`).
    pub render_sun_pitch: f32,
    /// Export resolution `[width, height]` for studio-rendered PNGs.
    pub render_resolution: [u32; 2],
    /// Current project file path on desktop, if saved or opened.
    pub project_path: Option<PathBuf>,
    /// Most recently exported files in memory (used by web downloads and headless tests).
    pub last_exported_files: Vec<ExportFile>,
    /// Import options configured in the UI.
    pub import_options: ImportOptions,
    /// Export options configured in the UI.
    pub export_options: ExportOptions,
    /// Active toast notifications.
    pub toasts: Vec<Toast>,
    /// Queued UI actions to be dispatched this frame.
    pub action_queue: Vec<Action>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    /// Creates a new editor state initialized with the clean `10×10×10` startup voxel cube
    /// ready to sculpt immediately (without blocking the viewport behind a modal).
    pub fn new() -> Self {
        Self::from_document(build_default_cube_document())
    }

    /// Creates a new editor state around an existing [`Document`].
    pub fn from_document(doc: Document) -> Self {
        let size = doc.model.size();
        let mut camera = OrbitCamera::default();
        camera.frame_bounds_instant(Vec3::ZERO, size.as_vec3());

        let selected_bone = doc.rig.bones().first().map(|b| b.id);
        let selected_group = doc.library.groups().first().map(|g| g.id);
        let mut player = Player::new();
        if let Some(active_clip) = doc.library.active {
            player.set_target(&doc.library, PlaybackTarget::Clip(active_clip));
        }

        let mut session = Session::new(doc);
        session.mark_saved();

        let mut dirty = DirtyFlags::default();
        dirty.mark_all();

        let mut state = Self {
            session,
            workspace: Workspace::Model,
            settings: Settings::default(),
            camera,
            tool: ToolKind::Attach,
            brush: Brush::new(BrushMode::Attach, BrushShape::Voxel, 3),
            wand_options: WandOptions::default(),
            active_color: 3,
            replace_color_to: 4,
            shift_step: 1,
            shift_wrap: true,
            noise_params: NoiseParams::default(),
            generator_kind: GeneratorKind::Sphere,
            generator_settings: GeneratorSettings::default(),
            clipboard: Clipboard::default(),
            paste_mode: PasteMode::Overwrite,
            selected_bone,
            hovered_bone: None,
            selected_group,
            selected_keyframes: Vec::new(),
            player,
            pose_override: Pose::new(),
            pose_gizmo_mode: PoseGizmoMode::Rotate,
            auto_key: true,
            default_interpolation: Interpolation::Bezier,
            default_easing: Easing::Auto,
            default_handle_type: HandleType::AutoClamped,
            hovered_hit: None,
            stroke: StrokeState::None,
            dirty,
            cached_part_bounds: rustc_hash::FxHashMap::default(),
            part_bounds_dirty: true,
            last_stats: RenderStats::default(),
            fps_estimate: 60.0,
            mobile_drawer: MobileDrawer::None,
            touch_orbit_mode: false,
            show_splash_window: false,
            splash_texture: None,
            show_settings_window: false,
            show_shortcuts_window: false,
            show_about_window: false,
            rename_modal: None,
            resize_draft: [size.x as i32, size.y as i32, size.z as i32],
            render_turntable: false,
            render_sun_yaw: 38.0,
            render_sun_pitch: 52.0,
            render_resolution: [512, 512],
            project_path: None,
            last_exported_files: Vec::new(),
            import_options: ImportOptions::default().with_vox_objects_as_parts(true),
            export_options: ExportOptions::default(),
            toasts: Vec::new(),
            action_queue: Vec::new(),
        };
        state.drain_doc_events();
        state
    }

    /// Enqueues an [`Action`] to be processed during the frame dispatch phase.
    pub fn enqueue(&mut self, action: Action) {
        self.action_queue.push(action);
    }

    /// Dispatches all queued actions in FIFO order.
    pub fn dispatch_queued(&mut self) {
        while !self.action_queue.is_empty() {
            let batch: Vec<Action> = std::mem::take(&mut self.action_queue);
            for action in batch {
                self.dispatch(action);
            }
        }
        self.drain_doc_events();
    }

    /// Adds a temporary toast message.
    pub fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        let message = message.into();
        if let Some(last) = self.toasts.last_mut() {
            if last.message == message && last.is_error == is_error {
                last.ttl = 3.5;
                return;
            }
        }
        self.toasts.push(Toast {
            message,
            is_error,
            ttl: 3.5,
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Part ID assigned to newly attached voxels (uses the selected part bone if any).
    pub fn active_part_for_brush(&self) -> PartId {
        self.selected_bone
            .and_then(|id| self.session.doc().rig.get(id))
            .filter(|b| b.kind == BoneKind::Part)
            .map_or(0, |b| b.part)
    }

    /// Evaluates the current rig pose at `player.frame` overlaid with interactive `pose_override`.
    pub fn evaluated_pose(&self) -> Pose {
        let doc = self.session.doc();
        let clip_id = self.player.current_clip().or(doc.library.active);
        let mut pose = clip_id
            .and_then(|id| doc.library.clip(id))
            .map(|c| c.evaluate(&doc.rig, self.player.frame))
            .unwrap_or_default();
        pose.overlay(&self.pose_override);
        pose
    }

    /// Returns the cached tight voxel bounds for `part` in O(1), recomputing only
    /// when the model or rig has changed.
    pub fn part_bounds(&mut self, part: PartId) -> Option<vxid_core::math::IAabb> {
        if self.part_bounds_dirty {
            self.cached_part_bounds = self.session.doc().model.all_part_bounds();
            self.part_bounds_dirty = false;
        }
        self.cached_part_bounds.get(&part).copied()
    }

    /// Drains pending [`DocEvent`]s from `session` into [`DirtyFlags`].
    pub fn drain_doc_events(&mut self) {
        for ev in self.session.drain_events() {
            match ev {
                DocEvent::ChunksChanged(chunks) => {
                    if !self.dirty.model_all {
                        self.dirty.dirty_chunks.extend(chunks);
                    }
                    self.dirty.selection_dirty = true;
                    self.part_bounds_dirty = true;
                }
                DocEvent::ModelReplaced => {
                    self.dirty.model_all = true;
                    self.dirty.dirty_chunks.clear();
                    self.dirty.selection_dirty = true;
                    self.part_bounds_dirty = true;
                    let sz = self.session.doc().model.size();
                    self.resize_draft = [sz.x as i32, sz.y as i32, sz.z as i32];
                }
                DocEvent::PaletteChanged => {
                    self.dirty.palette_dirty = true;
                }
                DocEvent::SelectionChanged => {
                    self.dirty.selection_dirty = true;
                }
                DocEvent::RigChanged => {
                    self.dirty.model_all = true;
                    self.part_bounds_dirty = true;
                    if let Some(sel) = self.selected_bone {
                        if self.session.doc().rig.get(sel).is_none() {
                            self.selected_bone =
                                self.session.doc().rig.bones().first().map(|b| b.id);
                        }
                    }
                }
                DocEvent::AnimationChanged | DocEvent::MetaChanged => {}
            }
        }
    }

    /// Executes a single [`Action`] immediately and updates state/history.
    pub fn dispatch(&mut self, action: Action) {
        match action {
            // --- Project & Files ---
            Action::NewProject { size } => {
                let doc = Document::new(size);
                self.replace_with_document(doc);
                self.project_path = None;
                self.push_toast(t!("menu.file.new"), false);
            }
            Action::LoadDemoScene => {
                let doc = build_demo_document();
                self.replace_with_document(doc);
                self.project_path = None;
                self.push_toast(t!("app.welcome"), false);
            }
            Action::LoadExample(kind) => {
                let doc = build_example_document(kind);
                let name = doc.meta.name.clone();
                self.replace_with_document(doc);
                self.project_path = None;
                self.show_splash_window = false;
                if self.session.doc().library.active.is_some() {
                    self.player.play(&self.session.doc().library);
                }
                self.push_toast(t!("msg.opened", name = name), false);
            }
            Action::ExportRenderedPng { sprite_sheet } => {
                match self.render_studio_png_bytes(sprite_sheet) {
                    Ok((file_name, bytes)) => {
                        self.last_exported_files = vec![ExportFile {
                            name: file_name.clone(),
                            bytes: bytes.clone(),
                            mime: "image/png",
                        }];
                        crate::platform::save_rendered_png_dialog(self, &file_name, &bytes);
                    }
                    Err(err) => {
                        self.push_toast(t!("msg.error", error = err), true);
                    }
                }
            }
            Action::OpenProjectDialog => {
                crate::platform::open_project_dialog(self);
            }
            Action::SaveProject => {
                crate::platform::save_project_current_or_dialog(self);
            }
            Action::SaveProjectAsDialog => {
                crate::platform::save_project_as_dialog(self);
            }
            Action::ImportDialog(format) => {
                crate::platform::import_dialog(self, format);
            }
            Action::ExportDialog(format) => {
                crate::platform::export_dialog(self, format);
            }
            Action::ImportBytes {
                format,
                name,
                bytes,
            } => {
                let res = if format == FormatId::Vxid {
                    load_project(&bytes)
                } else {
                    import(format, &bytes, &self.import_options)
                };
                match res {
                    Ok(mut doc) => {
                        if !name.is_empty() {
                            doc.meta.name = name.clone();
                        }
                        self.replace_with_document(doc);
                        self.push_toast(t!("msg.imported", name = name), false);
                    }
                    Err(err) => {
                        self.push_toast(t!("msg.error", error = err), true);
                    }
                }
            }
            Action::ExportToMemory(format) => {
                let base = self.session.doc().meta.name.clone();
                let opts = self.export_options.clone().with_base_name(base);
                let res = if format == FormatId::Vxid {
                    save_project(self.session.doc()).map(|bytes| {
                        vec![ExportFile {
                            name: format!("{}.vxid", opts.base_name),
                            bytes,
                            mime: "application/x-voxel-id",
                        }]
                    })
                } else {
                    export(format, self.session.doc(), &opts)
                };
                match res {
                    Ok(files) => {
                        let first_name = files
                            .first()
                            .map(|f| f.name.clone())
                            .unwrap_or_else(|| "export".into());
                        self.last_exported_files = files;
                        self.push_toast(t!("msg.exported", path = first_name), false);
                    }
                    Err(err) => {
                        self.push_toast(t!("msg.error", error = err), true);
                    }
                }
            }

            // --- History & Clipboard ---
            Action::Undo => {
                if let Some(label) = self.session.undo() {
                    self.pose_override.clear();
                    self.push_toast(t!("msg.undo", action = label), false);
                } else {
                    self.push_toast(t!("msg.nothing_to_undo"), false);
                }
            }
            Action::Redo => {
                if let Some(label) = self.session.redo() {
                    self.pose_override.clear();
                    self.push_toast(t!("msg.redo", action = label), false);
                }
            }
            Action::Copy => {
                let doc = self.session.doc();
                self.clipboard = Clipboard::copy(&doc.model, doc.selection.mask());
                self.push_toast(t!("msg.copied", count = self.clipboard.len()), false);
            }
            Action::Cut => {
                let (clip, diff) = {
                    let doc = self.session.doc();
                    Clipboard::cut(&doc.model, doc.selection.mask())
                };
                let count = clip.len();
                self.clipboard = clip;
                if self.session.apply_diff("Cut", diff) {
                    self.push_toast(t!("msg.copied", count = count), false);
                }
            }
            Action::Paste => {
                if !self.clipboard.is_empty() {
                    let (diff, mask, count) = {
                        let model = &self.session.doc().model;
                        let diff = self.clipboard.paste_in_place(model, self.paste_mode);
                        let mask = self.clipboard.pasted_mask(model, self.clipboard.origin);
                        (diff, mask, self.clipboard.len())
                    };
                    self.session
                        .apply_volume_edit("Paste", diff, None, Some(mask));
                    self.push_toast(t!("msg.pasted", count = count), false);
                }
            }
            Action::DeleteSelection => {
                if self.workspace == Workspace::Animate && self.session.doc().selection.is_empty() {
                    self.dispatch(Action::DeleteKeyframe);
                } else {
                    let res = {
                        let doc = self.session.doc();
                        vxid_tools::ops::clear(&doc.model, doc.selection.mask())
                    };
                    self.session.apply_volume_edit(
                        "Delete",
                        res.diff,
                        res.new_size,
                        res.new_selection,
                    );
                }
            }

            // --- Workspace & Preferences ---
            Action::SetWorkspace(ws) => {
                self.workspace = ws;
                if ws == Workspace::Animate
                    && !matches!(
                        self.tool,
                        ToolKind::PoseBone
                            | ToolKind::MovePivot
                            | ToolKind::SelectBox
                            | ToolKind::MagicWand
                    )
                {
                    self.tool = ToolKind::PoseBone;
                } else if ws == Workspace::Model
                    && matches!(self.tool, ToolKind::PoseBone | ToolKind::MovePivot)
                {
                    self.tool = ToolKind::Attach;
                    self.brush.mode = BrushMode::Attach;
                }
            }
            Action::SetTool(tool) => {
                self.tool = tool;
                if let Some(mode) = tool.brush_mode() {
                    self.brush.mode = mode;
                }
            }
            Action::SetBrushMode(mode) => {
                self.brush.mode = mode;
                self.tool = match mode {
                    BrushMode::Attach => ToolKind::Attach,
                    BrushMode::Erase => ToolKind::Erase,
                    BrushMode::Paint => ToolKind::Paint,
                };
            }
            Action::SetBrushShape(shape) => {
                self.brush.shape = shape;
                if self.tool.brush_mode().is_none() {
                    self.tool = match self.brush.mode {
                        BrushMode::Attach => ToolKind::Attach,
                        BrushMode::Erase => ToolKind::Erase,
                        BrushMode::Paint => ToolKind::Paint,
                    };
                }
            }
            Action::ToggleMirror(axis) => match axis {
                Axis::X => self.brush.mirror.x = !self.brush.mirror.x,
                Axis::Y => self.brush.mirror.y = !self.brush.mirror.y,
                Axis::Z => self.brush.mirror.z = !self.brush.mirror.z,
            },
            Action::SetBrushHollow(hollow) => {
                self.brush.hollow = hollow;
            }
            Action::SetActiveColor(idx) => {
                let idx = idx.max(1);
                self.active_color = idx;
                self.brush.color = idx;
            }
            Action::SetColorRgba {
                index,
                color,
                mergeable,
            } => {
                self.session.edit_palette("Edit Color", mergeable, |pal| {
                    pal.set_color(index, color);
                });
            }
            Action::SetMaterial {
                index,
                material,
                mergeable,
            } => {
                self.session
                    .edit_palette("Edit Material", mergeable, |pal| {
                        *pal.material_mut(index) = material;
                    });
            }
            Action::ResetPalette => {
                self.session.edit_palette("Reset Palette", false, |pal| {
                    *pal = Palette::voxel_id_default();
                });
            }
            Action::SortPalette => {
                self.session.edit_palette("Sort Palette", false, |pal| {
                    let mut entries: Vec<_> = (1..=255u8)
                        .map(|i| (pal.color(i), *pal.material(i)))
                        .collect();
                    entries.sort_by(|(ca, _), (cb, _)| {
                        let (ha, sa, va) = ca.to_hsv();
                        let (hb, sb, vb) = cb.to_hsv();
                        let bucket_a = if sa < 0.08 { 999 } else { (ha / 15.0) as i32 };
                        let bucket_b = if sb < 0.08 { 999 } else { (hb / 15.0) as i32 };
                        bucket_a.cmp(&bucket_b).then_with(|| vb.total_cmp(&va))
                    });
                    for (idx, (c, m)) in entries.into_iter().enumerate() {
                        let slot = (idx + 1) as u8;
                        pal.set_color(slot, c);
                        *pal.material_mut(slot) = m;
                    }
                });
            }
            Action::SetLanguage(lang) => {
                self.settings.language = lang;
                set_language(lang);
            }
            Action::SetAccent(accent) => {
                self.settings.accent = accent;
            }
            Action::SetNavPreset(preset) => {
                self.settings.nav_preset = preset;
            }
            Action::ToggleSettingsWindow => {
                self.show_settings_window = !self.show_settings_window;
            }
            Action::ToggleShortcutsWindow => {
                self.show_shortcuts_window = !self.show_shortcuts_window;
            }
            Action::ToggleAboutWindow => {
                self.show_about_window = !self.show_about_window;
            }
            Action::RestoreDefaultSettings => {
                self.settings = Settings::default();
                set_language(self.settings.language);
                self.session.set_history_config(HistoryConfig {
                    max_steps: self.settings.undo_steps,
                    ..HistoryConfig::default()
                });
            }
            Action::SetMobileDrawer(drawer) => {
                self.mobile_drawer = if self.mobile_drawer == drawer {
                    MobileDrawer::None
                } else {
                    drawer
                };
            }

            // --- Viewport & Camera ---
            Action::SetViewPreset(preset) => {
                self.camera.set_view(preset);
            }
            Action::ToggleOrtho => {
                self.camera.toggle_ortho();
            }
            Action::FrameAll => {
                let sz = self.session.doc().model.size().as_vec3();
                self.camera.frame_bounds(Vec3::ZERO, sz);
            }
            Action::ResetCamera => {
                let sz = self.session.doc().model.size().as_vec3();
                self.camera.set_view_instant(ViewPreset::Iso);
                self.camera.frame_bounds(Vec3::ZERO, sz);
            }
            Action::ToggleGrid => {
                self.settings.show_grid = !self.settings.show_grid;
            }
            Action::ToggleBounds => {
                self.settings.show_bounds = !self.settings.show_bounds;
            }
            Action::ToggleWireframe => {
                self.settings.wireframe = !self.settings.wireframe;
            }
            Action::ToggleShowBones => {
                self.settings.show_bones = !self.settings.show_bones;
            }
            Action::ToggleAmbientOcclusion => {
                self.settings.ambient_occlusion = !self.settings.ambient_occlusion;
                self.dirty.model_all = true;
            }

            // --- Selection ---
            Action::SelectAll => {
                let mask = select::select_all(&self.session.doc().model);
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Select All", sel);
            }
            Action::SelectNone => {
                self.session.set_selection("Select None", Selection::new());
            }
            Action::SelectInvert => {
                let mask = {
                    let doc = self.session.doc();
                    select::invert(&doc.model, doc.selection.mask())
                };
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Invert Selection", sel);
            }
            Action::SelectGrow => {
                let mask = {
                    let doc = self.session.doc();
                    select::grow(&doc.model, doc.selection.mask())
                };
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Grow Selection", sel);
            }
            Action::SelectShrink => {
                let mask = select::shrink(self.session.doc().selection.mask());
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Shrink Selection", sel);
            }
            Action::SelectByColor(color) => {
                let mask = select::select_color(&self.session.doc().model, color);
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Select By Color", sel);
            }
            Action::SelectByPart(part) => {
                let mask = select::select_part(&self.session.doc().model, part);
                let mut sel = Selection::new();
                sel.set_mask(mask);
                self.session.set_selection("Select Part", sel);
            }

            // --- Volume Edit Operations & Procedural Generators ---
            Action::ResizeModel(size) => {
                let clamped = size.clamp(UVec3::ONE, UVec3::splat(vxid_core::voxel::MAX_DIMENSION));
                self.session.resize(clamped);
                self.resize_draft = [clamped.x as i32, clamped.y as i32, clamped.z as i32];
            }
            Action::RunEditOp(op) => {
                let is_whole_model = self.session.doc().selection.is_empty();
                let old_solid_bounds = self.session.doc().model.solid_bounds();
                let res = {
                    let doc = self.session.doc();
                    op.run(&doc.model, doc.selection.mask())
                };
                self.session
                    .apply_volume_edit(op.key(), res.diff, res.new_size, res.new_selection);

                // Keep bone anchor pivots aligned with their voxels after Crop, Center, Scale, Flip, Rotate, or Shift!
                if is_whole_model && !self.session.doc().rig.is_empty() {
                    let new_size = self.session.doc().model.size().as_vec3();
                    let new_solid_bounds = self.session.doc().model.solid_bounds();
                    match op {
                        vxid_tools::ops::EditOp::Crop => {
                            if let Some(sb) = old_solid_bounds {
                                let shift = sb.min.as_vec3();
                                self.session.edit_rig("Align Rig After Crop", true, |rig| {
                                    for b in rig.bones_mut() {
                                        b.pivot = (b.pivot - shift).clamp(Vec3::ZERO, new_size);
                                    }
                                });
                            }
                        }
                        vxid_tools::ops::EditOp::Center => {
                            if let (Some(old_sb), Some(new_sb)) =
                                (old_solid_bounds, new_solid_bounds)
                            {
                                let shift = (new_sb.min - old_sb.min).as_vec3();
                                self.session
                                    .edit_rig("Align Rig After Center", true, |rig| {
                                        for b in rig.bones_mut() {
                                            b.pivot = (b.pivot + shift).clamp(Vec3::ZERO, new_size);
                                        }
                                    });
                            }
                        }
                        vxid_tools::ops::EditOp::Scale(vxid_tools::ops::ScaleFactor::Double) => {
                            self.session
                                .edit_rig("Align Rig After Scale 2x", true, |rig| {
                                    for b in rig.bones_mut() {
                                        b.pivot = (b.pivot * 2.0).clamp(Vec3::ZERO, new_size);
                                    }
                                });
                        }
                        vxid_tools::ops::EditOp::Scale(vxid_tools::ops::ScaleFactor::Half) => {
                            self.session
                                .edit_rig("Align Rig After Scale 0.5x", true, |rig| {
                                    for b in rig.bones_mut() {
                                        b.pivot = (b.pivot * 0.5).clamp(Vec3::ZERO, new_size);
                                    }
                                });
                        }
                        vxid_tools::ops::EditOp::Translate { offset, .. } => {
                            let shift = offset.as_vec3();
                            self.session.edit_rig("Align Rig After Shift", true, |rig| {
                                for b in rig.bones_mut() {
                                    b.pivot = (b.pivot + shift).clamp(Vec3::ZERO, new_size);
                                }
                            });
                        }
                        vxid_tools::ops::EditOp::Flip(axis) => {
                            self.session.edit_rig("Align Rig After Flip", true, |rig| {
                                for b in rig.bones_mut() {
                                    match axis {
                                        Axis::X => {
                                            b.pivot.x =
                                                (new_size.x - b.pivot.x).clamp(0.0, new_size.x)
                                        }
                                        Axis::Y => {
                                            b.pivot.y =
                                                (new_size.y - b.pivot.y).clamp(0.0, new_size.y)
                                        }
                                        Axis::Z => {
                                            b.pivot.z =
                                                (new_size.z - b.pivot.z).clamp(0.0, new_size.z)
                                        }
                                    }
                                }
                            });
                        }
                        vxid_tools::ops::EditOp::Rotate { .. } => {
                            let part_bounds = self.session.doc().model.all_part_bounds();
                            self.session
                                .edit_rig("Align Rig After Rotate", true, |rig| {
                                    for b in rig.bones_mut() {
                                        if let Some(aabb) = part_bounds.get(&b.part) {
                                            b.pivot = aabb.center();
                                        }
                                    }
                                });
                        }
                        _ => {}
                    }
                }
            }
            Action::RunGenerator(kind) => {
                self.generator_kind = kind;
                let part = self.active_part_for_brush();
                let color = self.active_color.max(1);
                let region = self.session.doc().selection.bounds();
                let opts = GenOptions {
                    region,
                    clear: self.generator_settings.clear_existing,
                    part,
                };
                let diff = {
                    let model = &self.session.doc().model;
                    let gs = &self.generator_settings;
                    match kind {
                        GeneratorKind::Sphere => generate::generate(
                            model,
                            &SphereParams {
                                color,
                                hollow: gs.hollow,
                            },
                            &opts,
                        ),
                        GeneratorKind::Cylinder => generate::generate(
                            model,
                            &CylinderParams {
                                color,
                                axis: gs.axis,
                                hollow: gs.hollow,
                            },
                            &opts,
                        ),
                        GeneratorKind::Cone => generate::generate(
                            model,
                            &ConeParams {
                                color,
                                axis: gs.axis,
                            },
                            &opts,
                        ),
                        GeneratorKind::Torus => generate::generate(
                            model,
                            &TorusParams {
                                color,
                                axis: gs.axis,
                                tube_ratio: gs.torus_tube_ratio,
                            },
                            &opts,
                        ),
                        GeneratorKind::Pyramid => generate::generate(
                            model,
                            &PyramidParams {
                                color,
                                axis: gs.axis,
                            },
                            &opts,
                        ),
                        GeneratorKind::Menger => generate::generate(
                            model,
                            &MengerParams {
                                color,
                                level: gs.menger_level,
                            },
                            &opts,
                        ),
                        GeneratorKind::Terrain => generate::generate(model, &gs.terrain, &opts),
                    }
                };
                self.session.apply_diff(kind.i18n_key(), diff);
            }

            // --- Rig & Bones ---
            Action::SelectBone(bone) => {
                self.selected_bone = bone;
                self.brush.part = self.active_part_for_brush();
            }
            Action::CreatePartFromSelection => {
                let n = self.session.doc().rig.len() + 1;
                let default_name = t!("rig.part_default_name", n = n);
                if let Some(id) = self.session.create_part_from_selection(&default_name) {
                    self.selected_bone = Some(id);
                    self.brush.part = self.active_part_for_brush();
                    let name = self
                        .session
                        .doc()
                        .rig
                        .get(id)
                        .map(|b| b.name.clone())
                        .unwrap_or(default_name);
                    self.push_toast(t!("msg.part_created", name = name), false);
                } else {
                    self.push_toast(t!("msg.nothing_selected"), true);
                }
            }
            Action::AssignSelectionToPart(part) => {
                if !self.session.assign_selection_to_part(part) {
                    self.push_toast(t!("msg.nothing_selected"), true);
                }
            }
            Action::AddHelperBone => {
                let center = self.session.doc().selection.bounds().map_or_else(
                    || self.session.doc().model.bounds().center(),
                    |b| b.center(),
                );
                let parent = self.selected_bone;
                if let Some(id) = self.session.add_helper("Control", center, parent) {
                    self.selected_bone = Some(id);
                }
            }
            Action::DeleteBone(id) => {
                if self.session.delete_bone(id) {
                    self.pose_override.set(id, BonePose::REST);
                    if self.selected_bone == Some(id) {
                        self.selected_bone = self.session.doc().rig.bones().first().map(|b| b.id);
                    }
                    self.brush.part = self.active_part_for_brush();
                }
            }
            Action::AutoRig => {
                // If the user has no parts yet, automatically split connected color regions
                // into animated parts before running `auto_rig` hierarchy & pivot detection!
                if self.session.doc().rig.is_empty() {
                    self.auto_create_parts_from_components();
                }
                self.session.auto_rig();
                if self.selected_bone.is_none() {
                    self.selected_bone = self.session.doc().rig.bones().first().map(|b| b.id);
                }
            }
            Action::RenameBone(id, name) => {
                self.session.edit_rig("Rename Bone", false, |rig| {
                    let _ = rig.rename(id, &name);
                });
            }
            Action::SetBoneParent(id, parent) => {
                self.session.edit_rig("Set Parent", false, |rig| {
                    let _ = rig.set_parent(id, parent);
                });
            }
            Action::SetBonePivot {
                bone,
                pivot,
                mergeable,
            } => {
                self.session.edit_rig("Move Pivot", mergeable, |rig| {
                    if let Some(b) = rig.get_mut(bone) {
                        b.pivot = pivot;
                    }
                });
            }
            Action::ToggleBoneVisible(id) => {
                self.session
                    .edit_rig("Toggle Bone Visibility", false, |rig| {
                        if let Some(b) = rig.get_mut(id) {
                            b.visible = !b.visible;
                        }
                    });
            }
            Action::ToggleBoneLocked(id) => {
                self.session.edit_rig("Toggle Bone Lock", false, |rig| {
                    if let Some(b) = rig.get_mut(id) {
                        b.locked = !b.locked;
                    }
                });
            }
            Action::ResetPose => {
                self.pose_override.clear();
            }
            Action::SetPoseGizmoMode(mode) => {
                self.pose_gizmo_mode = mode;
            }
            Action::SetBonePose {
                bone,
                pose,
                key_group,
            } => {
                let locked = self.session.doc().rig.get(bone).is_some_and(|b| b.locked);
                if locked {
                    return;
                }
                self.pose_override.set(bone, pose);
                if let Some(group) = key_group {
                    let frame = self.player.frame.round();
                    self.session
                        .insert_keys(bone, &pose, frame, &group.channels());
                } else if self.auto_key {
                    let frame = self.player.frame.round();
                    self.session.insert_keys(bone, &pose, frame, &Channel::ALL);
                }
            }

            // --- Animation Timeline & Library ---
            Action::PlayPause => {
                self.player.toggle(&self.session.doc().library);
            }
            Action::StopPlayback => {
                self.player.stop(&self.session.doc().library);
            }
            Action::StepFrame(delta) => {
                self.player.step(&self.session.doc().library, delta);
                self.pose_override.clear();
            }
            Action::JumpToStart => {
                self.player.pause();
                if let Some(clip) = self.session.doc().library.active_clip() {
                    self.player.seek(clip.start as f32);
                } else {
                    self.player.seek(0.0);
                }
                self.pose_override.clear();
            }
            Action::JumpToEnd => {
                self.player.pause();
                if let Some(clip) = self.session.doc().library.active_clip() {
                    self.player.seek(clip.end as f32);
                }
                self.pose_override.clear();
            }
            Action::SeekFrame(frame) => {
                self.player.seek(frame.max(0.0));
                self.pose_override.clear();
            }
            Action::SetLoopMode(mode) => {
                self.player.loop_mode = mode;
            }
            Action::SetPlaybackSpeed(speed) => {
                self.player.speed = speed.clamp(0.1, 4.0);
            }
            Action::InsertKeyframe => {
                let Some(bone) = self
                    .selected_bone
                    .or_else(|| self.session.doc().rig.bones().first().map(|b| b.id))
                else {
                    self.push_toast(t!("msg.no_parts"), true);
                    return;
                };
                let pose = self.evaluated_pose().get(bone);
                let frame = self.player.frame.round();
                self.session.insert_keys(bone, &pose, frame, &Channel::ALL);
                if let Some(active) = self.session.doc().library.active {
                    if self.player.current_clip().is_none() {
                        self.player
                            .set_target(&self.session.doc().library, PlaybackTarget::Clip(active));
                    }
                }
                self.push_toast(t!("msg.key_inserted", frame = frame as i32), false);
            }
            Action::InsertChannelGroupKey(bone, group) => {
                let pose = self.evaluated_pose().get(bone);
                let frame = self.player.frame.round();
                self.session
                    .insert_keys(bone, &pose, frame, &group.channels());
                self.push_toast(t!("msg.key_inserted", frame = frame as i32), false);
            }
            Action::DeleteKeyframe => {
                if !self.selected_keyframes.is_empty() {
                    self.dispatch(Action::DeleteSelectedKeyframes);
                } else {
                    let frame = self.player.frame.round();
                    self.session.delete_keys(self.selected_bone, frame);
                    self.push_toast(t!("msg.key_deleted", frame = frame as i32), false);
                }
            }
            Action::DeleteSelectedKeyframes => {
                let targets = std::mem::take(&mut self.selected_keyframes);
                if targets.is_empty() {
                    let frame = self.player.frame.round();
                    self.session.delete_keys(self.selected_bone, frame);
                    self.push_toast(t!("msg.key_deleted", frame = frame as i32), false);
                } else {
                    let first_frame = targets[0].1;
                    for (bone, f) in targets {
                        self.session.delete_keys(bone, f as f32);
                    }
                    self.push_toast(t!("msg.key_deleted", frame = first_frame), false);
                }
            }
            Action::MoveKeyframes {
                bone,
                from_frame,
                to_frame,
            } => {
                let to = to_frame.round().max(0.0);
                if (from_frame - to).abs() > 1e-3 {
                    self.session.edit_library("Move Keyframes", |lib| {
                        if let Some(clip) = lib.active_clip_mut() {
                            clip.move_keys(bone, from_frame, to);
                        }
                    });
                    for item in &mut self.selected_keyframes {
                        if item.0 == bone && (item.1 as f32 - from_frame).abs() < 0.5 {
                            item.1 = to as i32;
                        }
                    }
                }
            }
            Action::MoveSelectedKeyframes { delta_frames } => {
                if delta_frames != 0 && !self.selected_keyframes.is_empty() {
                    let mut sorted = self.selected_keyframes.clone();
                    if delta_frames > 0 {
                        sorted.sort_by_key(|a| std::cmp::Reverse(a.1));
                    } else {
                        sorted.sort_by_key(|a| a.1);
                    }
                    self.session.edit_library("Move Selected Keyframes", |lib| {
                        if let Some(clip) = lib.active_clip_mut() {
                            for &(bone, f) in &sorted {
                                let to = (f + delta_frames).max(0) as f32;
                                clip.move_keys(bone, f as f32, to);
                            }
                        }
                    });
                    for item in &mut self.selected_keyframes {
                        item.1 = (item.1 + delta_frames).max(0);
                    }
                }
            }
            Action::SetKeyInterpolation(interp) => {
                self.default_interpolation = interp;
                let frame = self.player.frame.round();
                let bone = self.selected_bone;
                let sel_keys = self.selected_keyframes.clone();
                self.session.edit_library("Set Interpolation", |lib| {
                    if let Some(clip) = lib.active_clip_mut() {
                        if !sel_keys.is_empty() {
                            for (b_opt, kf) in &sel_keys {
                                if let Some(b) = b_opt {
                                    for ch in Channel::ALL {
                                        let curve = clip.curve_mut(*b, ch);
                                        if let Some(idx) = curve.find(*kf as f32) {
                                            curve.update_key(idx, |k| k.interpolation = interp);
                                        }
                                    }
                                }
                            }
                        } else if let Some(b) = bone {
                            for ch in Channel::ALL {
                                let curve = clip.curve_mut(b, ch);
                                if let Some(idx) = curve.find(frame) {
                                    curve.update_key(idx, |k| k.interpolation = interp);
                                } else {
                                    curve.set_interpolation_all(interp);
                                }
                            }
                        }
                    }
                });
            }
            Action::SetKeyEasing(easing) => {
                self.default_easing = easing;
                let frame = self.player.frame.round();
                let bone = self.selected_bone;
                let sel_keys = self.selected_keyframes.clone();
                self.session.edit_library("Set Easing", |lib| {
                    if let Some(clip) = lib.active_clip_mut() {
                        if !sel_keys.is_empty() {
                            for (b_opt, kf) in &sel_keys {
                                if let Some(b) = b_opt {
                                    for ch in Channel::ALL {
                                        let curve = clip.curve_mut(*b, ch);
                                        if let Some(idx) = curve.find(*kf as f32) {
                                            curve.update_key(idx, |k| k.easing = easing);
                                        }
                                    }
                                }
                            }
                        } else if let Some(b) = bone {
                            for ch in Channel::ALL {
                                let curve = clip.curve_mut(b, ch);
                                if let Some(idx) = curve.find(frame) {
                                    curve.update_key(idx, |k| k.easing = easing);
                                }
                            }
                        }
                    }
                });
            }
            Action::SetKeyHandleType(ht) => {
                self.default_handle_type = ht;
                let frame = self.player.frame.round();
                let bone = self.selected_bone;
                let sel_keys = self.selected_keyframes.clone();
                self.session.edit_library("Set Handle Type", |lib| {
                    if let Some(clip) = lib.active_clip_mut() {
                        if !sel_keys.is_empty() {
                            for (b_opt, kf) in &sel_keys {
                                if let Some(b) = b_opt {
                                    for ch in Channel::ALL {
                                        let curve = clip.curve_mut(*b, ch);
                                        if let Some(idx) = curve.find(*kf as f32) {
                                            curve.update_key(idx, |k| k.handle_type = ht);
                                        }
                                    }
                                }
                            }
                        } else if let Some(b) = bone {
                            for ch in Channel::ALL {
                                let curve = clip.curve_mut(b, ch);
                                if let Some(idx) = curve.find(frame) {
                                    curve.update_key(idx, |k| k.handle_type = ht);
                                }
                            }
                        }
                    }
                });
            }
            Action::CreateClip => {
                let n = self.session.doc().library.clips().len() + 1;
                let default_name = t!("anim.clip_default_name", n = n);
                let group = self.selected_group;
                let id = self
                    .session
                    .edit_library("Create Clip", |lib| lib.create_clip(&default_name, group));
                self.player
                    .set_target(&self.session.doc().library, PlaybackTarget::Clip(id));
                let name = self
                    .session
                    .doc()
                    .library
                    .clip(id)
                    .map(|c| c.name.clone())
                    .unwrap_or(default_name);
                self.push_toast(t!("msg.clip_created", name = name), false);
            }
            Action::DuplicateClip(id) => {
                if let Some(new_id) = self
                    .session
                    .edit_library("Duplicate Clip", |lib| lib.duplicate_clip(id))
                {
                    self.player
                        .set_target(&self.session.doc().library, PlaybackTarget::Clip(new_id));
                }
            }
            Action::DeleteClip(id) => {
                self.session.edit_library("Delete Clip", |lib| {
                    lib.remove_clip(id);
                });
                if let Some(active) = self.session.doc().library.active {
                    self.player
                        .set_target(&self.session.doc().library, PlaybackTarget::Clip(active));
                }
            }
            Action::RenameClip(id, name) => {
                self.session.edit_library("Rename Clip", |lib| {
                    let _ = lib.rename_clip(id, &name);
                });
            }
            Action::SelectClip(id) => {
                self.session.doc_mut_untracked().library.active = Some(id);
                self.player
                    .set_target(&self.session.doc().library, PlaybackTarget::Clip(id));
                self.pose_override.clear();
            }
            Action::PlayClip(id) => {
                self.session.doc_mut_untracked().library.active = Some(id);
                self.player
                    .set_target(&self.session.doc().library, PlaybackTarget::Clip(id));
                self.player.play(&self.session.doc().library);
                self.pose_override.clear();
            }
            Action::MoveClipToGroup(id, group) => {
                self.session.edit_library("Move Clip to Group", |lib| {
                    lib.move_clip_to_group(id, group);
                });
            }
            Action::SetClipSettings {
                clip,
                start,
                end,
                fps,
                looping,
            } => {
                self.session.edit_library("Edit Clip Settings", |lib| {
                    if let Some(c) = lib.clip_mut(clip) {
                        c.start = start.min(end);
                        c.end = end.max(start + 1);
                        c.fps = fps.clamp(1.0, 120.0);
                        c.looping = looping;
                    }
                });
            }
            Action::CreateGroup => {
                let n = self.session.doc().library.groups().len() + 1;
                let default_name = t!("anim.group_default_name", n = n);
                let id = self
                    .session
                    .edit_library("Create Group", |lib| lib.create_group(&default_name));
                self.selected_group = Some(id);
            }
            Action::RenameGroup(id, name) => {
                self.session.edit_library("Rename Group", |lib| {
                    let _ = lib.rename_group(id, &name);
                });
            }
            Action::DeleteGroup(id) => {
                self.session.edit_library("Delete Group", |lib| {
                    lib.remove_group(id, false);
                });
                if self.selected_group == Some(id) {
                    self.selected_group = self.session.doc().library.groups().first().map(|g| g.id);
                }
            }
            Action::PlayGroup(id) => {
                self.selected_group = Some(id);
                self.player
                    .set_target(&self.session.doc().library, PlaybackTarget::Group(id));
                if let Some(c) = self.player.current_clip() {
                    self.session.doc_mut_untracked().library.active = Some(c);
                }
                self.player.play(&self.session.doc().library);
                self.pose_override.clear();
            }
        }
    }

    pub(crate) fn replace_with_document(&mut self, doc: Document) {
        let size = doc.model.size();
        self.session.replace_document(doc);
        self.camera.frame_bounds(Vec3::ZERO, size.as_vec3());
        self.selected_bone = self.session.doc().rig.bones().first().map(|b| b.id);
        self.hovered_bone = None;
        self.selected_group = self.session.doc().library.groups().first().map(|g| g.id);
        self.selected_keyframes.clear();
        self.pose_override.clear();
        self.player = Player::new();
        if let Some(active) = self.session.doc().library.active {
            self.player
                .set_target(&self.session.doc().library, PlaybackTarget::Clip(active));
        }
        self.resize_draft = [size.x as i32, size.y as i32, size.z as i32];
        self.dirty.mark_all();
        self.part_bounds_dirty = true;
    }

    /// Renders a studio PBR PNG image (single frame or animated horizontal sprite-sheet).
    pub fn render_studio_png_bytes(&self, sprite_sheet: bool) -> Result<(String, Vec<u8>), String> {
        use vxid_core::math::Ray;
        use vxid_core::palette::MaterialKind;
        use vxid_core::voxel::raycast::raycast_voxels;
        use vxid_core::voxel::{Voxel, VoxelModel};

        let doc = self.session.doc();
        let base_w = self.render_resolution[0].clamp(64, 1024);
        let base_h = self.render_resolution[1].clamp(64, 1024);

        let frames: Vec<f32> = if sprite_sheet {
            if let Some(clip) = doc.library.active_clip() {
                let start = clip.start;
                let end = clip.end.max(start);
                let count = (end - start + 1).clamp(1, 8);
                let step = if count > 1 {
                    (end - start) as f32 / (count - 1) as f32
                } else {
                    1.0
                };
                (0..count)
                    .map(|i| (start as f32 + i as f32 * step).min(end as f32))
                    .collect()
            } else {
                vec![self.player.frame]
            }
        } else {
            vec![self.player.frame]
        };

        let frame_w = if sprite_sheet && frames.len() > 1 {
            base_w.min(256)
        } else {
            base_w.min(1024)
        };
        let frame_h = if sprite_sheet && frames.len() > 1 {
            base_h.min(256)
        } else {
            base_h.min(1024)
        };
        let total_w = frame_w * (frames.len() as u32);
        let total_h = frame_h;

        let mut img = image::RgbaImage::new(total_w, total_h);

        let yaw_rad = self.render_sun_yaw.to_radians();
        let pitch_rad = self.render_sun_pitch.to_radians();
        let sun_dir = Vec3::new(
            yaw_rad.cos() * pitch_rad.cos(),
            yaw_rad.sin() * pitch_rad.cos(),
            pitch_rad.sin(),
        )
        .normalize_or_zero();
        let view_dir = (-self.camera.forward()).normalize_or_zero();
        let viewport_px = glam::Vec2::new(frame_w as f32, frame_h as f32);

        for (frame_idx, &frame_time) in frames.iter().enumerate() {
            // Bake posed voxel model for this frame
            let mut posed_model = VoxelModel::new(doc.model.size()).map_err(|e| e.to_string())?;
            let pose = doc
                .library
                .active_clip()
                .map(|c| c.evaluate(&doc.rig, frame_time))
                .unwrap_or_else(|| self.evaluated_pose());
            let mats = doc.rig.part_matrices(&pose);

            for (pos, vox) in doc.model.iter() {
                if let Some(m) = mats.get(&vox.part) {
                    let center = pos.as_vec3() + Vec3::splat(0.5);
                    let world = m.transform_point3(center);
                    let dst = world.floor().as_ivec3();
                    if posed_model.in_bounds(dst) {
                        posed_model.set(dst, Voxel::with_part(vox.color, vox.part));
                    }
                } else {
                    posed_model.set(pos, vox);
                }
            }

            let solid_aabb = posed_model.solid_bounds();
            let x_offset = (frame_idx as u32) * frame_w;
            for py in 0..frame_h {
                for px in 0..frame_w {
                    let ray = self.camera.ray_from_screen(
                        glam::Vec2::new(px as f32 + 0.5, py as f32 + 0.5),
                        viewport_px,
                    );
                    if let Some(sb) = solid_aabb {
                        if ray
                            .intersect_aabb(sb.min.as_vec3(), sb.max.as_vec3())
                            .is_none()
                        {
                            continue;
                        }
                    }
                    if let Some(hit) = raycast_voxels(&posed_model, &ray, 10_000.0) {
                        let vox = posed_model.get(hit.pos);
                        let c = doc.palette.color(vox.color);
                        let mat = doc.palette.material(vox.color);
                        let base =
                            Vec3::new(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
                        let n = hit.face.normal_vec3();
                        let hit_point = ray.at(hit.t);

                        // Soft shadow ray toward sun
                        let shadow_origin = hit_point + n * 0.04;
                        let shadow_ray = Ray::new(shadow_origin, sun_dir);
                        let in_shadow = raycast_voxels(&posed_model, &shadow_ray, 256.0).is_some();
                        let shadow_mul = if in_shadow { 0.42 } else { 1.0 };

                        let ndotl = n.dot(sun_dir).max(0.0) * shadow_mul;
                        let half_v = (sun_dir + view_dir).normalize_or_zero();
                        let spec_pow =
                            (2.0 / mat.roughness.clamp(0.08, 1.0).powi(2)).clamp(4.0, 128.0);
                        let spec = n.dot(half_v).max(0.0).powf(spec_pow) * shadow_mul;

                        let mut lit = match mat.kind {
                            MaterialKind::Emissive => {
                                base * (1.15 + mat.emission * 1.45)
                                    + Vec3::splat(mat.emission * 0.18)
                            }
                            MaterialKind::Metal => {
                                let sky = Vec3::new(0.28, 0.36, 0.48).lerp(
                                    Vec3::new(0.85, 0.92, 1.0),
                                    (n.z * 0.5 + 0.5).clamp(0.0, 1.0),
                                );
                                base * (0.25 + ndotl * 0.65)
                                    + base * sky * mat.metalness * 0.55
                                    + base * spec * (0.4 + mat.metalness * 0.6)
                            }
                            MaterialKind::Glass => {
                                let rim = (1.0_f32 - n.dot(view_dir).abs()).powi(2);
                                base * (0.45 + ndotl * 0.55) + Vec3::splat(spec * 0.7 + rim * 0.35)
                            }
                            MaterialKind::Diffuse => {
                                base * (0.30 + ndotl * 0.72) + Vec3::splat(spec * 0.14)
                            }
                        };

                        // Micro-bevel highlight on voxel edges
                        let frac = (hit_point - hit_point.floor() - Vec3::splat(0.5)).abs();
                        let edge = frac.x.max(frac.y).max(frac.z);
                        if edge > 0.46 {
                            lit += Vec3::splat(0.05);
                        }

                        // ACES filmic tone mapping
                        let mapped = (lit * (2.51 * lit + Vec3::splat(0.03)))
                            / (lit * (2.43 * lit + Vec3::splat(0.59)) + Vec3::splat(0.14));
                        let srgb = mapped.clamp(Vec3::ZERO, Vec3::ONE);
                        let alpha = if mat.kind == MaterialKind::Glass {
                            ((1.0 - mat.transparency * 0.55) * 255.0).round() as u8
                        } else {
                            255
                        };
                        img.put_pixel(
                            x_offset + px,
                            py,
                            image::Rgba([
                                (srgb.x * 255.0).round() as u8,
                                (srgb.y * 255.0).round() as u8,
                                (srgb.z * 255.0).round() as u8,
                                alpha,
                            ]),
                        );
                    } else {
                        img.put_pixel(x_offset + px, py, image::Rgba([0, 0, 0, 0]));
                    }
                }
            }
        }

        let mut png_bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut png_bytes);
        img.write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;

        let suffix = if sprite_sheet { "sheet" } else { "render" };
        let file_name = format!("{}_{suffix}.png", doc.meta.name);
        Ok((file_name, png_bytes))
    }

    /// Splits solid voxels into parts by connected color region (up to 16 parts) when
    /// `AutoRig` is invoked on a static model with no existing bones.
    fn auto_create_parts_from_components(&mut self) {
        let seeds: Vec<IVec3> = self.session.doc().model.iter().map(|(p, _)| p).collect();
        let mut visited = FxHashSet::default();
        let mut created = 0usize;
        for seed in seeds {
            if visited.contains(&seed) || created >= 16 {
                continue;
            }
            let mask = select::magic_wand(
                &self.session.doc().model,
                seed,
                &WandOptions {
                    any_color: false,
                    ..WandOptions::default()
                },
            );
            if mask.is_empty() {
                continue;
            }
            for p in mask.iter() {
                visited.insert(p);
            }
            let mut sel = Selection::new();
            sel.set_mask(mask);
            self.session.set_selection("Auto Select Part", sel);
            let name = format!("Part.{}", created + 1);
            if self.session.create_part_from_selection(&name).is_some() {
                created += 1;
            }
        }
        self.session
            .set_selection("Clear Selection", Selection::new());
    }
}
