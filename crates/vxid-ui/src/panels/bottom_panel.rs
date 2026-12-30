//! Bottom panel: Animation Playback Transport, Selected Keyframe Inspector, Animation Library
//! (Groups & Clips), interactive Dope Sheet / Timeline canvas with multi-keyframe box selection,
//! mobile bottom tab bar, and Status Bar.

use egui::{
    Align, Align2, Color32, ComboBox, CursorIcon, DragValue, FontId, Layout, PointerButton, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use vxid_anim::easing::{Easing, Interpolation};
use vxid_anim::fcurve::HandleType;
use vxid_anim::player::LoopMode;
use vxid_i18n::t;
use vxid_widgets::{
    badge, color_swatch_sized, icon_button, icon_button_sized, icon_label_selectable,
    icon_selectable, icon_selectable_sized, palette, Icon, ToolTipExt,
};

use crate::actions::Action;
use crate::state::{EditorState, MobileDrawer, RenameModal, RenameTarget, StrokeState, ToolKind};

/// Renders the animation timeline + library panel (shown in `Workspace::Animate` or `MobileDrawer::Timeline`).
pub fn show_timeline_and_library(ui: &mut Ui, state: &mut EditorState) {
    show_transport_bar(ui, state);
    ui.separator();

    let avail_h = ui.available_height().max(90.0);
    ui.horizontal(|ui| {
        ui.set_min_height(avail_h);

        // Left column: Animation Groups & Clips Library
        let lib_w = (ui.available_width() * 0.28).clamp(210.0, 310.0);
        ui.allocate_ui_with_layout(
            Vec2::new(lib_w, avail_h),
            Layout::top_down(Align::Min),
            |ui| {
                show_library_column(ui, state);
            },
        );

        ui.separator();

        // Right column: Interactive Dope Sheet / Timeline Canvas
        let dope_w = ui.available_width().max(120.0);
        ui.allocate_ui_with_layout(
            Vec2::new(dope_w, avail_h),
            Layout::top_down(Align::Min),
            |ui| {
                show_dope_sheet_canvas(ui, state);
            },
        );
    });
}

fn show_transport_bar(ui: &mut Ui, state: &mut EditorState) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;

        // Playback transport controls
        if icon_button(ui, Icon::JumpStart)
            .tip_key(Some(Icon::JumpStart), "anim.jump_start", None)
            .clicked()
        {
            state.enqueue(Action::JumpToStart);
        }
        if icon_button(ui, Icon::StepBack)
            .tip_key(Some(Icon::StepBack), "anim.step_back", Some("Left"))
            .clicked()
        {
            state.enqueue(Action::StepFrame(-1));
        }

        let is_playing = state.player.is_playing();
        let play_icon = if is_playing { Icon::Pause } else { Icon::Play };
        let play_key = if is_playing {
            "anim.pause"
        } else {
            "anim.play"
        };
        if icon_selectable(ui, play_icon, is_playing)
            .tip_key(Some(play_icon), play_key, Some("Space"))
            .clicked()
        {
            state.enqueue(Action::PlayPause);
        }

        if icon_button(ui, Icon::Stop)
            .tip_key(Some(Icon::Stop), "anim.stop", None)
            .clicked()
        {
            state.enqueue(Action::StopPlayback);
        }
        if icon_button(ui, Icon::StepForward)
            .tip_key(Some(Icon::StepForward), "anim.step_forward", Some("Right"))
            .clicked()
        {
            state.enqueue(Action::StepFrame(1));
        }
        if icon_button(ui, Icon::JumpEnd)
            .tip_key(Some(Icon::JumpEnd), "anim.jump_end", None)
            .clicked()
        {
            state.enqueue(Action::JumpToEnd);
        }

        ui.separator();

        // Loop Mode buttons (Once, Loop, Ping-Pong)
        for (mode, icon, key) in [
            (LoopMode::Once, Icon::Once, "anim.loop.once"),
            (LoopMode::Loop, Icon::Loop, "anim.loop.loop"),
            (LoopMode::PingPong, Icon::PingPong, "anim.loop.ping_pong"),
        ] {
            let active = state.player.loop_mode == mode
                || (state.player.loop_mode == LoopMode::ClipDefault && mode == LoopMode::Loop);
            if icon_selectable(ui, icon, active)
                .tip_key(Some(icon), key, None)
                .clicked()
            {
                state.enqueue(Action::SetLoopMode(mode));
            }
        }

        ui.separator();

        // Auto-Key + Insert / Delete Keyframe buttons
        if icon_selectable(ui, Icon::Keyframe, state.auto_key)
            .tip_key(Some(Icon::Keyframe), "anim.auto_key", None)
            .clicked()
        {
            state.auto_key = !state.auto_key;
        }
        if icon_button(ui, Icon::KeyframeAdd)
            .tip_key(Some(Icon::KeyframeAdd), "anim.insert_key", Some("I"))
            .clicked()
        {
            state.enqueue(Action::InsertKeyframe);
        }
        if icon_button(ui, Icon::KeyframeRemove)
            .tip_key(Some(Icon::KeyframeRemove), "anim.delete_key", Some("Del"))
            .clicked()
        {
            state.enqueue(Action::DeleteKeyframe);
        }

        ui.separator();

        // Frame, Start, End, FPS, Speed numeric controls
        let mut cur_frame = state.player.frame;
        ui.label(RichText::new(t!("anim.frame")).color(palette::TEXT_WEAK));
        if ui
            .add(
                DragValue::new(&mut cur_frame)
                    .range(0.0..=9999.0)
                    .speed(0.25)
                    .max_decimals(1),
            )
            .changed()
        {
            state.enqueue(Action::SeekFrame(cur_frame));
        }

        if let Some(clip) = state.session.doc().library.active_clip().cloned() {
            let mut start = clip.start;
            let mut end = clip.end;
            let mut fps = clip.fps;
            let mut changed = false;

            ui.label(RichText::new(t!("anim.start")).color(palette::TEXT_WEAK));
            changed |= ui
                .add(DragValue::new(&mut start).range(0..=9999).speed(0.5))
                .changed();

            ui.label(RichText::new(t!("anim.end")).color(palette::TEXT_WEAK));
            changed |= ui
                .add(DragValue::new(&mut end).range(1..=9999).speed(0.5))
                .changed();

            ui.label(RichText::new(t!("anim.fps")).color(palette::TEXT_WEAK));
            changed |= ui
                .add(
                    DragValue::new(&mut fps)
                        .range(1.0..=120.0)
                        .speed(0.5)
                        .max_decimals(0),
                )
                .changed();

            if changed {
                state.enqueue(Action::SetClipSettings {
                    clip: clip.id,
                    start,
                    end: end.max(start + 1),
                    fps,
                    looping: clip.looping,
                });
            }
        }

        let mut speed = state.player.speed;
        ui.label(RichText::new(t!("anim.speed")).color(palette::TEXT_WEAK));
        if ui
            .add(
                DragValue::new(&mut speed)
                    .range(0.1..=4.0)
                    .speed(0.05)
                    .suffix("x")
                    .max_decimals(2),
            )
            .changed()
        {
            state.enqueue(Action::SetPlaybackSpeed(speed));
        }

        // Inline Selected Keyframe Settings Inspector (when 1+ keyframes are selected)
        if !state.selected_keyframes.is_empty() {
            ui.separator();
            let sel_len = state.selected_keyframes.len();
            let accent = state.settings.accent.color();
            if sel_len == 1 {
                let (bone_opt, kf_frame) = state.selected_keyframes[0];
                let mut edit_f = kf_frame;
                badge(ui, "Key", accent);
                if ui
                    .add(
                        DragValue::new(&mut edit_f)
                            .range(0..=9999)
                            .speed(0.25)
                            .prefix("F:"),
                    )
                    .changed()
                    && edit_f != kf_frame
                {
                    state.enqueue(Action::MoveKeyframes {
                        bone: bone_opt,
                        from_frame: kf_frame as f32,
                        to_frame: edit_f as f32,
                    });
                    state.enqueue(Action::SeekFrame(edit_f as f32));
                }
            } else {
                badge(ui, &format!("{sel_len} Keys"), accent);
                if ui.small_button("-1F").clicked() {
                    state.enqueue(Action::MoveSelectedKeyframes { delta_frames: -1 });
                }
                if ui.small_button("+1F").clicked() {
                    state.enqueue(Action::MoveSelectedKeyframes { delta_frames: 1 });
                }
            }

            // Quick Interpolation buttons (Constant / Linear / Bezier + Dropdown)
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
                if icon_selectable_sized(ui, icon, state.default_interpolation == interp, 22.0)
                    .tip_key(Some(icon), key, None)
                    .clicked()
                {
                    state.enqueue(Action::SetKeyInterpolation(interp));
                }
            }

            let cur_key = format!("anim.interp.{}", state.default_interpolation.key());
            ComboBox::from_id_salt("timeline_key_interp")
                .width(82.0)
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

            let cur_ease = match state.default_easing {
                Easing::Auto => t!("anim.easing.auto"),
                Easing::In => t!("anim.easing.in"),
                Easing::Out => t!("anim.easing.out"),
                Easing::InOut => t!("anim.easing.in_out"),
            };
            ComboBox::from_id_salt("timeline_key_ease")
                .width(68.0)
                .selected_text(cur_ease)
                .show_ui(ui, |ui| {
                    for (e, k) in [
                        (Easing::Auto, "anim.easing.auto"),
                        (Easing::In, "anim.easing.in"),
                        (Easing::Out, "anim.easing.out"),
                        (Easing::InOut, "anim.easing.in_out"),
                    ] {
                        if ui
                            .selectable_label(state.default_easing == e, t!(k))
                            .clicked()
                        {
                            state.enqueue(Action::SetKeyEasing(e));
                        }
                    }
                });

            let handle_label = |ht: HandleType| match ht {
                HandleType::AutoClamped => t!("anim.handle.auto_clamped"),
                HandleType::Auto => t!("anim.handle.auto"),
                HandleType::Vector => t!("anim.handle.vector"),
                HandleType::Aligned => t!("anim.handle.aligned"),
                HandleType::Free => t!("anim.handle.free"),
            };
            ComboBox::from_id_salt("timeline_key_handle")
                .width(82.0)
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
        }
    });
}

