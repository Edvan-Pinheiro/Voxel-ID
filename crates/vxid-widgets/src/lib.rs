//! # vxid-widgets — Voxel-ID UI kit
//!
//! * [`theme`] — Blender-inspired dark theme, Cyan (`#38D9F5`) and Orange
//!   (`#FF9A2E`) accents, responsive [`LayoutClass`] (`Phone` / `Tablet` /
//!   `Desktop`) and touch-friendly [`Metrics`].
//! * [`icons`] — ~116 procedural, colored, hover-animated vector [`Icon`]s
//!   drawn directly with [`egui::Painter`] (crisp at every DPI).
//! * [`widgets`] — Icon buttons & toggles, rich localized tooltips
//!   ([`ToolTipExt`]), segmented controls, collapsible Blender-style panel
//!   headers, compact property rows, colored X/Y/Z vector editors, palette
//!   swatches, badges and keyboard shortcut chips.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod icons;
pub mod theme;
pub mod widgets;

pub use icons::{paint_icon, Icon, IconCategory, IconState};
pub use theme::{palette, Accent, LayoutClass, Metrics, Theme};
pub use widgets::{
    animated_icon_state, badge, color_swatch, color_swatch_sized, drag_row, gradient_slider,
    icon_button, icon_button_sized, icon_label_button, icon_label_selectable,
    icon_label_selectable_sized, icon_selectable, icon_selectable_sized, icon_toggle, icon_widget,
    ivec3_edit, kbd_chip, menu_check_item_icon, menu_item_icon, panel_header, prop_row, segmented,
    toolbar, vec3_edit, SegmentItem, Tip, ToolTipExt,
};
