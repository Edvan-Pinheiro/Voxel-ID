mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::generate::{self, positions, GenOptions, Generator};
use vxid_tools::prelude::*;

#[test]
fn sphere_generator() {
    let mut m = model(5, 5, 5);
    let d = generate::sphere(
        &m,
        &SphereParams {
            color: 3,
            hollow: false,
        },
    );
    assert_eq!(d.len(), 81);
    apply_checked(&mut m, &d);
    assert!(m.iter().all(|(_, v)| v.color == 3));
    let h = generate::sphere(
        &model(9, 9, 9),
        &SphereParams {
            color: 3,
            hollow: true,
        },
    );
    let f = generate::sphere(&model(9, 9, 9), &SphereParams::default());
    assert!(h.len() < f.len());
}

#[test]
fn cylinder_generator() {
    let m = model(5, 5, 3);
    assert_eq!(generate::cylinder(&m, &CylinderParams::default()).len(), 63);
    let px = CylinderParams {
        axis: Axis::X,
        ..CylinderParams::default()
    };
    assert_eq!(generate::cylinder(&model(4, 5, 5), &px).len(), 84);
}

#[test]
fn cone_generator_layers_shrink() {
    let region = IAabb::from_size(uvec3(9, 9, 9));
    let cells = positions(&ConeParams::default(), region);
    let layer = |z: i32| cells.iter().filter(|p| p.z == z).count();
    assert_eq!(
        layer(0),
        shapes::circle(ivec3(4, 4, 0), 4, Axis::Z, true).len()
    );
    for z in 1..9 {
        assert!(layer(z) <= layer(z - 1));
    }
    assert!(layer(8) >= 1, "apex present");
    assert!(cells.contains(&ivec3(4, 4, 8)));
}

#[test]
fn torus_generator() {
    let region = IAabb::from_size(uvec3(16, 16, 4));
    let cells = positions(&TorusParams::default(), region);
    assert!(cells.contains(&ivec3(14, 8, 1)));
    assert!(
        !cells.iter().any(|p| p.x == 8 && p.y == 8),
        "hole in the middle"
    );
    for p in &cells {
        assert!(cells.contains(&ivec3(15 - p.x, p.y, p.z)));
        assert!(cells.contains(&ivec3(p.y, p.x, p.z)));
        assert!(cells.contains(&ivec3(p.x, p.y, 3 - p.z)));
    }
}

#[test]
fn pyramid_generator() {
    assert_eq!(
        generate::pyramid(&model(5, 5, 3), &PyramidParams::default()).len(),
        35
    );
    assert_eq!(
        generate::pyramid(&model(8, 8, 4), &PyramidParams::default()).len(),
        120
    );
    let side = PyramidParams {
        axis: Axis::X,
        ..PyramidParams::default()
    };
    assert_eq!(generate::pyramid(&model(3, 5, 5), &side).len(), 35);
}

#[test]
fn menger_generator() {
    let p = |level| MengerParams { color: 1, level };
    assert_eq!(generate::menger(&model(3, 3, 3), &p(0)).len(), 27);
    assert_eq!(generate::menger(&model(3, 3, 3), &p(1)).len(), 20);
    assert_eq!(generate::menger(&model(9, 9, 9), &p(2)).len(), 400);
    assert_eq!(generate::menger(&model(9, 9, 9), &p(1)).len(), 20 * 27);
    let d = generate::menger(&model(9, 9, 9), &p(2));
    assert!(d.after(ivec3(4, 4, 4)).is_none(), "center is a hole");
    assert!(d.after(ivec3(0, 0, 0)).is_some());
    // Centered in a non-cubic region.
    let d = generate::menger(&model(9, 3, 3), &p(1));
    assert_eq!(d.len(), 20);
    assert!(d.iter().all(|(q, _, _)| (3..6).contains(&q.x)));
}

#[test]
fn terrain_generator() {
    let m = model(32, 32, 16);
    let params = TerrainParams::default();
    let a = generate::terrain(&m, &params);
    assert_eq!(a, generate::terrain(&m, &params), "deterministic");
    assert_ne!(
        a,
        generate::terrain(
            &m,
            &TerrainParams {
                seed: 7,
                ..params.clone()
            }
        )
    );
    let mut t = m.clone();
    apply_checked(&mut t, &a);
    let band_colors: Vec<u8> = params.bands.iter().map(|b| b.color).collect();
    for y in 0..32 {
        for x in 0..32 {
            let h = (0..16).filter(|z| t.is_solid(ivec3(x, y, *z))).count() as i32;
            assert!(h >= 1, "every column has ground");
            assert!(h as f32 <= 16.0 * params.max_height + 1.0);
            for z in 0..16 {
                assert_eq!(
                    t.is_solid(ivec3(x, y, z)),
                    z < h,
                    "columns are contiguous from z = 0"
                );
            }
        }
    }
    assert!(t.iter().all(|(_, v)| band_colors.contains(&v.color)));
    assert_eq!(t.color(ivec3(0, 0, 0)), 1, "lowest band at the bottom");
    let heights: std::collections::BTreeSet<i32> = (0..32)
        .map(|x| (0..16).filter(|z| t.is_solid(ivec3(x, 5, *z))).count() as i32)
        .collect();
    assert!(heights.len() > 1, "terrain is not flat");
}

#[test]
fn gen_options_region_clear_part() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(0, 0, 0), Voxel::new(9));
    m.set(ivec3(7, 7, 7), Voxel::new(9));
    let opts = GenOptions {
        region: Some(IAabb::new(ivec3(-2, -2, -2), ivec3(3, 3, 3))),
        clear: true,
        part: 4,
    };
    let gen = MengerParams { color: 2, level: 1 };
    assert_eq!(gen.key(), "gen.menger");
    let d = generate::generate(&m, &gen, &opts);
    apply_checked(&mut m, &d);
    // Region clipped to [0,3)³: the 3³ sponge starts at the origin, whose
    // center (1,1,1) is a hole.
    assert_eq!(m.len(), 20 + 1);
    assert!(m
        .iter()
        .filter(|(p, _)| p.max_element() < 3)
        .all(|(_, v)| v == Voxel::with_part(2, 4)));
    assert_eq!(m.color(ivec3(7, 7, 7)), 9, "outside the region untouched");

    let mut m = model(8, 8, 8);
    m.set(ivec3(4, 4, 4), Voxel::new(9));
    let opts = GenOptions {
        region: Some(IAabb::new(ivec3(3, 3, 3), ivec3(6, 6, 6))),
        clear: true,
        part: 0,
    };
    let d = generate::generate(&m, &gen, &opts);
    apply_checked(&mut m, &d);
    assert!(!m.is_solid(ivec3(4, 4, 4)), "cleared hole");
    assert_eq!(m.len(), 20);
}
