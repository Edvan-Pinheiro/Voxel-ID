//! `.vox` export → import round trips.

mod common;
use common::*;
use glam::{IVec3, UVec3};
use vxid_core::palette::{Material, MaterialKind, Rgba};
use vxid_core::voxel::Voxel;
use vxid_doc::Document;
use vxid_io::vox::{parse, write};
use vxid_io::{export, import, AnimationSelection, ExportOptions, FormatId, ImportOptions};

fn roundtrip(doc: &Document) -> Document {
    let opts = ExportOptions::default().with_animation(AnimationSelection::None);
    let files = export(FormatId::Vox, doc, &opts).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "model.vox");
    import(FormatId::Vox, &files[0].bytes, &ImportOptions::default()).unwrap()
}

#[test]
fn random_model_palette_and_materials_roundtrip() {
    let mut doc = Document::new(UVec3::new(20, 17, 9));
    let mut rng = Rng(0x1234_5678_9abc_def0);
    for _ in 0..600 {
        let p = IVec3::new(
            rng.below(20) as i32,
            rng.below(17) as i32,
            rng.below(9) as i32,
        );
        doc.model.set(p, Voxel::new(1 + rng.below(255) as u8));
    }
    for i in 1..=255u8 {
        doc.palette.set_color(i, Rgba::rgba(i, 255 - i, i / 2, 255));
    }
    *doc.palette.material_mut(3) = Material {
        kind: MaterialKind::Glass,
        transparency: 0.5,
        ior: 1.45,
        roughness: 0.05,
        ..Material::default()
    };
    *doc.palette.material_mut(4) = Material {
        kind: MaterialKind::Emissive,
        emission: 3.5,
        ..Material::default()
    };
    *doc.palette.material_mut(255) = Material {
        kind: MaterialKind::Metal,
        metalness: 1.0,
        roughness: 0.3,
        ..Material::default()
    };
    let back = roundtrip(&doc);
    assert_eq!(back.model, doc.model);
    assert_eq!(back.palette, doc.palette);
}

#[test]
fn odd_sizes_and_empty_documents_keep_their_bounds() {
    for size in [
        UVec3::new(7, 5, 3),
        UVec3::new(1, 1, 1),
        UVec3::new(33, 2, 64),
    ] {
        let mut doc = Document::new(size);
        let back = roundtrip(&doc);
        assert_eq!(back.model.size(), size, "empty {size}");
        assert!(back.model.is_empty());

        doc.model.set(IVec3::ZERO, Voxel::new(9));
        doc.model.set(size.as_ivec3() - IVec3::ONE, Voxel::new(10));
        let back = roundtrip(&doc);
        assert_eq!(back.model, doc.model, "size {size}");
    }
}

#[test]
fn parts_are_flattened_into_the_static_model() {
    let r = rigged_doc();
    let back = roundtrip(&r.doc);
    assert_eq!(voxels(&back), voxels(&r.doc));
    assert!(back.model.iter().all(|(_, v)| v.part == 0));
    assert!(back.rig.is_empty());
}

#[test]
fn raw_layer_roundtrip_is_byte_exact() {
    let r = rigged_doc();
    let files = export(
        FormatId::Vox,
        &r.doc,
        &ExportOptions::default().with_animation(AnimationSelection::None),
    )
    .unwrap();
    let parsed = parse(&files[0].bytes).unwrap();
    assert_eq!(write(&parsed).unwrap(), files[0].bytes);
}

#[test]
fn voxels_outside_bounds_are_cropped() {
    let mut doc = Document::new(UVec3::splat(4));
    doc.model.set(IVec3::new(1, 1, 1), Voxel::new(3));
    doc.model.set(IVec3::new(10, 1, 1), Voxel::new(4)); // outside the editing bounds
    let back = roundtrip(&doc);
    assert_eq!(voxels(&back), vec![(IVec3::new(1, 1, 1), 3)]);
}
