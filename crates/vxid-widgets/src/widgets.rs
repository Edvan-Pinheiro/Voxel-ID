//! Reusable Blender-styled widgets with animated vector icons and rich tooltips.

use std::hash::Hash;
use std::ops::RangeInclusive;

use egui::{
    emath::Numeric, Align, Color32, CornerRadius, DragValue, FontId, Frame, Id, Layout, Margin,
    Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2,
};
use vxid_i18n::{tr, try_tr};

use crate::icons::{paint_icon, Icon, IconState};
use crate::theme::{self, palette};

// =============================================================================
//  Hover animation helper
// =============================================================================

/// Computes the animated [`IconState`] for `resp` and schedules a repaint while
/// hovered so looping icon animations stay smooth.
pub fn animated_icon_state(ui: &Ui, resp: &Response, active: bool) -> IconState {
    let disabled = !ui.is_enabled();
    let hovered = resp.hovered() && !disabled;
    let hover = ui.ctx().animate_bool(resp.id.with("vxid_hover"), hovered);
    let time = ui.input(|i| i.time);
    // Repaint only while the hover transition eases in/out, never spinning at 60 FPS while idle.
    if hover > 0.001 && hover < 0.999 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    IconState {
        hover,
        active,
        disabled,
        time,
        tint: None,
    }
}

// =============================================================================
//  Rich tooltips
// =============================================================================

/// Rich tooltip descriptor: animated vector icon, bold title, optional keyboard
/// shortcut chip, and detailed description paragraph.
#[derive(Clone, Copy, Debug)]
pub struct Tip<'a> {
    /// Optional vector icon rendered on the left of the tooltip header.
    pub icon: Option<Icon>,
    /// Bold title shown at the top of the tooltip.
    pub title: &'a str,
    /// Longer explanation shown below the header.
    pub desc: &'a str,
    /// Optional keyboard shortcut (e.g. `"Ctrl+Z"`, `"B"`).
    pub shortcut: Option<&'a str>,
}

impl<'a> Tip<'a> {
    /// Creates a tooltip with a title.
    pub const fn new(title: &'a str) -> Self {
        Self {
            icon: None,
            title,
            desc: "",
            shortcut: None,
        }
    }

    /// Creates a tooltip from an i18n key (`key` for the title and
    /// `"{key}.tip"` for the detailed description if present).
    pub fn from_key(key: &'a str) -> Self {
        let title = tr(key);
        let tip_key = format!("{key}.tip");
        let desc = try_tr(&tip_key).unwrap_or("");
        Self {
            icon: None,
            title,
            desc,
            shortcut: None,
        }
    }

    /// Sets the vector icon displayed in the tooltip.
    pub const fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the detailed description text.
    pub const fn desc(mut self, desc: &'a str) -> Self {
        self.desc = desc;
        self
    }

    /// Sets the keyboard shortcut chip.
    pub const fn shortcut(mut self, shortcut: &'a str) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Renders this tooltip inside a tooltip [`Ui`].
    pub fn show(self, ui: &mut Ui) {
        ui.set_max_width(280.0);
        let time = ui.input(|i| i.time);

        ui.horizontal(|ui| {
            if let Some(icon) = self.icon {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                paint_icon(ui.painter(), rect, icon, IconState::hovered(1.0, time));
            }
            ui.label(
                RichText::new(self.title)
                    .strong()
                    .size(13.0)
                    .color(palette::TEXT),
            );
            if let Some(sc) = self.shortcut.filter(|s| !s.is_empty()) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    kbd_chip(ui, sc);
                });
            }
        });

        if !self.desc.is_empty() {
            ui.add_space(2.0);
            ui.label(
                RichText::new(self.desc)
                    .size(11.5)
                    .color(palette::TEXT_WEAK),
            );
        }
    }
}

