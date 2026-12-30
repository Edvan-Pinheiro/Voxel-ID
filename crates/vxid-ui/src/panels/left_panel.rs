//! Left panel: tool strip, brush shape/mode/mirror sub-panel, 256-color
//! palette grid (8×32), market-standard colored gradient HSV/RGB bars, and PBR material editor.

use egui::{Color32, RichText, ScrollArea, Ui};
use vxid_core::math::Axis;
use vxid_core::palette::{MaterialKind, Rgba};
use vxid_i18n::t;
use vxid_tools::brush::BrushShape;
use vxid_tools::flood::Connectivity;
use vxid_widgets::{
    color_swatch_sized, drag_row, gradient_slider, icon_button, icon_label_selectable,
    panel_header, prop_row, segmented, Icon, SegmentItem, ToolTipExt,
};

use crate::actions::Action;
use crate::state::{EditorState, PoseGizmoMode, ToolKind, Workspace};

/// Renders the complete left panel (tools, brush options, and palette/material).
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical()
        .id_salt("vxid_left_scroll")
        .show(ui, |ui| {
            show_tools_section(ui, state);
            show_brush_section(ui, state);
            show_palette_section(ui, state);
        });
}

/// Renders only the tools & brush sections (used by the compact `MobileDrawer::Tools`).
pub fn show_tools_and_brush_only(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical()
        .id_salt("vxid_drawer_tools")
        .show(ui, |ui| {
            show_tools_section(ui, state);
            show_brush_section(ui, state);
        });
}

/// Renders only the palette & material section (used by `MobileDrawer::Palette`).
pub fn show_palette_only(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical()
        .id_salt("vxid_drawer_palette")
        .show(ui, |ui| {
            show_palette_section(ui, state);
        });
}

fn show_tools_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "left_tools",
        Some(Icon::Select),
        t!("panel.tools"),
        true,
        |ui| {
            // Primary labeled sculpting modes (unclipped full labels)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for (tool, icon, key, sc) in [
                    (ToolKind::Attach, Icon::Attach, "tool.attach", Some("A")),
                    (ToolKind::Erase, Icon::Erase, "tool.erase", Some("E")),
                    (ToolKind::Paint, Icon::Paint, "tool.paint", Some("G")),
                ] {
                    if icon_label_selectable(ui, icon, t!(key), state.tool == tool)
                        .tip_key(Some(icon), key, sc)
                        .clicked()
                    {
                        state.enqueue(Action::SetTool(tool));
                    }
                }
            });

            ui.add_space(4.0);

            // Secondary selection, picking, move & rig tools with clear short labels
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for tool in [
                    ToolKind::Picker,
                    ToolKind::SelectBox,
                    ToolKind::MagicWand,
                    ToolKind::MoveVoxels,
                    ToolKind::SelectColor,
                    ToolKind::SelectPart,
                ] {
                    let active = state.tool == tool;
                    let icon = tool.icon();
                    if icon_label_selectable(ui, icon, t!(tool.i18n_key()), active)
                        .tip_key(Some(icon), tool.i18n_key(), tool.shortcut())
                        .clicked()
                    {
                        state.enqueue(Action::SetTool(tool));
                    }
                }
            });

            // Rig / Animation tools (prominent in Animate workspace or compact row below)
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for tool in [ToolKind::PoseBone, ToolKind::MovePivot] {
                    let active = state.tool == tool;
                    let icon = tool.icon();
                    if icon_label_selectable(ui, icon, t!(tool.i18n_key()), active)
                        .tip_key(Some(icon), tool.i18n_key(), tool.shortcut())
                        .clicked()
                    {
                        state.enqueue(Action::SetTool(tool));
                    }
                }
                if icon_button(ui, Icon::Bone)
                    .tip_key(Some(Icon::Bone), "tool.bone", None)
                    .clicked()
                {
                    state.enqueue(Action::CreatePartFromSelection);
                }
                if icon_button(ui, Icon::AutoRig)
                    .tip_key(Some(Icon::AutoRig), "tool.auto_rig", None)
                    .clicked()
                {
                    state.enqueue(Action::AutoRig);
                }
            });

            // Contextual options for PoseBone or MagicWand
            if state.tool == ToolKind::PoseBone || state.workspace == Workspace::Animate {
                ui.add_space(4.0);
                let mut gizmo = state.pose_gizmo_mode;
                let items = [
                    SegmentItem::icon_only(PoseGizmoMode::Translate, Icon::Move, "tool.move"),
                    SegmentItem::icon_only(PoseGizmoMode::Rotate, Icon::Rotate, "tool.rotate"),
                    SegmentItem::icon_only(PoseGizmoMode::Scale, Icon::Scale, "tool.scale"),
                ];
                if segmented(ui, &mut gizmo, &items) {
                    state.enqueue(Action::SetPoseGizmoMode(gizmo));
                }
            }

            if state.tool == ToolKind::MagicWand {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.wand_options.any_color, t!("tool.wand.connected"));
                    let mut planar =
                        matches!(state.wand_options.connectivity, Connectivity::Plane(_));
                    if ui.checkbox(&mut planar, t!("tool.wand.face")).changed() {
                        state.wand_options.connectivity = if planar {
                            Connectivity::Plane(Axis::Z)
                        } else {
                            Connectivity::Volume
                        };
                    }
                });
            }
        },
    );
}

