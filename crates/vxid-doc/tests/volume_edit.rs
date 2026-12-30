//! EditVolume command tests (diff + size + selection in one undo step).

use glam::{ivec3, uvec3};
use vxid_core::diff::VoxelDiff;
use vxid_core::voxel::{Voxel, VoxelMask};
use vxid_doc::{DocEvent, Document, Session};

#[test]
fn volume_edit_changes_size_and_selection_atomically() {
    let mut s = Session::new(Document::new(uvec3(4, 8, 2)));
    let mut d = VoxelDiff::new();
    d.record(&s.doc().model, ivec3(0, 6, 0), Voxel::new(3));
    s.apply_diff("Draw", d);
    s.drain_events();

    // Simulate a whole-model rotation: dims swap, voxel moves.
    let mut rot = VoxelDiff::new();
    rot.record(&s.doc().model, ivec3(0, 6, 0), Voxel::EMPTY);
    rot.record(&s.doc().model, ivec3(6, 0, 0), Voxel::new(3));
    let sel: VoxelMask = [ivec3(6, 0, 0)].into_iter().collect();
    assert!(s.apply_volume_edit("Rotate", rot, Some(uvec3(8, 4, 2)), Some(sel)));
    assert_eq!(s.doc().model.size(), uvec3(8, 4, 2));
    assert_eq!(s.doc().model.get(ivec3(6, 0, 0)).color, 3);
    assert_eq!(s.doc().selection.len(), 1);
    let ev = s.drain_events();
    assert!(ev.contains(&DocEvent::ModelReplaced));
    assert!(ev.contains(&DocEvent::SelectionChanged));

    s.undo();
    assert_eq!(s.doc().model.size(), uvec3(4, 8, 2));
    assert_eq!(s.doc().model.get(ivec3(0, 6, 0)).color, 3);
    assert!(s.doc().selection.is_empty());
}

#[test]
fn noop_volume_edit_is_not_recorded() {
    let mut s = Session::default();
    let size = s.doc().model.size();
    assert!(!s.apply_volume_edit("Nothing", VoxelDiff::new(), Some(size), None));
    assert!(!s.history().can_undo());
}