/// Extension trait on [`egui::Response`] to attach rich Voxel-ID tooltips.
pub trait ToolTipExt {
    /// Attaches a [`Tip`] to this response (works both when enabled and disabled).
    fn with_tip(self, tip: Tip<'_>) -> Self;

    /// Attaches a rich tooltip with explicit `title`, `desc`, optional `icon` and `shortcut`.
    fn tip(self, icon: Option<Icon>, title: &str, desc: &str, shortcut: Option<&str>) -> Self;

    /// Attaches a rich tooltip localized from `i18n_key` (`tr(key)` + `tr("{key}.tip")`).
    fn tip_key(self, icon: Option<Icon>, i18n_key: &str, shortcut: Option<&str>) -> Self;
}

impl ToolTipExt for Response {
    fn with_tip(self, tip: Tip<'_>) -> Self {
        if !self.hovered() && !self.contains_pointer() {
            return self;
        }
        let icon = tip.icon;
        let title = tip.title.to_owned();
        let desc = tip.desc.to_owned();
        let shortcut = tip.shortcut.map(str::to_owned);
        self.on_hover_ui(|ui| {
            Tip {
                icon,
                title: &title,
                desc: &desc,
                shortcut: shortcut.as_deref(),
            }
            .show(ui);
        })
        .on_disabled_hover_ui(|ui| {
            Tip {
                icon,
                title: &title,
                desc: &desc,
                shortcut: shortcut.as_deref(),
            }
            .show(ui);
        })
    }

    fn tip(self, icon: Option<Icon>, title: &str, desc: &str, shortcut: Option<&str>) -> Self {
        if !self.hovered() && !self.contains_pointer() {
            return self;
        }
        let mut t = Tip::new(title).desc(desc);
        if let Some(i) = icon {
            t = t.icon(i);
        }
        if let Some(s) = shortcut {
            t = t.shortcut(s);
        }
        self.with_tip(t)
    }

    fn tip_key(self, icon: Option<Icon>, i18n_key: &str, shortcut: Option<&str>) -> Self {
        if !self.hovered() && !self.contains_pointer() {
            return self;
        }
        let mut t = Tip::from_key(i18n_key);
        if let Some(i) = icon {
            t = t.icon(i);
        }
        if let Some(s) = shortcut {
            t = t.shortcut(s);
        }
        self.with_tip(t)
    }
}

// =============================================================================
//  Icon buttons & toggles
// =============================================================================

/// Draws a non-interactive (hover-animated) vector icon of `size` × `size` points.
pub fn icon_widget(ui: &mut Ui, icon: Icon, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let state = animated_icon_state(ui, &resp, false);
        paint_icon(ui.painter(), rect, icon, state);
    }
    resp
}

/// Square icon-only button using the current theme's button size.
pub fn icon_button(ui: &mut Ui, icon: Icon) -> Response {
    let m = theme::current(ui.ctx()).metrics();
    icon_selectable_sized(ui, icon, false, m.button)
}

/// Square icon-only button with an explicit side in points.
pub fn icon_button_sized(ui: &mut Ui, icon: Icon, side: f32) -> Response {
    icon_selectable_sized(ui, icon, false, side)
}

/// Square selectable icon button (highlighted when `selected` is `true`).
pub fn icon_selectable(ui: &mut Ui, icon: Icon, selected: bool) -> Response {
    let m = theme::current(ui.ctx()).metrics();
    icon_selectable_sized(ui, icon, selected, m.button)
}

/// Square selectable icon button with an explicit side in points.
pub fn icon_selectable_sized(ui: &mut Ui, icon: Icon, selected: bool, side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    if ui.is_rect_visible(rect) {
        let th = theme::current(ui.ctx());
        let accent = th.accent.color();
        let state = animated_icon_state(ui, &resp, selected);

        let bg = if selected {
            th.accent.selection_bg()
        } else if resp.is_pointer_button_down_on() {
            palette::HEADER
        } else {
            palette::lerp(palette::WIDGET, palette::WIDGET_HOVER, state.hover)
        };
        let border = if selected {
            Stroke::new(1.2_f32, accent)
        } else if state.hover > 0.01 {
            Stroke::new(
                1.0_f32,
                palette::lerp(palette::SEPARATOR, accent, state.hover * 0.75),
            )
        } else {
            Stroke::new(1.0_f32, palette::SEPARATOR)
        };

        ui.painter()
            .rect(rect, CornerRadius::same(4), bg, border, StrokeKind::Inside);

        let pad = (side * 0.16).clamp(2.5, 6.0);
        paint_icon(ui.painter(), rect.shrink(pad), icon, state);
    }
    resp
}

