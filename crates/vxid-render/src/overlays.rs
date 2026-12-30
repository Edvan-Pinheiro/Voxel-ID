//! Line-list overlay builders (model bounds box, hovered voxel face, bone links, wireframe).
//!
//! All coordinates are in world/model voxel space (`Z` is up) and colors are
//! linear RGBA (`[f32; 4]`) matching [`crate::vertex::LineVertex`].

use glam::{IVec3, UVec3, Vec3};
use vxid_core::math::Face;
use vxid_mesh::Quad;

use crate::vertex::{face_corners, LineVertex};

/// Default inflation offset (in voxel units) applied to hovered face outlines
/// so they never z-fight with the underlying voxel surface.
pub const DEFAULT_HOVER_INFLATE: f32 = 0.015;

/// A visual link between a parent bone pivot and a child bone pivot (or a standalone pivot marker).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneLink {
    /// Start position in world voxel space (parent pivot, or equal to `to` for a root pivot).
    pub from: Vec3,
    /// End position in world voxel space (bone pivot).
    pub to: Vec3,
    /// Linear RGBA color.
    pub color: [f32; 4],
}

impl BoneLink {
    /// Creates a bone link segment between `from` and `to`.
    #[inline]
    pub const fn new(from: Vec3, to: Vec3, color: [f32; 4]) -> Self {
        Self { from, to, color }
    }

    /// Creates a standalone pivot marker at `pivot`.
    #[inline]
    pub const fn pivot(pivot: Vec3, color: [f32; 4]) -> Self {
        Self {
            from: pivot,
            to: pivot,
            color,
        }
    }
}

/// Appends a single line segment `(a, b)` to `out`.
#[inline]
pub fn append_line(out: &mut Vec<LineVertex>, a: Vec3, b: Vec3, color: [f32; 4]) {
    out.push(LineVertex {
        pos: a.to_array(),
        color,
    });
    out.push(LineVertex {
        pos: b.to_array(),
        color,
    });
}

/// Appends the 12 edges (24 [`LineVertex`] items) of an axis-aligned box `[min, max]`.
pub fn append_box_lines(out: &mut Vec<LineVertex>, min: Vec3, max: Vec3, color: [f32; 4]) {
    let c000 = Vec3::new(min.x, min.y, min.z);
    let c100 = Vec3::new(max.x, min.y, min.z);
    let c010 = Vec3::new(min.x, max.y, min.z);
    let c110 = Vec3::new(max.x, max.y, min.z);
    let c001 = Vec3::new(min.x, min.y, max.z);
    let c101 = Vec3::new(max.x, min.y, max.z);
    let c011 = Vec3::new(min.x, max.y, max.z);
    let c111 = Vec3::new(max.x, max.y, max.z);

    // Bottom face (z = min.z)
    append_line(out, c000, c100, color);
    append_line(out, c100, c110, color);
    append_line(out, c110, c010, color);
    append_line(out, c010, c000, color);

    // Top face (z = max.z)
    append_line(out, c001, c101, color);
    append_line(out, c101, c111, color);
    append_line(out, c111, c011, color);
    append_line(out, c011, c001, color);

    // Vertical pillars
    append_line(out, c000, c001, color);
    append_line(out, c100, c101, color);
    append_line(out, c110, c111, color);
    append_line(out, c010, c011, color);
}

/// Builds the 12 edges (24 [`LineVertex`] items) of an axis-aligned box `[min, max]`.
pub fn aabb_lines(min: Vec3, max: Vec3, color: [f32; 4]) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(24);
    append_box_lines(&mut out, min, max, color);
    out
}

/// Builds the 12 edges (24 [`LineVertex`] items) of the `[0, size)` model bounds box.
pub fn bounds_box_lines(size: UVec3, color: [f32; 4]) -> Vec<LineVertex> {
    aabb_lines(Vec3::ZERO, size.as_vec3(), color)
}

