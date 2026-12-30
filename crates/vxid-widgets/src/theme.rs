//! Blender-like dark theme with a cyan or orange accent, responsive metrics.

use egui::{
    epaint::Shadow, style::ScrollStyle, Color32, Context, CornerRadius, FontFamily, FontId, Id,
    Margin, Stroke, TextStyle, Vec2,
};

/// Color constants of the Voxel-ID look (taken from Blender's default theme
/// and the Voxel-ID application icon).
pub mod palette {
    pub use egui::Color32;

    /// Window / viewport background `#1D1D1D`.
    pub const BG: Color32 = Color32::from_rgb(0x1D, 0x1D, 0x1D);
    /// Panel background `#303030`.
    pub const PANEL: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    /// Panel header / section title `#3D3D3D`.
    pub const HEADER: Color32 = Color32::from_rgb(0x3D, 0x3D, 0x3D);
    /// Button / field background `#545454`.
    pub const WIDGET: Color32 = Color32::from_rgb(0x54, 0x54, 0x54);
    /// Hovered button background.
    pub const WIDGET_HOVER: Color32 = Color32::from_rgb(0x65, 0x65, 0x65);
    /// Text fields and sunken areas.
    pub const FIELD: Color32 = Color32::from_rgb(0x28, 0x28, 0x28);
    /// Thin separators and outlines.
    pub const SEPARATOR: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
    /// Main text `#E6E6E6`.
    pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
    /// Secondary text.
    pub const TEXT_WEAK: Color32 = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    /// Cyan accent `#38D9F5` (icon glow).
    pub const CYAN: Color32 = Color32::from_rgb(0x38, 0xD9, 0xF5);
    /// Orange accent `#FF9A2E` (icon glow).
    pub const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x9A, 0x2E);
    /// X axis `#FF3352`.
    pub const AXIS_X: Color32 = Color32::from_rgb(0xFF, 0x33, 0x52);
    /// Y axis `#8BDC00`.
    pub const AXIS_Y: Color32 = Color32::from_rgb(0x8B, 0xDC, 0x00);
    /// Z axis `#2890FF`.
    pub const AXIS_Z: Color32 = Color32::from_rgb(0x28, 0x90, 0xFF);
    /// Destructive actions / errors.
    pub const RED: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x5E);
    /// Success / playback.
    pub const GREEN: Color32 = Color32::from_rgb(0x5E, 0xD8, 0x6A);
    /// Warnings / light.
    pub const YELLOW: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3F);
    /// Files / information.
    pub const BLUE: Color32 = Color32::from_rgb(0x4C, 0x9B, 0xFF);
    /// Curves / interpolation.
    pub const PURPLE: Color32 = Color32::from_rgb(0xB0, 0x82, 0xFF);
    /// Light metallic gray (icon cubes, top face).
    pub const METAL_LIGHT: Color32 = Color32::from_rgb(0xC4, 0xC9, 0xD0);
    /// Medium metallic gray (icon cubes, left face).
    pub const METAL: Color32 = Color32::from_rgb(0x8E, 0x94, 0x9C);
    /// Dark metallic gray (icon cubes, right face).
    pub const METAL_DARK: Color32 = Color32::from_rgb(0x5C, 0x62, 0x6A);

    /// Linear interpolation between two colors (`t` clamped to `0..=1`).
    pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgba_premultiplied(
            m(a.r(), b.r()),
            m(a.g(), b.g()),
            m(a.b(), b.b()),
            m(a.a(), b.a()),
        )
    }

    /// Multiplies the RGB channels (`f < 1` darkens, `f > 1` brightens).
    pub fn shade(c: Color32, f: f32) -> Color32 {
        let m = |x: u8| (x as f32 * f).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgba_premultiplied(m(c.r()), m(c.g()), m(c.b()), c.a())
    }
}

/// Highlight color of the interface (always one of the icon's glow colors).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Accent {
    /// Cyan `#38D9F5`.
    #[default]
    Cyan,
    /// Orange `#FF9A2E`.
    Orange,
}

impl Accent {
    /// Both accents.
    pub const ALL: [Accent; 2] = [Accent::Cyan, Accent::Orange];

    /// The accent color.
    pub const fn color(self) -> Color32 {
        match self {
            Accent::Cyan => palette::CYAN,
            Accent::Orange => palette::ORANGE,
        }
    }

