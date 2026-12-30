//! Models larger than 256 voxels are split into ≤ 256³ tiles placed with `nTRN` translations.

mod common;
use common::*;
use glam::{IVec3, UVec3};
use vxid_core::voxel::Voxel;
use vxid_doc::Document;
use vxid_io::vox::{parse, VoxNode, VOX_MAX_MODEL_SIZE};
use vxid_io::{export, import, AnimationSelection, ExportOptions, FormatId, ImportOptions};

fn big_doc() -> Document {
    let mut doc = Document::new(UVec3::new(300, 40, 520));
    let s = doc.model.size().as_ivec3();
    let corners = [
        IVec3::ZERO,
        IVec3::new(s.x - 1, 0, 0),
        IVec3::new(0, s.y - 1, 0),
        IVec3::new(0, 0, s.z - 1),
        s - IVec3::ONE,
        IVec3::new(255, 20, 255),
        IVec3::new(256, 20, 256),
        IVec3::new(150, 39, 511),
        IVec3::new(150, 39, 512),
    ];
    for (i, p) in corners.iter().enumerate() {
        doc.model.set(*p, Voxel::new(1 + i as u8));
    }
    // A wall crossing the tile seams.
    for x in 240..270 {
        for z in 500..530.min(s.z) {
            doc.model.set(IVec3::new(x, 5, z), Voxel::new(77));
        }
    }
    doc
}

fn export_vox(doc: &Document) -> Vec<u8> {
    export(
        FormatId::Vox,
        doc,
        &ExportOptions::default().with_animation(AnimationSelection::None),
    )
    .unwrap()
    .remove(0)
    .bytes
}

#[test]
fn tiles_respect_the_256_limit() {
    let doc = big_doc();
    let file = parse(&export_vox(&doc)).unwrap();
    // 300 → 256 + 44, 40 → 40, 520 → 256 + 256 + 8 (2 × 1 × 3 = 6 tiles).
    assert_eq!(file.models.len(), 6);
    let mut sizes: Vec<UVec3> = file.models.iter().map(|m| m.size).collect();
    sizes.sort_by_key(|s| (s.x, s.y, s.z));
    assert!(sizes.iter().all(|s| s.max_element() <= VOX_MAX_MODEL_SIZE));
    assert!(sizes.contains(&UVec3::new(256, 40, 256)));
    assert!(sizes.contains(&UVec3::new(44, 40, 8)));
    let total: u64 = sizes
        .iter()
        .map(|s| s.x as u64 * s.y as u64 * s.z as u64)
        .sum();
    assert_eq!(total, 300 * 40 * 520);
    let shapes = file
        .nodes
        .values()
        .filter(|n| matches!(n, VoxNode::Shape(_)))
        .count();
    assert_eq!(shapes, 6);
    // Every tile has its own named transform.
    let named = file
        .nodes
        .values()
        .filter(|n| matches!(n, VoxNode::Transform(t) if vxid_io::vox::dict_get(&t.attributes, "_name").is_some()))
        .count();
    assert_eq!(named, 6);
}

#[test]
fn split_model_reassembles_exactly() {
    let doc = big_doc();
    let back = import(FormatId::Vox, &export_vox(&doc), &ImportOptions::default()).unwrap();
    assert_eq!(back.model.size(), doc.model.size());
    assert_eq!(voxels(&back), voxels(&doc));
}

#[test]
fn split_tiles_become_parts_when_requested() {
    let doc = big_doc();
    let back = import(
        FormatId::Vox,
        &export_vox(&doc),
        &ImportOptions::default().with_vox_objects_as_parts(true),
    )
    .unwrap();
    assert_eq!(back.rig.len(), 6);
    assert_eq!(voxels(&back), voxels(&doc));
}
