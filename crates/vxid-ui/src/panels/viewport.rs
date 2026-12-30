//! Center 3D viewport: WGPU render callback, camera navigation (Blender &
//! MagicaVoxel presets), raycast voxel picking, interactive brush/select/pose/pivot
//! strokes, 2D bone handles, and the 3D axis navigation gizmo.

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, PointerButton, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, Vec2 as EguiVec2,
};
use glam::{IVec3, Vec2, Vec3};
use rustc_hash::FxHashSet;
use vxid_anim::rig::BoneKind;
use vxid_core::diff::VoxelDiff;
use vxid_core::selection::SelectMode;
use vxid_core::voxel::raycast::{raycast, HitKind};
use vxid_core::voxel::PartId;
use vxid_render::{
    srgb_to_linear4, viewport_callback, BoneLink, FrameParams, ModelChange, PreviewKind, ViewPreset,
};
use vxid_tools::brush::{stroke_into, BrushHit, BrushShape};
use vxid_tools::select;
use vxid_widgets::{icon_button_sized, icon_selectable_sized, palette, Icon, ToolTipExt};

use crate::actions::Action;
use crate::state::{EditorState, NavPreset, PoseGizmoMode, StrokeState, ToolKind, Workspace};

/// Renders the interactive 3D viewport and its 2D overlays.
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    let rect = ui.available_rect_before_wrap();
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }

    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let viewport_px = Vec2::new(rect.width().max(1.0), rect.height().max(1.0));

    // 1. Update camera transitions
    let dt = ui.input(|i| i.stable_dt.clamp(0.001, 0.1));
    state.camera.orbit_speed = 0.0075 * state.settings.orbit_sensitivity.clamp(0.1, 4.0);
    if state.camera.update(dt) {
        ui.ctx().request_repaint();
    }

    // 2. Check if pointer is over the top-right gizmo or bottom-left quick HUD bar so we don't start a brush stroke there
    let gizmo_zone = Rect::from_min_max(
        Pos2::new((rect.right() - 120.0).max(rect.left()), rect.top()),
        Pos2::new(rect.right(), (rect.top() + 260.0).min(rect.bottom())),
    );
    let hud_zone = Rect::from_min_max(
        Pos2::new(rect.left(), (rect.bottom() - 48.0).max(rect.top())),
        Pos2::new((rect.left() + 420.0).min(rect.right()), rect.bottom()),
    );
    let pointer_pos = resp
        .interact_pointer_pos()
        .or_else(|| ui.ctx().pointer_hover_pos());
    let in_gizmo_zone =
        pointer_pos.is_some_and(|p| gizmo_zone.contains(p) || hud_zone.contains(p));

    // 3. Camera navigation (Blender / MagicaVoxel mouse & touch gestures)
    let nav_active = handle_camera_navigation(ui, &resp, state, viewport_px, in_gizmo_zone);

    // 4. Raycast under pointer
    state.hovered_hit =
        if let Some(pos) = pointer_pos.filter(|p| rect.contains(*p) && !in_gizmo_zone) {
            let local_px = Vec2::new(pos.x - rect.left(), pos.y - rect.top());
            let ray = state.camera.ray_from_screen(local_px, viewport_px);
            raycast(&state.session.doc().model, &ray, 10_000.0)
        } else {
            None
        };

    // 5. Evaluate current animation pose & bone world positions
    let evaluated_pose = state.evaluated_pose();
    let part_transforms = state.session.doc().rig.part_matrices(&evaluated_pose);
    let posed_pivots = state.session.doc().rig.posed_pivots(&evaluated_pose);

    let hidden_parts: FxHashSet<PartId> = state
        .session
        .doc()
        .rig
        .bones()
        .iter()
        .filter(|b| b.kind == BoneKind::Part && !b.visible)
        .map(|b| b.part)
        .collect();

    // 6. Interactive tool strokes & live preview
    if !nav_active && !in_gizmo_zone {
        handle_tool_interaction(ui, &resp, rect, viewport_px, state, &posed_pivots);
    }

    // 7. Build ghost brush / selection preview for this frame
    let (preview_kind, preview_voxels) = build_live_preview(state);

    // 8. Build bone links overlay & Bone Zone of Influence visualization
    let show_bones = state.settings.show_bones || state.workspace == Workspace::Animate;
    let screen_hovered_bone = if show_bones && !in_gizmo_zone {
        pick_screen_bone_handle_at(pointer_pos, rect, viewport_px, state, &posed_pivots)
    } else {
        None
    };
    state.hovered_bone = screen_hovered_bone.or(state.hovered_bone);

    let mut bone_links = Vec::new();
    let mut part_tints = rustc_hash::FxHashMap::default();
    let mut extra_lines = Vec::new();

    // Determine which bone's Zone of Influence to display (hovered bone handle, or selected bone in Animate/Rig tools)
    let influence_bone_id = state.hovered_bone.or_else(|| {
        if state.workspace == Workspace::Animate
            || matches!(
                state.tool,
                ToolKind::PoseBone | ToolKind::MovePivot | ToolKind::SelectPart
            )
        {
            state.selected_bone
        } else {
            None
        }
    });

    if let Some(inf_id) = influence_bone_id {
        let bone_opt = state
            .session
            .doc()
            .rig
            .get(inf_id)
            .filter(|b| b.kind == BoneKind::Part && b.part != 0)
            .map(|b| (b.id, b.part, b.color));
        if let Some((bone_id, part_id, bone_color)) = bone_opt {
            let bone_lin = srgb_to_linear4([
                bone_color[0] as f32 / 255.0,
                bone_color[1] as f32 / 255.0,
                bone_color[2] as f32 / 255.0,
                0.44,
            ]);
            part_tints.insert(part_id, bone_lin);

            if let Some(aabb) = state.part_bounds(part_id) {
                let mat = part_transforms
                    .get(&part_id)
                    .copied()
                    .unwrap_or(glam::Mat4::IDENTITY);
                let mn = aabb.min.as_vec3();
                let mx = aabb.max.as_vec3();
                let corners = [
                    mat.transform_point3(Vec3::new(mn.x, mn.y, mn.z)),
                    mat.transform_point3(Vec3::new(mx.x, mn.y, mn.z)),
                    mat.transform_point3(Vec3::new(mx.x, mx.y, mn.z)),
                    mat.transform_point3(Vec3::new(mn.x, mx.y, mn.z)),
                    mat.transform_point3(Vec3::new(mn.x, mn.y, mx.z)),
                    mat.transform_point3(Vec3::new(mx.x, mn.y, mx.z)),
                    mat.transform_point3(Vec3::new(mx.x, mx.y, mx.z)),
                    mat.transform_point3(Vec3::new(mn.x, mx.y, mx.z)),
                ];
                let zone_col = [bone_lin[0], bone_lin[1], bone_lin[2], 0.92];
                for &(a, b) in &[
                    (0, 1),
                    (1, 2),
                    (2, 3),
                    (3, 0),
                    (4, 5),
                    (5, 6),
                    (6, 7),
                    (7, 4),
                    (0, 4),
                    (1, 5),
                    (2, 6),
                    (3, 7),
                ] {
                    extra_lines.push(vxid_render::LineVertex::new(corners[a], zone_col));
                    extra_lines.push(vxid_render::LineVertex::new(corners[b], zone_col));
                }
                if let Some(&piv) = posed_pivots.get(&bone_id) {
                    let spoke_col = [bone_lin[0], bone_lin[1], bone_lin[2], 0.45];
                    for &c in &corners {
                        extra_lines.push(vxid_render::LineVertex::new(piv, spoke_col));
                        extra_lines.push(vxid_render::LineVertex::new(c, spoke_col));
                    }
                }
            }
        }
    }

    if show_bones {
        for bone in state.session.doc().rig.bones() {
            let Some(&to) = posed_pivots.get(&bone.id) else {
                continue;
            };
            let from = bone
                .parent
                .and_then(|p| posed_pivots.get(&p).copied())
                .unwrap_or(to);
            let is_selected =
                state.selected_bone == Some(bone.id) || state.hovered_bone == Some(bone.id);
            let col = if is_selected {
                let c = state.settings.accent.color();
                srgb_to_linear4([
                    c.r() as f32 / 255.0,
                    c.g() as f32 / 255.0,
                    c.b() as f32 / 255.0,
                    1.0,
                ])
            } else {
                srgb_to_linear4([
                    bone.color[0] as f32 / 255.0,
                    bone.color[1] as f32 / 255.0,
                    bone.color[2] as f32 / 255.0,
                    0.9,
                ])
            };
            bone_links.push(BoneLink::new(from, to, col));
        }
    }

    // 9. Build FrameParams and issue the WGPU paint callback
    let dirty_chunks_snapshot = state.dirty.dirty_chunks.clone();
    let model_change = if state.dirty.model_all {
        ModelChange::All
    } else if !dirty_chunks_snapshot.is_empty() {
        ModelChange::Chunks(&dirty_chunks_snapshot)
    } else {
        ModelChange::None
    };

    let accent_c = state.settings.accent.color();
    let accent_lin = srgb_to_linear4([
        accent_c.r() as f32 / 255.0,
        accent_c.g() as f32 / 255.0,
        accent_c.b() as f32 / 255.0,
        1.0,
    ]);

    let hovered_face = state.hovered_hit.map(|h| (h.pos, h.face));
    let time = ui.input(|i| i.time as f32);
    let is_render_mode = state.workspace == Workspace::Render;

    let mut params = FrameParams::new(
        &state.session.doc().model,
        &state.session.doc().palette,
        state.camera.clone(),
    )
    .with_change(model_change)
    .with_selection(&state.session.doc().selection)
    .with_hovered_face(if is_render_mode { None } else { hovered_face })
    .with_preview(preview_kind, preview_voxels)
    .with_part_transforms(part_transforms)
    .with_part_tints(part_tints)
    .with_hidden_parts(hidden_parts)
    .with_bone_links(bone_links)
    .with_extra_lines(extra_lines)
    .with_grid(state.settings.show_grid)
    .with_bounds(state.settings.show_bounds && !is_render_mode)
    .with_wireframe(state.settings.wireframe && !is_render_mode)
    .with_ambient_occlusion(state.settings.ambient_occlusion)
    .with_render_mode(is_render_mode)
    .with_time(time);

    if is_render_mode {
        let yaw = state.render_sun_yaw.to_radians();
        let pitch = state.render_sun_pitch.to_radians();
        params.light_dir = Vec3::new(
            yaw.cos() * pitch.cos(),
            yaw.sin() * pitch.cos(),
            pitch.sin(),
        )
        .normalize_or_zero();
    }

    params.palette_dirty = state.dirty.palette_dirty;
    params.selection_dirty = state.dirty.selection_dirty;
    params.ao_strength = state.settings.ao_strength;
    params.greedy_meshing = state.settings.greedy_meshing;
    params.accent = accent_lin;

    ui.painter().add(viewport_callback(rect, params));

    // Clear dirty flags now that they've been packaged into the paint callback
    state.dirty.model_all = false;
    state.dirty.dirty_chunks.clear();
    state.dirty.palette_dirty = false;
    state.dirty.selection_dirty = false;
    state.hovered_bone = None;

    // 10. Draw 2D Bone Pivot & Pose overlays on top of the 3D scene
    if show_bones {
        draw_bone_handles_overlay(ui, rect, viewport_px, state, &posed_pivots);
    }

    // 11. Draw the interactive 3D Axis Navigation Gizmo & Viewport overlay toolbar
    draw_navigation_gizmo_and_overlays(ui, rect, state);
}

