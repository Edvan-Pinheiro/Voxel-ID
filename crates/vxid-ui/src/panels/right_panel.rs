//! Right panel: Outliner (Parts / Bones hierarchy), Example Models panel (6 rigged
//! & animated models), and context-sensitive Properties (`Model`, `Animate`, `Render`).

use egui::{Color32, ComboBox, RichText, ScrollArea, Slider, Ui};
use glam::{IVec3, UVec3, Vec3};
use vxid_anim::channel::ChannelGroup;
use vxid_anim::easing::{Easing, Interpolation};
use vxid_anim::fcurve::HandleType;
use vxid_anim::rig::BoneKind;
use vxid_core::math::Axis;
use vxid_i18n::t;
use vxid_io::FormatId;
use vxid_tools::geom::Rotation;
use vxid_tools::ops::{EditOp, ScaleFactor};
use vxid_widgets::{
    badge, color_swatch_sized, drag_row, gradient_slider, icon_button, icon_button_sized,
    icon_label_button, icon_selectable, ivec3_edit, panel_header, prop_row, segmented, vec3_edit,
    Icon, SegmentItem, ToolTipExt,
};

use crate::actions::Action;
use crate::demo::ExampleModel;
use crate::state::{
    EditorState, GeneratorKind, PoseGizmoMode, RenameModal, RenameTarget, ToolKind, Workspace,
};

/// Renders the complete right panel (Workspace Properties + Outliner + Example Models).
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical()
        .id_salt("vxid_right_scroll")
        .show(ui, |ui| match state.workspace {
            Workspace::Model => {
                show_model_volume_section(ui, state);
                show_edit_ops_section(ui, state);
                show_generators_section(ui, state);
                show_outliner_section(ui, state, !state.session.doc().rig.bones().is_empty());
                show_examples_section(ui, state, false);
                show_io_quick_section(ui, state);
            }
            Workspace::Animate => {
                show_outliner_section(ui, state, true);
                show_bone_properties_section(ui, state);
                show_pose_transform_section(ui, state);
                show_interpolation_section(ui, state);
            }
            Workspace::Render => {
                show_render_section(ui, state);
                show_io_quick_section(ui, state);
                show_examples_section(ui, state, false);
            }
        });
}

fn show_examples_section(ui: &mut Ui, state: &mut EditorState, default_open: bool) {
    panel_header(
        ui,
        "right_examples",
        Some(Icon::WorkspaceAnimate),
        t!("panel.examples"),
        default_open,
        |ui| {
            let current_name = state.session.doc().meta.name.clone();
            for ex in ExampleModel::ALL {
                let is_active = current_name == ex.name();
                ui.horizontal(|ui| {
                    let resp =
                        vxid_widgets::icon_label_selectable(ui, ex.icon(), ex.name(), is_active)
                            .tip(Some(ex.icon()), ex.name(), ex.summary(), None);
                    if resp.clicked() {
                        state.enqueue(Action::LoadExample(ex));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_sized(ui, Icon::Play, 20.0)
                            .tip(Some(Icon::Play), ex.name(), ex.summary(), None)
                            .clicked()
                        {
                            state.enqueue(Action::LoadExample(ex));
                        }
                        ui.label(
                            RichText::new(ex.summary())
                                .size(10.0)
                                .color(vxid_widgets::palette::TEXT_WEAK),
                        );
                    });
                });
            }
        },
    );
}

