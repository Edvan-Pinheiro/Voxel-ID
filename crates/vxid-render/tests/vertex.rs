//! Integration tests for [`vxid_render::vertex`], [`vxid_render::uniforms`],
//! [`vxid_render::mesh_cache`], and [`vxid_render::overlays`].

use glam::{IVec3, UVec3, Vec3};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Face;
use vxid_core::voxel::{Voxel, VoxelMask};
use vxid_mesh::Quad;
use vxid_render::mesh_cache::{
    build_preview_from_diff, build_preview_vertices, build_selection_vertices, pack_quads,
    quad_indices, PreviewKind,
};
use vxid_render::overlays::{bone_link_lines, bounds_box_lines, hovered_face_lines};
use vxid_render::uniforms::{
    srgb_to_linear, DrawUniform, FrameUniform, GlobalsUniform, ModelUniform, UNIFORM_ALIGN,
};
use vxid_render::vertex::{
    face_corners, flags, push_face, push_quad, LineVertex, VoxelVertex, INDICES_PER_QUAD,
    VERTICES_PER_QUAD,
};

#[test]
fn voxel_vertex_size_is_12_bytes_and_roundtrips() {
    assert_eq!(std::mem::size_of::<VoxelVertex>(), 12);
    assert_eq!(VoxelVertex::SIZE, 12);
    assert_eq!(VoxelVertex::layout().array_stride, 12);

    let pos = IVec3::new(-12, 34, 512);
    let v = VoxelVertex::new(pos, Face::NegY, 199, 2, flags::RESERVED);
    assert_eq!(v.position(), pos);
    assert_eq!(v.face(), Face::NegY);
    assert_eq!(v.color(), 199);
    assert_eq!(v.ao(), 2);
    assert_eq!(v.flags(), flags::RESERVED);

    // AO values > 3 are clamped to 3.
    let v_clamped = VoxelVertex::new(IVec3::ZERO, Face::PosZ, 1, 9, flags::NONE);
    assert_eq!(v_clamped.ao(), 3);
}

#[test]
fn line_vertex_size_and_layout() {
    assert_eq!(std::mem::size_of::<LineVertex>(), 28);
    assert_eq!(LineVertex::layout().array_stride, 28);

    let lv = LineVertex {
        pos: [1.0, 2.0, 3.0],
        color: [0.2, 0.4, 0.6, 1.0],
    };
    assert_eq!(lv.pos, [1.0, 2.0, 3.0]);
    assert_eq!(lv.color[3], 1.0);
}

#[test]
fn uniforms_are_256_byte_aligned() {
    assert_eq!(UNIFORM_ALIGN, 256);
    assert_eq!(std::mem::size_of::<FrameUniform>(), 256);
    assert_eq!(std::mem::size_of::<GlobalsUniform>(), 256);
    assert_eq!(std::mem::size_of::<DrawUniform>(), 256);
    assert_eq!(std::mem::size_of::<ModelUniform>(), 256);

    assert!((srgb_to_linear(0.0) - 0.0).abs() < 1e-6);
    assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    assert!(srgb_to_linear(0.5) < 0.5 && srgb_to_linear(0.5) > 0.2);
}

#[test]
fn quad_packing_handles_normal_and_flipped_ao_diagonals() {
    let corners = face_corners(IVec3::new(3, 4, 5), Face::PosZ);

    // Non-flipped diagonal: ao[0] + ao[2] >= ao[1] + ao[3]
    let q_normal = Quad {
        face: Face::PosZ,
        color: 42,
        corners,
        ao: [3, 1, 3, 1],
    };
    assert!(!q_normal.flip_diagonal());
    let mut verts = Vec::new();
    push_quad(&mut verts, &q_normal, flags::NONE);
    assert_eq!(verts.len(), VERTICES_PER_QUAD);
    for (i, c) in corners.iter().enumerate() {
        assert_eq!(verts[i].position(), *c);
        assert_eq!(verts[i].color(), 42);
        assert_eq!(verts[i].face(), Face::PosZ);
    }

    // Flipped diagonal: ao[0] + ao[2] < ao[1] + ao[3] -> rotated by 1 corner
    let q_flipped = Quad {
        face: Face::PosZ,
        color: 77,
        corners,
        ao: [0, 3, 0, 3],
    };
    assert!(q_flipped.flip_diagonal());
    verts.clear();
    push_quad(&mut verts, &q_flipped, flags::NONE);
    assert_eq!(verts[0].position(), corners[1]);
    assert_eq!(verts[1].position(), corners[2]);
    assert_eq!(verts[2].position(), corners[3]);
    assert_eq!(verts[3].position(), corners[0]);

    let (packed_v, packed_i) = pack_quads(&[q_normal, q_flipped], flags::NONE);
    assert_eq!(packed_v.len(), 2 * VERTICES_PER_QUAD);
    assert_eq!(packed_i.len(), 2 * INDICES_PER_QUAD);
    assert_eq!(packed_i, vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    assert_eq!(quad_indices(1), vec![0, 1, 2, 0, 2, 3]);
}

#[test]
fn push_face_and_shell_culling_for_selection_and_preview() {
    let mut single_face = Vec::new();
    push_face(&mut single_face, IVec3::ZERO, Face::PosX, 5, flags::NONE);
    assert_eq!(single_face.len(), 4);

    // Two adjacent selected voxels share one internal face -> 10 outer faces (40 vertices).
    let mut mask = VoxelMask::new();
    mask.insert(IVec3::new(0, 0, 0));
    mask.insert(IVec3::new(1, 0, 0));
    let sel = build_selection_vertices(&mask, None);
    assert_eq!(sel[&0].len(), 10 * VERTICES_PER_QUAD);

    // Two adjacent preview voxels also cull the shared face -> 10 outer faces (40 vertices).
    let prev = build_preview_vertices(&[(IVec3::new(0, 0, 0), 3), (IVec3::new(0, 1, 0), 3)]);
    assert_eq!(prev.len(), 10 * VERTICES_PER_QUAD);

    // Diff preview kind detection.
    let mut diff = VoxelDiff::new();
    diff.record_raw(IVec3::ZERO, Voxel::new(2), Voxel::EMPTY);
    let (kind, erase_verts) = build_preview_from_diff(&diff).expect("non-empty diff");
    assert_eq!(kind, PreviewKind::Erase);
    assert_eq!(erase_verts.len(), 6 * VERTICES_PER_QUAD);
}

#[test]
fn overlay_line_builders_emit_expected_vertex_counts() {
    let bounds = bounds_box_lines(UVec3::new(16, 16, 16), [1.0; 4]);
    assert_eq!(bounds.len(), 24, "12 box edges = 24 line vertices");

    let hover_none = hovered_face_lines(None, [1.0; 4]);
    assert!(hover_none.is_empty());

    let hover_some = hovered_face_lines(Some((IVec3::new(2, 3, 4), Face::PosZ)), [1.0; 4]);
    assert_eq!(hover_some.len(), 8, "4 quad edges = 8 line vertices");

    let bones = bone_link_lines(&[(Vec3::ZERO, Vec3::new(0.0, 0.0, 8.0), [1.0; 4])]);
    assert_eq!(
        bones.len(),
        8,
        "1 link segment (2) + 3-axis cross (6) = 8 vertices"
    );
}