fn handle_camera_navigation(
    ui: &mut Ui,
    resp: &egui::Response,
    state: &mut EditorState,
    viewport_px: Vec2,
    in_gizmo_zone: bool,
) -> bool {
    let mut active = false;
    ui.input(|input| {
        let delta = input.pointer.delta();
        let shift = input.modifiers.shift;
        let ctrl = input.modifiers.ctrl || input.modifiers.command;

        let mmb_down = input.pointer.button_down(PointerButton::Middle);
        let rmb_down = input.pointer.button_down(PointerButton::Secondary);
        let lmb_down = input.pointer.button_down(PointerButton::Primary);

        if resp.hovered() || resp.dragged() {
            let alt = input.modifiers.alt;
            match state.settings.nav_preset {
                NavPreset::Blender => {
                    if mmb_down {
                        active = true;
                        if shift {
                            state.camera.pan(Vec2::new(delta.x, delta.y), viewport_px);
                        } else if ctrl {
                            state.camera.zoom(-delta.y * 0.05);
                        } else {
                            state.camera.orbit(delta.x, delta.y);
                        }
                    } else if rmb_down {
                        active = true;
                        if shift {
                            state.camera.pan(Vec2::new(delta.x, delta.y), viewport_px);
                        } else {
                            state.camera.orbit(delta.x, delta.y);
                        }
                    }
                }
                NavPreset::MagicaVoxel => {
                    if rmb_down {
                        active = true;
                        if shift {
                            state.camera.pan(Vec2::new(delta.x, delta.y), viewport_px);
                        } else {
                            state.camera.orbit(delta.x, delta.y);
                        }
                    } else if mmb_down {
                        active = true;
                        state.camera.pan(Vec2::new(delta.x, delta.y), viewport_px);
                    }
                }
            }

            // Trackpad & mobile friendly single-button orbit/pan (Toggle button or Alt+Drag)
            if (state.touch_orbit_mode || (alt && delta.length_sq() > 1.0))
                && lmb_down
                && !in_gizmo_zone
            {
                active = true;
                if shift {
                    state.camera.pan(Vec2::new(delta.x, delta.y), viewport_px);
                } else {
                    state.camera.orbit(delta.x, delta.y);
                }
            }
        }

        // Scroll wheel & pinch zoom when hovering viewport
        if resp.hovered() {
            let mut scroll_y = input.smooth_scroll_delta.y;
            if scroll_y.abs() > 0.01 {
                if state.settings.invert_zoom {
                    scroll_y = -scroll_y;
                }
                let steps = scroll_y * 0.025;
                if let Some(pos) = input.pointer.hover_pos() {
                    let cursor_px = Vec2::new(pos.x - resp.rect.left(), pos.y - resp.rect.top());
                    state.camera.zoom_at(steps, cursor_px, viewport_px);
                } else {
                    state.camera.zoom(steps);
                }
            }

            let pinch = input.zoom_delta();
            if (pinch - 1.0).abs() > 1e-3 {
                state.camera.zoom_by(pinch);
            }
        }
    });
    active
}