/// Square toggle button that flips `*selected` when clicked.
pub fn icon_toggle(ui: &mut Ui, icon: Icon, selected: &mut bool) -> Response {
    let mut resp = icon_selectable(ui, icon, *selected);
    if resp.clicked() {
        *selected = !*selected;
        resp.mark_changed();
    }
    resp
}

/// Button with a vector icon on the left and a short text label on the right.
pub fn icon_label_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    icon_label_selectable(ui, icon, label, false)
}

/// Selectable button with a vector icon on the left and a short text label on the right.
pub fn icon_label_selectable(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    icon_label_selectable_sized(ui, icon, label, selected, None)
}

/// Selectable button with a vector icon, label, and optional explicit width.
pub fn icon_label_selectable_sized(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    explicit_width: Option<f32>,
) -> Response {
    let th = theme::current(ui.ctx());
    let m = th.metrics();
    let font = ui
        .style()
        .text_styles
        .get(&TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| FontId::proportional(12.0));
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette::TEXT);
    let pad_x = if th.touch_mode { 8.0 } else { 5.5 };
    let gap = 4.5;
    let natural_w = pad_x * 2.0 + m.icon + gap + galley.size().x;
    let width = explicit_width.unwrap_or(natural_w).max(24.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, m.button), Sense::click());

    if ui.is_rect_visible(rect) {
        let accent = th.accent.color();
        let state = animated_icon_state(ui, &resp, selected);
        let bg = if selected {
            th.accent.selection_bg()
        } else {
            palette::lerp(palette::WIDGET, palette::WIDGET_HOVER, state.hover)
        };
        let border = if selected {
            Stroke::new(1.2_f32, accent)
        } else if state.hover > 0.01 {
            Stroke::new(
                1.0_f32,
                palette::lerp(palette::SEPARATOR, accent, state.hover * 0.7),
            )
        } else {
            Stroke::new(1.0_f32, palette::SEPARATOR)
        };
        ui.painter()
            .rect(rect, CornerRadius::same(4), bg, border, StrokeKind::Inside);

        let content_w = (m.icon + gap + galley.size().x).min(rect.width() - 6.0);
        let start_x = (rect.center().x - content_w * 0.5).max(rect.left() + 4.0);
        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + m.icon * 0.5, rect.center().y),
            Vec2::splat(m.icon),
        );
        paint_icon(ui.painter(), icon_rect, icon, state);

        let text_pos = Pos2::new(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        let text_col = if !ui.is_enabled() {
            palette::TEXT_WEAK
        } else if selected || state.hover > 0.3 {
            Color32::WHITE
        } else {
            palette::TEXT
        };
        ui.painter()
            .with_clip_rect(rect.shrink(2.0))
            .galley(text_pos, galley, text_col);
    }
    resp
}

/// Window dropdown menu item with an animated vector icon, label, and optional shortcut chip.
/// Returns `true` when clicked.
pub fn menu_item_icon(ui: &mut Ui, icon: Icon, label: &str, shortcut: Option<&str>) -> bool {
    menu_item_icon_inner(ui, icon, None, label, shortcut).clicked()
}

/// Window dropdown menu item with an animated vector icon, checkmark state, label, and shortcut.
/// Returns `true` when clicked.
pub fn menu_check_item_icon(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    checked: bool,
    shortcut: Option<&str>,
) -> bool {
    menu_item_icon_inner(ui, icon, Some(checked), label, shortcut).clicked()
}

