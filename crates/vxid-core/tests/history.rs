//! VoxelDiff and History (Command pattern) tests.

use std::any::Any;
use vxid_core::command::{Command, CompoundCommand, FnCommand, History, HistoryConfig};
use vxid_core::prelude::*;

#[test]
fn diff_apply_revert() {
    let mut m = VoxelModel::default();
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    let original = m.clone();
    let mut d = VoxelDiff::new();
    d.record(&m, ivec3(0, 0, 0), Voxel::EMPTY);
    d.record(&m, ivec3(1, 0, 0), Voxel::new(2));
    d.apply(&mut m);
    assert_eq!(m.get(ivec3(1, 0, 0)).color, 2);
    assert!(m.get(ivec3(0, 0, 0)).is_empty());
    d.revert(&mut m);
    assert_eq!(m, original);
}

#[test]
fn diff_collapses_strokes_and_noops() {
    let m = VoxelModel::default();
    let mut d = VoxelDiff::new();
    d.record(&m, ivec3(0, 0, 0), Voxel::new(1));
    d.record(&m, ivec3(0, 0, 0), Voxel::new(2));
    assert_eq!(d.len(), 1);
    assert_eq!(d.after(ivec3(0, 0, 0)), Some(Voxel::new(2)));
    d.record(&m, ivec3(0, 0, 0), Voxel::EMPTY);
    assert!(d.is_empty(), "back to original = no change");
}

#[test]
fn touched_chunks_include_border_neighbors() {
    let m = VoxelModel::default();
    let mut d = VoxelDiff::new();
    d.record(&m, ivec3(5, 5, 5), Voxel::new(1));
    assert_eq!(d.touched_chunks().len(), 1);
    let mut d = VoxelDiff::new();
    d.record(&m, ivec3(15, 5, 5), Voxel::new(1));
    assert_eq!(d.touched_chunks().len(), 2);
    let mut d = VoxelDiff::new();
    d.record(&m, ivec3(0, 0, 0), Voxel::new(1));
    assert_eq!(d.touched_chunks().len(), 8, "corner touches 8 chunks");
}

#[test]
fn diff_inverse_and_merge() {
    let mut m = VoxelModel::default();
    let mut a = VoxelDiff::new();
    a.record(&m, ivec3(0, 0, 0), Voxel::new(1));
    a.apply(&mut m);
    let mut b = VoxelDiff::new();
    b.record(&m, ivec3(0, 0, 0), Voxel::new(3));
    let mut ab = a.clone();
    ab.merge(&b);
    assert_eq!(ab.iter().next().unwrap().1, Voxel::EMPTY);
    assert_eq!(ab.iter().next().unwrap().2, Voxel::new(3));
    let inv = a.inverted();
    inv.apply(&mut m);
    assert!(m.is_empty());
}

struct Add(i32);
impl Command<i32> for Add {
    fn label(&self) -> &str {
        "add"
    }
    fn apply(&mut self, t: &mut i32) {
        *t += self.0;
    }
    fn revert(&mut self, t: &mut i32) {
        *t -= self.0;
    }
    fn try_merge(&mut self, next: &dyn Command<i32>) -> bool {
        match next.as_any().downcast_ref::<Add>() {
            Some(n) if self.0 < 0 && n.0 < 0 => {
                self.0 += n.0;
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn history_undo_redo() {
    let mut v = 0;
    let mut h = History::<i32>::default();
    h.execute(Box::new(Add(5)), &mut v);
    h.execute(Box::new(Add(3)), &mut v);
    assert_eq!(v, 8);
    h.undo(&mut v);
    assert_eq!(v, 5);
    h.redo(&mut v);
    assert_eq!(v, 8);
    h.undo(&mut v);
    h.execute(Box::new(Add(1)), &mut v);
    assert!(!h.can_redo(), "new command clears redo");
    assert_eq!(v, 6);
}

#[test]
fn history_merge_and_dirty() {
    let mut v = 0;
    let mut h = History::<i32>::default();
    assert!(!h.is_dirty());
    h.execute(Box::new(Add(-1)), &mut v);
    h.execute(Box::new(Add(-1)), &mut v);
    assert_eq!(h.len(), 1, "negative adds merge");
    h.mark_saved();
    assert!(!h.is_dirty());
    h.execute(Box::new(Add(2)), &mut v);
    assert!(h.is_dirty());
    h.undo(&mut v);
    assert!(!h.is_dirty(), "undo back to the saved state");
}

#[test]
fn history_step_limit() {
    let mut v = 0;
    let mut h = History::<i32>::new(HistoryConfig {
        max_steps: 3,
        max_bytes: usize::MAX,
    });
    for _ in 0..10 {
        h.execute(Box::new(Add(1)), &mut v);
    }
    assert_eq!(h.len(), 3);
}

#[test]
fn compound_and_fn_commands() {
    let mut v = 0;
    let mut h = History::<i32>::default();
    let mut c = CompoundCommand::new("both");
    let mut a: Box<dyn Command<i32>> = Box::new(Add(2));
    a.apply(&mut v);
    c.push(a);
    let mut b: Box<dyn Command<i32>> = Box::new(FnCommand::new(
        "x10",
        |t: &mut i32| *t *= 10,
        |t: &mut i32| *t /= 10,
    ));
    b.apply(&mut v);
    c.push(b);
    h.push_applied(Box::new(c));
    assert_eq!(v, 20);
    h.undo(&mut v);
    assert_eq!(v, 0);
    h.redo(&mut v);
    assert_eq!(v, 20);
}