fn handle_tool_interaction(
    ui: &mut Ui,
    resp: &egui::Response,
    rect: Rect,
    viewport_px: Vec2,
    state: &mut EditorState,
    posed_pivots: &rustc_hash::FxHashMap<vxid_anim::BoneId, Vec3>,
) {
    let (alt, shift, ctrl, lmb_pressed, lmb_down, lmb_released) = ui.input(|i| {
        (
            i.modifiers.alt,
            i.modifiers.shift,
            i.modifiers.ctrl || i.modifiers.command,
            i.pointer.button_pressed(PointerButton::Primary) && resp.hovered(),
            i.pointer.button_down(PointerButton::Primary) && (resp.hovered() || resp.dragged()),
            i.pointer.button_released(PointerButton::Primary),
        )
    });

    let select_mode = if shift {
        SelectMode::Add
    } else if ctrl {
        SelectMode::Subtract
    } else {
        SelectMode::Replace
    };

    // Quick Alt+Click eyedropper from any brush tool
    if (alt || state.tool == ToolKind::Picker) && lmb_pressed {
        if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
            let v = state.session.doc().model.get(hit.pos);
            if !v.is_empty() {
                state.enqueue(Action::SetActiveColor(v.color));
                if v.part != 0 {
                    if let Some(b) = state.session.doc().rig.bone_for_part(v.part) {
                        state.enqueue(Action::SelectBone(Some(b.id)));
                    }
                }
            }
        }
        return;
    }

    // Clicking directly on a visible 2D bone point selects it in Animate workspace
    // (never hijacks voxel sculpting clicks in Model workspace)
    if lmb_pressed
        && state.workspace == Workspace::Animate
        && !matches!(state.tool, ToolKind::MovePivot | ToolKind::PoseBone)
    {
        if let Some(bone_id) = pick_screen_bone_handle(ui, rect, viewport_px, state, posed_pivots) {
            state.selected_bone = Some(bone_id);
            state.hovered_bone = Some(bone_id);
            return;
        }
    }

    // Sync brush color & part
    state.brush.color = state.active_color.max(1);
    state.brush.part = state.active_part_for_brush();

    // Start new stroke on LMB press
    if lmb_pressed && matches!(state.stroke, StrokeState::None) {
        match state.tool {
            ToolKind::Attach | ToolKind::Erase | ToolKind::Paint => {
                if let Some(mode) = state.tool.brush_mode() {
                    state.brush.mode = mode;
                }
                if let Some(hit) = state.hovered_hit {
                    let b_hit = BrushHit::new(hit.pos, hit.face);
                    let target = state.brush.mode.target(b_hit);
                    // Auto-expand volume if attaching on the positive boundary of a tightly cropped model
                    if state.brush.mode == vxid_tools::brush::BrushMode::Attach
                        && target.x >= 0
                        && target.y >= 0
                        && target.z >= 0
                        && !state.session.doc().model.in_bounds(target)
                    {
                        let cur_sz = state.session.doc().model.size();
                        let needed = glam::UVec3::new(
                            (target.x as u32 + 1).max(cur_sz.x),
                            (target.y as u32 + 1).max(cur_sz.y),
                            (target.z as u32 + 1).max(cur_sz.z),
                        )
                        .min(glam::UVec3::splat(vxid_core::voxel::MAX_DIMENSION));
                        if needed != cur_sz {
                            state.session.resize(needed);
                            state.resize_draft =
                                [needed.x as i32, needed.y as i32, needed.z as i32];
                        }
                    }

                    if state.brush.shape == BrushShape::Voxel {
                        let mut diff = VoxelDiff::new();
                        stroke_into(
                            &mut diff,
                            &state.session.doc().model,
                            [target],
                            state.brush.mode,
                            state.brush.color,
                            state.brush.part,
                            state.brush.mirror,
                        );
                        state.stroke = StrokeState::FreehandBrush {
                            diff,
                            last_hit: b_hit,
                        };
                    } else {
                        let preview_diff =
                            state.brush.apply(&state.session.doc().model, b_hit, b_hit);
                        state.stroke = StrokeState::ShapeBrush {
                            start: b_hit,
                            current: b_hit,
                            preview_diff,
                        };
                    }
                }
            }
            ToolKind::SelectBox => {
                if let Some(hit) = state.hovered_hit {
                    let target = if hit.kind == HitKind::Voxel {
                        hit.pos
                    } else {
                        hit.adjacent()
                    };
                    state.stroke = StrokeState::BoxSelect {
                        start: target,
                        current: target,
                        mode: select_mode,
                    };
                } else if !shift && !ctrl {
                    state.enqueue(Action::SelectNone);
                }
            }
            ToolKind::MagicWand => {
                if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
                    let mask = select::magic_wand(
                        &state.session.doc().model,
                        hit.pos,
                        &state.wand_options,
                    );
                    let mut sel = state.session.doc().selection.clone();
                    sel.apply(&mask, select_mode);
                    state.session.set_selection("Magic Wand", sel);
                } else if !shift && !ctrl {
                    state.enqueue(Action::SelectNone);
                }
            }
            ToolKind::SelectColor => {
                if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
                    let c = state.session.doc().model.color(hit.pos);
                    if c != 0 {
                        let mask = select::select_color(&state.session.doc().model, c);
                        let mut sel = state.session.doc().selection.clone();
                        sel.apply(&mask, select_mode);
                        state.session.set_selection("Select By Color", sel);
                    }
                }
            }
            ToolKind::SelectPart => {
                if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
                    let v = state.session.doc().model.get(hit.pos);
                    if !v.is_empty() {
                        let mask = select::select_part(&state.session.doc().model, v.part);
                        let mut sel = state.session.doc().selection.clone();
                        sel.apply(&mask, select_mode);
                        state.session.set_selection("Select Part", sel);
                        let bone_id = state.session.doc().rig.bone_for_part(v.part).map(|b| b.id);
                        state.enqueue(Action::SelectBone(bone_id));
                    }
                }
            }
            ToolKind::MoveVoxels => {
                if let Some(hit) = state.hovered_hit {
                    let b_hit = BrushHit::new(hit.pos, hit.face);
                    state.stroke = StrokeState::MoveVoxels {
                        start_hit: b_hit,
                        offset: IVec3::ZERO,
                        preview_diff: VoxelDiff::new(),
                    };
                }
            }
            ToolKind::MovePivot => {
                // First check if a bone pivot handle was clicked, or place pivot at clicked voxel
                if let Some(bone_id) =
                    pick_screen_bone_handle(ui, rect, viewport_px, state, posed_pivots)
                        .or(state.selected_bone)
                {
                    state.selected_bone = Some(bone_id);
                    if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
                        let new_pivot = hit.pos.as_vec3() + Vec3::splat(0.5);
                        state.enqueue(Action::SetBonePivot {
                            bone: bone_id,
                            pivot: new_pivot,
                            mergeable: true,
                        });
                    }
                    let start_pivot = state
                        .session
                        .doc()
                        .rig
                        .get(bone_id)
                        .map_or(Vec3::ZERO, |b| b.pivot);
                    state.stroke = StrokeState::DragPivot {
                        bone: bone_id,
                        start_pivot,
                    };
                }
            }
            ToolKind::PoseBone => {
                // Pick bone by screen handle or by raycast voxel's part
                let picked_bone =
                    pick_screen_bone_handle(ui, rect, viewport_px, state, posed_pivots)
                        .or_else(|| {
                            state
                                .hovered_hit
                                .filter(|h| h.kind == HitKind::Voxel)
                                .and_then(|h| {
                                    let part = state.session.doc().model.get(h.pos).part;
                                    state.session.doc().rig.bone_for_part(part).map(|b| b.id)
                                })
                        })
                        .or(state.selected_bone);

                if let Some(bone_id) = picked_bone {
                    state.selected_bone = Some(bone_id);
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let start_pose = state.evaluated_pose().get(bone_id);
                        state.stroke = StrokeState::DragPose {
                            bone: bone_id,
                            start_pose,
                            start_screen: pos,
                        };
                    }
                }
            }
            ToolKind::Picker => {}
        }
    }

    // Update active drag stroke
    if lmb_down {
        match &mut state.stroke {
            StrokeState::FreehandBrush { diff, last_hit } => {
                if let Some(hit) = state.hovered_hit {
                    let b_hit = BrushHit::new(hit.pos, hit.face);
                    if b_hit != *last_hit {
                        let line = vxid_tools::brush::shapes::line(
                            state.brush.mode.target(*last_hit),
                            state.brush.mode.target(b_hit),
                        );
                        stroke_into(
                            diff,
                            &state.session.doc().model,
                            line,
                            state.brush.mode,
                            state.brush.color,
                            state.brush.part,
                            state.brush.mirror,
                        );
                        *last_hit = b_hit;
                    }
                }
            }
            StrokeState::ShapeBrush {
                start,
                current,
                preview_diff,
            } => {
                if let Some(hit) = state.hovered_hit {
                    let b_hit = BrushHit::new(hit.pos, hit.face);
                    if b_hit != *current {
                        *current = b_hit;
                        *preview_diff =
                            state
                                .brush
                                .apply(&state.session.doc().model, *start, *current);
                    }
                }
            }
            StrokeState::BoxSelect { current, .. } => {
                if let Some(hit) = state.hovered_hit {
                    *current = if hit.kind == HitKind::Voxel {
                        hit.pos
                    } else {
                        hit.adjacent()
                    };
                }
            }
            StrokeState::MoveVoxels {
                start_hit,
                offset,
                preview_diff,
            } => {
                if let Some(hit) = state.hovered_hit {
                    let new_offset = hit.pos - start_hit.voxel;
                    if new_offset != *offset {
                        *offset = new_offset;
                        let doc = state.session.doc();
                        let res = vxid_tools::ops::translate(
                            &doc.model,
                            doc.selection.mask(),
                            *offset,
                            state.shift_wrap,
                        );
                        *preview_diff = res.diff;
                    }
                }
            }
            StrokeState::DragPivot { bone, start_pivot } => {
                let bone_id = *bone;
                let sp = *start_pivot;
                if shift {
                    if let Some(hit) = state.hovered_hit.filter(|h| h.kind == HitKind::Voxel) {
                        let snapped = hit.pos.as_vec3() + Vec3::splat(0.5);
                        state.enqueue(Action::SetBonePivot {
                            bone: bone_id,
                            pivot: snapped,
                            mergeable: true,
                        });
                    }
                } else if let Some(pos) = ui.ctx().pointer_interact_pos() {
                    let local_px = Vec2::new(pos.x - rect.left(), pos.y - rect.top());
                    let ray = state.camera.ray_from_screen(local_px, viewport_px);
                    let n = state.camera.forward();
                    if let Some(t) = ray.intersect_plane(n, n.dot(sp)) {
                        let p = ray.at(t);
                        let sz = state.session.doc().model.size().as_vec3();
                        let clamped = p.clamp(Vec3::ZERO, sz);
                        state.enqueue(Action::SetBonePivot {
                            bone: bone_id,
                            pivot: clamped,
                            mergeable: true,
                        });
                    }
                }
            }
            StrokeState::DragPose {
                bone,
                start_pose,
                start_screen,
            } => {
                let bone_id = *bone;
                let mut pose = *start_pose;
                let start_pt = *start_screen;
                if let Some(pos) = ui.ctx().pointer_interact_pos() {
                    let dx = pos.x - start_pt.x;
                    let dy = pos.y - start_pt.y;
                    match state.pose_gizmo_mode {
                        PoseGizmoMode::Rotate => {
                            let step_x = -dy * 0.45;
                            let step_z = dx * 0.45;
                            pose.rotation.x = start_pose.rotation.x + step_x;
                            pose.rotation.z = start_pose.rotation.z + step_z;
                            if ctrl {
                                pose.rotation.x = (pose.rotation.x / 15.0).round() * 15.0;
                                pose.rotation.z = (pose.rotation.z / 15.0).round() * 15.0;
                            }
                        }
                        PoseGizmoMode::Translate => {
                            let upp = state.camera.units_per_pixel(viewport_px.y);
                            let delta_world =
                                (state.camera.right() * dx - state.camera.up() * dy) * upp;
                            pose.location = start_pose.location + delta_world;
                            if ctrl {
                                pose.location = pose.location.round();
                            }
                        }
                        PoseGizmoMode::Scale => {
                            let factor = (1.0 + (dx - dy) * 0.005).clamp(0.1, 5.0);
                            pose.scale = (start_pose.scale * factor)
                                .clamp(Vec3::splat(0.1), Vec3::splat(10.0));
                        }
                    }
                    state.enqueue(Action::SetBonePose {
                        bone: bone_id,
                        pose,
                        key_group: None,
                    });
                }
            }
            StrokeState::None
            | StrokeState::DragKeyframe { .. }
            | StrokeState::BoxSelectKeyframes { .. } => {}
        }
    }

    // Commit stroke on pointer release
    if lmb_released
        && !matches!(
            state.stroke,
            StrokeState::None
                | StrokeState::DragKeyframe { .. }
                | StrokeState::BoxSelectKeyframes { .. }
        )
    {
        let finished = std::mem::replace(&mut state.stroke, StrokeState::None);
        match finished {
            StrokeState::FreehandBrush { diff, .. } => {
                let label = state.brush.mode.key();
                state.session.apply_diff(label, diff);
            }
            StrokeState::ShapeBrush { preview_diff, .. } => {
                let label = state.brush.shape.key();
                state.session.apply_diff(label, preview_diff);
            }
            StrokeState::BoxSelect {
                start,
                current,
                mode,
            } => {
                let mask = select::box_select(&state.session.doc().model, start, current);
                let mut sel = state.session.doc().selection.clone();
                sel.apply(&mask, mode);
                state.session.set_selection("Box Select", sel);
            }
            StrokeState::MoveVoxels { offset, .. } => {
                if offset != IVec3::ZERO {
                    let res = {
                        let doc = state.session.doc();
                        vxid_tools::ops::translate(
                            &doc.model,
                            doc.selection.mask(),
                            offset,
                            state.shift_wrap,
                        )
                    };
                    state.session.apply_volume_edit(
                        "Move Voxels",
                        res.diff,
                        res.new_size,
                        res.new_selection,
                    );
                }
            }
            StrokeState::DragPivot { .. }
            | StrokeState::DragPose { .. }
            | StrokeState::DragKeyframe { .. }
            | StrokeState::BoxSelectKeyframes { .. }
            | StrokeState::None => {}
        }
    }
}