fn menu_item_icon_inner(
    ui: &mut Ui,
    icon: Icon,
    checked: Option<bool>,
    label: &str,
    shortcut: Option<&str>,
) -> Response {
    let th = theme::current(ui.ctx());
    let row_h = if th.touch_mode { 28.0 } else { 23.0 };
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette::TEXT);
    let sc_w = shortcut
        .filter(|s| !s.is_empty())
        .map_or(0.0, |s| (s.len() as f32 * 6.5 + 16.0).max(32.0));
    let min_w = (28.0 + galley.size().x + sc_w + 18.0).max(ui.available_width().min(220.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(min_w, row_h), Sense::click());

    if ui.is_rect_visible(rect) {
        let state = animated_icon_state(ui, &resp, checked.unwrap_or(false));
        let accent = th.accent.color();
        if state.hover > 0.01 || checked == Some(true) {
            let bg = if state.hover > 0.01 {
                palette::lerp(
                    palette::WIDGET,
                    th.accent.selection_bg(),
                    state.hover * 0.85,
                )
            } else {
                th.accent.selection_bg().gamma_multiply(0.55)
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                bg,
                if state.hover > 0.2 {
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.6))
                } else {
                    Stroke::NONE
                },
                StrokeKind::Inside,
            );
        }

        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Vec2::splat(15.5),
        );
        paint_icon(ui.painter(), icon_rect, icon, state);

        let mut text_x = icon_rect.right() + 7.0;
        if let Some(is_checked) = checked {
            let check_rect =
                Rect::from_center_size(Pos2::new(text_x + 5.0, rect.center().y), Vec2::splat(10.0));
            if is_checked {
                ui.painter().circle_filled(check_rect.center(), 3.5, accent);
            } else {
                ui.painter().circle_stroke(
                    check_rect.center(),
                    3.5,
                    Stroke::new(1.0_f32, palette::TEXT_WEAK),
                );
            }
            text_x = check_rect.right() + 5.0;
        }

        let text_col = if !ui.is_enabled() {
            palette::TEXT_WEAK
        } else if state.hover > 0.2 || checked == Some(true) {
            Color32::WHITE
        } else {
            palette::TEXT
        };
        ui.painter().galley(
            Pos2::new(text_x, rect.center().y - galley.size().y * 0.5),
            galley,
            text_col,
        );

        if let Some(sc) = shortcut.filter(|s| !s.is_empty()) {
            let sc_font = FontId::monospace(10.0);
            let sc_galley = ui
                .painter()
                .layout_no_wrap(sc.to_owned(), sc_font, palette::TEXT_WEAK);
            let chip_size = sc_galley.size() + Vec2::new(8.0, 3.0);
            let chip_rect = Rect::from_center_size(
                Pos2::new(rect.right() - chip_size.x * 0.5 - 5.0, rect.center().y),
                chip_size,
            );
            ui.painter().rect(
                chip_rect,
                CornerRadius::same(3),
                palette::FIELD,
                Stroke::new(1.0_f32, palette::SEPARATOR),
                StrokeKind::Inside,
            );
            ui.painter().galley(
                chip_rect.center() - sc_galley.size() * 0.5,
                sc_galley,
                palette::TEXT_WEAK,
            );
        }
    }
    resp
}

// =============================================================================
//  Segmented control & toolbar
// =============================================================================

/// One option inside a [`segmented`] strip.
#[derive(Clone, Copy, Debug)]
pub struct SegmentItem<'a, T> {
    /// Option value.
    pub value: T,
    /// Optional vector icon.
    pub icon: Option<Icon>,
    /// Short visible label (may be `""` for icon-only segments).
    pub label: &'a str,
    /// Optional i18n key used for the rich tooltip.
    pub tip_key: Option<&'a str>,
}

impl<'a, T> SegmentItem<'a, T> {
    /// Creates a segment with an icon and a label.
    pub const fn new(value: T, icon: Option<Icon>, label: &'a str) -> Self {
        Self {
            value,
            icon,
            label,
            tip_key: None,
        }
    }

    /// Creates an icon-only segment with a localized tooltip key.
    pub const fn icon_only(value: T, icon: Icon, tip_key: &'a str) -> Self {
        Self {
            value,
            icon: Some(icon),
            label: "",
            tip_key: Some(tip_key),
        }
    }

