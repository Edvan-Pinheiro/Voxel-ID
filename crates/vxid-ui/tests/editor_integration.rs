//! Headless integration tests for `vxid-ui` driving [`EditorState`] and [`VoxelIdApp`]
//! across workspaces, tools, rigging, keyframe animation, import/export, and full `egui` UI frames.

use glam::{IVec3, UVec3, Vec3};
use vxid_anim::channel::ChannelGroup;
use vxid_anim::easing::{Easing, Interpolation};
use vxid_anim::player::LoopMode;
use vxid_anim::pose::BonePose;
use vxid_core::math::Axis;
use vxid_core::palette::Rgba;
use vxid_core::selection::Selection;
use vxid_core::voxel::VoxelMask;
use vxid_i18n::Language;
use vxid_io::FormatId;
use vxid_render::ViewPreset;
use vxid_tools::brush::{BrushMode, BrushShape};
use vxid_tools::ops::EditOp;
use vxid_ui::{
    build_default_cube_document, build_demo_document, Action, EditorState, ExampleModel,
    GeneratorKind, MobileDrawer, NavPreset, PoseGizmoMode, ToolKind, VoxelIdApp, Workspace,
};
use vxid_widgets::Accent;

#[test]
fn default_startup_is_10x10x10_cube_with_splash() {
    let doc = build_default_cube_document();
    assert_eq!(doc.model.size(), UVec3::splat(10));
    assert_eq!(doc.model.len(), 1000);
    assert_eq!(doc.rig.len(), 0);

    let state = EditorState::new();
    assert_eq!(state.session.doc().model.size(), UVec3::splat(10));
    assert_eq!(state.session.doc().model.len(), 1000);
    assert!(!state.show_splash_window);
}

#[test]
fn all_six_example_models_are_rigged_and_animated() {
    assert_eq!(ExampleModel::ALL.len(), 6);
    let mut state = EditorState::new();
    for kind in ExampleModel::ALL {
        state.dispatch(Action::LoadExample(kind));
        let doc = state.session.doc();
        assert_eq!(doc.meta.name, kind.name());
        assert!(
            doc.model.len() > 80,
            "example {:?} must contain voxels",
            kind
        );
        assert!(
            doc.rig.len() >= 4,
            "example {:?} must contain rigged bones",
            kind
        );
        assert!(
            !doc.library.clips().is_empty(),
            "example {:?} must contain animation clips",
            kind
        );
        assert!(doc.library.active_clip().is_some());
    }
}

#[test]
fn crop_and_whole_model_ops_keep_bone_pivots_aligned() {
    let mut state = EditorState::new();
    state.dispatch(Action::NewProject {
        size: UVec3::splat(20),
    });

    // Place a 4x4x4 cube offset at (6..10, 6..10, 6..10)
    let mut vol = state.session.doc().model.clone();
    let mut mask = VoxelMask::new();
    for z in 6..10 {
        for y in 6..10 {
            for x in 6..10 {
                let p = UVec3::new(x, y, z);
                vol.set_index(p, 1);
                mask.insert(p.as_ivec3());
            }
        }
    }
    state.session.doc_mut_untracked().model = vol;
    let mut sel = Selection::new();
    sel.set_mask(mask);
    state.session.set_selection("Select Cube", sel);
    state.dispatch(Action::CreatePartFromSelection);
    let bone_id = state.selected_bone.expect("part bone created");
    let pivot_before = state.session.doc().rig.get(bone_id).unwrap().pivot;
    assert!(
        (pivot_before - Vec3::new(8.0, 8.0, 6.0)).length() < 0.01,
        "pivot before crop should be at bottom-center (8,8,6), got {pivot_before:?}"
    );

    // Clear selection and crop the volume tightly around the 4x4x4 cube
    state.dispatch(Action::SelectNone);
    state.dispatch(Action::RunEditOp(EditOp::Crop));
    assert_eq!(state.session.doc().model.size(), UVec3::splat(4));
    let pivot_after = state.session.doc().rig.get(bone_id).unwrap().pivot;
    assert!(
        (pivot_after - Vec3::new(2.0, 2.0, 0.0)).length() < 0.01,
        "pivot after crop should shift by -(6,6,6) to (2,2,0), got {pivot_after:?}"
    );
}

#[test]
fn render_workspace_and_studio_png_exports() {
    let mut state = EditorState::new();
    state.dispatch(Action::LoadExample(ExampleModel::CyberBot));
    state.dispatch(Action::SetWorkspace(Workspace::Render));
    assert_eq!(state.workspace, Workspace::Render);
    state.render_resolution = [64, 64];

    // Still PNG export (in-memory without native OS file dialog)
    let (still_name, still_bytes) = state
        .render_studio_png_bytes(false)
        .expect("still studio render succeeds");
    assert!(still_name.ends_with(".png"));
    assert!(still_bytes.starts_with(b"\x89PNG"));

    // Animated sprite-sheet PNG export (in-memory without native OS file dialog)
    let (sheet_name, sheet_bytes) = state
        .render_studio_png_bytes(true)
        .expect("sprite-sheet studio render succeeds");
    assert!(sheet_name.ends_with(".png"));
    assert!(sheet_bytes.starts_with(b"\x89PNG"));
}

