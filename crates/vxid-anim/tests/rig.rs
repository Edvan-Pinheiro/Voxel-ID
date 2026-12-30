//! Rig, pose and auto-rig tests.

use glam::{ivec3, vec3, Vec3};
use vxid_anim::auto_rig::{auto_rig, contact_graph};
use vxid_anim::pose::{BonePose, Pose};
use vxid_anim::rig::{BoneKind, Rig};
use vxid_core::voxel::{Voxel, VoxelModel};

#[test]
fn add_rename_unique() {
    let mut r = Rig::new();
    let a = r.add_bone("Arm", BoneKind::Part, None, Vec3::ZERO).unwrap();
    let b = r.add_bone("Arm", BoneKind::Part, None, Vec3::ZERO).unwrap();
    assert_eq!(r.get(a).unwrap().name, "Arm");
    assert_eq!(r.get(b).unwrap().name, "Arm.001");
    assert_eq!(r.get(a).unwrap().part, a.0 as u16);
    assert_eq!(r.rename(b, "Arm").unwrap(), "Arm.001");
    assert_eq!(r.rename(b, "Leg").unwrap(), "Leg");
}

#[test]
fn hierarchy_and_cycles() {
    let mut r = Rig::new();
    let root = r
        .add_bone("Body", BoneKind::Helper, None, Vec3::ZERO)
        .unwrap();
    let arm = r
        .add_bone("Arm", BoneKind::Part, Some(root), Vec3::ZERO)
        .unwrap();
    let hand = r
        .add_bone("Hand", BoneKind::Part, Some(arm), Vec3::ZERO)
        .unwrap();
    assert_eq!(r.hierarchy_order(), vec![root, arm, hand]);
    assert_eq!(r.depth(hand), 2);
    assert!(r.set_parent(root, Some(hand)).is_err(), "cycle refused");
    let (_, _, kids) = r.remove_bone(arm).unwrap();
    assert_eq!(kids, vec![hand]);
    assert_eq!(r.get(hand).unwrap().parent, Some(root));
    assert_eq!(r.get(root).unwrap().part, 0, "helpers own no voxels");
}

#[test]
fn rotation_around_pivot() {
    let mut r = Rig::new();
    let arm = r
        .add_bone("Arm", BoneKind::Part, None, vec3(1.0, 0.0, 0.0))
        .unwrap();
    let mut pose = Pose::new();
    pose.set(
        arm,
        BonePose {
            rotation: vec3(0.0, 0.0, 90.0),
            ..BonePose::REST
        },
    );
    let m = r.world_matrices(&pose)[&arm];
    // The pivot does not move.
    assert!((m.transform_point3(vec3(1.0, 0.0, 0.0)) - vec3(1.0, 0.0, 0.0)).length() < 1e-5);
    // A point 1 unit along +X from the pivot rotates to +Y.
    assert!((m.transform_point3(vec3(2.0, 0.0, 0.0)) - vec3(1.0, 1.0, 0.0)).length() < 1e-5);
}

#[test]
fn child_follows_parent() {
    let mut r = Rig::new();
    let a = r.add_bone("A", BoneKind::Part, None, Vec3::ZERO).unwrap();
    let b = r
        .add_bone("B", BoneKind::Part, Some(a), vec3(0.0, 0.0, 5.0))
        .unwrap();
    let mut pose = Pose::new();
    pose.set(
        a,
        BonePose {
            location: vec3(10.0, 0.0, 0.0),
            ..BonePose::REST
        },
    );
    let pivots = r.posed_pivots(&pose);
    assert!((pivots[&b] - vec3(10.0, 0.0, 5.0)).length() < 1e-5);
    let parts = r.part_matrices(&pose);
    assert_eq!(parts.len(), 2);
}

/// A tiny "character": body column (part 0) with an arm (part 1) attached at x = 1.
fn character() -> (VoxelModel, Rig) {
    let mut m = VoxelModel::default();
    for z in 0..4 {
        m.set(ivec3(0, 0, z), Voxel::new(1));
    }
    let mut rig = Rig::new();
    let arm = rig
        .add_bone("Arm", BoneKind::Part, None, Vec3::ZERO)
        .unwrap();
    let part = rig.get(arm).unwrap().part;
    for x in 1..4 {
        m.set(ivec3(x, 0, 3), Voxel::with_part(2, part));
    }
    // A detached part (no contact).
    let floating = rig
        .add_bone("Hat", BoneKind::Part, None, Vec3::ZERO)
        .unwrap();
    let fpart = rig.get(floating).unwrap().part;
    m.set(ivec3(0, 0, 8), Voxel::with_part(3, fpart));
    (m, rig)
}

#[test]
fn contact_graph_and_auto_pivot() {
    let (m, mut rig) = character();
    let g = contact_graph(&m);
    assert_eq!(g.len(), 1);
    let report = auto_rig(&m, &mut rig);
    assert_eq!(report.assignments.len(), 2);
    let arm = rig.find_by_name("Arm").unwrap();
    // Shoulder = shared face between (0,0,3) and (1,0,3) → x = 1, center of the face.
    assert!(
        (arm.pivot - vec3(1.0, 0.5, 3.5)).length() < 1e-5,
        "{:?}",
        arm.pivot
    );
    let hat = rig.find_by_name("Hat").unwrap();
    assert_eq!(hat.parent, None);
    assert!(
        (hat.pivot - vec3(0.5, 0.5, 8.0)).length() < 1e-5,
        "bottom center fallback"
    );
}

#[test]
fn auto_rig_builds_chain() {
    let (mut m, mut rig) = character();
    // Hand attached to the arm end.
    let hand = rig
        .add_bone("Hand", BoneKind::Part, None, Vec3::ZERO)
        .unwrap();
    let hp = rig.get(hand).unwrap().part;
    m.set(ivec3(4, 0, 3), Voxel::with_part(4, hp));
    auto_rig(&m, &mut rig);
    let arm = rig.find_by_name("Arm").unwrap().id;
    assert_eq!(rig.get(hand).unwrap().parent, Some(arm));
}
