//! `.vox` reader against hand-built bytes following the public specification.

mod common;
use common::*;
use glam::{IVec3, UVec3};
use vxid_core::palette::{MaterialKind, Palette, Rgba};
use vxid_io::vox::{parse, VoxNode, VoxRotation};
use vxid_io::{import, FormatId, ImportOptions};

fn opts() -> ImportOptions {
    ImportOptions::default()
}

#[test]
fn minimal_legacy_file_uses_default_palette() {
    let bytes = vox_file(
        150,
        &[
            size_chunk(2, 3, 4),
            xyzi_chunk(&[[0, 0, 0, 1], [1, 2, 3, 79], [1, 0, 2, 255]]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    assert_eq!(doc.model.size(), UVec3::new(2, 3, 4));
    assert_eq!(doc.model.len(), 3);
    assert_eq!(doc.model.get(IVec3::new(0, 0, 0)).color, 1);
    assert_eq!(doc.model.get(IVec3::new(1, 2, 3)).color, 79);
    assert_eq!(doc.model.get(IVec3::new(1, 0, 2)).color, 255);
    assert_eq!(doc.palette, Palette::magicavoxel_default());
    assert!(doc.rig.is_empty());
}

#[test]
fn rgba_chunk_is_shifted_by_one() {
    let mut rgba = vec![0u8; 1024];
    rgba[0..4].copy_from_slice(&[255, 0, 0, 255]); // rgba[0] → index 1
    rgba[4..8].copy_from_slice(&[0, 255, 0, 255]); // rgba[1] → index 2
    rgba[254 * 4..255 * 4].copy_from_slice(&[1, 2, 3, 255]); // rgba[254] → index 255
    rgba[255 * 4..].copy_from_slice(&[9, 9, 9, 255]); // unused slot
    let bytes = vox_file(
        150,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 2]]),
            chunk(b"RGBA", &rgba),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    assert_eq!(doc.palette.color(0), Rgba::rgba(0, 0, 0, 0));
    assert_eq!(doc.palette.color(1), Rgba::rgb(255, 0, 0));
    assert_eq!(doc.palette.color(2), Rgba::rgb(0, 255, 0));
    assert_eq!(doc.palette.color(255), Rgba::rgb(1, 2, 3));
}

#[test]
fn unknown_and_legacy_chunks_are_skipped() {
    let bytes = vox_file(
        150,
        &[
            chunk(b"PACK", &i32s(&[1])),
            chunk(b"ABCD", b"some unknown payload"),
            size_chunk(1, 1, 1),
            chunk(b"MATT", &[0u8; 16]),
            xyzi_chunk(&[[0, 0, 0, 5]]),
            chunk(b"ZZZZ", &[]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    assert_eq!(doc.model.len(), 1);
    assert_eq!(doc.model.get(IVec3::ZERO).color, 5);
}

#[test]
fn extension_chunks_are_parsed() {
    let mut matl = i32s(&[7]);
    matl.extend(vox_dict(&[
        ("_type", "_metal"),
        ("_metal", "0.5"),
        ("_rough", "0.25"),
    ]));
    let mut glass = i32s(&[8]);
    glass.extend(vox_dict(&[
        ("_type", "_glass"),
        ("_trans", "0.4"),
        ("_ior", "0.5"),
    ]));
    let mut emit = i32s(&[9]);
    emit.extend(vox_dict(&[("_type", "_emit"), ("_emit", "0.8")]));
    let mut layr = i32s(&[0]);
    layr.extend(vox_dict(&[("_name", "Base")]));
    layr.extend(i32s(&[-1]));
    let robj = vox_dict(&[("_type", "_bloom"), ("_mix", "0.5")]);
    let mut rcam = i32s(&[0]);
    rcam.extend(vox_dict(&[("_mode", "pers"), ("_fov", "45")]));
    let mut note = i32s(&[2]);
    vox_string(&mut note, "skin");
    vox_string(&mut note, "metal");
    let imap: Vec<u8> = (0..=255u8).collect();

    let bytes = vox_file(
        200,
        &[
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 7], [1, 1, 1, 8]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2]),
            ntrn(
                2,
                &[("_name", "Thing")],
                3,
                0,
                &[&[("_t", "-3 4 5"), ("_r", "4")]],
            ),
            nshp(3, &[(0, None)]),
            chunk(b"LAYR", &layr),
            chunk(b"MATL", &matl),
            chunk(b"MATL", &glass),
            chunk(b"MATL", &emit),
            chunk(b"rOBJ", &robj),
            chunk(b"rCAM", &rcam),
            chunk(b"NOTE", &note),
            chunk(b"IMAP", &imap),
        ],
    );
    let file = parse(&bytes).unwrap();
    assert_eq!(file.version, 200);
    assert_eq!(file.models.len(), 1);
    assert_eq!(file.nodes.len(), 4);
    match &file.nodes[&2] {
        VoxNode::Transform(t) => {
            assert_eq!(t.child, 3);
            assert_eq!(t.layer, 0);
            assert_eq!(t.frames[0].translation, IVec3::new(-3, 4, 5));
            assert_eq!(t.frames[0].rotation, VoxRotation::IDENTITY);
            assert_eq!(
                vxid_io::vox::dict_get(&t.attributes, "_name"),
                Some("Thing")
            );
        }
        n => panic!("unexpected node {n:?}"),
    }
    assert!(matches!(&file.nodes[&1], VoxNode::Group(g) if g.children == vec![2]));
    assert!(matches!(&file.nodes[&3], VoxNode::Shape(s) if s.models[0].model == 0));
    assert_eq!(file.layers.len(), 1);
    assert_eq!(file.render_objects.len(), 1);
    assert_eq!(file.cameras.len(), 1);
    assert_eq!(
        file.color_names,
        vec!["skin".to_string(), "metal".to_string()]
    );
    assert_eq!(file.index_map.as_ref().map(Vec::len), Some(256));

    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    let m7 = doc.palette.material(7);
    assert_eq!(m7.kind, MaterialKind::Metal);
    assert_eq!(m7.metalness, 0.5);
    assert_eq!(m7.roughness, 0.25);
    let m8 = doc.palette.material(8);
    assert_eq!(m8.kind, MaterialKind::Glass);
    assert_eq!(m8.transparency, 0.4);
    assert!((m8.ior - 1.5).abs() < 1e-6);
    assert_eq!(doc.palette.material(9).kind, MaterialKind::Emissive);
    assert!((doc.palette.material(9).emission - 0.8).abs() < 1e-6);
    // Model placed by the scene graph keeps its shape.
    assert_eq!(doc.model.size(), UVec3::new(2, 2, 2));
    assert_eq!(doc.model.get(IVec3::new(0, 0, 0)).color, 7);
    assert_eq!(doc.model.get(IVec3::new(1, 1, 1)).color, 8);
}

#[test]
fn hidden_nodes_and_layers() {
    let mut hidden_layer = i32s(&[1]);
    hidden_layer.extend(vox_dict(&[("_hidden", "1")]));
    hidden_layer.extend(i32s(&[-1]));
    let bytes = vox_file(
        200,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 2]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 3]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2, 4, 6]),
            ntrn(2, &[], 3, 0, &[&[("_t", "0 0 0")]]),
            nshp(3, &[(0, None)]),
            ntrn(4, &[("_hidden", "1")], 5, 0, &[&[("_t", "2 0 0")]]),
            nshp(5, &[(1, None)]),
            ntrn(6, &[], 7, 1, &[&[("_t", "4 0 0")]]),
            nshp(7, &[(2, None)]),
            chunk(b"LAYR", &hidden_layer),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    assert_eq!(voxels(&doc), vec![(IVec3::ZERO, 1)]);

    let all = import(FormatId::Vox, &bytes, &opts().with_vox_include_hidden(true)).unwrap();
    assert_eq!(
        voxels(&all),
        vec![
            (IVec3::new(0, 0, 0), 1),
            (IVec3::new(2, 0, 0), 2),
            (IVec3::new(4, 0, 0), 3)
        ]
    );
}

#[test]
fn zero_color_and_out_of_range_voxels_are_ignored() {
    let bytes = vox_file(
        150,
        &[
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 0], [5, 0, 0, 3], [1, 1, 1, 4]]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &opts()).unwrap();
    assert_eq!(voxels(&doc), vec![(IVec3::new(1, 1, 1), 4)]);
}
