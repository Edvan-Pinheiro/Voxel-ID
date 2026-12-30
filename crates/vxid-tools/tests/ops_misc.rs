mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::geom::Rotation;
use vxid_tools::ops::{
    clear, fill, invert, noise, replace_color, EditOp, NoiseParams, ScaleFactor,
};

fn none() -> VoxelMask {
    VoxelMask::new()
}

#[test]
fn fill_whole_and_selection() {
    let mut m = model(4, 4, 4);
    m.set(ivec3(1, 1, 1), Voxel::with_part(2, 5));
    let r = fill(&m, &none(), 7);
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 64);
    assert_eq!(m.get(ivec3(1, 1, 1)), Voxel::with_part(7, 5));

    let mut m = model(4, 4, 4);
    let sel = mask(&[ivec3(0, 0, 0), ivec3(3, 3, 3), ivec3(9, 9, 9)]);
    let r = fill(&m, &sel, 7);
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(0, 0, 0), ivec3(3, 3, 3)]);
}

#[test]
fn clear_whole_and_selection() {
    let mut m = model(4, 4, 4);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 0, 0), 1);
    let r = clear(&m, &mask(&[ivec3(0, 0, 0), ivec3(1, 0, 0)]));
    assert!(r.new_selection.as_ref().unwrap().is_empty());
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 2);
    {
        let res = clear(&m, &none());
        op_checked(&mut m, &res);
    }
    assert!(m.is_empty());
}

#[test]
fn invert_whole_and_selection() {
    let mut m = model(2, 2, 2);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(1, 0, 0), Voxel::new(1));
    m.set(ivec3(0, 1, 0), Voxel::new(1));
    let r = invert(&m, &none(), 6);
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 5);
    assert!(m.iter().all(|(_, v)| v.color == 6));
    assert!(!m.is_solid(ivec3(0, 0, 0)));

    let mut m = model(8, 8, 8);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(2, 0, 0), Voxel::new(1));
    m.set(ivec3(7, 7, 7), Voxel::new(1));
    let r = invert(&m, &mask(&[ivec3(0, 0, 0), ivec3(2, 0, 0)]), 6);
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 0, 0), ivec3(7, 7, 7)]);
    assert_eq!(
        mask_positions(&r.new_selection.unwrap()),
        vec![ivec3(1, 0, 0)]
    );
}

#[test]
fn replace_colors() {
    let mut m = model(4, 4, 4);
    m.set(ivec3(0, 0, 0), Voxel::with_part(1, 3));
    m.set(ivec3(1, 0, 0), Voxel::new(1));
    m.set(ivec3(2, 0, 0), Voxel::new(2));
    let r = replace_color(&m, &mask(&[ivec3(0, 0, 0), ivec3(2, 0, 0)]), 1, 9);
    assert_eq!(r.diff.len(), 1);
    op_checked(&mut m, &r);
    assert_eq!(m.get(ivec3(0, 0, 0)), Voxel::with_part(9, 3));
    assert_eq!(m.color(ivec3(1, 0, 0)), 1);

    let r = replace_color(&m, &none(), 1, 0);
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 2);
    assert!(replace_color(&m, &none(), 0, 4).is_noop());
}

#[test]
fn noise_is_deterministic_and_bounded() {
    let mut m = model(16, 16, 1);
    fill_box(&mut m, IVec3::ZERO, ivec3(15, 15, 0), 128);
    m.set(ivec3(0, 0, 0), Voxel::with_part(1, 4));
    let p = NoiseParams {
        seed: 42,
        probability: 1.0,
        strength: 3,
    };
    let a = noise(&m, &none(), &p);
    let b = noise(&m, &none(), &p);
    assert_eq!(a, b);
    assert!(a.diff.len() > 100, "most voxels change with probability 1");
    for (pos, before, after) in a.diff.iter() {
        assert!(after.color >= 1);
        assert!((after.color as i32 - before.color as i32).abs() <= 3);
        assert_eq!(after.part, before.part, "{pos:?}");
    }
    let c = noise(&m, &none(), &NoiseParams { seed: 43, ..p });
    assert_ne!(a, c);
    assert!(noise(
        &m,
        &none(),
        &NoiseParams {
            probability: 0.0,
            ..p
        }
    )
    .is_noop());
    let half = noise(
        &m,
        &none(),
        &NoiseParams {
            probability: 0.5,
            ..p
        },
    );
    assert!(half.diff.len() < a.diff.len());
    op_checked(&mut m, &a);

    // Selection restricted.
    let mut m2 = model(16, 16, 1);
    fill_box(&mut m2, IVec3::ZERO, ivec3(15, 15, 0), 128);
    let r = noise(
        &m2,
        &mask(&[ivec3(5, 5, 0)]),
        &NoiseParams { strength: 5, ..p },
    );
    assert!(r.diff.iter().all(|(q, _, _)| q == ivec3(5, 5, 0)));
}

#[test]
fn edit_op_strategy() {
    let ops = [
        EditOp::Fill { color: 1 },
        EditOp::Clear,
        EditOp::Invert { color: 1 },
        EditOp::Flip(Axis::X),
        EditOp::Mirror {
            axis: Axis::X,
            from_positive: false,
        },
        EditOp::Rotate {
            axis: Axis::Z,
            rotation: Rotation::Ccw,
        },
        EditOp::Translate {
            offset: ivec3(1, 0, 0),
            wrap: true,
        },
        EditOp::Scale(ScaleFactor::Double),
        EditOp::Hollow,
        EditOp::Outline { color: 2 },
        EditOp::Erode,
        EditOp::ReplaceColor { from: 1, to: 2 },
        EditOp::Crop,
        EditOp::Center,
        EditOp::Noise(NoiseParams::default()),
    ];
    let mut keys: Vec<&str> = ops.iter().map(|o| o.key()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), ops.len());

    let mut m = model(6, 5, 4);
    fill_box(&mut m, ivec3(1, 1, 1), ivec3(3, 3, 2), 1);
    m.set(ivec3(5, 4, 3), Voxel::with_part(3, 2));
    for op in ops {
        let r = op.run(&m, &none());
        let mut copy = m.clone();
        op_checked(&mut copy, &r);
    }
    assert_eq!(
        EditOp::Flip(Axis::Y).run(&m, &none()),
        vxid_tools::ops::flip(&m, &none(), Axis::Y)
    );
}