    /// Sets the tooltip i18n key.
    pub const fn tip_key(mut self, key: &'a str) -> Self {
        self.tip_key = Some(key);
        self
    }
}

/// Segmented radio strip that adapts to the available width so controls never overflow or clip.
/// Returns `true` when `*current` changed.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    items: &[SegmentItem<'_, T>],
) -> bool {
    if items.is_empty() {
        return false;
    }
    let mut changed = false;
    let avail = ui.available_width();
    let m = theme::current(ui.ctx()).metrics();
    let all_icon_only = items.iter().all(|i| i.label.is_empty());

    Frame::new()
        .fill(palette::FIELD)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(2))
        .stroke(Stroke::new(1.0_f32, palette::SEPARATOR))
        .show(ui, |ui| {
            let inner_avail = (avail - 6.0).max(48.0);
            ui.spacing_mut().item_spacing = Vec2::splat(2.0);

            if all_icon_only {
                let n = items.len() as f32;
                let each_w = ((inner_avail - 2.0 * (n - 1.0)) / n).clamp(m.button * 0.85, 42.0);
                ui.horizontal_wrapped(|ui| {
                    for item in items {
                        let selected = *current == item.value;
                        let resp = match item.icon {
                            Some(ic) => {
                                icon_selectable_sized(ui, ic, selected, each_w.min(m.button + 4.0))
                            }
                            None => ui.selectable_label(selected, item.label),
                        };
                        let resp = if let Some(key) = item.tip_key {
                            resp.tip_key(item.icon, key, None)
                        } else {
                            resp
                        };
                        if resp.clicked() && !selected {
                            *current = item.value;
                            changed = true;
                        }
                    }
                });
            } else {
                // Estimate natural width of all items in one row.
                let total_chars: usize = items.iter().map(|i| i.label.chars().count() + 4).sum();
                let est_row_w = total_chars as f32 * 7.2 + items.len() as f32 * 18.0;
                let cols = if items.len() >= 4 && est_row_w > inner_avail {
                    2
                } else {
                    items.len()
                };
                let item_w = ((inner_avail - 2.0 * (cols as f32 - 1.0)) / cols as f32).max(36.0);

                for row in items.chunks(cols) {
                    let row_item_w = if row.len() < cols {
                        ((inner_avail - 2.0 * (row.len() as f32 - 1.0)) / row.len() as f32)
                            .max(36.0)
                    } else {
                        item_w
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for item in row {
                            let selected = *current == item.value;
                            let resp = match item.icon {
                                Some(ic) => icon_label_selectable_sized(
                                    ui,
                                    ic,
                                    item.label,
                                    selected,
                                    Some(row_item_w),
                                ),
                                None => ui.add_sized(
                                    Vec2::new(row_item_w, m.button),
                                    egui::SelectableLabel::new(selected, item.label),
                                ),
                            };
                            let resp = if let Some(key) = item.tip_key {
                                resp.tip_key(item.icon, key, None)
                            } else {
                                resp
                            };
                            if resp.clicked() && !selected {
                                *current = item.value;
                                changed = true;
                            }
                        }
                    });
                }
            }
        });
    changed
}

/// Compact horizontal toolbar container.
pub fn toolbar<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let m = theme::current(ui.ctx()).metrics();
    Frame::new()
        .fill(palette::HEADER)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 3))
        .stroke(Stroke::new(1.0_f32, palette::SEPARATOR))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(m.gap);
            ui.horizontal(|ui| add_contents(ui)).inner
        })
        .inner
}

// =============================================================================
//  Blender-style collapsible panel header
// =============================================================================