fn build_live_preview(state: &EditorState) -> (PreviewKind, Vec<(IVec3, u8)>) {
    match &state.stroke {
        StrokeState::FreehandBrush { diff, .. }
        | StrokeState::ShapeBrush {
            preview_diff: diff, ..
        }
        | StrokeState::MoveVoxels {
            preview_diff: diff, ..
        } => diff_to_preview(diff),
        StrokeState::BoxSelect { start, current, .. } => {
            let mask = select::box_select(&state.session.doc().model, *start, *current);
            let col = state.active_color.max(1);
            (PreviewKind::Paint, mask.iter().map(|p| (p, col)).collect())
        }
        _ => {
            // Hover preview for brush tools
            if let (Some(mode), Some(hit)) = (state.tool.brush_mode(), state.hovered_hit) {
                let b_hit = BrushHit::new(hit.pos, hit.face);
                let mut brush = state.brush;
                brush.mode = mode;
                brush.color = state.active_color.max(1);
                brush.part = state.active_part_for_brush();
                if brush.shape == BrushShape::Voxel {
                    let diff = vxid_tools::brush::stroke(
                        &state.session.doc().model,
                        [mode.target(b_hit)],
                        mode,
                        brush.color,
                        brush.part,
                        brush.mirror,
                    );
                    return diff_to_preview(&diff);
                } else if matches!(brush.shape, BrushShape::Face) && hit.kind == HitKind::Voxel {
                    let diff = brush.apply(&state.session.doc().model, b_hit, b_hit);
                    return diff_to_preview(&diff);
                }
            }
            (PreviewKind::Attach, Vec::new())
        }
    }
}

