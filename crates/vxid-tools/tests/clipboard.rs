mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

fn sample() -> VoxelModel {
    let mut m = model(8, 8, 8);
    m.set(ivec3(2, 3, 1), Voxel::with_part(1, 5));
    m.set(ivec3(4, 3, 1), Voxel::new(2));
    m.set(ivec3(2, 4, 2), Voxel::new(3));
    m.set(ivec3(7, 7, 7), Voxel::new(9));
    m
}

fn sel() -> VoxelMask {
    mask(&[
        ivec3(2, 3, 1),
        ivec3(4, 3, 1),
        ivec3(2, 4, 2),
        ivec3(3, 3, 1),
    ])
}

#[test]
fn copy_selection() {
    let m = sample();
    let c = Clipboard::copy(&m, &sel());
    assert_eq!(c.len(), 3, "empty selected cells are not copied");
    assert_eq!(c.size, ivec3(3, 2, 2));
    assert_eq!(c.origin, ivec3(2, 3, 1));
    assert!(c.voxels.contains(&(ivec3(0, 0, 0), Voxel::with_part(1, 5))));
    assert!(c.voxels.contains(&(ivec3(2, 0, 0), Voxel::new(2))));
    assert!(c.voxels.contains(&(ivec3(0, 1, 1), Voxel::new(3))));
}

#[test]
fn copy_without_selection_copies_everything() {
    let m = sample();
    let c = Clipboard::copy(&m, &VoxelMask::new());
    assert_eq!(c.len(), 4);
    assert_eq!(c.size, ivec3(6, 5, 7));
    assert!(Clipboard::copy(&model(4, 4, 4), &VoxelMask::new()).is_empty());
}

#[test]
fn cut_and_paste_in_place() {
    let mut m = sample();
    let orig = m.clone();
    let (c, d) = Clipboard::cut(&m, &sel());
    assert_eq!(d.len(), 3);
    apply_checked(&mut m, &d);
    assert_eq!(m.len(), 1);
    let p = c.paste_in_place(&m, PasteMode::Attach);
    apply_checked(&mut m, &p);
    assert_eq!(m, orig);
}

#[test]
fn paste_modes_and_clipping() {
    let m = sample();
    let c = Clipboard::copy(&m, &sel());
    let mut target = model(8, 8, 8);
    target.set(ivec3(0, 0, 0), Voxel::new(7));
    let over = c.paste(&target, IVec3::ZERO, PasteMode::Overwrite);
    assert_eq!(over.len(), 3);
    assert_eq!(over.after(IVec3::ZERO), Some(Voxel::with_part(1, 5)));
    let attach = c.paste(&target, IVec3::ZERO, PasteMode::Attach);
    assert_eq!(attach.len(), 2);
    assert!(attach.after(IVec3::ZERO).is_none());
    let clipped = c.paste(&target, ivec3(6, 7, 0), PasteMode::Overwrite);
    assert_eq!(diff_positions(&clipped), vec![ivec3(6, 7, 0)]);
    assert_eq!(c.pasted_mask(&target, ivec3(6, 7, 0)).len(), 1);
    apply_checked(&mut target, &over);
}

#[test]
fn flip_clipboard() {
    let c = Clipboard::copy(&sample(), &sel());
    let f = c.flipped(Axis::X);
    assert_eq!(f.size, c.size);
    assert!(f.voxels.contains(&(ivec3(2, 0, 0), Voxel::with_part(1, 5))));
    assert!(f.voxels.contains(&(ivec3(0, 0, 0), Voxel::new(2))));
    assert!(f.voxels.contains(&(ivec3(2, 1, 1), Voxel::new(3))));
    assert_eq!(f.flipped(Axis::X), c);
}

#[test]
fn rotate_clipboard() {
    let c = Clipboard::copy(&sample(), &sel());
    let r = c.rotated(Axis::Z, Rotation::Ccw);
    assert_eq!(r.size, ivec3(2, 3, 2));
    // (2,0,0) → (size.y-1-0, 2, 0) = (1, 2, 0)
    assert!(r.voxels.contains(&(ivec3(1, 2, 0), Voxel::new(2))));
    assert!(r
        .voxels
        .iter()
        .all(|(p, _)| p.cmpge(IVec3::ZERO).all() && p.cmplt(r.size).all()));
    assert_eq!(r.rotated(Axis::Z, Rotation::Cw), c);
    let mut full = c.clone();
    for _ in 0..4 {
        full.rotate(Axis::Y, Rotation::Cw);
    }
    assert_eq!(full, c);
}

#[test]
fn from_voxels_normalizes() {
    let c = Clipboard::from_voxels([
        (ivec3(-3, 5, 2), Voxel::new(1)),
        (ivec3(-1, 5, 2), Voxel::new(1)),
        (ivec3(0, 0, 0), Voxel::EMPTY),
    ]);
    assert_eq!(c.len(), 2);
    assert_eq!(c.origin, ivec3(-3, 5, 2));
    assert_eq!(c.size, ivec3(3, 1, 1));
}
