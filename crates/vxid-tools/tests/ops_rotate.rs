mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::geom::Rotation;
use vxid_tools::ops::rotate;

fn none() -> VoxelMask {
    VoxelMask::new()
}

#[test]
fn rotate_z_ccw_swaps_size() {
    let mut m = model(4, 2, 3);
    m.set(ivec3(3, 0, 1), Voxel::with_part(5, 3));
    let r = rotate(&m, &none(), Axis::Z, Rotation::Ccw);
    assert_eq!(r.new_size, Some(uvec3(2, 4, 3)));
    op_checked(&mut m, &r);
    assert_eq!(m.size(), uvec3(2, 4, 3));
    assert_eq!(solid_positions(&m), vec![ivec3(1, 3, 1)]);
    assert_eq!(m.get(ivec3(1, 3, 1)), Voxel::with_part(5, 3));
}

#[test]
fn rotate_z_cw() {
    let mut m = model(4, 2, 3);
    m.set(ivec3(3, 0, 1), Voxel::new(5));
    {
        let res = rotate(&m, &none(), Axis::Z, Rotation::Cw);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(0, 0, 1)]);
}

#[test]
fn rotate_x_and_y() {
    let mut m = model(2, 4, 3);
    m.set(ivec3(1, 3, 0), Voxel::new(1));
    let r = rotate(&m, &none(), Axis::X, Rotation::Ccw);
    assert_eq!(r.new_size, Some(uvec3(2, 3, 4)));
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 2, 3)]);

    let mut m = model(4, 2, 3);
    m.set(ivec3(3, 0, 1), Voxel::new(1));
    let r = rotate(&m, &none(), Axis::Y, Rotation::Ccw);
    assert_eq!(r.new_size, Some(uvec3(3, 2, 4)));
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 0, 0)]);
}

#[test]
fn inverse_and_full_turn() {
    let mut m = model(5, 3, 4);
    fill_box(&mut m, ivec3(0, 0, 0), ivec3(3, 1, 0), 2);
    m.set(ivec3(4, 2, 3), Voxel::with_part(7, 1));
    let orig = m.clone();
    for axis in Axis::ALL {
        rotate(&m, &none(), axis, Rotation::Ccw).apply(&mut m);
        rotate(&m, &none(), axis, Rotation::Cw).apply(&mut m);
        assert_eq!(m, orig);
        for _ in 0..4 {
            rotate(&m, &none(), axis, Rotation::Ccw).apply(&mut m);
        }
        assert_eq!(m, orig);
    }
}

#[test]
fn rotate_selection_around_its_center() {
    let mut m = model(8, 8, 8);
    let bar = [ivec3(2, 2, 0), ivec3(3, 2, 0), ivec3(4, 2, 0)];
    for p in bar {
        m.set(p, Voxel::new(1));
    }
    m.set(ivec3(7, 7, 7), Voxel::new(2));
    let r = rotate(&m, &mask(&bar), Axis::Z, Rotation::Ccw);
    assert!(r.new_size.is_none());
    op_checked(&mut m, &r);
    let expected = vec![ivec3(3, 1, 0), ivec3(3, 2, 0), ivec3(3, 3, 0)];
    assert_eq!(mask_positions(r.new_selection.as_ref().unwrap()), expected);
    let mut all = expected.clone();
    all.push(ivec3(7, 7, 7));
    assert_eq!(solid_positions(&m), sorted(all));
}

#[test]
fn rotated_selection_is_clipped() {
    let mut m = model(8, 8, 8);
    let bar = [
        ivec3(0, 0, 0),
        ivec3(1, 0, 0),
        ivec3(2, 0, 0),
        ivec3(3, 0, 0),
    ];
    for p in bar {
        m.set(p, Voxel::new(1));
    }
    let r = rotate(&m, &mask(&bar), Axis::Z, Rotation::Ccw);
    op_checked(&mut m, &r);
    assert!(m.len() < 4);
    assert!(m.iter().all(|(p, _)| m.in_bounds(p)));
}