fn show_render_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_render_studio",
        Some(Icon::WorkspaceRender),
        t!("panel.render"),
        true,
        |ui| {
            prop_row(ui, "Sun Yaw", |ui| {
                let stops = [
                    Color32::from_rgb(45, 70, 120),
                    Color32::from_rgb(255, 200, 110),
                    Color32::from_rgb(45, 70, 120),
                ];
                let txt = format!("{:.0}°", state.render_sun_yaw);
                gradient_slider(
                    ui,
                    "sun_yaw",
                    &mut state.render_sun_yaw,
                    0.0..=360.0,
                    &stops,
                    Some(&txt),
                );
            });

            prop_row(ui, "Sun Pitch", |ui| {
                let stops = [
                    Color32::from_rgb(255, 130, 55),
                    Color32::from_rgb(235, 245, 255),
                ];
                let txt = format!("{:.0}°", state.render_sun_pitch);
                gradient_slider(
                    ui,
                    "sun_pitch",
                    &mut state.render_sun_pitch,
                    10.0..=85.0,
                    &stops,
                    Some(&txt),
                );
            });

            prop_row(ui, t!("settings.ao_strength"), |ui| {
                let stops = [
                    Color32::from_rgb(30, 34, 42),
                    Color32::from_rgb(56, 217, 245),
                ];
                let txt = format!("{:.0}%", state.settings.ao_strength * 100.0);
                gradient_slider(
                    ui,
                    "ren_ao",
                    &mut state.settings.ao_strength,
                    0.0..=1.0,
                    &stops,
                    Some(&txt),
                );
            });

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut state.render_turntable, "Turntable 360°");
                ui.checkbox(&mut state.settings.show_grid, t!("view.grid"));
                ui.checkbox(&mut state.settings.show_bounds, t!("view.bounds"));
            });

            let mut res = state.render_resolution[0];
            let res_items = [
                SegmentItem::new(256u32, None, "256px"),
                SegmentItem::new(512u32, None, "512px"),
                SegmentItem::new(1024u32, None, "1024px"),
            ];
            prop_row(ui, "Size", |ui| {
                if segmented(ui, &mut res, &res_items) {
                    state.render_resolution = [res, res];
                }
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if icon_label_button(
                    ui,
                    Icon::WorkspaceRender,
                    &format!("{} (.png)", t!("workspace.render")),
                )
                .tip_key(Some(Icon::WorkspaceRender), "panel.render", None)
                .clicked()
                {
                    state.enqueue(Action::ExportRenderedPng {
                        sprite_sheet: false,
                    });
                }
                if icon_label_button(ui, Icon::Clip, "Anim Sprite-Sheet (.png)")
                    .tip_key(Some(Icon::Clip), "panel.render", None)
                    .clicked()
                {
                    state.enqueue(Action::ExportRenderedPng { sprite_sheet: true });
                }
            });
        },
    );
}