/// Appends the 4 perimeter edges (8 [`LineVertex`] items) of a single voxel face,
/// displaced outward by `inflate` along the face normal.
pub fn append_face_outline(
    out: &mut Vec<LineVertex>,
    voxel: IVec3,
    face: Face,
    color: [f32; 4],
    inflate: f32,
) {
    let corners = face_corners(voxel, face);
    let offset = face.normal().as_vec3() * inflate;
    let pts = corners.map(|c| c.as_vec3() + offset);
    for i in 0..4 {
        append_line(out, pts[i], pts[(i + 1) & 3], color);
    }
}

/// Builds the 4 perimeter edges (8 [`LineVertex`] items) of a single voxel face.
pub fn face_outline_lines(
    voxel: IVec3,
    face: Face,
    color: [f32; 4],
    inflate: f32,
) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(8);
    append_face_outline(&mut out, voxel, face, color, inflate);
    out
}

/// Builds the outline of the hovered `(voxel, face)` pair, or an empty vector when `None`.
pub fn hovered_face_lines(hovered: Option<(IVec3, Face)>, color: [f32; 4]) -> Vec<LineVertex> {
    let mut out = Vec::new();
    if let Some((voxel, face)) = hovered {
        append_face_outline(&mut out, voxel, face, color, DEFAULT_HOVER_INFLATE);
    }
    out
}

/// Builds the 12 wireframe edges of a single unit voxel at `voxel`, inflated by `inflate`.
pub fn hovered_voxel_box_lines(voxel: IVec3, color: [f32; 4], inflate: f32) -> Vec<LineVertex> {
    let min = voxel.as_vec3() - Vec3::splat(inflate);
    let max = (voxel + IVec3::ONE).as_vec3() + Vec3::splat(inflate);
    aabb_lines(min, max, color)
}

/// Appends a 3-axis cross marker (6 [`LineVertex`] items) centered at `pivot`.
pub fn append_pivot_cross(out: &mut Vec<LineVertex>, pivot: Vec3, radius: f32, color: [f32; 4]) {
    append_line(
        out,
        pivot - Vec3::X * radius,
        pivot + Vec3::X * radius,
        color,
    );
    append_line(
        out,
        pivot - Vec3::Y * radius,
        pivot + Vec3::Y * radius,
        color,
    );
    append_line(
        out,
        pivot - Vec3::Z * radius,
        pivot + Vec3::Z * radius,
        color,
    );
}

/// Builds a 3-axis cross marker (6 [`LineVertex`] items) centered at `pivot`.
pub fn pivot_cross_lines(pivot: Vec3, radius: f32, color: [f32; 4]) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(6);
    append_pivot_cross(&mut out, pivot, radius, color);
    out
}

/// Appends line segments and pivot crosses for a slice of [`BoneLink`] items.
pub fn append_bone_links(out: &mut Vec<LineVertex>, links: &[BoneLink], pivot_radius: f32) {
    for link in links {
        if link.from.distance_squared(link.to) > 1e-6 {
            append_line(out, link.from, link.to, link.color);
        }
        if pivot_radius > 0.0 {
            append_pivot_cross(out, link.to, pivot_radius, link.color);
        }
    }
}

/// Builds line segments and pivot crosses from `(from, to, color)` tuples.
pub fn bone_link_lines(links: &[(Vec3, Vec3, [f32; 4])]) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(links.len() * 8);
    for &(from, to, color) in links {
        if from.distance_squared(to) > 1e-6 {
            append_line(&mut out, from, to, color);
        }
        append_pivot_cross(&mut out, to, 0.45, color);
    }
    out
}

/// Builds wireframe line segments (4 edges per quad) for a slice of meshed [`Quad`]s.
pub fn wireframe_quad_lines(quads: &[Quad], color: [f32; 4]) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(quads.len() * 8);
    for q in quads {
        let pts = q.corners.map(|c| c.as_vec3());
        for i in 0..4 {
            append_line(&mut out, pts[i], pts[(i + 1) & 3], color);
        }
    }
    out
}