    /// The complementary accent (used for secondary highlights).
    pub const fn other(self) -> Accent {
        match self {
            Accent::Cyan => Accent::Orange,
            Accent::Orange => Accent::Cyan,
        }
    }

    /// Accent blended into the panel color: background of selected items.
    pub fn selection_bg(self) -> Color32 {
        palette::lerp(palette::PANEL, self.color(), 0.42)
    }

    /// i18n key of the accent name (`settings.accent.*`).
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Accent::Cyan => "settings.accent.cyan",
            Accent::Orange => "settings.accent.orange",
        }
    }

    /// Stable identifier for persistence (`"cyan"` / `"orange"`).
    pub const fn code(self) -> &'static str {
        match self {
            Accent::Cyan => "cyan",
            Accent::Orange => "orange",
        }
    }

    /// Parses [`Accent::code`].
    pub fn from_code(code: &str) -> Option<Accent> {
        match code {
            "cyan" => Some(Accent::Cyan),
            "orange" => Some(Accent::Orange),
            _ => None,
        }
    }
}

/// Screen-size class used to choose between desktop panels and mobile drawers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LayoutClass {
    /// Narrower than [`LayoutClass::PHONE_MAX`] points.
    Phone,
    /// Up to [`LayoutClass::TABLET_MAX`] points.
    Tablet,
    /// Wide screens.
    Desktop,
}

impl LayoutClass {
    /// Largest width (points) still considered a phone.
    pub const PHONE_MAX: f32 = 600.0;
    /// Largest width (points) still considered a tablet.
    pub const TABLET_MAX: f32 = 1024.0;

    /// Classifies a screen width in points.
    pub fn from_width(width: f32) -> LayoutClass {
        if width < Self::PHONE_MAX {
            LayoutClass::Phone
        } else if width < Self::TABLET_MAX {
            LayoutClass::Tablet
        } else {
            LayoutClass::Desktop
        }
    }

    /// Classifies the current screen of `ctx`.
    pub fn of(ctx: &Context) -> LayoutClass {
        Self::from_width(ctx.screen_rect().width())
    }

    /// `true` for phones and tablets (drawers instead of docked panels).
    pub fn is_compact(self) -> bool {
        self != LayoutClass::Desktop
    }
}

/// Size metrics derived from the theme (bigger hit targets in touch mode).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Side of a square icon button, in points.
    pub button: f32,
    /// Side of the icon drawn inside a button.
    pub icon: f32,
    /// Height of a property row.
    pub row_height: f32,
    /// Gap between toolbar items.
    pub gap: f32,
    /// Side of a palette color swatch.
    pub swatch: f32,
}

impl Metrics {
    /// Desktop (mouse) metrics.
    pub const DESKTOP: Metrics = Metrics {
        button: 28.0,
        icon: 18.0,
        row_height: 20.0,
        gap: 2.0,
        swatch: 16.0,
    };
    /// Touch metrics (≈ 44 px recommended minimum hit target).
    pub const TOUCH: Metrics = Metrics {
        button: 42.0,
        icon: 26.0,
        row_height: 34.0,
        gap: 4.0,
        swatch: 28.0,
    };
}

/// User-facing appearance settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Highlight color.
    pub accent: Accent,
    /// Global interface scale (zoom factor), typically `0.75..=2.0`.
    pub ui_scale: f32,
    /// Larger widgets and hit targets for touch screens.
    pub touch_mode: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            accent: Accent::Cyan,
            ui_scale: 1.0,
            touch_mode: false,
        }
    }
}

impl Theme {
    /// Size metrics for this theme.
    pub fn metrics(&self) -> Metrics {
        if self.touch_mode {
            Metrics::TOUCH
        } else {
            Metrics::DESKTOP
        }
    }

    /// Builds the complete egui [`egui::Style`] for this theme.
    pub fn style(&self) -> egui::Style {
        build_style(self)
    }
}

fn theme_id() -> Id {
    Id::new("vxid_widgets::theme")
}

/// Returns the theme last passed to [`apply`] (or the default theme).
pub fn current(ctx: &Context) -> Theme {
    ctx.data(|d| d.get_temp::<Theme>(theme_id()))
        .unwrap_or_default()
}

/// Accent color of the current theme.
pub fn accent_color(ctx: &Context) -> Color32 {
    current(ctx).accent.color()
}