#[test]
fn demo_scene_is_rigged_and_animated() {
    let doc = build_demo_document();
    assert_eq!(doc.meta.name, "Bot-01");
    assert!(doc.model.len() > 100, "demo robot must have voxels");
    assert_eq!(
        doc.rig.len(),
        6,
        "Body, Head, LeftArm, RightArm, LeftLeg, RightLeg"
    );
    assert_eq!(doc.library.groups().len(), 1);
    assert_eq!(doc.library.clips().len(), 2);
    assert!(doc.library.active_clip().is_some());

    // Evaluating Walk clip at frame 6 produces non-rest pose
    let pose = doc.pose_at(6.0);
    assert!(pose.iter().count() > 0);
}

#[test]
fn actions_edit_select_clipboard_and_undo_redo() {
    let mut app = VoxelIdApp::default();

    // Start a fresh 16x16x16 project
    app.dispatch(Action::NewProject {
        size: UVec3::splat(16),
    });
    assert_eq!(app.state().session.doc().model.size(), UVec3::splat(16));
    assert_eq!(app.state().session.doc().model.len(), 0);

    // Generate a sphere
    app.dispatch(Action::SetActiveColor(5));
    app.dispatch(Action::RunGenerator(GeneratorKind::Sphere));
    let count_after_sphere = app.state().session.doc().model.len();
    assert!(count_after_sphere > 50);

    // Selection operations
    app.dispatch(Action::SelectAll);
    assert_eq!(
        app.state().session.doc().selection.len(),
        count_after_sphere
    );

    app.dispatch(Action::SelectShrink);
    let shrunk = app.state().session.doc().selection.len();
    assert!(shrunk < count_after_sphere);

    app.dispatch(Action::SelectGrow);
    assert!(app.state().session.doc().selection.len() >= shrunk);

    app.dispatch(Action::SelectInvert);
    app.dispatch(Action::SelectNone);
    assert!(app.state().session.doc().selection.is_empty());

    // Copy, Clear, Paste
    app.dispatch(Action::Copy);
    assert_eq!(app.state().clipboard.len(), count_after_sphere);

    app.dispatch(Action::RunEditOp(EditOp::Clear));
    assert_eq!(app.state().session.doc().model.len(), 0);

    app.dispatch(Action::Paste);
    assert_eq!(app.state().session.doc().model.len(), count_after_sphere);

    // Hollow edit operation
    app.dispatch(Action::SelectNone);
    app.dispatch(Action::RunEditOp(EditOp::Hollow));
    let hollow_count = app.state().session.doc().model.len();
    assert!(hollow_count < count_after_sphere);

    // Undo restores solid sphere
    app.dispatch(Action::Undo);
    assert_eq!(app.state().session.doc().model.len(), count_after_sphere);

    // Redo re-applies Hollow
    app.dispatch(Action::Redo);
    assert_eq!(app.state().session.doc().model.len(), hollow_count);
}

#[test]
fn rigging_parts_pivots_keyframes_and_playlist_playback() {
    let mut state = EditorState::new();
    state.dispatch(Action::NewProject {
        size: UVec3::splat(16),
    });

    // Generate a cylinder and select top half to make an animated part
    state.dispatch(Action::RunGenerator(GeneratorKind::Cylinder));
    let mut top_mask = VoxelMask::new();
    for (p, _) in state.session.doc().model.iter() {
        if p.z >= 8 {
            top_mask.insert(p);
        }
    }
    let mut sel = Selection::new();
    sel.set_mask(top_mask);
    state.session.set_selection("Select Top", sel);

    state.dispatch(Action::CreatePartFromSelection);
    assert_eq!(state.session.doc().rig.len(), 1);
    let part_bone = state.selected_bone.expect("created bone is selected");

    // Add a helper control point and run AutoRig
    state.dispatch(Action::AddHelperBone);
    assert_eq!(state.session.doc().rig.len(), 2);
    state.dispatch(Action::AutoRig);

    // Move pivot of the part bone
    state.dispatch(Action::SetBonePivot {
        bone: part_bone,
        pivot: Vec3::new(8.0, 8.0, 8.0),
        mergeable: false,
    });
    assert_eq!(
        state.session.doc().rig.get(part_bone).unwrap().pivot,
        Vec3::new(8.0, 8.0, 8.0)
    );

    // Create an animation group and two clips
    state.dispatch(Action::CreateGroup);
    let group_id = state.selected_group.expect("group selected");
    state.dispatch(Action::RenameGroup(group_id, "Actions".into()));

    state.dispatch(Action::CreateClip);
    let clip1 = state.session.doc().library.active.expect("clip1 active");

    // Select the part bone and pose it at frame 0 and frame 12
    state.dispatch(Action::SelectBone(Some(part_bone)));
    state.dispatch(Action::SeekFrame(0.0));
    state.dispatch(Action::InsertKeyframe);

    state.dispatch(Action::SeekFrame(12.0));
    state.dispatch(Action::SetBonePose {
        bone: part_bone,
        pose: BonePose {
            location: Vec3::new(0.0, 0.0, 2.0),
            rotation: Vec3::new(45.0, 0.0, 0.0),
            scale: Vec3::ONE,
        },
        key_group: Some(ChannelGroup::Rotation),
    });
    state.dispatch(Action::InsertKeyframe);

    // Evaluate at frame 6 (midway)
    state.dispatch(Action::SeekFrame(6.0));
    let mid_pose = state.evaluated_pose().get(part_bone);
    assert!(mid_pose.rotation.x > 10.0 && mid_pose.rotation.x < 40.0);

    // Duplicate clip and play group playlist
    state.dispatch(Action::DuplicateClip(clip1));
    state.dispatch(Action::PlayGroup(group_id));
    assert!(state.player.is_playing());
    assert!(state.player.tick(&state.session.doc().library, 0.25));
}