/// Blender-style collapsible panel section with an animated chevron and optional
/// header icon. Returns `Some(R)` when expanded.
pub fn panel_header<R>(
    ui: &mut Ui,
    id_salt: impl Hash,
    icon: Option<Icon>,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui
        .ctx()
        .data_mut(|d| *d.get_persisted_mut_or(id, default_open));

    let th = theme::current(ui.ctx());
    let m = th.metrics();
    let header_h = (m.row_height + 4.0).max(24.0);
    let avail_w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, header_h), Sense::click());
    let resp = resp.tip_key(icon, "panel.collapse", None);

    if resp.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }

    if ui.is_rect_visible(rect) {
        let state = animated_icon_state(ui, &resp, open);
        let bg = palette::lerp(palette::HEADER, palette::WIDGET, state.hover * 0.65);
        let corner = if open {
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            }
        } else {
            CornerRadius::same(4)
        };
        ui.painter().rect(
            rect,
            corner,
            bg,
            Stroke::new(1.0_f32, palette::SEPARATOR),
            StrokeKind::Inside,
        );

        let mut x = rect.left() + 6.0;
        let chev_rect =
            Rect::from_center_size(Pos2::new(x + 7.0, rect.center().y), Vec2::splat(14.0));
        let chev = if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        paint_icon(ui.painter(), chev_rect, chev, state);
        x = chev_rect.right() + 4.0;

        if let Some(ic) = icon {
            let ic_rect =
                Rect::from_center_size(Pos2::new(x + 8.0, rect.center().y), Vec2::splat(16.0));
            paint_icon(ui.painter(), ic_rect, ic, state);
            x = ic_rect.right() + 5.0;
        }

        let font = FontId::proportional(if th.touch_mode { 14.5 } else { 12.5 });
        let galley = ui
            .painter()
            .layout_no_wrap(title.to_owned(), font, palette::TEXT);
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y * 0.5),
            galley,
            palette::TEXT,
        );
    }

    if open {
        let out = Frame::new()
            .fill(palette::PANEL)
            .corner_radius(CornerRadius {
                nw: 0,
                ne: 0,
                sw: 4,
                se: 4,
            })
            .inner_margin(Margin::symmetric(8, 6))
            .stroke(Stroke::new(1.0_f32, palette::SEPARATOR))
            .show(ui, |ui| add_body(ui))
            .inner;
        ui.add_space(2.0);
        Some(out)
    } else {
        ui.add_space(2.0);
        None
    }
}

// =============================================================================
//  Property rows & Vec3 / IVec3 editors
// =============================================================================

/// Two-column property row (`label` on the left, `add_control` filling the right).
pub fn prop_row<R>(ui: &mut Ui, label: &str, add_control: impl FnOnce(&mut Ui) -> R) -> R {
    let m = theme::current(ui.ctx()).metrics();
    ui.horizontal(|ui| {
        ui.set_min_height(m.row_height);
        let avail = ui.available_width();
        let label_w = (avail * 0.34).clamp(46.0, 92.0);
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, m.row_height),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add(egui::Label::new(RichText::new(label).color(palette::TEXT_WEAK)).truncate());
            },
        );
        let control_w = ui.available_width().max(36.0);
        ui.allocate_ui_with_layout(
            Vec2::new(control_w, m.row_height),
            Layout::left_to_right(Align::Center),
            add_control,
        )
        .inner
    })
    .inner
}

/// Property row with a single numeric [`DragValue`].
pub fn drag_row<Num: Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut Num,
    range: RangeInclusive<Num>,
    speed: f64,
) -> Response {
    prop_row(ui, label, |ui| {
        ui.add_sized(
            Vec2::new(
                ui.available_width().max(36.0),
                theme::current(ui.ctx()).metrics().row_height,
            ),
            DragValue::new(value).range(range).speed(speed),
        )
    })
}