fn show_library_column(ui: &mut Ui, state: &mut EditorState) {
    ScrollArea::vertical()
        .id_salt("vxid_anim_library_scroll")
        .show(ui, |ui| {
            // --- Groups header ---
            ui.horizontal(|ui| {
                ui.label(RichText::new(t!("anim.groups")).strong().size(12.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button_sized(ui, Icon::Plus, 20.0)
                        .tip_key(Some(Icon::Plus), "anim.new_group", None)
                        .clicked()
                    {
                        state.enqueue(Action::CreateGroup);
                    }
                });
            });

            let groups_snapshot = state.session.doc().library.groups().to_vec();
            for group in &groups_snapshot {
                ui.horizontal(|ui| {
                    let col = Color32::from_rgb(group.color[0], group.color[1], group.color[2]);
                    color_swatch_sized(ui, col, false, 10.0);

                    let selected = state.selected_group == Some(group.id);
                    let resp = icon_label_selectable(ui, Icon::Group, &group.name, selected);
                    if resp.clicked() {
                        state.selected_group = Some(group.id);
                    }
                    if resp.double_clicked() {
                        state.rename_modal = Some(RenameModal {
                            target: RenameTarget::Group(group.id),
                            buffer: group.name.clone(),
                        });
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button_sized(ui, Icon::Trash, 20.0)
                            .tip_key(Some(Icon::Trash), "anim.delete", None)
                            .clicked()
                        {
                            state.enqueue(Action::DeleteGroup(group.id));
                        }
                        if icon_button_sized(ui, Icon::Rename, 20.0)
                            .tip_key(Some(Icon::Rename), "anim.rename", None)
                            .clicked()
                        {
                            state.rename_modal = Some(RenameModal {
                                target: RenameTarget::Group(group.id),
                                buffer: group.name.clone(),
                            });
                        }
                        if icon_button_sized(ui, Icon::Play, 20.0)
                            .tip_key(Some(Icon::Play), "anim.play_group", None)
                            .clicked()
                        {
                            state.enqueue(Action::PlayGroup(group.id));
                        }
                    });
                });
            }

            ui.add_space(4.0);
            ui.separator();

            // --- Clips header ---
            ui.horizontal(|ui| {
                ui.label(RichText::new(t!("anim.clips")).strong().size(12.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button_sized(ui, Icon::Plus, 20.0)
                        .tip_key(Some(Icon::Plus), "anim.new_clip", None)
                        .clicked()
                    {
                        state.enqueue(Action::CreateClip);
                    }
                    if let Some(active_id) = state.session.doc().library.active {
                        if icon_button_sized(ui, Icon::Duplicate, 20.0)
                            .tip_key(Some(Icon::Duplicate), "anim.duplicate", None)
                            .clicked()
                        {
                            state.enqueue(Action::DuplicateClip(active_id));
                        }
                    }
                });
            });

            let active_clip_id = state.session.doc().library.active;
            let clips_snapshot = state.session.doc().library.clips().to_vec();

            for clip in &clips_snapshot {
                ui.horizontal(|ui| {
                    let is_active = active_clip_id == Some(clip.id);
                    let resp = icon_label_selectable(ui, Icon::Clip, &clip.name, is_active);
                    if resp.clicked() {
                        state.enqueue(Action::SelectClip(clip.id));
                    }
                    if resp.double_clicked() {
                        state.rename_modal = Some(RenameModal {
                            target: RenameTarget::Clip(clip.id),
                            buffer: clip.name.clone(),
                        });
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button_sized(ui, Icon::Trash, 20.0)
                            .tip_key(Some(Icon::Trash), "anim.delete", None)
                            .clicked()
                        {
                            state.enqueue(Action::DeleteClip(clip.id));
                        }
                        if icon_button_sized(ui, Icon::Rename, 20.0)
                            .tip_key(Some(Icon::Rename), "anim.rename", None)
                            .clicked()
                        {
                            state.rename_modal = Some(RenameModal {
                                target: RenameTarget::Clip(clip.id),
                                buffer: clip.name.clone(),
                            });
                        }
                        if icon_button_sized(ui, Icon::Play, 20.0)
                            .tip_key(Some(Icon::Play), "anim.play", None)
                            .clicked()
                        {
                            state.enqueue(Action::PlayClip(clip.id));
                        }

                        let grp_name = clip
                            .group
                            .and_then(|gid| {
                                groups_snapshot
                                    .iter()
                                    .find(|g| g.id == gid)
                                    .map(|g| g.name.as_str())
                            })
                            .unwrap_or("-");
                        ComboBox::from_id_salt(("clip_grp", clip.id.0))
                            .width(68.0)
                            .selected_text(grp_name)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(clip.group.is_none(), t!("common.none"))
                                    .clicked()
                                {
                                    state.enqueue(Action::MoveClipToGroup(clip.id, None));
                                }
                                for g in &groups_snapshot {
                                    if ui
                                        .selectable_label(clip.group == Some(g.id), &g.name)
                                        .clicked()
                                    {
                                        state.enqueue(Action::MoveClipToGroup(clip.id, Some(g.id)));
                                    }
                                }
                            });
                    });
                });
            }
        });
}

