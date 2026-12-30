//! Procedural, animated, colored vector icons.
//!
//! Every [`Icon`] is drawn with egui shapes (paths, polygons, circles) inside
//! any rectangle, so icons are crisp at every size and DPI — no bitmaps.
//! Each icon has default colors and a hover animation driven by
//! [`IconState::hover`] (eased `0..=1`) and [`IconState::time`] (looping
//! animations while hovered).
//!
//! ```no_run
//! # fn demo(ui: &mut egui::Ui) {
//! use vxid_widgets::icons::{paint_icon, Icon, IconState};
//! let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
//! paint_icon(ui.painter(), rect, Icon::Settings, IconState::default());
//! # }
//! ```

mod anim;
mod edit;
mod files;
mod interface;
pub(crate) mod pen;
mod shapes;
mod tools;
mod view;

use egui::{Color32, Painter, Rect};

use crate::theme::palette::*;
use pen::Pen;

/// Visual state of an icon for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconState {
    /// Eased hover amount in `0..=1` (0 = idle, 1 = fully hovered).
    pub hover: f32,
    /// The owning control is selected / toggled on (slightly brighter, glows).
    pub active: bool,
    /// Grayed out.
    pub disabled: bool,
    /// Seconds since the hover started; drives looping hover animations.
    /// Absolute time also works (animations simply start at a random phase).
    pub time: f64,
    /// Replaces the icon's primary color.
    pub tint: Option<Color32>,
}

impl IconState {
    /// Idle icon.
    pub const IDLE: IconState = IconState {
        hover: 0.0,
        active: false,
        disabled: false,
        time: 0.0,
        tint: None,
    };

    /// Hovered icon with the given eased amount and time since hover start.
    pub fn hovered(hover: f32, time: f64) -> IconState {
        IconState {
            hover,
            time,
            ..IconState::IDLE
        }
    }

    /// Builder: sets [`IconState::active`].
    pub fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Builder: sets [`IconState::disabled`].
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Builder: sets [`IconState::tint`].
    pub fn with_tint(mut self, tint: Color32) -> Self {
        self.tint = Some(tint);
        self
    }
}

/// Icon families (used for default colors and by galleries / menus).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IconCategory {
    /// Application logo.
    Brand,
    /// Selection, brushes, transform and rig tools.
    Tool,
    /// Volume edit operations and clipboard.
    Edit,
    /// Shape generators.
    Shape,
    /// Files, import / export.
    File,
    /// Viewport and visibility.
    View,
    /// Playback, keyframes and interpolation.
    Animation,
    /// Generic interface glyphs and status.
    Interface,
}

impl IconCategory {
    /// All categories in display order.
    pub const ALL: [IconCategory; 8] = [
        IconCategory::Brand,
        IconCategory::Tool,
        IconCategory::Edit,
        IconCategory::Shape,
        IconCategory::File,
        IconCategory::View,
        IconCategory::Animation,
        IconCategory::Interface,
    ];

    /// Stable identifier.
    pub const fn key(self) -> &'static str {
        match self {
            IconCategory::Brand => "brand",
            IconCategory::Tool => "tool",
            IconCategory::Edit => "edit",
            IconCategory::Shape => "shape",
            IconCategory::File => "file",
            IconCategory::View => "view",
            IconCategory::Animation => "animation",
            IconCategory::Interface => "interface",
        }
    }
}