/// Market-standard colored gradient slider bar with a draggable thumb and inline value readout.
pub fn gradient_slider(
    ui: &mut Ui,
    id_salt: impl Hash,
    value: &mut f32,
    range: RangeInclusive<f32>,
    stops: &[Color32],
    value_text: Option<&str>,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);
    let m = theme::current(ui.ctx()).metrics();
    let height = (m.row_height - 1.0).max(17.0);
    let width = ui.available_width().max(48.0);

    let id = ui.make_persistent_id(id_salt);
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let _ = id;

    if (resp.dragged() || resp.clicked()) && ui.is_enabled() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let pad = 6.0;
            let track_min = rect.left() + pad;
            let track_max = (rect.right() - pad).max(track_min + 1.0);
            let t = ((pos.x - track_min) / (track_max - track_min)).clamp(0.0, 1.0);
            let new_val = (min + t * span).clamp(min, max);
            if (new_val - *value).abs() > 1e-5 {
                *value = new_val;
                resp.mark_changed();
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let inner = rect.shrink(1.0);

        // Paint horizontal multi-stop color gradient using an egui Mesh.
        if stops.len() >= 2 {
            let mut mesh = egui::epaint::Mesh::default();
            let n = stops.len() - 1;
            for i in 0..n {
                let t0 = i as f32 / n as f32;
                let t1 = (i + 1) as f32 / n as f32;
                let x0 = egui::lerp(inner.left()..=inner.right(), t0);
                let x1 = egui::lerp(inner.left()..=inner.right(), t1);
                let c0 = stops[i];
                let c1 = stops[i + 1];
                let base = mesh.vertices.len() as u32;
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: Pos2::new(x0, inner.top()),
                    uv: Pos2::ZERO,
                    color: c0,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: Pos2::new(x1, inner.top()),
                    uv: Pos2::ZERO,
                    color: c1,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: Pos2::new(x1, inner.bottom()),
                    uv: Pos2::ZERO,
                    color: c1,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: Pos2::new(x0, inner.bottom()),
                    uv: Pos2::ZERO,
                    color: c0,
                });
                mesh.indices.extend_from_slice(&[
                    base,
                    base + 1,
                    base + 2,
                    base,
                    base + 2,
                    base + 3,
                ]);
            }
            painter.add(egui::Shape::mesh(mesh));
        } else {
            let fill = stops.first().copied().unwrap_or(palette::FIELD);
            painter.rect_filled(inner, CornerRadius::same(4), fill);
        }

        let border_col = if resp.dragged() || resp.hovered() {
            theme::accent_color(ui.ctx())
        } else {
            palette::SEPARATOR
        };
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.2_f32, border_col),
            StrokeKind::Inside,
        );

        // Thumb marker.
        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let pad = 6.0;
        let thumb_x = egui::lerp(
            (rect.left() + pad)..=(rect.right() - pad).max(rect.left() + pad),
            t,
        );
        let thumb_rect = Rect::from_center_size(
            Pos2::new(thumb_x, rect.center().y),
            Vec2::new(6.0, (rect.height() - 2.0).max(10.0)),
        );
        painter.rect(
            thumb_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(18, 20, 26, 210),
            Stroke::new(1.5_f32, Color32::WHITE),
            StrokeKind::Inside,
        );

        // Numeric value text with subtle dark pill shadow on the right.
        if let Some(txt) = value_text {
            let font = FontId::monospace(10.5);
            let galley = painter.layout_no_wrap(txt.to_owned(), font, Color32::WHITE);
            let text_pos = Pos2::new(
                (rect.right() - galley.size().x - 6.0).max(rect.left() + 4.0),
                rect.center().y - galley.size().y * 0.5,
            );
            let pill_rect = Rect::from_min_size(
                text_pos - Vec2::new(3.0, 1.0),
                galley.size() + Vec2::new(6.0, 2.0),
            );
            painter.rect_filled(
                pill_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(12, 14, 18, 165),
            );
            painter.galley(text_pos, galley, Color32::WHITE);
        }
    }

    resp
}

/// Three-axis `f32` editor with colored X (`AXIS_X`), Y (`AXIS_Y`), Z (`AXIS_Z`) tags.
/// Returns `true` if any component changed.
pub fn vec3_edit(ui: &mut Ui, value: &mut [f32; 3], speed: f32) -> bool {
    let axes = [
        ("X", palette::AXIS_X),
        ("Y", palette::AXIS_Y),
        ("Z", palette::AXIS_Z),
    ];
    let mut changed = false;
    let m = theme::current(ui.ctx()).metrics();
    let avail = ui.available_width();
    let gap = 3.0;
    let tag_w = 12.0;
    let drag_w = ((avail - gap * 2.0 - tag_w * 3.0) / 3.0).max(24.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, &(name, col)) in axes.iter().enumerate() {
            if i > 0 {
                ui.add_space(gap);
            }
            ui.push_id(i, |ui| {
                axis_tag(ui, name, col, m.row_height);
                let r = ui.add_sized(
                    Vec2::new(drag_w, m.row_height),
                    DragValue::new(&mut value[i]).speed(speed).max_decimals(2),
                );
                changed |= r.changed();
            });
        }
    });
    changed
}