fn show_outliner_section(ui: &mut Ui, state: &mut EditorState, default_open: bool) {
    panel_header(
        ui,
        "right_outliner",
        Some(Icon::Bone),
        t!("panel.outliner"),
        default_open,
        |ui| {
            // Outliner action bar
            ui.horizontal_wrapped(|ui| {
                if icon_button(ui, Icon::Bone)
                    .tip_key(Some(Icon::Bone), "rig.create_part", None)
                    .clicked()
                {
                    state.enqueue(Action::CreatePartFromSelection);
                }
                if icon_button(ui, Icon::Helper)
                    .tip_key(Some(Icon::Helper), "rig.add_control_point", None)
                    .clicked()
                {
                    state.enqueue(Action::AddHelperBone);
                }
                if icon_button(ui, Icon::AutoRig)
                    .tip_key(Some(Icon::AutoRig), "rig.auto_rig", None)
                    .clicked()
                {
                    state.enqueue(Action::AutoRig);
                }
                if icon_button(ui, Icon::Undo)
                    .tip_key(Some(Icon::Undo), "rig.reset_pose", None)
                    .clicked()
                {
                    state.enqueue(Action::ResetPose);
                }
                if icon_selectable(ui, Icon::Eye, state.settings.show_bones)
                    .tip_key(Some(Icon::Eye), "rig.show_bones", None)
                    .clicked()
                {
                    state.enqueue(Action::ToggleShowBones);
                }
            });

            ui.add_space(3.0);

            // Static body row (Part 0)
            ui.horizontal(|ui| {
                let body_selected = state.selected_bone.is_none();
                if ui
                    .selectable_label(body_selected, format!("▪ {} (0)", t!("workspace.model")))
                    .clicked()
                {
                    state.enqueue(Action::SelectBone(None));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button_sized(ui, Icon::SelectBox, 20.0)
                        .tip_key(Some(Icon::SelectBox), "rig.select_voxels", None)
                        .clicked()
                    {
                        state.enqueue(Action::SelectByPart(0));
                    }
                });
            });

            // Hierarchical bone list
            let order = state.session.doc().rig.hierarchy_order();
            let bones_snapshot: Vec<_> = order
                .into_iter()
                .filter_map(|id| {
                    let depth = state.session.doc().rig.depth(id);
                    let bone = state.session.doc().rig.get(id)?.clone();
                    Some((depth, bone))
                })
                .collect();

            ScrollArea::vertical()
                .id_salt("vxid_outliner_tree")
                .max_height(165.0)
                .show(ui, |ui| {
                    for (depth, bone) in bones_snapshot {
                        ui.horizontal(|ui| {
                            ui.add_space((depth as f32) * 10.0);
                            let col =
                                Color32::from_rgb(bone.color[0], bone.color[1], bone.color[2]);
                            color_swatch_sized(ui, col, false, 10.0);

                            let kind_icon = match bone.kind {
                                BoneKind::Part => Icon::Bone,
                                BoneKind::Helper => Icon::Helper,
                            };
                            let is_sel = state.selected_bone == Some(bone.id);
                            let resp = vxid_widgets::icon_label_selectable(
                                ui, kind_icon, &bone.name, is_sel,
                            );
                            if resp.clicked() {
                                state.enqueue(Action::SelectBone(Some(bone.id)));
                            }
                            if resp.hovered() {
                                state.hovered_bone = Some(bone.id);
                            }
                            if resp.double_clicked() {
                                state.rename_modal = Some(RenameModal {
                                    target: RenameTarget::Bone(bone.id),
                                    buffer: bone.name.clone(),
                                });
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button_sized(ui, Icon::Trash, 20.0)
                                        .tip_key(Some(Icon::Trash), "rig.delete_part", None)
                                        .clicked()
                                    {
                                        state.enqueue(Action::DeleteBone(bone.id));
                                    }

                                    let lock_icon = if bone.locked {
                                        Icon::Lock
                                    } else {
                                        Icon::Unlock
                                    };
                                    if icon_selectable_small(ui, lock_icon, bone.locked)
                                        .tip(Some(lock_icon), &bone.name, "", None)
                                        .clicked()
                                    {
                                        state.enqueue(Action::ToggleBoneLocked(bone.id));
                                    }

                                    if bone.kind == BoneKind::Part {
                                        let eye_icon = if bone.visible {
                                            Icon::Eye
                                        } else {
                                            Icon::EyeClosed
                                        };
                                        if icon_selectable_small(ui, eye_icon, !bone.visible)
                                            .tip(Some(eye_icon), &bone.name, "", None)
                                            .clicked()
                                        {
                                            state.enqueue(Action::ToggleBoneVisible(bone.id));
                                        }

                                        if icon_button_sized(ui, Icon::SelectBox, 20.0)
                                            .tip_key(
                                                Some(Icon::SelectBox),
                                                "rig.select_voxels",
                                                None,
                                            )
                                            .clicked()
                                        {
                                            state.enqueue(Action::SelectByPart(bone.part));
                                        }
                                    }
                                },
                            );
                        });
                    }
                });
        },
    );
}

fn icon_selectable_small(ui: &mut Ui, icon: Icon, selected: bool) -> egui::Response {
    vxid_widgets::icon_selectable_sized(ui, icon, selected, 20.0)
}

fn show_model_volume_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_volume_size",
        Some(Icon::Bounds),
        t!("edit.resize"),
        true,
        |ui| {
            let max_dim = vxid_core::voxel::MAX_DIMENSION as i32;
            let edited = ivec3_edit(ui, &mut state.resize_draft, 1..=max_dim);
            let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let cur_sz = state.session.doc().model.size();
            let draft_sz = UVec3::new(
                state.resize_draft[0].clamp(1, max_dim) as u32,
                state.resize_draft[1].clamp(1, max_dim) as u32,
                state.resize_draft[2].clamp(1, max_dim) as u32,
            );

            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                let apply_clicked = icon_label_button(ui, Icon::Bounds, t!("edit.resize"))
                    .tip_key(Some(Icon::Bounds), "edit.resize", None)
                    .clicked();
                if (apply_clicked || (edited && enter_pressed)) && draft_sz != cur_sz {
                    state.enqueue(Action::ResizeModel(draft_sz));
                }
                if icon_button(ui, Icon::Crop)
                    .tip_key(Some(Icon::Crop), "edit.crop", None)
                    .clicked()
                {
                    state.enqueue(Action::RunEditOp(EditOp::Crop));
                }
                if icon_button(ui, Icon::Center)
                    .tip_key(Some(Icon::Center), "edit.center", None)
                    .clicked()
                {
                    state.enqueue(Action::RunEditOp(EditOp::Center));
                }
                for preset in [16u32, 32, 64] {
                    if ui
                        .small_button(format!("{preset}³"))
                        .tip_key(Some(Icon::Bounds), "edit.resize", None)
                        .clicked()
                    {
                        state.enqueue(Action::ResizeModel(UVec3::splat(preset)));
                    }
                }
            });
        },
    );
}