fn show_dope_sheet_canvas(ui: &mut Ui, state: &mut EditorState) {
    let rect = ui.available_rect_before_wrap();
    if rect.width() < 40.0 || rect.height() < 30.0 {
        return;
    }

    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 3.0, palette::FIELD);

    let (start_f, end_f) = state
        .session
        .doc()
        .library
        .active_clip()
        .map_or((0.0_f32, 24.0_f32), |c| {
            (c.start as f32, (c.end.max(c.start + 1)) as f32)
        });
    let span = (end_f - start_f).max(1.0);

    let label_col_w = 108.0f32.min(rect.width() * 0.30);
    let track_left = rect.left() + label_col_w + 8.0;
    let track_right = (rect.right() - 10.0).max(track_left + 16.0);
    let track_w = (track_right - track_left).max(1.0);

    let frame_to_x = |f: f32| -> f32 { track_left + ((f - start_f) / span) * track_w };
    let x_to_frame =
        |x: f32| -> f32 { (start_f + ((x - track_left) / track_w) * span).clamp(start_f, end_f) };

    let ruler_h = 20.0f32;
    let row_h = 21.0f32;

    // Ruler header background
    let ruler_rect = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + ruler_h));
    painter.rect_filled(ruler_rect, 2.0, palette::HEADER);

    // Frame grid lines & ruler labels
    let step = if span > 80.0 {
        10
    } else if span > 36.0 {
        6
    } else if span > 16.0 {
        3
    } else {
        1
    };
    let mut f_int = start_f.ceil() as i32;
    let end_int = end_f.floor() as i32;
    while f_int <= end_int {
        let x = frame_to_x(f_int as f32);
        let is_major = (f_int - start_f as i32) % step == 0;
        let line_col = if is_major {
            palette::WIDGET
        } else {
            palette::SEPARATOR
        };
        painter.line_segment(
            [
                Pos2::new(x, rect.top() + ruler_h),
                Pos2::new(x, rect.bottom()),
            ],
            Stroke::new(1.0_f32, line_col),
        );
        if is_major {
            painter.text(
                Pos2::new(x, rect.top() + ruler_h * 0.5),
                Align2::CENTER_CENTER,
                format!("{f_int}"),
                FontId::monospace(10.0),
                palette::TEXT_WEAK,
            );
        }
        f_int += 1;
    }

    // Left label column divider
    painter.line_segment(
        [
            Pos2::new(rect.left() + label_col_w, rect.top()),
            Pos2::new(rect.left() + label_col_w, rect.bottom()),
        ],
        Stroke::new(1.0_f32, palette::SEPARATOR),
    );
    painter.text(
        Pos2::new(rect.left() + 6.0, rect.top() + ruler_h * 0.5),
        Align2::LEFT_CENTER,
        t!("anim.dope_sheet"),
        FontId::proportional(11.0),
        palette::TEXT_WEAK,
    );

    // Build rows: Summary row (None) + each bone in hierarchy order
    let bone_rows: Vec<_> = std::iter::once((None, t!("common.all").to_owned(), palette::CYAN))
        .chain(
            state
                .session
                .doc()
                .rig
                .hierarchy_order()
                .into_iter()
                .filter_map(|id| {
                    let b = state.session.doc().rig.get(id)?;
                    Some((
                        Some(id),
                        b.name.clone(),
                        Color32::from_rgb(b.color[0], b.color[1], b.color[2]),
                    ))
                }),
        )
        .collect();

    let clip_snapshot = state.session.doc().library.active_clip().cloned();
    let pointer_pos = resp
        .interact_pointer_pos()
        .or_else(|| ui.ctx().pointer_hover_pos());
    let (lmb_pressed, lmb_down, lmb_released, shift_held) = ui.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary) && resp.hovered(),
            i.pointer.button_down(PointerButton::Primary) && (resp.hovered() || resp.dragged()),
            i.pointer.button_released(PointerButton::Primary),
            i.modifiers.shift,
        )
    });

    let drag_delta_frames = if let StrokeState::DragKeyframe {
        from_frame,
        current_frame,
        ..
    } = &state.stroke
    {
        (*current_frame - *from_frame).round() as i32
    } else {
        0
    };

    let mut clicked_diamond = false;
    let mut any_diamond_hovered = false;
    let mut diamond_positions: Vec<(Option<vxid_anim::BoneId>, i32, Pos2)> = Vec::new();
    let accent = state.settings.accent.color();

    for (row_idx, (bone_opt, name, row_col)) in bone_rows.iter().enumerate() {
        let y_top = rect.top() + ruler_h + (row_idx as f32) * row_h;
        if y_top + row_h > rect.bottom() {
            break;
        }
        let y_mid = y_top + row_h * 0.5;
        let row_rect = Rect::from_min_max(
            Pos2::new(rect.left(), y_top),
            Pos2::new(rect.right(), y_top + row_h),
        );

        let is_selected_row = bone_opt.is_some() && *bone_opt == state.selected_bone;
        if is_selected_row {
            painter.rect_filled(
                row_rect,
                0.0,
                state.settings.accent.selection_bg().gamma_multiply(0.45),
            );
        } else if row_idx % 2 == 1 {
            painter.rect_filled(row_rect, 0.0, Color32::from_black_alpha(28));
        }

        // Row label
        painter.circle_filled(Pos2::new(rect.left() + 8.0, y_mid), 3.5, *row_col);
        painter.text(
            Pos2::new(rect.left() + 16.0, y_mid),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(11.5),
            if is_selected_row {
                Color32::WHITE
            } else {
                palette::TEXT
            },
        );

        // Click on label column selects bone
        if lmb_pressed {
            if let Some(pos) = pointer_pos {
                if pos.x < rect.left() + label_col_w && pos.y >= y_top && pos.y <= y_top + row_h {
                    state.enqueue(Action::SelectBone(*bone_opt));
                }
            }
        }

        // Draw keyframe diamonds for this row
        if let Some(clip) = &clip_snapshot {
            for kf in clip.key_frames(*bone_opt) {
                if kf < start_f || kf > end_f {
                    continue;
                }
                let kf_int = kf.round() as i32;
                let key_id = (*bone_opt, kf_int);
                let is_key_selected = state.selected_keyframes.contains(&key_id);

                let mut draw_f = kf;
                if let StrokeState::DragKeyframe {
                    bone,
                    from_frame,
                    current_frame,
                } = &state.stroke
                {
                    if (*bone == *bone_opt && (*from_frame - kf).abs() < 1e-2) || is_key_selected {
                        draw_f = (kf + drag_delta_frames as f32).clamp(start_f, end_f);
                        let _ = current_frame;
                    }
                }

                let kx = frame_to_x(draw_f);
                let center_pt = Pos2::new(kx, y_mid);
                diamond_positions.push((*bone_opt, kf_int, center_pt));

                let is_hovered = pointer_pos.is_some_and(|p| p.distance(center_pt) <= 9.5);
                if is_hovered {
                    any_diamond_hovered = true;
                }

                let r = if is_key_selected || is_hovered {
                    6.4
                } else {
                    5.2
                };
                let pts = vec![
                    Pos2::new(kx, y_mid - r),
                    Pos2::new(kx + r, y_mid),
                    Pos2::new(kx, y_mid + r),
                    Pos2::new(kx - r, y_mid),
                ];
                let on_playhead = (draw_f - state.player.frame).abs() < 0.4;
                let fill = if is_key_selected {
                    palette::ORANGE
                } else if on_playhead {
                    accent
                } else {
                    *row_col
                };
                let stroke_col = if is_key_selected || is_hovered {
                    Color32::WHITE
                } else {
                    palette::BG
                };
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    fill,
                    Stroke::new(if is_key_selected { 1.8_f32 } else { 1.2_f32 }, stroke_col),
                ));

                if lmb_pressed && is_hovered && !clicked_diamond {
                    clicked_diamond = true;
                    if bone_opt.is_some() {
                        state.enqueue(Action::SelectBone(*bone_opt));
                    }
                    if shift_held {
                        if let Some(pos_idx) =
                            state.selected_keyframes.iter().position(|x| *x == key_id)
                        {
                            state.selected_keyframes.remove(pos_idx);
                        } else {
                            state.selected_keyframes.push(key_id);
                        }
                    } else if !state.selected_keyframes.contains(&key_id) {
                        state.selected_keyframes.clear();
                        state.selected_keyframes.push(key_id);
                    }
                    state.enqueue(Action::SeekFrame(kf));
                    state.stroke = StrokeState::DragKeyframe {
                        bone: *bone_opt,
                        from_frame: kf,
                        current_frame: kf,
                    };
                }
            }
        }
    }

    if matches!(state.stroke, StrokeState::DragKeyframe { .. }) {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if any_diamond_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    // Start ruler scrub or marquee box selection when clicking empty track space
    if lmb_pressed && !clicked_diamond {
        if let Some(pos) = pointer_pos {
            if pos.x >= track_left - 6.0 {
                let f = x_to_frame(pos.x).round();
                if pos.y <= rect.top() + ruler_h + 2.0 {
                    state.enqueue(Action::SeekFrame(f));
                } else {
                    if !shift_held {
                        state.selected_keyframes.clear();
                    }
                    state.enqueue(Action::SeekFrame(f));
                    state.stroke = StrokeState::BoxSelectKeyframes {
                        start_pos: pos,
                        current_pos: pos,
                    };
                }
            }
        }
    }

    // Handle active keyframe drag, marquee box select, or ruler scrubbing
    if lmb_down {
        if let Some(pos) = pointer_pos {
            let f = x_to_frame(pos.x).round();
            match &mut state.stroke {
                StrokeState::DragKeyframe { current_frame, .. } => {
                    *current_frame = f;
                }
                StrokeState::BoxSelectKeyframes {
                    start_pos,
                    current_pos,
                } => {
                    *current_pos = pos;
                    let sel_rect = Rect::from_two_pos(*start_pos, *current_pos);
                    if sel_rect.width() > 3.0 || sel_rect.height() > 3.0 {
                        if !shift_held {
                            state.selected_keyframes.clear();
                        }
                        for &(b_opt, kf_int, pt) in &diamond_positions {
                            if sel_rect.contains(pt)
                                && !state.selected_keyframes.contains(&(b_opt, kf_int))
                            {
                                state.selected_keyframes.push((b_opt, kf_int));
                            }
                        }
                    }
                }
                _ => {
                    if !clicked_diamond
                        && pos.x >= track_left - 6.0
                        && pos.y <= rect.top() + ruler_h + 6.0
                    {
                        state.enqueue(Action::SeekFrame(f));
                    }
                }
            }
        }
    }

    // Draw marquee selection box if active
    if let StrokeState::BoxSelectKeyframes {
        start_pos,
        current_pos,
    } = &state.stroke
    {
        let sel_rect = Rect::from_two_pos(*start_pos, *current_pos);
        if sel_rect.width() > 2.0 || sel_rect.height() > 2.0 {
            painter.rect(
                sel_rect,
                2.0,
                state.settings.accent.selection_bg().gamma_multiply(0.55),
                Stroke::new(1.2_f32, accent),
                StrokeKind::Inside,
            );
        }
    }

    if lmb_released {
        match state.stroke {
            StrokeState::DragKeyframe {
                bone,
                from_frame,
                current_frame,
            } => {
                state.stroke = StrokeState::None;
                let delta = (current_frame - from_frame).round() as i32;
                if delta != 0 {
                    if state.selected_keyframes.len() > 1 {
                        state.enqueue(Action::MoveSelectedKeyframes {
                            delta_frames: delta,
                        });
                    } else {
                        state.enqueue(Action::MoveKeyframes {
                            bone,
                            from_frame,
                            to_frame: current_frame,
                        });
                    }
                    state.enqueue(Action::SeekFrame(current_frame.round()));
                }
            }
            StrokeState::BoxSelectKeyframes { .. } => {
                state.stroke = StrokeState::None;
            }
            _ => {}
        }
    }

    // Draw Playhead vertical line & frame badge
    let playhead_x = frame_to_x(state.player.frame.clamp(start_f, end_f));
    painter.line_segment(
        [
            Pos2::new(playhead_x, rect.top()),
            Pos2::new(playhead_x, rect.bottom()),
        ],
        Stroke::new(2.0_f32, accent),
    );
    let head_rect = Rect::from_center_size(
        Pos2::new(playhead_x, rect.top() + ruler_h * 0.5),
        Vec2::new(28.0, ruler_h - 2.0),
    );
    painter.rect_filled(head_rect, 3.0, accent);
    painter.text(
        head_rect.center(),
        Align2::CENTER_CENTER,
        format!("{}", state.player.frame.round() as i32),
        FontId::monospace(10.5),
        Color32::BLACK,
    );
}