fn diff_to_preview(diff: &VoxelDiff) -> (PreviewKind, Vec<(IVec3, u8)>) {
    let mut kind = PreviewKind::Attach;
    let mut voxels = Vec::new();
    for (p, before, after) in diff.iter() {
        if after.is_empty() {
            kind = PreviewKind::Erase;
            voxels.push((p, before.color.max(1)));
        } else if !before.is_empty() {
            kind = PreviewKind::Paint;
            voxels.push((p, after.color.max(1)));
        } else {
            voxels.push((p, after.color.max(1)));
        }
    }
    (kind, voxels)
}

fn pick_screen_bone_handle(
    ui: &Ui,
    rect: Rect,
    viewport_px: Vec2,
    state: &EditorState,
    posed_pivots: &rustc_hash::FxHashMap<vxid_anim::BoneId, Vec3>,
) -> Option<vxid_anim::BoneId> {
    pick_screen_bone_handle_at(
        ui.ctx().pointer_interact_pos(),
        rect,
        viewport_px,
        state,
        posed_pivots,
    )
}

fn pick_screen_bone_handle_at(
    pos: Option<Pos2>,
    rect: Rect,
    viewport_px: Vec2,
    state: &EditorState,
    posed_pivots: &rustc_hash::FxHashMap<vxid_anim::BoneId, Vec3>,
) -> Option<vxid_anim::BoneId> {
    let pos = pos?;
    let mut best: Option<(vxid_anim::BoneId, f32)> = None;
    for bone in state.session.doc().rig.bones() {
        let Some(&pivot) = posed_pivots.get(&bone.id) else {
            continue;
        };
        let Some(sc) = state.camera.world_to_screen(pivot, viewport_px) else {
            continue;
        };
        let screen_pos = Pos2::new(rect.left() + sc.x, rect.top() + sc.y);
        let d = screen_pos.distance(pos);
        if d <= 14.0
            && match best {
                None => true,
                Some((_, best_d)) => d < best_d,
            }
        {
            best = Some((bone.id, d));
        }
    }
    best.map(|(id, _)| id)
}