fn show_edit_ops_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_edit_ops",
        Some(Icon::Hollow),
        t!("panel.edit"),
        true,
        |ui| {
            let color = state.active_color.max(1);

            // Row 1: Volume & Shell operations (icon-only with rich tooltips)
            ui.horizontal_wrapped(|ui| {
                for (icon, key, op) in [
                    (Icon::Fill, "edit.fill", EditOp::Fill { color }),
                    (Icon::Clear, "edit.clear", EditOp::Clear),
                    (Icon::Invert, "edit.invert", EditOp::Invert { color }),
                    (Icon::Hollow, "edit.hollow", EditOp::Hollow),
                    (Icon::Outline, "edit.outline", EditOp::Outline { color }),
                    (Icon::Erode, "edit.erode", EditOp::Erode),
                    (Icon::Crop, "edit.crop", EditOp::Crop),
                    (Icon::Center, "edit.center", EditOp::Center),
                    (
                        Icon::ScaleUp,
                        "edit.scale_up",
                        EditOp::Scale(ScaleFactor::Double),
                    ),
                    (
                        Icon::ScaleDown,
                        "edit.scale_down",
                        EditOp::Scale(ScaleFactor::Half),
                    ),
                    (Icon::Noise, "edit.noise", EditOp::Noise(state.noise_params)),
                    (
                        Icon::ReplaceColor,
                        "edit.replace_color",
                        EditOp::ReplaceColor {
                            from: color,
                            to: state.replace_color_to.max(1),
                        },
                    ),
                ] {
                    if icon_button(ui, icon)
                        .tip_key(Some(icon), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::RunEditOp(op));
                    }
                }
            });

            ui.add_space(4.0);

            // Row 2: Flip X / Y / Z & Mirror X / Y / Z
            prop_row(ui, t!("edit.flip_x"), |ui| {
                for (axis, label, key) in [
                    (Axis::X, "X", "edit.flip_x"),
                    (Axis::Y, "Y", "edit.flip_y"),
                    (Axis::Z, "Z", "edit.flip_z"),
                ] {
                    if vxid_widgets::icon_label_button(ui, Icon::Flip, label)
                        .tip_key(Some(Icon::Flip), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::RunEditOp(EditOp::Flip(axis)));
                    }
                }
            });

            prop_row(ui, t!("tool.mirror"), |ui| {
                for (axis, icon, key) in [
                    (Axis::X, Icon::MirrorX, "tool.mirror_x"),
                    (Axis::Y, Icon::MirrorY, "tool.mirror_y"),
                    (Axis::Z, Icon::MirrorZ, "tool.mirror_z"),
                ] {
                    if icon_button(ui, icon)
                        .tip_key(Some(icon), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::RunEditOp(EditOp::Mirror {
                            axis,
                            from_positive: false,
                        }));
                    }
                }
            });

            // Row 3: Rotate 90° around X / Y / Z
            prop_row(ui, t!("edit.rotate_90"), |ui| {
                for (axis, label) in [(Axis::X, "X"), (Axis::Y, "Y"), (Axis::Z, "Z")] {
                    if vxid_widgets::icon_label_button(ui, Icon::Rotate90, label)
                        .tip_key(Some(Icon::Rotate90), "edit.rotate_90", None)
                        .clicked()
                    {
                        state.enqueue(Action::RunEditOp(EditOp::Rotate {
                            axis,
                            rotation: Rotation::Cw,
                        }));
                    }
                }
            });

            // Row 4: Shift / Loop along ±X, ±Y, ±Z
            let step = state.shift_step.max(1);
            let wrap = state.shift_wrap;
            prop_row(ui, t!("edit.shift"), |ui| {
                for (label, offset) in [
                    ("+X", IVec3::new(step, 0, 0)),
                    ("-X", IVec3::new(-step, 0, 0)),
                    ("+Y", IVec3::new(0, step, 0)),
                    ("-Y", IVec3::new(0, -step, 0)),
                    ("+Z", IVec3::new(0, 0, step)),
                    ("-Z", IVec3::new(0, 0, -step)),
                ] {
                    if ui
                        .small_button(label)
                        .tip_key(Some(Icon::Shift), "edit.shift", None)
                        .clicked()
                    {
                        state.enqueue(Action::RunEditOp(EditOp::Translate { offset, wrap }));
                    }
                }
            });
        },
    );
}

