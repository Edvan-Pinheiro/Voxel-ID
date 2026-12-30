//! Session (Facade) tests: voxel edits, undo/redo, events, parts, animation.

use glam::{ivec3, uvec3, vec3, UVec3};
use vxid_anim::channel::Channel;
use vxid_anim::pose::BonePose;
use vxid_core::diff::VoxelDiff;
use vxid_core::selection::Selection;
use vxid_core::voxel::{Voxel, VoxelMask};
use vxid_doc::{DocEvent, Document, Session};

fn session_with_column() -> Session {
    let mut s = Session::new(Document::new(UVec3::splat(16)));
    let mut d = VoxelDiff::new();
    for z in 0..4 {
        d.record(&s.doc().model, ivec3(0, 0, z), Voxel::new(1));
    }
    for x in 1..4 {
        d.record(&s.doc().model, ivec3(x, 0, 3), Voxel::new(2));
    }
    s.apply_diff("Build", d);
    s.drain_events();
    s
}

#[test]
fn apply_diff_undo_redo_and_events() {
    let mut s = Session::default();
    s.drain_events();
    let mut d = VoxelDiff::new();
    d.record(&s.doc().model, ivec3(1, 1, 1), Voxel::new(4));
    assert!(s.apply_diff("Paint", d));
    assert_eq!(s.doc().model.len(), 1);
    assert!(s.is_dirty());
    let ev = s.drain_events();
    assert!(matches!(ev[0], DocEvent::ChunksChanged(_)));
    assert_eq!(s.undo().as_deref(), Some("Paint"));
    assert!(s.doc().model.is_empty());
    s.redo();
    assert_eq!(s.doc().model.len(), 1);
    assert!(!s.apply_diff("Nothing", VoxelDiff::new()));
}

#[test]
fn resize_crops_and_restores() {
    let mut s = session_with_column();
    s.resize(uvec3(2, 2, 2));
    assert_eq!(s.doc().model.size(), uvec3(2, 2, 2));
    assert_eq!(s.doc().model.len(), 2);
    s.undo();
    assert_eq!(s.doc().model.size(), UVec3::splat(16));
    assert_eq!(s.doc().model.len(), 7);
}

#[test]
fn selection_and_palette_are_undoable() {
    let mut s = session_with_column();
    let mut sel = Selection::new();
    sel.select_all(&s.doc().model);
    s.set_selection("Select All", sel);
    assert_eq!(s.doc().selection.len(), 7);
    s.edit_palette("Color", true, |p| {
        p.set_color(5, vxid_core::palette::Rgba::rgb(1, 2, 3))
    });
    s.edit_palette("Color", true, |p| {
        p.set_color(5, vxid_core::palette::Rgba::rgb(4, 5, 6))
    });
    assert_eq!(s.history().len(), 3, "palette drags merged into one step");
    s.undo();
    assert_ne!(
        s.doc().palette.color(5),
        vxid_core::palette::Rgba::rgb(4, 5, 6)
    );
    s.undo();
    assert!(s.doc().selection.is_empty());
}

#[test]
fn create_part_from_selection_sets_part_and_pivot() {
    let mut s = session_with_column();
    let arm: VoxelMask = (1..4).map(|x| ivec3(x, 0, 3)).collect();
    let mut sel = Selection::new();
    sel.set_mask(arm);
    s.set_selection("Select", sel);
    let id = s.create_part_from_selection("Arm").unwrap();
    let bone = s.doc().rig.get(id).unwrap().clone();
    assert_eq!(bone.name, "Arm");
    assert_eq!(s.doc().model.iter_part(bone.part).count(), 3);
    assert!(
        (bone.pivot - vec3(1.0, 0.5, 3.5)).length() < 1e-5,
        "shoulder pivot {:?}",
        bone.pivot
    );
    // One undo step removes both the bone and the voxel assignment.
    s.undo();
    assert!(s.doc().rig.is_empty());
    assert_eq!(s.doc().model.iter_part(bone.part).count(), 0);
    s.redo();
    assert_eq!(s.doc().rig.len(), 1);
}

#[test]
fn delete_bone_returns_voxels_and_removes_tracks() {
    let mut s = session_with_column();
    let mut sel = Selection::new();
    sel.set_mask((1..4).map(|x| ivec3(x, 0, 3)).collect());
    s.set_selection("Select", sel);
    let id = s.create_part_from_selection("Arm").unwrap();
    let pose = BonePose {
        rotation: vec3(0.0, 0.0, 45.0),
        ..BonePose::REST
    };
    s.insert_keys(id, &pose, 10.0, &[Channel::RotZ]);
    assert_eq!(
        s.doc().library.clips().len(),
        1,
        "a clip is created on demand"
    );
    assert!(s.delete_bone(id));
    assert!(s.doc().rig.is_empty());
    assert!(s.doc().model.iter().all(|(_, v)| v.part == 0));
    assert!(s.doc().library.clips()[0].tracks().is_empty());
    s.undo();
    assert_eq!(s.doc().rig.len(), 1);
    assert_eq!(s.doc().library.clips()[0].tracks().len(), 1);
}

#[test]
fn keys_and_pose_evaluation() {
    let mut s = session_with_column();
    let mut sel = Selection::new();
    sel.set_mask((1..4).map(|x| ivec3(x, 0, 3)).collect());
    s.set_selection("Select", sel);
    let id = s.create_part_from_selection("Arm").unwrap();
    s.insert_keys(id, &BonePose::REST, 0.0, &[Channel::RotZ]);
    let up = BonePose {
        rotation: vec3(0.0, 0.0, 90.0),
        ..BonePose::REST
    };
    s.insert_keys(id, &up, 20.0, &[Channel::RotZ]);
    let pose = s.doc().pose_at(20.0);
    assert!((pose.get(id).rotation.z - 90.0).abs() < 1e-3);
    s.delete_keys(Some(id), 20.0);
    assert_eq!(
        s.doc().library.active_clip().unwrap().key_frames(None),
        vec![0.0]
    );
}

#[test]
fn auto_rig_is_one_undo_step() {
    let mut s = session_with_column();
    let mut sel = Selection::new();
    sel.set_mask((1..4).map(|x| ivec3(x, 0, 3)).collect());
    s.set_selection("Select", sel);
    let id = s.create_part_from_selection("Arm").unwrap();
    s.edit_rig("Move Pivot", false, |r| {
        r.get_mut(id).unwrap().pivot = vec3(9.0, 9.0, 9.0)
    });
    s.auto_rig();
    assert!((s.doc().rig.get(id).unwrap().pivot - vec3(1.0, 0.5, 3.5)).length() < 1e-5);
    s.undo();
    assert_eq!(s.doc().rig.get(id).unwrap().pivot, vec3(9.0, 9.0, 9.0));
}

#[test]
fn replace_document_clears_history() {
    let mut s = session_with_column();
    assert!(s.history().can_undo());
    s.replace_document(Document::default());
    assert!(!s.history().can_undo());
    assert!(s.drain_events().contains(&DocEvent::ModelReplaced));
}
