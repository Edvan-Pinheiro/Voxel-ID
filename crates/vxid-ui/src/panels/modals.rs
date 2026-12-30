//! Floating modal windows: Splash Screen (with official `icon-voxel-id.png` artwork),
//! Preferences / Settings, Keyboard Shortcuts, About Voxel-ID, and Rename dialog.

use egui::{
    Align2, Color32, ColorImage, ComboBox, Context, CornerRadius, Pos2, Rect, RichText, ScrollArea,
    Slider, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2, Window,
};
use vxid_core::command::HistoryConfig;
use vxid_i18n::{t, Language};
use vxid_widgets::{
    drag_row, icon_label_button, kbd_chip, palette, prop_row, segmented, Accent, Icon, SegmentItem,
    ToolTipExt,
};

use crate::actions::Action;
use crate::demo::ExampleModel;
use crate::keymap::SHORTCUT_REFERENCE;
use crate::state::{EditorState, NavPreset, RenameTarget};

/// Renders all active modal windows on `ctx`.
pub fn show_all(ctx: &Context, state: &mut EditorState) {
    if state.show_splash_window {
        show_splash_window(ctx, state);
    }
    if state.show_settings_window {
        show_settings_window(ctx, state);
    }
    if state.show_shortcuts_window {
        show_shortcuts_window(ctx, state);
    }
    if state.show_about_window {
        show_about_window(ctx, state);
    }
    if state.rename_modal.is_some() {
        show_rename_modal(ctx, state);
    }
}

fn ensure_official_icon_texture(ctx: &Context, state: &mut EditorState) -> Option<TextureHandle> {
    if let Some(tex) = &state.splash_texture {
        return Some(tex.clone());
    }
    // Lightweight 128x128 PNG (~21 KB instead of 943 KB) to keep WASM & native binaries lean.
    const ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/icon-voxel-id-128.png");
    let image = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = image.into_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let handle = ctx.load_texture("vxid_official_icon", color_image, TextureOptions::LINEAR);
    state.splash_texture = Some(handle.clone());
    Some(handle)
}