fn show_generators_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_generators",
        Some(Icon::Shapes),
        t!("panel.generators"),
        false,
        |ui| {
            // Generator icon strip
            ui.horizontal_wrapped(|ui| {
                for kind in GeneratorKind::ALL {
                    let selected = state.generator_kind == kind;
                    let icon = kind.icon();
                    if icon_selectable(ui, icon, selected)
                        .tip_key(Some(icon), kind.i18n_key(), None)
                        .clicked()
                    {
                        state.generator_kind = kind;
                    }
                }
            });

            ui.add_space(4.0);

            // Generator options
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut state.generator_settings.clear_existing,
                    t!("gen.replace"),
                );
                if matches!(
                    state.generator_kind,
                    GeneratorKind::Sphere | GeneratorKind::Cylinder
                ) {
                    ui.checkbox(&mut state.generator_settings.hollow, t!("gen.hollow"));
                }
            });

            if matches!(
                state.generator_kind,
                GeneratorKind::Cylinder
                    | GeneratorKind::Cone
                    | GeneratorKind::Torus
                    | GeneratorKind::Pyramid
            ) {
                let mut axis = state.generator_settings.axis;
                let items = [
                    SegmentItem::new(Axis::X, None, "X"),
                    SegmentItem::new(Axis::Y, None, "Y"),
                    SegmentItem::new(Axis::Z, None, "Z"),
                ];
                prop_row(ui, t!("common.axis"), |ui| {
                    if segmented(ui, &mut axis, &items) {
                        state.generator_settings.axis = axis;
                    }
                });
            }

            match state.generator_kind {
                GeneratorKind::Torus => {
                    prop_row(ui, t!("gen.minor_radius"), |ui| {
                        ui.add(
                            Slider::new(&mut state.generator_settings.torus_tube_ratio, 0.08..=0.8)
                                .show_value(true),
                        );
                    });
                }
                GeneratorKind::Menger => {
                    let mut lvl = state.generator_settings.menger_level as i32;
                    if drag_row(ui, t!("gen.level"), &mut lvl, 0..=4, 0.1).changed() {
                        state.generator_settings.menger_level = lvl.clamp(0, 4) as u32;
                    }
                }
                GeneratorKind::Terrain => {
                    let mut seed = state.generator_settings.terrain.seed as i32;
                    if drag_row(ui, t!("gen.seed"), &mut seed, 0..=99_999, 1.0).changed() {
                        state.generator_settings.terrain.seed = seed.max(0) as u64;
                    }
                    let mut oct = state.generator_settings.terrain.octaves as i32;
                    if drag_row(ui, t!("gen.octaves"), &mut oct, 1..=6, 0.1).changed() {
                        state.generator_settings.terrain.octaves = oct.clamp(1, 6) as u32;
                    }
                }
                _ => {}
            }

            ui.add_space(3.0);
            let kind = state.generator_kind;
            if icon_label_button(ui, kind.icon(), t!("gen.generate"))
                .tip_key(Some(kind.icon()), kind.i18n_key(), None)
                .clicked()
            {
                state.enqueue(Action::RunGenerator(kind));
            }
        },
    );
}