/// Renders the compact mobile/tablet bottom drawer tab bar.
pub fn show_mobile_tab_bar(ui: &mut Ui, state: &mut EditorState) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (drawer, icon, key) in [
            (MobileDrawer::Tools, Icon::BrushVoxel, "panel.tools"),
            (MobileDrawer::Palette, Icon::Palette, "panel.palette"),
            (MobileDrawer::Properties, Icon::Bone, "panel.properties"),
            (MobileDrawer::Timeline, Icon::Timeline, "panel.timeline"),
        ] {
            let active = state.mobile_drawer == drawer;
            if icon_selectable_sized(ui, icon, active, 36.0)
                .tip_key(Some(icon), key, None)
                .clicked()
            {
                state.enqueue(Action::SetMobileDrawer(drawer));
            }
        }
    });
}

/// Renders the bottom status bar (tool hint, voxel/selection counts, cursor XYZ, frame, zoom, FPS).
pub fn show_status_bar(ui: &mut Ui, state: &EditorState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // 1. Contextual tool hint or active toast (hide long hint on narrow phone screens to avoid overlap)
        let compact = ui.available_width() < 560.0;
        if let Some(toast) = state.toasts.last() {
            let col = if toast.is_error {
                palette::RED
            } else {
                state.settings.accent.color()
            };
            ui.label(RichText::new(&toast.message).color(col).strong().size(11.5));
        } else if !compact {
            let hint_key = match state.tool {
                ToolKind::SelectBox
                | ToolKind::MagicWand
                | ToolKind::SelectColor
                | ToolKind::SelectPart => "status.hint.select",
                ToolKind::MoveVoxels => "status.hint.move",
                ToolKind::PoseBone => "status.hint.rotate",
                ToolKind::MovePivot => "status.hint.pivot",
                ToolKind::Picker => "status.hint.pick",
                _ => "status.hint.draw",
            };
            ui.label(
                RichText::new(t!(hint_key))
                    .color(palette::TEXT_WEAK)
                    .size(11.5),
            );
        }

        // Right-aligned live statistics
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if state.settings.show_fps {
                let fps = state.fps_estimate.round() as i32;
                ui.label(
                    RichText::new(t!("status.fps", fps = fps))
                        .monospace()
                        .size(11.0)
                        .color(palette::TEXT_WEAK),
                );
                ui.separator();
            }

            let zoom_pct = ((64.0 / state.camera.distance.max(0.5)) * 100.0).round() as i32;
            ui.label(
                RichText::new(t!("status.zoom", zoom = zoom_pct))
                    .monospace()
                    .size(11.0)
                    .color(palette::TEXT_WEAK),
            );
            ui.separator();

            let frame_num = state.player.frame.round() as i32;
            ui.label(
                RichText::new(t!("status.frame", frame = frame_num))
                    .monospace()
                    .size(11.0)
                    .color(palette::TEXT_WEAK),
            );
            ui.separator();

            if let Some(hit) = state.hovered_hit {
                let p = hit.pos;
                ui.label(
                    RichText::new(t!("status.cursor", x = p.x, y = p.y, z = p.z))
                        .monospace()
                        .size(11.0)
                        .color(palette::TEXT),
                );
                ui.separator();
            }

            let sel_count = state.session.doc().selection.len();
            if sel_count > 0 {
                ui.label(
                    RichText::new(t!("status.selected", count = sel_count))
                        .monospace()
                        .size(11.0)
                        .color(state.settings.accent.color()),
                );
                ui.separator();
            }

            let vox_count = state.session.doc().model.len();
            ui.label(
                RichText::new(t!("status.voxels", count = vox_count))
                    .monospace()
                    .size(11.0)
                    .color(palette::TEXT_WEAK),
            );
        });
    });
}