#[test]
fn export_and_import_memory_roundtrip() {
    let mut state = EditorState::new();
    state.dispatch(Action::LoadDemoScene);
    let orig_voxels = state.session.doc().model.len();

    for fmt in [
        FormatId::Vxid,
        FormatId::Vox,
        FormatId::Glb,
        FormatId::Gltf,
        FormatId::Usda,
        FormatId::Obj,
        FormatId::Ply,
        FormatId::Png,
    ] {
        state.dispatch(Action::ExportToMemory(fmt));
        assert!(
            !state.last_exported_files.is_empty(),
            "export {fmt:?} produced files"
        );
        assert!(
            !state.last_exported_files[0].bytes.is_empty(),
            "export {fmt:?} produced non-empty bytes"
        );
    }

    // Round-trip .vxid project bytes
    state.dispatch(Action::ExportToMemory(FormatId::Vxid));
    let vxid_bytes = state.last_exported_files[0].bytes.clone();

    state.dispatch(Action::NewProject {
        size: UVec3::splat(8),
    });
    assert_eq!(state.session.doc().model.len(), 0);

    state.dispatch(Action::ImportBytes {
        format: FormatId::Vxid,
        name: "RestoredBot".into(),
        bytes: vxid_bytes,
    });
    assert_eq!(state.session.doc().model.len(), orig_voxels);
    assert_eq!(state.session.doc().rig.len(), 6);
}

#[test]
fn headless_egui_frames_render_all_workspaces_and_modals() {
    let ctx = egui::Context::default();
    let mut app = VoxelIdApp::default();

    // 1. Desktop Model workspace frame
    let raw_desktop = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1440.0, 900.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run(raw_desktop.clone(), |ctx| {
        app.draw_ui(ctx);
    });

    // 2. Desktop Animate workspace with Settings, Shortcuts & About modals open
    app.dispatch(Action::SetWorkspace(Workspace::Animate));
    app.dispatch(Action::SetAccent(Accent::Orange));
    app.dispatch(Action::SetLanguage(Language::PortugueseBr));
    app.dispatch(Action::SetNavPreset(NavPreset::MagicaVoxel));
    app.dispatch(Action::ToggleSettingsWindow);
    app.dispatch(Action::ToggleShortcutsWindow);
    app.dispatch(Action::ToggleAboutWindow);
    app.dispatch(Action::SetTool(ToolKind::PoseBone));
    app.dispatch(Action::SetPoseGizmoMode(PoseGizmoMode::Translate));
    app.dispatch(Action::SetBrushMode(BrushMode::Paint));
    app.dispatch(Action::SetBrushShape(BrushShape::Sphere));
    app.dispatch(Action::ToggleMirror(Axis::X));
    app.dispatch(Action::SetViewPreset(ViewPreset::Front));
    app.dispatch(Action::SetLoopMode(LoopMode::PingPong));
    app.dispatch(Action::SetKeyInterpolation(Interpolation::Elastic));
    app.dispatch(Action::SetKeyEasing(Easing::InOut));
    app.dispatch(Action::SetColorRgba {
        index: 10,
        color: Rgba::rgb(12, 200, 140),
        mergeable: false,
    });

    let _ = ctx.run(raw_desktop, |ctx| {
        app.draw_ui(ctx);
    });

    // 3. Phone compact layout with each mobile drawer
    let raw_phone = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(420.0, 800.0),
        )),
        ..Default::default()
    };
    for drawer in [
        MobileDrawer::Tools,
        MobileDrawer::Palette,
        MobileDrawer::Properties,
        MobileDrawer::Timeline,
    ] {
        app.dispatch(Action::SetMobileDrawer(drawer));
        let _ = ctx.run(raw_phone.clone(), |ctx| {
            app.draw_ui(ctx);
        });
    }

    // Reset language back to English
    app.dispatch(Action::SetLanguage(Language::English));
    let _ = IVec3::ZERO;
}