fn show_brush_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "left_brush",
        Some(Icon::BrushVoxel),
        t!("panel.brush"),
        true,
        |ui| {
            // 1. Labeled Brush Shape pills (Voxel, Line, Box, Sphere, Circle, Face, Fill)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for (shape, icon, key) in [
                    (BrushShape::Voxel, Icon::BrushVoxel, "tool.brush_voxel"),
                    (BrushShape::Line, Icon::BrushLine, "tool.brush_line"),
                    (BrushShape::Box, Icon::BrushBox, "tool.brush_box"),
                    (BrushShape::Sphere, Icon::BrushSphere, "tool.brush_sphere"),
                    (BrushShape::Circle, Icon::BrushCircle, "tool.brush_circle"),
                    (BrushShape::Face, Icon::BrushFace, "tool.brush_face"),
                    (BrushShape::Fill, Icon::Fill, "tool.fill"),
                ] {
                    let selected = state.brush.shape == shape;
                    if icon_label_selectable(ui, icon, t!(key), selected)
                        .tip_key(Some(icon), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::SetBrushShape(shape));
                    }
                }
            });

            ui.add_space(4.0);

            // 2. Symmetry Mirror X / Y / Z + Hollow toggle
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(t!("tool.mirror"))
                        .size(11.0)
                        .color(vxid_widgets::palette::TEXT_WEAK),
                );
                for (axis, label, icon, key) in [
                    (Axis::X, "X", Icon::MirrorX, "tool.mirror_x"),
                    (Axis::Y, "Y", Icon::MirrorY, "tool.mirror_y"),
                    (Axis::Z, "Z", Icon::MirrorZ, "tool.mirror_z"),
                ] {
                    let on = match axis {
                        Axis::X => state.brush.mirror.x,
                        Axis::Y => state.brush.mirror.y,
                        Axis::Z => state.brush.mirror.z,
                    };
                    if icon_label_selectable(ui, icon, label, on)
                        .tip_key(Some(icon), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::ToggleMirror(axis));
                    }
                }

                if icon_label_selectable(ui, Icon::Hollow, t!("gen.hollow"), state.brush.hollow)
                    .tip_key(Some(Icon::Hollow), "gen.hollow", None)
                    .clicked()
                {
                    state.enqueue(Action::SetBrushHollow(!state.brush.hollow));
                }
            });

            // Contextual Face / Fill brush options
            if state.brush.shape == BrushShape::Face {
                ui.add_space(3.0);
                let mut depth = state.brush.face_depth as i32;
                if drag_row(ui, t!("common.amount"), &mut depth, 1..=32, 0.2).changed() {
                    state.brush.face_depth = depth.max(1) as u32;
                }
                ui.checkbox(&mut state.brush.face.same_color, t!("tool.wand.connected"));
            } else if state.brush.shape == BrushShape::Fill {
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.brush.fill_on_face_plane, t!("tool.wand.face"));
                    ui.checkbox(&mut state.brush.fill.same_color, t!("tool.wand.connected"));
                });
            }
        },
    );
}