macro_rules! define_icons {
    ($( $(#[doc = $doc:literal])* $name:ident => $key:literal, $cat:ident; )*) => {
        /// Every icon of the Voxel-ID interface.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Icon {
            $( $(#[doc = $doc])* $name, )*
        }

        impl Icon {
            /// All icons, in category order.
            pub const ALL: &'static [Icon] = &[$(Icon::$name),*];

            /// Unique, stable snake_case identifier (e.g. `"magic_wand"`).
            pub const fn key(self) -> &'static str {
                match self { $(Icon::$name => $key),* }
            }

            /// Family of the icon.
            pub const fn category(self) -> IconCategory {
                match self { $(Icon::$name => IconCategory::$cat),* }
            }
        }
    };
}

define_icons! {
    /// The Voxel-ID logo: metallic and glowing cubes on RGB axes.
    Logo => "logo", Brand;

    /// Pointer selection.
    Select => "select", Tool;
    /// Rectangle (marquee) selection.
    SelectBox => "select_box", Tool;
    /// Magic wand selection.
    MagicWand => "magic_wand", Tool;
    /// Add-voxels mode.
    Attach => "attach", Tool;
    /// Erase mode.
    Erase => "erase", Tool;
    /// Paint mode.
    Paint => "paint", Tool;
    /// Single-voxel brush.
    BrushVoxel => "brush_voxel", Tool;
    /// Line brush.
    BrushLine => "brush_line", Tool;
    /// Box brush.
    BrushBox => "brush_box", Tool;
    /// Sphere brush.
    BrushSphere => "brush_sphere", Tool;
    /// Circle (disc) brush.
    BrushCircle => "brush_circle", Tool;
    /// Face extrusion brush.
    BrushFace => "brush_face", Tool;
    /// Flood fill (paint bucket).
    Fill => "fill", Tool;
    /// Color picker (eyedropper).
    Picker => "picker", Tool;
    /// Move / translate.
    Move => "move", Tool;
    /// Rotate.
    Rotate => "rotate", Tool;
    /// Scale.
    Scale => "scale", Tool;
    /// Pivot / anchor point.
    Pivot => "pivot", Tool;
    /// Bone / animated part.
    Bone => "bone", Tool;
    /// Helper / control point.
    Helper => "helper", Tool;
    /// Automatic rig.
    AutoRig => "auto_rig", Tool;
    /// Mirror (generic).
    Mirror => "mirror", Tool;
    /// Mirror across X.
    MirrorX => "mirror_x", Tool;
    /// Mirror across Y.
    MirrorY => "mirror_y", Tool;
    /// Mirror across Z.
    MirrorZ => "mirror_z", Tool;

    /// Undo.
    Undo => "undo", Edit;
    /// Redo.
    Redo => "redo", Edit;
    /// Copy.
    Copy => "copy", Edit;
    /// Paste.
    Paste => "paste", Edit;
    /// Cut.
    Cut => "cut", Edit;
    /// Delete (trash can).
    Trash => "trash", Edit;
    /// Clear volume.
    Clear => "clear", Edit;
    /// Invert solid / empty.
    Invert => "invert", Edit;
    /// Flip.
    Flip => "flip", Edit;
    /// Rotate 90°.
    Rotate90 => "rotate_90", Edit;
    /// Shift / loop voxels.
    Shift => "shift", Edit;
    /// Scale ×2.
    ScaleUp => "scale_up", Edit;
    /// Scale ½.
    ScaleDown => "scale_down", Edit;
    /// Hollow out.
    Hollow => "hollow", Edit;
    /// Outline.
    Outline => "outline", Edit;
    /// Erode.
    Erode => "erode", Edit;
    /// Crop to content.
    Crop => "crop", Edit;
    /// Center model.
    Center => "center", Edit;
    /// Replace color.
    ReplaceColor => "replace_color", Edit;
    /// Noise.
    Noise => "noise", Edit;

    /// Shape generators (group).
    Shapes => "shapes", Shape;
    /// Sphere generator.
    Sphere => "sphere", Shape;
    /// Cylinder generator.
    Cylinder => "cylinder", Shape;
    /// Cone generator.
    Cone => "cone", Shape;
    /// Torus generator.
    Torus => "torus", Shape;
    /// Stepped pyramid generator.
    Pyramid => "pyramid", Shape;
    /// Noise terrain generator.
    Terrain => "terrain", Shape;
    /// Menger sponge generator.
    Menger => "menger", Shape;

    /// New project.
    New => "new", File;
    /// Open project.
    Open => "open", File;
    /// Save.
    Save => "save", File;
    /// Save as.
    SaveAs => "save_as", File;
    /// Import.
    Import => "import", File;
    /// Export.
    Export => "export", File;
    /// Image file.
    Image => "image", File;
    /// Color palette.
    Palette => "palette", File;
    /// Open folder.
    FolderOpen => "folder_open", File;

    /// Perspective projection.
    Perspective => "perspective", View;
    /// Orthographic projection.
    Ortho => "ortho", View;
    /// Ground grid.
    Grid => "grid", View;
    /// Volume bounds.
    Bounds => "bounds", View;
    /// Wireframe overlay.
    Wireframe => "wireframe", View;
    /// Visible.
    Eye => "eye", View;
    /// Hidden.
    EyeClosed => "eye_closed", View;
    /// Locked.
    Lock => "lock", View;
    /// Unlocked.
    Unlock => "unlock", View;
    /// Frame all.
    FrameAll => "frame_all", View;
    /// Camera.
    Camera => "camera", View;
    /// Light bulb.
    Light => "light", View;
    /// Sun light.
    Sun => "sun", View;
    /// Fullscreen.
    Fullscreen => "fullscreen", View;

    /// Play.
    Play => "play", Animation;
    /// Pause.
    Pause => "pause", Animation;
    /// Stop.
    Stop => "stop", Animation;
    /// Next frame.
    StepForward => "step_forward", Animation;
    /// Previous frame.
    StepBack => "step_back", Animation;
    /// Jump to start.
    JumpStart => "jump_start", Animation;
    /// Jump to end.
    JumpEnd => "jump_end", Animation;
    /// Loop playback.
    Loop => "loop", Animation;
    /// Ping-pong playback.
    PingPong => "ping_pong", Animation;
    /// Play once.
    Once => "once", Animation;
    /// Keyframe diamond.
    Keyframe => "keyframe", Animation;
    /// Insert keyframe.
    KeyframeAdd => "keyframe_add", Animation;
    /// Delete keyframe.
    KeyframeRemove => "keyframe_remove", Animation;
    /// Animation clip (film strip).
    Clip => "clip", Animation;
    /// Clip group.
    Group => "group", Animation;
    /// Timeline.
    Timeline => "timeline", Animation;
    /// Graph editor.
    Graph => "graph", Animation;
    /// Constant interpolation.
    InterpConstant => "interp_constant", Animation;
    /// Linear interpolation.
    InterpLinear => "interp_linear", Animation;
    /// Bézier interpolation.
    InterpBezier => "interp_bezier", Animation;

    /// Add.
    Plus => "plus", Interface;
    /// Remove.
    Minus => "minus", Interface;
    /// Rename.
    Rename => "rename", Interface;
    /// Duplicate.
    Duplicate => "duplicate", Interface;
    /// Settings (gear).
    Settings => "settings", Interface;
    /// Language (globe).
    Language => "language", Interface;
    /// Help.
    Help => "help", Interface;
    /// Information.
    Info => "info", Interface;
    /// Warning.
    Warning => "warning", Interface;
    /// Error.
    Error => "error", Interface;
    /// Success / confirm.
    Check => "check", Interface;
    /// Close.
    Close => "close", Interface;
    /// Hamburger menu.
    Menu => "menu", Interface;
    /// Expanded / dropdown chevron.
    ChevronDown => "chevron_down", Interface;
    /// Collapsed chevron.
    ChevronRight => "chevron_right", Interface;
    /// Search.
    Search => "search", Interface;
    /// Model workspace.
    WorkspaceModel => "workspace_model", Interface;
    /// Animate workspace.
    WorkspaceAnimate => "workspace_animate", Interface;
    /// Render workspace.
    WorkspaceRender => "workspace_render", Interface;
    /// Keyboard.
    Keyboard => "keyboard", Interface;
    /// Mouse.
    Mouse => "mouse", Interface;
    /// Touch input.
    Touch => "touch", Interface;
}

impl Icon {
    /// Looks an icon up by its [`Icon::key`].
    pub fn from_key(key: &str) -> Option<Icon> {
        Icon::ALL.iter().copied().find(|i| i.key() == key)
    }

    /// Default `(primary, secondary)` colors. The primary color is the one
    /// replaced by [`IconState::tint`].
    pub fn colors(self) -> (Color32, Color32) {
        use Icon::*;
        match self {
            Logo => (CYAN, ORANGE),
            // selection & transform: cyan; brushes & modes: orange
            Select | SelectBox | MagicWand | Move | Rotate | Scale | Mirror => (CYAN, ORANGE),
            Attach => (CYAN, GREEN),
            Erase => (RED, TEXT),
            Paint | BrushVoxel | BrushLine | BrushBox | BrushSphere | BrushCircle | BrushFace
            | Fill | Picker => (ORANGE, CYAN),
            Pivot | Helper => (ORANGE, CYAN),
            Bone | AutoRig => (CYAN, ORANGE),
            MirrorX => (AXIS_X, TEXT),
            MirrorY => (AXIS_Y, TEXT),
            MirrorZ => (AXIS_Z, TEXT),
            Undo => (CYAN, TEXT),
            Redo => (ORANGE, TEXT),
            Trash | Clear => (RED, TEXT),
            Copy | Paste | Cut | Invert | Flip | Rotate90 | Shift | ScaleUp | ScaleDown
            | Hollow | Outline | Erode | Crop | Center | Noise => (CYAN, ORANGE),
            ReplaceColor => (CYAN, ORANGE),
            Shapes | Sphere | Cylinder | Cone | Torus | Pyramid | Menger => (CYAN, ORANGE),
            Terrain => (GREEN, YELLOW),
            New | Save | SaveAs | Image => (BLUE, ORANGE),
            Open | FolderOpen => (BLUE, YELLOW),
            Import => (GREEN, TEXT),
            Export => (ORANGE, TEXT),
            Palette => (ORANGE, CYAN),
            Perspective | Ortho | Grid | Bounds | Wireframe | FrameAll | Fullscreen => {
                (CYAN, ORANGE)
            }
            Eye => (CYAN, TEXT),
            EyeClosed => (TEXT_WEAK, TEXT),
            Lock | Unlock => (YELLOW, TEXT),
            Camera => (CYAN, ORANGE),
            Light | Sun => (YELLOW, ORANGE),
            Play => (GREEN, TEXT),
            Pause => (YELLOW, TEXT),
            Stop => (RED, TEXT),
            StepForward | StepBack | JumpStart | JumpEnd => (TEXT, CYAN),
            Loop | PingPong | Once => (CYAN, ORANGE),
            Keyframe | KeyframeAdd | KeyframeRemove => (ORANGE, YELLOW),
            Clip | Group | Timeline => (CYAN, ORANGE),
            Graph | InterpConstant | InterpLinear | InterpBezier => (PURPLE, ORANGE),
            Plus => (GREEN, TEXT),
            Minus => (RED, TEXT),
            Rename => (CYAN, ORANGE),
            Duplicate => (CYAN, ORANGE),
            Settings => (TEXT, CYAN),
            Language => (CYAN, ORANGE),
            Help | Info => (BLUE, TEXT),
            Warning => (YELLOW, BG),
            Error => (RED, TEXT),
            Check => (GREEN, TEXT),
            Close => (TEXT, RED),
            Menu | ChevronDown | ChevronRight => (TEXT, CYAN),
            Search => (CYAN, TEXT),
            WorkspaceModel => (CYAN, ORANGE),
            WorkspaceAnimate => (ORANGE, CYAN),
            WorkspaceRender => (CYAN, YELLOW),
            Keyboard | Mouse | Touch => (CYAN, TEXT),
        }
    }
}

/// Paints `icon` inside `rect` (fitted as a centered square).
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, state: IconState) {
    let (pri, sec) = icon.colors();
    let pri = state.tint.unwrap_or(pri);
    let pri = if state.active {
        lerp(pri, Color32::WHITE, 0.12)
    } else {
        pri
    };
    let time = (state.time % 10_000.0) as f32;
    let mut pen = Pen::new(
        painter,
        rect,
        pen::ease_out_cubic(state.hover),
        time,
        state.active,
        state.disabled,
        pri,
        sec,
    );
    if !state.disabled {
        let glow = pen.t * 0.9 + if state.active { 0.45 } else { 0.0 };
        pen.glow((12.0, 12.0), 11.5, pri, glow);
        // subtle "lift" on hover
        let s = 1.0 + 0.06 * pen.t;
        pen.scale(12.0, 12.0, s, s);
    }
    match icon.category() {
        IconCategory::Brand | IconCategory::Tool => tools::draw(&mut pen, icon),
        IconCategory::Edit => edit::draw(&mut pen, icon),
        IconCategory::Shape => shapes::draw(&mut pen, icon),
        IconCategory::File => files::draw(&mut pen, icon),
        IconCategory::View => view::draw(&mut pen, icon),
        IconCategory::Animation => anim::draw(&mut pen, icon),
        IconCategory::Interface => interface::draw(&mut pen, icon),
    }
}