fn show_splash_window(ctx: &Context, state: &mut EditorState) {
    let tex_opt = ensure_official_icon_texture(ctx, state);
    let mut open = state.show_splash_window;
    let mut close_requested = false;

    Window::new("Voxel-ID Studio")
        .id(egui::Id::new("vxid_splash_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(500.0)
        .show(ctx, |ui| {
            // Artistic banner with glowing isometric voxel rings & official icon-voxel-id.png
            let banner_w = ui.available_width().max(460.0);
            let banner_h = 185.0;
            let (banner_rect, _) =
                ui.allocate_exact_size(Vec2::new(banner_w, banner_h), egui::Sense::hover());
            let painter = ui.painter_at(banner_rect);

            // Deep studio backdrop
            painter.rect(
                banner_rect,
                CornerRadius::same(8),
                Color32::from_rgb(15, 18, 25),
                Stroke::new(1.2_f32, palette::CYAN.gamma_multiply(0.45)),
                StrokeKind::Inside,
            );

            // Subtle decorative isometric rays & glowing accents behind the official icon
            let center = Pos2::new(banner_rect.center().x, banner_rect.top() + 74.0);
            painter.circle_filled(center, 66.0, palette::CYAN.gamma_multiply(0.08));
            painter.circle_filled(center, 48.0, palette::ORANGE.gamma_multiply(0.09));
            painter.circle_stroke(
                center,
                58.0,
                Stroke::new(1.0_f32, palette::CYAN.gamma_multiply(0.28)),
            );

            if let Some(tex) = &tex_opt {
                let icon_rect = Rect::from_center_size(center, Vec2::splat(112.0));
                painter.image(
                    tex.id(),
                    icon_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            // Title & tagline inside the splash banner
            painter.text(
                Pos2::new(banner_rect.center().x, banner_rect.bottom() - 36.0),
                Align2::CENTER_CENTER,
                "VOXEL-ID",
                egui::FontId::proportional(23.0),
                Color32::WHITE,
            );
            painter.text(
                Pos2::new(banner_rect.center().x, banner_rect.bottom() - 15.0),
                Align2::CENTER_CENTER,
                format!("{}  ·  v{}", t!("app.tagline"), env!("CARGO_PKG_VERSION")),
                egui::FontId::proportional(12.0),
                palette::CYAN,
            );

            ui.add_space(8.0);

            // Quick Start Actions: Start with clean 10x10x10 Cube or Open Project
            ui.horizontal(|ui| {
                if icon_label_button(ui, Icon::WorkspaceModel, "Cube 10×10×10")
                    .tip_key(Some(Icon::WorkspaceModel), "workspace.model", None)
                    .clicked()
                {
                    close_requested = true;
                }
                if icon_label_button(ui, Icon::Open, t!("menu.file.open"))
                    .tip_key(Some(Icon::Open), "menu.file.open", Some("Ctrl+O"))
                    .clicked()
                {
                    state.enqueue(Action::OpenProjectDialog);
                    close_requested = true;
                }
                if icon_label_button(ui, Icon::WorkspaceRender, t!("workspace.render"))
                    .tip_key(Some(Icon::WorkspaceRender), "workspace.render", None)
                    .clicked()
                {
                    state.enqueue(Action::SetWorkspace(crate::state::Workspace::Render));
                    close_requested = true;
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.label(
                RichText::new(t!("panel.examples"))
                    .strong()
                    .size(12.5)
                    .color(palette::TEXT),
            );
            ui.add_space(2.0);

            // 6 Rigged & Animated Example Models (2 columns × 3 rows)
            egui::Grid::new("vxid_splash_examples_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    for (idx, ex) in ExampleModel::ALL.iter().copied().enumerate() {
                        ui.horizontal(|ui| {
                            if icon_label_button(ui, ex.icon(), ex.name())
                                .tip(Some(ex.icon()), ex.name(), ex.summary(), None)
                                .clicked()
                            {
                                state.enqueue(Action::LoadExample(ex));
                                close_requested = true;
                            }
                            ui.label(
                                RichText::new(ex.summary())
                                    .size(10.5)
                                    .color(palette::TEXT_WEAK),
                            );
                        });
                        if idx % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
        });

    if close_requested {
        open = false;
    }
    state.show_splash_window = open;
}

fn show_settings_window(ctx: &Context, state: &mut EditorState) {
    let mut open = state.show_settings_window;
    Window::new(t!("settings.title"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(380.0)
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("vxid_settings_scroll")
                .max_height(460.0)
                .show(ui, |ui| {
                    // --- Interface ---
                    ui.label(RichText::new(t!("settings.interface")).strong());
                    ui.separator();

                    prop_row(ui, t!("settings.language"), |ui| {
                        ComboBox::from_id_salt("settings_lang_combo")
                            .selected_text(format!(
                                "{} ({})",
                                state.settings.language.native_name(),
                                state.settings.language.code()
                            ))
                            .show_ui(ui, |ui| {
                                for lang in Language::ALL {
                                    if ui
                                        .selectable_label(
                                            state.settings.language == lang,
                                            format!("{} ({})", lang.native_name(), lang.code()),
                                        )
                                        .clicked()
                                    {
                                        state.enqueue(Action::SetLanguage(lang));
                                    }
                                }
                            });
                    });

                    let mut accent = state.settings.accent;
                    let accent_items = [
                        SegmentItem::new(Accent::Cyan, None, t!("settings.accent.cyan")),
                        SegmentItem::new(Accent::Orange, None, t!("settings.accent.orange")),
                    ];
                    prop_row(ui, t!("settings.accent"), |ui| {
                        if segmented(ui, &mut accent, &accent_items) {
                            state.enqueue(Action::SetAccent(accent));
                        }
                    });

                    prop_row(ui, t!("settings.ui_scale"), |ui| {
                        ui.add(
                            Slider::new(&mut state.settings.ui_scale, 0.75..=2.0)
                                .step_by(0.05)
                                .show_value(true),
                        );
                    });

                    let mut touch_opt = state.settings.touch_mode;
                    let touch_items = [
                        SegmentItem::new(None, None, t!("settings.touch.auto")),
                        SegmentItem::new(Some(false), Some(Icon::Mouse), t!("common.off")),
                        SegmentItem::new(Some(true), Some(Icon::Touch), t!("common.on")),
                    ];
                    prop_row(ui, t!("settings.touch_mode"), |ui| {
                        if segmented(ui, &mut touch_opt, &touch_items) {
                            state.settings.touch_mode = touch_opt;
                        }
                    });

                    ui.add_space(6.0);

                    // --- Navigation ---
                    ui.label(RichText::new(t!("settings.navigation")).strong());
                    ui.separator();

                    let mut nav = state.settings.nav_preset;
                    let nav_items = [
                        SegmentItem::new(
                            NavPreset::Blender,
                            Some(Icon::Mouse),
                            t!("settings.nav.blender"),
                        )
                        .tip_key("settings.nav.blender"),
                        SegmentItem::new(
                            NavPreset::MagicaVoxel,
                            Some(Icon::Mouse),
                            t!("settings.nav.magicavoxel"),
                        )
                        .tip_key("settings.nav.magicavoxel"),
                    ];
                    prop_row(ui, t!("settings.nav_preset"), |ui| {
                        if segmented(ui, &mut nav, &nav_items) {
                            state.enqueue(Action::SetNavPreset(nav));
                        }
                    });

                    prop_row(ui, t!("settings.invert_zoom"), |ui| {
                        ui.checkbox(&mut state.settings.invert_zoom, "");
                    });

                    prop_row(ui, t!("settings.orbit_sensitivity"), |ui| {
                        ui.add(
                            Slider::new(&mut state.settings.orbit_sensitivity, 0.2..=3.0)
                                .show_value(true),
                        );
                    });

                    ui.add_space(6.0);

                    // --- Viewport & Shading ---
                    ui.label(RichText::new(t!("settings.viewport")).strong());
                    ui.separator();

                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut state.settings.show_grid, t!("view.grid"));
                        ui.checkbox(&mut state.settings.show_bounds, t!("view.bounds"));
                        ui.checkbox(&mut state.settings.wireframe, t!("view.wireframe"));
                        ui.checkbox(&mut state.settings.show_bones, t!("rig.show_bones"));
                        ui.checkbox(&mut state.settings.show_fps, t!("settings.show_fps"));
                    });

                    prop_row(ui, t!("view.ao"), |ui| {
                        if ui
                            .checkbox(&mut state.settings.ambient_occlusion, "")
                            .changed()
                        {
                            state.dirty.model_all = true;
                        }
                    });

                    prop_row(ui, t!("settings.ao_strength"), |ui| {
                        ui.add(
                            Slider::new(&mut state.settings.ao_strength, 0.0..=1.0)
                                .show_value(true),
                        );
                    });

                    ui.add_space(6.0);

                    // --- History / Performance ---
                    ui.label(RichText::new(t!("settings.performance")).strong());
                    ui.separator();

                    let mut steps = state.settings.undo_steps as i32;
                    if drag_row(ui, t!("settings.undo_steps"), &mut steps, 10..=500, 1.0).changed()
                    {
                        state.settings.undo_steps = steps.clamp(10, 500) as usize;
                        state.session.set_history_config(HistoryConfig {
                            max_steps: state.settings.undo_steps,
                            ..HistoryConfig::default()
                        });
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if icon_label_button(ui, Icon::Undo, t!("settings.restore_defaults"))
                            .tip_key(Some(Icon::Undo), "settings.restore_defaults", None)
                            .clicked()
                        {
                            state.enqueue(Action::RestoreDefaultSettings);
                        }
                    });
                });
        });
    state.show_settings_window = open;
}

fn show_shortcuts_window(ctx: &Context, state: &mut EditorState) {
    let mut open = state.show_shortcuts_window;
    Window::new(t!("menu.help.shortcuts"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(360.0)
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("vxid_shortcuts_scroll")
                .max_height(420.0)
                .show(ui, |ui| {
                    for entry in SHORTCUT_REFERENCE {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t!(entry.i18n_key)).color(palette::TEXT));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    kbd_chip(ui, entry.keys);
                                },
                            );
                        });
                        ui.separator();
                    }
                });
        });
    state.show_shortcuts_window = open;
}

