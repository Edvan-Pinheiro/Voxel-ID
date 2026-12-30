//! Baking animated documents into multi-frame `.vox` models.

mod common;
use common::*;
use glam::{IVec3, UVec3, Vec3};
use vxid_anim::channel::Channel;
use vxid_anim::pose::{BonePose, Pose};
use vxid_anim::rig::BoneKind;
use vxid_core::voxel::Voxel;
use vxid_doc::Document;
use vxid_io::bake::{clip_frame_voxels, pose_voxels};
use vxid_io::vox::{document_to_vox, parse, VoxNode};
use vxid_io::{export, import, AnimationSelection, ExportOptions, FormatId, ImportOptions};

#[test]
fn translating_part_bakes_into_keyframed_vox_models() {
    let mut doc = Document::new(UVec3::new(8, 4, 4));
    doc.model.set(IVec3::new(0, 0, 0), Voxel::new(1)); // static anchor
    let b = doc
        .rig
        .add_bone("Slider", BoneKind::Part, None, Vec3::new(1.5, 0.5, 0.5))
        .unwrap();
    let part = doc.rig.get(b).unwrap().part;
    doc.model
        .set(IVec3::new(1, 0, 0), Voxel::with_part(2, part));

    let clip = doc.library.create_clip("Slide", None);
    {
        let c = doc.library.clip_mut(clip).unwrap();
        c.start = 0;
        c.end = 3;
        c.insert_keyframe(b, Channel::LocX, linear(0.0, 0.0));
        c.insert_keyframe(b, Channel::LocX, linear(3.0, 3.0));
    }
    doc.library.active = Some(clip);

    let opts = ExportOptions::default().with_animation(AnimationSelection::Active);
    let vox = document_to_vox(&doc, &opts).unwrap();
    // 4 distinct frames (x = 1, 2, 3, 4).
    assert_eq!(vox.models.len(), 4);
    let Some(VoxNode::Shape(shape)) = vox.nodes.get(&3) else {
        panic!("expected shape node 3");
    };
    assert_eq!(shape.models.len(), 4);

    let files = export(FormatId::Vox, &doc, &opts).unwrap();
    let parsed = parse(&files[0].bytes).unwrap();
    assert_eq!(parsed.models.len(), 4);

    let c = doc.library.clip(clip).unwrap();
    for f in 0..=3u32 {
        let imported = import(
            FormatId::Vox,
            &files[0].bytes,
            &ImportOptions::default().with_vox_frame(f),
        )
        .unwrap();
        let expected: Vec<(IVec3, u8)> = clip_frame_voxels(&doc, c, f as f32)
            .into_iter()
            .map(|(p, v)| (p, v.color))
            .collect();
        assert_eq!(voxels(&imported), expected, "frame {f}");
    }
}

#[test]
fn identical_consecutive_frames_deduplicate_vox_models() {
    let mut doc = Document::new(UVec3::new(4, 4, 4));
    let b = doc
        .rig
        .add_bone("Block", BoneKind::Part, None, Vec3::new(1.5, 1.5, 1.5))
        .unwrap();
    let part = doc.rig.get(b).unwrap().part;
    doc.model
        .set(IVec3::new(1, 1, 1), Voxel::with_part(5, part));
    let clip = doc.library.create_clip("Hold", None);
    {
        let c = doc.library.clip_mut(clip).unwrap();
        c.start = 0;
        c.end = 4;
        // No motion at all across 5 frames -> only 1 model should be emitted.
        c.insert_keyframe(b, Channel::LocX, linear(0.0, 0.0));
        c.insert_keyframe(b, Channel::LocX, linear(4.0, 0.0));
    }
    doc.library.active = Some(clip);

    let vox = document_to_vox(&doc, &ExportOptions::default()).unwrap();
    assert_eq!(vox.models.len(), 1);
}

#[test]
fn zero_scaled_part_disappears_in_pose_voxels() {
    let r = rigged_doc();
    let mut pose = Pose::default();
    pose.set(
        r.arm,
        BonePose {
            scale: Vec3::ZERO,
            ..BonePose::default()
        },
    );
    let baked = pose_voxels(&r.doc, &pose);
    let arm_part = r.doc.rig.get(r.arm).unwrap().part;
    assert!(baked.iter().all(|(_, v)| v.part != arm_part));
}