/// Three-axis `i32` editor with colored X/Y/Z tags. Returns `true` if any component changed.
pub fn ivec3_edit(ui: &mut Ui, value: &mut [i32; 3], range: RangeInclusive<i32>) -> bool {
    let axes = [
        ("X", palette::AXIS_X),
        ("Y", palette::AXIS_Y),
        ("Z", palette::AXIS_Z),
    ];
    let mut changed = false;
    let m = theme::current(ui.ctx()).metrics();
    let avail = ui.available_width();
    let gap = 3.0;
    let tag_w = 12.0;
    let drag_w = ((avail - gap * 2.0 - tag_w * 3.0) / 3.0).max(24.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, &(name, col)) in axes.iter().enumerate() {
            if i > 0 {
                ui.add_space(gap);
            }
            ui.push_id(i, |ui| {
                axis_tag(ui, name, col, m.row_height);
                let r = ui.add_sized(
                    Vec2::new(drag_w, m.row_height),
                    DragValue::new(&mut value[i])
                        .range(range.clone())
                        .speed(0.25),
                );
                changed |= r.changed();
            });
        }
    });
    changed
}

fn axis_tag(ui: &mut Ui, label: &str, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(
            rect,
            CornerRadius {
                nw: 3,
                sw: 3,
                ne: 0,
                se: 0,
            },
            color.gamma_multiply(0.85),
        );
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(10.5),
            Color32::WHITE,
        );
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, Color32::WHITE);
    }
}

// =============================================================================
//  Color swatches, badges & keyboard shortcut chips
// =============================================================================

/// Palette color swatch using the current theme's swatch size.
pub fn color_swatch(ui: &mut Ui, color: Color32, selected: bool) -> Response {
    let side = theme::current(ui.ctx()).metrics().swatch;
    color_swatch_sized(ui, color, selected, side)
}

/// Palette color swatch with an explicit side in points.
pub fn color_swatch_sized(ui: &mut Ui, color: Color32, selected: bool, side: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover = ui
            .ctx()
            .animate_bool(Id::new(resp.id).with("sw_hover"), resp.hovered());
        let draw_rect = rect.expand(hover * 1.2);
        ui.painter()
            .rect_filled(draw_rect, CornerRadius::same(3), color);
        let stroke = if selected {
            Stroke::new(2.0_f32, Color32::WHITE)
        } else if hover > 0.05 {
            Stroke::new(1.2_f32, theme::accent_color(ui.ctx()))
        } else {
            Stroke::new(1.0_f32, palette::SEPARATOR)
        };
        ui.painter()
            .rect_stroke(draw_rect, CornerRadius::same(3), stroke, StrokeKind::Inside);
    }
    resp
}

/// Pill-shaped colored badge.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::proportional(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let size = galley.size() + Vec2::new(10.0, 4.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            color.gamma_multiply(0.28),
            Stroke::new(1.0_f32, color),
            StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, palette::TEXT);
    }
    resp
}

/// Compact keyboard shortcut keycap chip (e.g. `"Ctrl+Z"`, `"B"`).
pub fn kbd_chip(ui: &mut Ui, shortcut: &str) -> Response {
    let font = FontId::monospace(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(shortcut.to_owned(), font, palette::TEXT);
    let size = galley.size() + Vec2::new(8.0, 3.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            CornerRadius::same(3),
            palette::FIELD,
            Stroke::new(1.0_f32, palette::WIDGET_HOVER),
            StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, palette::TEXT);
    }
    resp
}