/// Applies `theme` to `ctx`: forces dark mode, installs the Voxel-ID style,
/// sets the zoom factor and remembers the theme for the widgets of this crate.
///
/// Cheap enough to call every frame; work is only done when the theme changed.
pub fn apply(ctx: &Context, theme: &Theme) {
    let stored = ctx.data(|d| d.get_temp::<Theme>(theme_id()));
    if stored.as_ref() != Some(theme)
        || ctx.style().visuals.selection.bg_fill != theme.accent.selection_bg()
    {
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_style_of(egui::Theme::Dark, build_style(theme));
        ctx.data_mut(|d| d.insert_temp(theme_id(), *theme));
    }
    let scale = theme.ui_scale.clamp(0.5, 3.0);
    if (ctx.zoom_factor() - scale).abs() > f32::EPSILON {
        ctx.set_zoom_factor(scale);
    }
}

fn build_style(theme: &Theme) -> egui::Style {
    use palette::*;
    let accent = theme.accent.color();
    let touch = theme.touch_mode;
    let mut style = egui::Style::default();
    let radius = CornerRadius::same(4);

    // --- text ----------------------------------------------------------------
    let bump = if touch { 3.0 } else { 0.0 };
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(10.0 + bump, FontFamily::Proportional),
        ),
        (
            TextStyle::Body,
            FontId::new(12.5 + bump, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(12.5 + bump, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(15.0 + bump, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(11.5 + bump, FontFamily::Monospace),
        ),
    ]
    .into();

    // --- spacing -------------------------------------------------------------
    let s = &mut style.spacing;
    s.item_spacing = if touch {
        Vec2::new(6.0, 6.0)
    } else {
        Vec2::new(4.0, 3.0)
    };
    s.button_padding = if touch {
        Vec2::new(10.0, 6.0)
    } else {
        Vec2::new(6.0, 2.0)
    };
    s.interact_size = if touch {
        Vec2::new(40.0, 36.0)
    } else {
        Vec2::new(36.0, 20.0)
    };
    s.window_margin = Margin::same(6);
    s.menu_margin = Margin::same(4);
    s.indent = if touch { 20.0 } else { 14.0 };
    s.icon_width = if touch { 20.0 } else { 13.0 };
    s.icon_width_inner = if touch { 12.0 } else { 7.0 };
    s.icon_spacing = 4.0;
    s.slider_width = 120.0;
    s.combo_width = 120.0;
    s.tooltip_width = 300.0;
    s.menu_width = 180.0;
    s.scroll = ScrollStyle {
        bar_width: if touch { 10.0 } else { 6.0 },
        floating_width: 2.0,
        handle_min_length: 16.0,
        ..ScrollStyle::floating()
    };

    // --- interaction ---------------------------------------------------------
    style.interaction.tooltip_delay = 0.35;
    style.interaction.show_tooltips_only_when_still = false;
    style.interaction.selectable_labels = false;
    style.animation_time = 0.12;

    // --- visuals -------------------------------------------------------------
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = None;
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, SEPARATOR);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = radius;
    v.window_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = Shadow {
        offset: [0, 3],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(100),
    };
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    v.code_bg_color = Color32::from_rgb(0x26, 0x26, 0x26);
    v.hyperlink_color = accent;
    v.warn_fg_color = YELLOW;
    v.error_fg_color = RED;
    v.striped = true;
    v.slider_trailing_fill = true;
    v.collapsing_header_frame = true;
    v.indent_has_left_vline = true;
    v.window_highlight_topmost = false;
    v.resize_corner_size = 10.0;
    v.text_cursor.stroke = Stroke::new(2.0_f32, accent);
    v.selection.bg_fill = theme.accent.selection_bg();
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, SEPARATOR);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = WIDGET;
    w.inactive.weak_bg_fill = HEADER;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, SEPARATOR);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.inactive.corner_radius = radius;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = WIDGET_HOVER;
    w.hovered.weak_bg_fill = Color32::from_rgb(0x4A, 0x4A, 0x4A);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, accent.gamma_multiply(0.7));
    w.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = theme.accent.selection_bg();
    w.active.weak_bg_fill = theme.accent.selection_bg();
    w.active.bg_stroke = Stroke::new(1.0_f32, accent);
    w.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = HEADER;
    w.open.weak_bg_fill = HEADER;
    w.open.bg_stroke = Stroke::new(1.0_f32, accent.gamma_multiply(0.5));
    w.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.open.corner_radius = radius;

    style
}