fn show_io_quick_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_io_quick",
        Some(Icon::Export),
        t!("io.export"),
        true,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                if vxid_widgets::icon_label_button(
                    ui,
                    Icon::WorkspaceRender,
                    &format!("{} .png", t!("workspace.render")),
                )
                .tip_key(Some(Icon::WorkspaceRender), "panel.render", None)
                .clicked()
                {
                    state.enqueue(Action::ExportRenderedPng {
                        sprite_sheet: false,
                    });
                }
                if vxid_widgets::icon_label_button(ui, Icon::Clip, "Sheet .png")
                    .tip_key(Some(Icon::Clip), "panel.render", None)
                    .clicked()
                {
                    state.enqueue(Action::ExportRenderedPng { sprite_sheet: true });
                }
                for (fmt, key) in [
                    (FormatId::Vox, "io.format.vox"),
                    (FormatId::Glb, "io.format.glb"),
                    (FormatId::Gltf, "io.format.gltf"),
                    (FormatId::Usda, "io.format.usda"),
                    (FormatId::Obj, "io.format.obj"),
                    (FormatId::Ply, "io.format.ply"),
                    (FormatId::Png, "io.format.png"),
                    (FormatId::Vxid, "io.format.vxid"),
                ] {
                    let ext = fmt.info().extensions.first().copied().unwrap_or("");
                    if vxid_widgets::icon_label_button(ui, Icon::Export, &format!(".{ext}"))
                        .tip_key(Some(Icon::Export), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::ExportDialog(fmt));
                    }
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut state.export_options.y_up, t!("io.y_up"));
                ui.checkbox(&mut state.export_options.bake_ao, t!("view.ao"));
            });
        },
    );
}

fn show_bone_properties_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_bone_props",
        Some(Icon::Pivot),
        t!("panel.rig"),
        true,
        |ui| {
            let Some(bone_id) = state.selected_bone else {
                ui.label(RichText::new(t!("msg.no_parts")).color(vxid_widgets::palette::TEXT_WEAK));
                return;
            };
            let Some(bone) = state.session.doc().rig.get(bone_id).cloned() else {
                return;
            };

            let mut name_buf = bone.name.clone();
            prop_row(ui, t!("common.name"), |ui| {
                let r = ui.text_edit_singleline(&mut name_buf);
                if r.lost_focus() && name_buf != bone.name && !name_buf.trim().is_empty() {
                    state.enqueue(Action::RenameBone(bone_id, name_buf));
                }
            });

            prop_row(ui, t!("rig.part"), |ui| {
                let col = Color32::from_rgb(bone.color[0], bone.color[1], bone.color[2]);
                let label = match bone.kind {
                    BoneKind::Part => format!("{} #{}", t!("rig.part"), bone.part),
                    BoneKind::Helper => t!("tool.helper").to_owned(),
                };
                badge(ui, &label, col);
            });

            let current_parent_name = bone
                .parent
                .and_then(|p| state.session.doc().rig.get(p))
                .map(|b| b.name.clone())
                .unwrap_or_else(|| t!("common.none").to_owned());

            let candidate_parents: Vec<_> = state
                .session
                .doc()
                .rig
                .bones()
                .iter()
                .filter(|b| {
                    b.id != bone_id && !state.session.doc().rig.is_descendant(b.id, bone_id)
                })
                .map(|b| (b.id, b.name.clone()))
                .collect();

            prop_row(ui, t!("rig.parent"), |ui| {
                ComboBox::from_id_salt("bone_parent_combo")
                    .selected_text(current_parent_name)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(bone.parent.is_none(), t!("common.none"))
                            .clicked()
                        {
                            state.enqueue(Action::SetBoneParent(bone_id, None));
                        }
                        for (pid, pname) in &candidate_parents {
                            if ui
                                .selectable_label(bone.parent == Some(*pid), pname)
                                .clicked()
                            {
                                state.enqueue(Action::SetBoneParent(bone_id, Some(*pid)));
                            }
                        }
                    });
            });

            // Anchor Pivot X/Y/Z
            ui.label(
                RichText::new(t!("rig.pivot"))
                    .size(11.0)
                    .color(vxid_widgets::palette::TEXT_WEAK),
            );
            let mut piv = bone.pivot.to_array();
            if vec3_edit(ui, &mut piv, 0.25) {
                state.enqueue(Action::SetBonePivot {
                    bone: bone_id,
                    pivot: Vec3::from_array(piv),
                    mergeable: true,
                });
            }

            // Quick rig tools for this bone
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if icon_selectable(ui, Icon::Pivot, state.tool == ToolKind::MovePivot)
                    .tip_key(Some(Icon::Pivot), "tool.pivot", Some("P"))
                    .clicked()
                {
                    state.enqueue(Action::SetTool(ToolKind::MovePivot));
                }
                if bone.kind == BoneKind::Part {
                    if icon_button(ui, Icon::SelectBox)
                        .tip_key(Some(Icon::SelectBox), "rig.select_voxels", None)
                        .clicked()
                    {
                        state.enqueue(Action::SelectByPart(bone.part));
                    }
                    if icon_button(ui, Icon::Attach)
                        .tip_key(Some(Icon::Attach), "rig.create_part", None)
                        .clicked()
                    {
                        state.enqueue(Action::AssignSelectionToPart(bone.part));
                    }
                }
            });
        },
    );
}