/// Appends the 9 back-facing edges (18 [`LineVertex`] items) of an axis-aligned box `[min, max]`
/// relative to `camera_eye`, omitting the 3 front-most edges that meet at the corner closest to
/// the camera so they never cross in front of the voxel artwork.
pub fn append_box_lines_culled(
    out: &mut Vec<LineVertex>,
    min: Vec3,
    max: Vec3,
    color: [f32; 4],
    camera_eye: Vec3,
) {
    let center = (min + max) * 0.5;
    let front = Vec3::new(
        if camera_eye.x >= center.x {
            max.x
        } else {
            min.x
        },
        if camera_eye.y >= center.y {
            max.y
        } else {
            min.y
        },
        if camera_eye.z >= center.z {
            max.z
        } else {
            min.z
        },
    );
    let is_front = |v: Vec3| (v - front).length_squared() < 1e-4;
    let push_if_back = |out: &mut Vec<LineVertex>, a: Vec3, b: Vec3| {
        if !is_front(a) && !is_front(b) {
            append_line(out, a, b, color);
        }
    };

    let c000 = Vec3::new(min.x, min.y, min.z);
    let c100 = Vec3::new(max.x, min.y, min.z);
    let c010 = Vec3::new(min.x, max.y, min.z);
    let c110 = Vec3::new(max.x, max.y, min.z);
    let c001 = Vec3::new(min.x, min.y, max.z);
    let c101 = Vec3::new(max.x, min.y, max.z);
    let c011 = Vec3::new(min.x, max.y, max.z);
    let c111 = Vec3::new(max.x, max.y, max.z);

    // Bottom face (z = min.z)
    push_if_back(out, c000, c100);
    push_if_back(out, c100, c110);
    push_if_back(out, c110, c010);
    push_if_back(out, c010, c000);

    // Top face (z = max.z)
    push_if_back(out, c001, c101);
    push_if_back(out, c101, c111);
    push_if_back(out, c111, c011);
    push_if_back(out, c011, c001);

    // Vertical pillars
    push_if_back(out, c000, c001);
    push_if_back(out, c100, c101);
    push_if_back(out, c110, c111);
    push_if_back(out, c010, c011);
}

/// Combines the bounds box, hovered face highlight, bone links, and any custom line vertices
/// into one line list buffer.
pub fn build_overlay_lines(
    bounds: Option<(UVec3, [f32; 4])>,
    hovered_face: Option<((IVec3, Face), [f32; 4])>,
    bone_links: &[BoneLink],
    extra_lines: &[LineVertex],
) -> Vec<LineVertex> {
    build_overlay_lines_for_eye(bounds, hovered_face, bone_links, extra_lines, None)
}

/// Combines the bounds box (culling front-facing edges relative to `camera_eye` when provided),
/// hovered face highlight, bone links, and any custom line vertices into one line list buffer.
pub fn build_overlay_lines_for_eye(
    bounds: Option<(UVec3, [f32; 4])>,
    hovered_face: Option<((IVec3, Face), [f32; 4])>,
    bone_links: &[BoneLink],
    extra_lines: &[LineVertex],
    camera_eye: Option<Vec3>,
) -> Vec<LineVertex> {
    let mut out = Vec::with_capacity(32 + bone_links.len() * 8 + extra_lines.len());
    if let Some((size, color)) = bounds {
        if let Some(eye) = camera_eye {
            append_box_lines_culled(&mut out, Vec3::ZERO, size.as_vec3(), color, eye);
        } else {
            append_box_lines(&mut out, Vec3::ZERO, size.as_vec3(), color);
        }
    }
    if let Some(((voxel, face), color)) = hovered_face {
        append_face_outline(&mut out, voxel, face, color, DEFAULT_HOVER_INFLATE);
    }
    append_bone_links(&mut out, bone_links, 0.45);
    out.extend_from_slice(extra_lines);
    out
}