fn draw_bone_handles_overlay(
    ui: &mut Ui,
    rect: Rect,
    viewport_px: Vec2,
    state: &mut EditorState,
    posed_pivots: &rustc_hash::FxHashMap<vxid_anim::BoneId, Vec3>,
) {
    let painter = ui.painter_at(rect);
    let hover_pos = ui.ctx().pointer_hover_pos();

    for bone in state.session.doc().rig.bones() {
        let Some(&pivot) = posed_pivots.get(&bone.id) else {
            continue;
        };
        let Some(sc) = state.camera.world_to_screen(pivot, viewport_px) else {
            continue;
        };
        let center = Pos2::new(rect.left() + sc.x, rect.top() + sc.y);
        if !rect.contains(center) {
            continue;
        }

        // Draw 2D bone link line to parent for crisp visibility
        if let Some(parent_id) = bone.parent {
            if let Some(&parent_piv) = posed_pivots.get(&parent_id) {
                if let Some(psc) = state.camera.world_to_screen(parent_piv, viewport_px) {
                    let p_center = Pos2::new(rect.left() + psc.x, rect.top() + psc.y);
                    let link_col = Color32::from_rgba_unmultiplied(
                        bone.color[0],
                        bone.color[1],
                        bone.color[2],
                        180,
                    );
                    painter.line_segment([p_center, center], Stroke::new(2.0_f32, link_col));
                }
            }
        }

        let is_selected = state.selected_bone == Some(bone.id);
        let is_hovered = hover_pos.is_some_and(|p| p.distance(center) <= 12.0);
        let radius = if is_selected {
            7.0
        } else if is_hovered {
            6.5
        } else {
            5.0
        };
        let base_col = Color32::from_rgb(bone.color[0], bone.color[1], bone.color[2]);
        let fill = if is_selected {
            state.settings.accent.color()
        } else {
            base_col
        };
        let stroke_col = if is_selected || is_hovered {
            Color32::WHITE
        } else {
            palette::BG
        };

        // Draw diamond for Part bones, circle for Helper control points
        if bone.kind == BoneKind::Part {
            let pts = vec![
                Pos2::new(center.x, center.y - radius),
                Pos2::new(center.x + radius, center.y),
                Pos2::new(center.x, center.y + radius),
                Pos2::new(center.x - radius, center.y),
            ];
            painter.add(egui::Shape::convex_polygon(
                pts,
                fill,
                Stroke::new(1.5_f32, stroke_col),
            ));
        } else {
            painter.circle(center, radius, fill, Stroke::new(1.5_f32, stroke_col));
        }

        // Show bone name label when selected or hovered
        if is_selected || is_hovered {
            let label_pos = Pos2::new(center.x + 10.0, center.y - 8.0);
            painter.text(
                label_pos,
                Align2::LEFT_CENTER,
                &bone.name,
                FontId::proportional(11.5),
                Color32::WHITE,
            );
        }
    }
}