fn show_about_window(ctx: &Context, state: &mut EditorState) {
    let tex_opt = ensure_official_icon_texture(ctx, state);
    let mut open = state.show_about_window;
    Window::new(t!("menu.help.about"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(tex) = &tex_opt {
                    ui.image((tex.id(), Vec2::splat(88.0)));
                } else {
                    vxid_widgets::icon_widget(ui, Icon::Logo, 56.0);
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(t!("app.name"))
                        .size(22.0)
                        .strong()
                        .color(state.settings.accent.color()),
                );
                ui.label(RichText::new(t!("app.tagline")).color(palette::TEXT));
                ui.label(
                    RichText::new(t!("app.version", version = env!("CARGO_PKG_VERSION")))
                        .size(11.5)
                        .color(palette::TEXT_WEAK),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(".vxid · .vox · .glb · .gltf · .usda · .obj · .ply · .png")
                        .monospace()
                        .size(11.0)
                        .color(palette::TEXT_WEAK),
                );
            });
        });
    state.show_about_window = open;
}

fn show_rename_modal(ctx: &Context, state: &mut EditorState) {
    let Some(mut modal) = state.rename_modal.clone() else {
        return;
    };
    let mut keep_open = true;
    let mut confirmed = false;
    let mut cancel_clicked = false;

    Window::new(t!("dialog.rename.title"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            let r = ui.text_edit_singleline(&mut modal.buffer);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                confirmed = true;
            }
            ui.horizontal(|ui| {
                if ui.button(t!("dialog.ok")).clicked() {
                    confirmed = true;
                }
                if ui.button(t!("dialog.cancel")).clicked() {
                    cancel_clicked = true;
                }
            });
        });

    if confirmed {
        let name = modal.buffer.trim().to_owned();
        if !name.is_empty() {
            match modal.target {
                RenameTarget::Bone(id) => state.enqueue(Action::RenameBone(id, name)),
                RenameTarget::Clip(id) => state.enqueue(Action::RenameClip(id, name)),
                RenameTarget::Group(id) => state.enqueue(Action::RenameGroup(id, name)),
            }
        }
        state.rename_modal = None;
    } else if !keep_open || cancel_clicked {
        state.rename_modal = None;
    } else {
        state.rename_modal = Some(modal);
    }
}