fn show_pose_transform_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_pose_transform",
        Some(Icon::Rotate),
        t!("panel.transform"),
        true,
        |ui| {
            let Some(bone_id) = state.selected_bone else {
                ui.label(RichText::new(t!("msg.no_parts")).color(vxid_widgets::palette::TEXT_WEAK));
                return;
            };

            let mut pose = state.evaluated_pose().get(bone_id);

            let mut mode = state.pose_gizmo_mode;
            let items = [
                SegmentItem::icon_only(PoseGizmoMode::Translate, Icon::Move, "tool.move"),
                SegmentItem::icon_only(PoseGizmoMode::Rotate, Icon::Rotate, "tool.rotate"),
                SegmentItem::icon_only(PoseGizmoMode::Scale, Icon::Scale, "tool.scale"),
            ];
            if segmented(ui, &mut mode, &items) {
                state.enqueue(Action::SetPoseGizmoMode(mode));
            }

            ui.add_space(3.0);

            let mut loc = pose.location.to_array();
            ui.horizontal(|ui| {
                if icon_button_sized(ui, Icon::KeyframeAdd, 20.0)
                    .tip_key(Some(Icon::KeyframeAdd), "anim.channel.location", None)
                    .clicked()
                {
                    state.enqueue(Action::InsertChannelGroupKey(
                        bone_id,
                        ChannelGroup::Location,
                    ));
                }
                ui.label(t!("anim.channel.location"));
            });
            ui.push_id("pose_loc", |ui| {
                if vec3_edit(ui, &mut loc, 0.1) {
                    pose.location = Vec3::from_array(loc);
                    state.enqueue(Action::SetBonePose {
                        bone: bone_id,
                        pose,
                        key_group: None,
                    });
                }
            });

            let mut rot = pose.rotation.to_array();
            ui.horizontal(|ui| {
                if icon_button_sized(ui, Icon::KeyframeAdd, 20.0)
                    .tip_key(Some(Icon::KeyframeAdd), "anim.channel.rotation", None)
                    .clicked()
                {
                    state.enqueue(Action::InsertChannelGroupKey(
                        bone_id,
                        ChannelGroup::Rotation,
                    ));
                }
                ui.label(t!("anim.channel.rotation"));
            });
            ui.push_id("pose_rot", |ui| {
                if vec3_edit(ui, &mut rot, 1.0) {
                    pose.rotation = Vec3::from_array(rot);
                    state.enqueue(Action::SetBonePose {
                        bone: bone_id,
                        pose,
                        key_group: None,
                    });
                }
            });

            let mut scl = pose.scale.to_array();
            ui.horizontal(|ui| {
                if icon_button_sized(ui, Icon::KeyframeAdd, 20.0)
                    .tip_key(Some(Icon::KeyframeAdd), "anim.channel.scale", None)
                    .clicked()
                {
                    state.enqueue(Action::InsertChannelGroupKey(bone_id, ChannelGroup::Scale));
                }
                ui.label(t!("anim.channel.scale"));
            });
            ui.push_id("pose_scl", |ui| {
                if vec3_edit(ui, &mut scl, 0.02) {
                    pose.scale = Vec3::from_array(scl);
                    state.enqueue(Action::SetBonePose {
                        bone: bone_id,
                        pose,
                        key_group: None,
                    });
                }
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if icon_label_button(ui, Icon::KeyframeAdd, t!("anim.insert_key"))
                    .tip_key(Some(Icon::KeyframeAdd), "anim.insert_key", Some("I"))
                    .clicked()
                {
                    state.enqueue(Action::InsertKeyframe);
                }
                if icon_button(ui, Icon::KeyframeRemove)
                    .tip_key(Some(Icon::KeyframeRemove), "anim.delete_key", None)
                    .clicked()
                {
                    state.enqueue(Action::DeleteKeyframe);
                }
                if icon_button(ui, Icon::Undo)
                    .tip_key(Some(Icon::Undo), "rig.reset_pose", None)
                    .clicked()
                {
                    state.enqueue(Action::ResetPose);
                }
            });
        },
    );
}