fn draw_navigation_gizmo_and_overlays(ui: &mut Ui, rect: Rect, state: &mut EditorState) {
    let gizmo_radius = 38.0f32;
    let gizmo_center = Pos2::new(
        rect.right() - gizmo_radius - 14.0,
        rect.top() + gizmo_radius + 14.0,
    );
    let gizmo_rect = Rect::from_center_size(gizmo_center, EguiVec2::splat(gizmo_radius * 2.1));

    let painter = ui.painter_at(rect);
    let hover_pos = ui.ctx().pointer_hover_pos();
    let gizmo_hovered = hover_pos.is_some_and(|p| p.distance(gizmo_center) <= gizmo_radius + 6.0);

    // Subtle circular backdrop when hovering the 3D navigation gizmo
    if gizmo_hovered {
        painter.circle(
            gizmo_center,
            gizmo_radius + 4.0,
            Color32::from_black_alpha(95),
            Stroke::new(1.0_f32, palette::SEPARATOR),
        );
    }

    let basis = state.camera.axis_basis();
    let axes = [
        (
            0usize,
            "X",
            palette::AXIS_X,
            ViewPreset::Right,
            ViewPreset::Left,
        ),
        (
            1usize,
            "Y",
            palette::AXIS_Y,
            ViewPreset::Back,
            ViewPreset::Front,
        ),
        (
            2usize,
            "Z",
            palette::AXIS_Z,
            ViewPreset::Top,
            ViewPreset::Bottom,
        ),
    ];

    // Build positive and negative axis endpoints sorted back-to-front (largest z first)
    #[derive(Clone, Copy)]
    struct GizmoOrb {
        pos: Pos2,
        depth: f32,
        color: Color32,
        label: &'static str,
        positive: bool,
        preset: ViewPreset,
    }

    let mut orbs = Vec::with_capacity(6);
    for (idx, label, col, pos_preset, neg_preset) in axes {
        let dir = basis[idx];
        let arm = gizmo_radius - 10.0;
        let pos_pt = Pos2::new(gizmo_center.x + dir.x * arm, gizmo_center.y + dir.y * arm);
        let neg_pt = Pos2::new(gizmo_center.x - dir.x * arm, gizmo_center.y - dir.y * arm);
        orbs.push(GizmoOrb {
            pos: pos_pt,
            depth: dir.z,
            color: col,
            label,
            positive: true,
            preset: pos_preset,
        });
        orbs.push(GizmoOrb {
            pos: neg_pt,
            depth: -dir.z,
            color: palette::shade(col, 0.55),
            label,
            positive: false,
            preset: neg_preset,
        });
    }

    orbs.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    let clicked_pos = if ui.input(|i| i.pointer.button_clicked(PointerButton::Primary)) {
        ui.ctx().pointer_interact_pos()
    } else {
        None
    };

    for orb in orbs {
        let orb_r = if orb.positive { 8.5 } else { 5.5 };
        let is_orb_hovered = hover_pos.is_some_and(|p| p.distance(orb.pos) <= orb_r + 2.5);
        if orb.positive {
            painter.line_segment([gizmo_center, orb.pos], Stroke::new(2.2_f32, orb.color));
        }
        let fill = if is_orb_hovered {
            palette::lerp(orb.color, Color32::WHITE, 0.35)
        } else {
            orb.color
        };
        painter.circle(
            orb.pos,
            orb_r,
            fill,
            Stroke::new(
                if is_orb_hovered { 1.5_f32 } else { 1.0_f32 },
                Color32::BLACK,
            ),
        );
        if orb.positive {
            painter.text(
                orb.pos,
                Align2::CENTER_CENTER,
                orb.label,
                FontId::proportional(10.5),
                Color32::WHITE,
            );
        } else if is_orb_hovered {
            painter.text(
                orb.pos,
                Align2::CENTER_CENTER,
                format!("-{}", orb.label),
                FontId::proportional(9.0),
                Color32::WHITE,
            );
        }

        if let Some(cp) = clicked_pos {
            if cp.distance(orb.pos) <= orb_r + 3.0 {
                state.enqueue(Action::SetViewPreset(orb.preset));
            }
        }
    }

    // Vertical strip of quick viewport icon buttons below the 3D axis gizmo
    let strip_top = gizmo_rect.bottom() + 8.0;
    let strip_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 36.0, strip_top),
        EguiVec2::new(30.0, 210.0),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(strip_rect)
            .id_salt(Id::new("vxid_viewport_overlay_strip")),
        |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(120))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::same(2))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        let side = 24.0;

                        let proj_icon = if state.camera.ortho {
                            Icon::Ortho
                        } else {
                            Icon::Perspective
                        };
                        let proj_key = if state.camera.ortho {
                            "view.ortho"
                        } else {
                            "view.perspective"
                        };
                        if icon_selectable_sized(ui, proj_icon, state.camera.ortho, side)
                            .tip_key(Some(proj_icon), proj_key, Some("5"))
                            .clicked()
                        {
                            state.enqueue(Action::ToggleOrtho);
                        }

                        if icon_button_sized(ui, Icon::FrameAll, side)
                            .tip_key(Some(Icon::FrameAll), "view.frame_all", Some("F"))
                            .clicked()
                        {
                            state.enqueue(Action::FrameAll);
                        }

                        if icon_button_sized(ui, Icon::Camera, side)
                            .tip_key(Some(Icon::Camera), "view.iso", Some("0"))
                            .clicked()
                        {
                            state.enqueue(Action::SetViewPreset(ViewPreset::Iso));
                        }

                        if icon_selectable_sized(ui, Icon::Grid, state.settings.show_grid, side)
                            .tip_key(Some(Icon::Grid), "view.grid", None)
                            .clicked()
                        {
                            state.enqueue(Action::ToggleGrid);
                        }

                        if icon_selectable_sized(ui, Icon::Bounds, state.settings.show_bounds, side)
                            .tip_key(Some(Icon::Bounds), "view.bounds", None)
                            .clicked()
                        {
                            state.enqueue(Action::ToggleBounds);
                        }

                        if icon_selectable_sized(
                            ui,
                            Icon::Wireframe,
                            state.settings.wireframe,
                            side,
                        )
                        .tip_key(Some(Icon::Wireframe), "view.wireframe", None)
                        .clicked()
                        {
                            state.enqueue(Action::ToggleWireframe);
                        }

                        if icon_selectable_sized(ui, Icon::Bone, state.settings.show_bones, side)
                            .tip_key(Some(Icon::Bone), "rig.show_bones", None)
                            .clicked()
                        {
                            state.enqueue(Action::ToggleShowBones);
                        }

                        if icon_selectable_sized(ui, Icon::Touch, state.touch_orbit_mode, side)
                            .tip_key(Some(Icon::Touch), "settings.touch_mode", None)
                            .clicked()
                        {
                            state.touch_orbit_mode = !state.touch_orbit_mode;
                        }
                    });
                });
        },
    );

    // Bottom-left quick camera & ergonomics HUD bar (one-tap Orbit toggle + Zoom + Frame)
    let hud_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, (rect.bottom() - 40.0).max(rect.top())),
        Pos2::new((rect.right() - 10.0).max(rect.left() + 120.0), rect.bottom() - 8.0),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(hud_rect)
            .id_salt(Id::new("vxid_viewport_bottom_hud")),
        |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(135))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let orbit_label = if state.touch_orbit_mode {
                            vxid_i18n::t!("view.camera")
                        } else {
                            vxid_i18n::t!(state.tool.i18n_key())
                        };
                        if vxid_widgets::icon_label_selectable(
                            ui,
                            if state.touch_orbit_mode {
                                Icon::Touch
                            } else {
                                state.tool.icon()
                            },
                            orbit_label,
                            state.touch_orbit_mode,
                        )
                        .tip_key(Some(Icon::Touch), "settings.touch_mode", None)
                        .clicked()
                        {
                            state.touch_orbit_mode = !state.touch_orbit_mode;
                        }

                        if ui
                            .small_button("+")
                            .tip_key(Some(Icon::Camera), "menu.view.zoom_in", None)
                            .clicked()
                        {
                            state.camera.zoom(1.5);
                        }
                        if ui
                            .small_button("-")
                            .tip_key(Some(Icon::Camera), "menu.view.zoom_out", None)
                            .clicked()
                        {
                            state.camera.zoom(-1.5);
                        }
                        if icon_button_sized(ui, Icon::FrameAll, 20.0)
                            .tip_key(Some(Icon::FrameAll), "view.frame_all", Some("F"))
                            .clicked()
                        {
                            state.enqueue(Action::FrameAll);
                        }

                        if rect.width() > 540.0 {
                            ui.separator();
                            let hint = match state.settings.language {
                                vxid_i18n::Language::PortugueseBr => {
                                    "Esq: Editar  ·  Dir: Girar  ·  Shift+Dir: Mover  ·  Scroll: Zoom"
                                }
                                _ => "LMB: Edit  ·  RMB: Orbit  ·  Shift+RMB: Pan  ·  Wheel: Zoom",
                            };
                            ui.label(
                                egui::RichText::new(hint)
                                    .size(10.5)
                                    .color(palette::TEXT_WEAK),
                            );
                        }
                    });
                });
        },
    );

    // Unused import guard for StrokeKind
    let _ = StrokeKind::Inside;
}
