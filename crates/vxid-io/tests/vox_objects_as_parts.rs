//! Importing multi-shape `.vox` files with `vox_objects_as_parts = true`.

mod common;
use common::*;
use glam::{IVec3, Vec3};
use vxid_anim::rig::BoneKind;
use vxid_io::{export, import, AnimationSelection, ExportOptions, FormatId, ImportOptions};

#[test]
fn multi_shape_vox_creates_part_bones_and_assigns_part_ids() {
    // Two shapes under a nested group:
    // root(0) -> group(1) -> [trn(2,"Head") -> shp(3, model 0), trn(4,"SubGrp") -> grp(5) -> [trn(6,"Foot") -> shp(7, model 1)]]
    let bytes = vox_file(
        200,
        &[
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 10], [1, 1, 1, 10]]),
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 20]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2, 4]),
            ntrn(2, &[("_name", "Head")], 3, 0, &[&[("_t", "0 0 4")]]),
            nshp(3, &[(0, None)]),
            ntrn(4, &[("_name", "SubGrp")], 5, 0, &[&[("_t", "4 0 0")]]),
            ngrp(5, &[6]),
            ntrn(6, &[("_name", "Foot")], 7, 0, &[&[("_t", "0 0 0")]]),
            nshp(7, &[(1, None)]),
        ],
    );

    let opts = ImportOptions::default().with_vox_objects_as_parts(true);
    let doc = import(FormatId::Vox, &bytes, &opts).unwrap();

    // Expect 3 bones: "Head" (Part), "SubGrp" (Helper), "Foot" (Part, child of SubGrp).
    assert_eq!(doc.rig.len(), 3);
    let head = doc.rig.find_by_name("Head").expect("Head bone");
    let subgrp = doc.rig.find_by_name("SubGrp").expect("SubGrp helper bone");
    let foot = doc.rig.find_by_name("Foot").expect("Foot bone");

    assert_eq!(head.kind, BoneKind::Part);
    assert_eq!(head.parent, None);
    assert_ne!(head.part, 0);

    assert_eq!(subgrp.kind, BoneKind::Helper);
    assert_eq!(subgrp.parent, None);

    assert_eq!(foot.kind, BoneKind::Part);
    assert_eq!(foot.parent, Some(subgrp.id));
    assert_ne!(foot.part, 0);
    assert_ne!(foot.part, head.part);

    // Check voxel part assignments.
    let head_voxels: Vec<_> = doc.model.iter_part(head.part).collect();
    let foot_voxels: Vec<_> = doc.model.iter_part(foot.part).collect();
    assert_eq!(head_voxels.len(), 2);
    assert!(head_voxels.iter().all(|(_, v)| v.color == 10));
    assert_eq!(foot_voxels.len(), 1);
    assert_eq!(foot_voxels[0].1.color, 20);
}

#[test]
fn export_parts_as_objects_and_reimport_as_parts() {
    let r = rigged_doc();
    let export_opts = ExportOptions::default()
        .with_animation(AnimationSelection::None)
        .with_vox_parts_as_objects(true);
    let files = export(FormatId::Vox, &r.doc, &export_opts).unwrap();

    let import_opts = ImportOptions::default().with_vox_objects_as_parts(true);
    let back = import(FormatId::Vox, &files[0].bytes, &import_opts).unwrap();

    // Per-part objects have tight bounds, so re-importing shifts by the content min.
    let offset = r.doc.model.content_bounds().unwrap().min;
    let shifted: Vec<(IVec3, u8)> = voxels(&back)
        .into_iter()
        .map(|(p, c)| (p + offset, c))
        .collect();
    assert_eq!(shifted, voxels(&r.doc));
    assert!(back.rig.find_by_name("Body").is_some());
    let arm = back.rig.find_by_name("Arm").expect("Arm bone");
    let leg = back.rig.find_by_name("Leg").expect("Leg bone");
    assert_eq!(back.model.iter_part(arm.part).count(), 6);
    assert_eq!(back.model.iter_part(leg.part).count(), 16);
}

#[test]
fn animated_ntrn_keyframes_import_as_clip_when_objects_as_parts_enabled() {
    let bytes = vox_file(
        200,
        &[
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 5]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2]),
            ntrn(
                2,
                &[("_name", "Mover")],
                3,
                0,
                &[
                    &[("_f", "0"), ("_t", "1 1 1")],
                    &[("_f", "6"), ("_t", "5 1 1")],
                ],
            ),
            nshp(3, &[(0, None)]),
        ],
    );

    let opts = ImportOptions::default()
        .with_vox_objects_as_parts(true)
        .with_vox_import_animation(true);
    let doc = import(FormatId::Vox, &bytes, &opts).unwrap();

    let mover = doc.rig.find_by_name("Mover").unwrap().id;
    assert_eq!(doc.library.clips().len(), 1);
    let clip = &doc.library.clips()[0];
    assert_eq!(clip.start, 0);
    assert_eq!(clip.end, 6);
    let pose0 = clip.evaluate_bone(mover, 0.0);
    let pose6 = clip.evaluate_bone(mover, 6.0);
    assert!((pose0.location - Vec3::ZERO).length() < 1e-4);
    assert!((pose6.location - Vec3::new(4.0, 0.0, 0.0)).length() < 1e-4);
    let _ = IVec3::ZERO;
}