fn show_interpolation_section(ui: &mut Ui, state: &mut EditorState) {
    panel_header(
        ui,
        "right_interpolation",
        Some(Icon::Graph),
        t!("anim.interpolation"),
        false,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                for (interp, icon, key) in [
                    (
                        Interpolation::Constant,
                        Icon::InterpConstant,
                        "anim.interp.constant",
                    ),
                    (
                        Interpolation::Linear,
                        Icon::InterpLinear,
                        "anim.interp.linear",
                    ),
                    (
                        Interpolation::Bezier,
                        Icon::InterpBezier,
                        "anim.interp.bezier",
                    ),
                ] {
                    if icon_selectable(ui, icon, state.default_interpolation == interp)
                        .tip_key(Some(icon), key, None)
                        .clicked()
                    {
                        state.enqueue(Action::SetKeyInterpolation(interp));
                    }
                }

                let cur_key = format!("anim.interp.{}", state.default_interpolation.key());
                ComboBox::from_id_salt("key_interp_combo")
                    .selected_text(t!(&cur_key))
                    .show_ui(ui, |ui| {
                        for mode in Interpolation::ALL {
                            let k = format!("anim.interp.{}", mode.key());
                            if ui
                                .selectable_label(state.default_interpolation == mode, t!(&k))
                                .clicked()
                            {
                                state.enqueue(Action::SetKeyInterpolation(mode));
                            }
                        }
                    });
            });

            let mut easing = state.default_easing;
            let easing_items = [
                SegmentItem::new(Easing::Auto, None, t!("anim.easing.auto")),
                SegmentItem::new(Easing::In, None, t!("anim.easing.in")),
                SegmentItem::new(Easing::Out, None, t!("anim.easing.out")),
                SegmentItem::new(Easing::InOut, None, t!("anim.easing.in_out")),
            ];
            prop_row(ui, t!("anim.easing"), |ui| {
                if segmented(ui, &mut easing, &easing_items) {
                    state.enqueue(Action::SetKeyEasing(easing));
                }
            });

            let handle_label = |ht: HandleType| match ht {
                HandleType::AutoClamped => t!("anim.handle.auto_clamped"),
                HandleType::Auto => t!("anim.handle.auto"),
                HandleType::Vector => t!("anim.handle.vector"),
                HandleType::Aligned => t!("anim.handle.aligned"),
                HandleType::Free => t!("anim.handle.free"),
            };
            prop_row(ui, t!("anim.handle"), |ui| {
                ComboBox::from_id_salt("key_handle_combo")
                    .selected_text(handle_label(state.default_handle_type))
                    .show_ui(ui, |ui| {
                        for ht in [
                            HandleType::AutoClamped,
                            HandleType::Auto,
                            HandleType::Vector,
                            HandleType::Aligned,
                            HandleType::Free,
                        ] {
                            if ui
                                .selectable_label(state.default_handle_type == ht, handle_label(ht))
                                .clicked()
                            {
                                state.enqueue(Action::SetKeyHandleType(ht));
                            }
                        }
                    });
            });
        },
    );
}