fn show_palette_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "left_palette",
        Some(Icon::Palette),
        t!("panel.palette"),
        true,
        |ui| {
            // Palette toolbar (Load, Save, Sort, Reset)
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Open)
                    .tip_key(Some(Icon::Open), "palette.load", None)
                    .clicked()
                {
                    crate::platform::load_palette_dialog(state);
                }
                if icon_button(ui, Icon::Save)
                    .tip_key(Some(Icon::Save), "palette.save", None)
                    .clicked()
                {
                    crate::platform::save_palette_dialog(state);
                }
                if icon_button(ui, Icon::Palette)
                    .tip_key(Some(Icon::Palette), "palette.sort", None)
                    .clicked()
                {
                    state.enqueue(Action::SortPalette);
                }
                if icon_button(ui, Icon::Undo)
                    .tip_key(Some(Icon::Undo), "palette.reset", None)
                    .clicked()
                {
                    state.enqueue(Action::ResetPalette);
                }
            });

            ui.add_space(4.0);

            // 8×32 Palette Swatch Grid (zero allocation unless hovered)
            let avail_w = ui.available_width().max(120.0);
            let cols = 8usize;
            let gap = 2.0f32;
            let swatch_side =
                ((avail_w - gap * (cols as f32 - 1.0) - 10.0) / cols as f32).clamp(13.0, 28.0);

            ScrollArea::vertical()
                .id_salt("vxid_palette_grid")
                .max_height(210.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                    for row in 0..32usize {
                        ui.horizontal(|ui| {
                            for col in 0..cols {
                                let raw_idx = (row * cols + col) as u8;
                                let idx = raw_idx.max(1);
                                let rgba = state.session.doc().palette.color(idx);
                                let col32 = Color32::from_rgb(rgba.r, rgba.g, rgba.b);
                                let selected = state.active_color == idx && raw_idx != 0;
                                let mut resp = color_swatch_sized(ui, col32, selected, swatch_side);
                                if resp.hovered() {
                                    let hex = format!(
                                        "#{:02X}{:02X}{:02X} ({idx})",
                                        rgba.r, rgba.g, rgba.b
                                    );
                                    resp = resp.tip(
                                        Some(Icon::Palette),
                                        &hex,
                                        t!("palette.swatch.tip"),
                                        None,
                                    );
                                }
                                if resp.clicked() {
                                    state.enqueue(Action::SetActiveColor(idx));
                                }
                            }
                        });
                    }
                });

            ui.add_space(6.0);
            ui.separator();

            // Active color HSV / RGB picker with market-standard colored gradient bars
            let active_idx = state.active_color.max(1);
            let current_rgba = state.session.doc().palette.color(active_idx);
            let (mut h, mut s, mut v) = current_rgba.to_hsv();

            ui.horizontal(|ui| {
                let col32 = Color32::from_rgb(current_rgba.r, current_rgba.g, current_rgba.b);
                color_swatch_sized(ui, col32, true, 22.0);
                ui.label(
                    RichText::new(format!(
                        "#{active_idx}  #{:02X}{:02X}{:02X}",
                        current_rgba.r, current_rgba.g, current_rgba.b
                    ))
                    .monospace()
                    .size(11.5),
                );
            });

            let mut hsv_changed = false;

            // 1. Hue rainbow gradient bar (0..=360°)
            let hue_stops = [
                Color32::from_rgb(255, 50, 50),
                Color32::from_rgb(255, 235, 50),
                Color32::from_rgb(50, 235, 75),
                Color32::from_rgb(50, 235, 245),
                Color32::from_rgb(65, 95, 255),
                Color32::from_rgb(235, 55, 245),
                Color32::from_rgb(255, 50, 50),
            ];
            prop_row(ui, t!("palette.hue"), |ui| {
                let txt = format!("{:.0}°", h);
                hsv_changed |=
                    gradient_slider(ui, "pal_h", &mut h, 0.0..=360.0, &hue_stops, Some(&txt))
                        .changed();
            });

            // 2. Saturation gradient bar (desaturated -> vivid)
            let sat_low = Rgba::from_hsv(h, 0.0, v.max(0.25));
            let sat_high = Rgba::from_hsv(h, 1.0, v.max(0.35));
            let sat_stops = [
                Color32::from_rgb(sat_low.r, sat_low.g, sat_low.b),
                Color32::from_rgb(sat_high.r, sat_high.g, sat_high.b),
            ];
            prop_row(ui, t!("palette.saturation"), |ui| {
                let txt = format!("{:.0}%", s * 100.0);
                hsv_changed |=
                    gradient_slider(ui, "pal_s", &mut s, 0.0..=1.0, &sat_stops, Some(&txt))
                        .changed();
            });

            // 3. Value / Brightness gradient bar (black -> lit color)
            let val_high = Rgba::from_hsv(h, s, 1.0);
            let val_stops = [
                Color32::from_rgb(12, 14, 18),
                Color32::from_rgb(val_high.r, val_high.g, val_high.b),
            ];
            prop_row(ui, t!("palette.value"), |ui| {
                let txt = format!("{:.0}%", v * 100.0);
                hsv_changed |=
                    gradient_slider(ui, "pal_v", &mut v, 0.0..=1.0, &val_stops, Some(&txt))
                        .changed();
            });

            if hsv_changed {
                let new_c = Rgba::from_hsv(h, s, v);
                state.enqueue(Action::SetColorRgba {
                    index: active_idx,
                    color: new_c,
                    mergeable: true,
                });
            }

            // 4. Collapsible RGB fine-tune sliders (keeps left panel compact and scannable)
            egui::CollapsingHeader::new(RichText::new("RGB").size(11.0))
                .id_salt("vxid_pal_rgb_collapse")
                .default_open(false)
                .show(ui, |ui| {
                    let mut rf = current_rgba.r as f32;
                    let mut gf = current_rgba.g as f32;
                    let mut bf = current_rgba.b as f32;
                    let mut rgb_bar_changed = false;

                    prop_row(ui, "R", |ui| {
                        let stops = [
                            Color32::from_rgb(0, current_rgba.g, current_rgba.b),
                            Color32::from_rgb(255, current_rgba.g, current_rgba.b),
                        ];
                        let txt = format!("{:.0}", rf);
                        rgb_bar_changed |= gradient_slider(
                            ui,
                            "pal_r",
                            &mut rf,
                            0.0..=255.0,
                            &stops,
                            Some(&txt),
                        )
                        .changed();
                    });
                    prop_row(ui, "G", |ui| {
                        let stops = [
                            Color32::from_rgb(current_rgba.r, 0, current_rgba.b),
                            Color32::from_rgb(current_rgba.r, 255, current_rgba.b),
                        ];
                        let txt = format!("{:.0}", gf);
                        rgb_bar_changed |= gradient_slider(
                            ui,
                            "pal_g",
                            &mut gf,
                            0.0..=255.0,
                            &stops,
                            Some(&txt),
                        )
                        .changed();
                    });
                    prop_row(ui, "B", |ui| {
                        let stops = [
                            Color32::from_rgb(current_rgba.r, current_rgba.g, 0),
                            Color32::from_rgb(current_rgba.r, current_rgba.g, 255),
                        ];
                        let txt = format!("{:.0}", bf);
                        rgb_bar_changed |= gradient_slider(
                            ui,
                            "pal_b",
                            &mut bf,
                            0.0..=255.0,
                            &stops,
                            Some(&txt),
                        )
                        .changed();
                    });
                    if rgb_bar_changed {
                        state.enqueue(Action::SetColorRgba {
                            index: active_idx,
                            color: Rgba::rgb(
                                rf.round() as u8,
                                gf.round() as u8,
                                bf.round() as u8,
                            ),
                            mergeable: true,
                        });
                    }

                    let mut rgb = [
                        current_rgba.r as i32,
                        current_rgba.g as i32,
                        current_rgba.b as i32,
                    ];
                    if vxid_widgets::ivec3_edit(ui, &mut rgb, 0..=255) {
                        state.enqueue(Action::SetColorRgba {
                            index: active_idx,
                            color: Rgba::rgb(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8),
                            mergeable: true,
                        });
                    }
                });

            ui.add_space(4.0);
            ui.separator();

            // Material selector (Diffuse, Metal, Glass, Emissive)
            let mut mat = *state.session.doc().palette.material(active_idx);
            let mut mat_changed = false;

            let mut kind = mat.kind;
            let mat_items = [
                SegmentItem::new(MaterialKind::Diffuse, None, t!("palette.material.diffuse")),
                SegmentItem::new(MaterialKind::Metal, None, t!("palette.material.metal")),
                SegmentItem::new(MaterialKind::Glass, None, t!("palette.material.glass")),
                SegmentItem::new(
                    MaterialKind::Emissive,
                    None,
                    t!("palette.material.emissive"),
                ),
            ];
            if segmented(ui, &mut kind, &mat_items) {
                mat.kind = kind;
                mat_changed = true;
            }

            prop_row(ui, t!("palette.roughness"), |ui| {
                let stops = [
                    Color32::from_rgb(190, 215, 245),
                    Color32::from_rgb(48, 54, 66),
                ];
                let txt = format!("{:.0}%", mat.roughness * 100.0);
                mat_changed |= gradient_slider(
                    ui,
                    "mat_rough",
                    &mut mat.roughness,
                    0.0..=1.0,
                    &stops,
                    Some(&txt),
                )
                .changed();
            });
            if matches!(mat.kind, MaterialKind::Metal | MaterialKind::Diffuse) {
                prop_row(ui, t!("palette.metalness"), |ui| {
                    let stops = [
                        Color32::from_rgb(55, 62, 74),
                        Color32::from_rgb(125, 200, 255),
                    ];
                    let txt = format!("{:.0}%", mat.metalness * 100.0);
                    mat_changed |= gradient_slider(
                        ui,
                        "mat_metal",
                        &mut mat.metalness,
                        0.0..=1.0,
                        &stops,
                        Some(&txt),
                    )
                    .changed();
                });
            }
            if mat.kind == MaterialKind::Emissive {
                prop_row(ui, t!("palette.emission"), |ui| {
                    let stops = [
                        Color32::from_rgb(45, 50, 62),
                        Color32::from_rgb(current_rgba.r, current_rgba.g, current_rgba.b),
                        Color32::from_rgb(255, 245, 200),
                    ];
                    let txt = format!("{:.1}", mat.emission);
                    mat_changed |= gradient_slider(
                        ui,
                        "mat_emit",
                        &mut mat.emission,
                        0.0..=2.0,
                        &stops,
                        Some(&txt),
                    )
                    .changed();
                });
            }
            if mat.kind == MaterialKind::Glass {
                prop_row(ui, t!("palette.alpha"), |ui| {
                    let stops = [
                        Color32::from_rgb(current_rgba.r, current_rgba.g, current_rgba.b),
                        Color32::from_rgb(40, 175, 220),
                    ];
                    let txt = format!("{:.0}%", mat.transparency * 100.0);
                    mat_changed |= gradient_slider(
                        ui,
                        "mat_glass",
                        &mut mat.transparency,
                        0.0..=1.0,
                        &stops,
                        Some(&txt),
                    )
                    .changed();
                });
            }

            if mat_changed {
                state.enqueue(Action::SetMaterial {
                    index: active_idx,
                    material: mat,
                    mergeable: true,
                });
            }
        },
    );
}
