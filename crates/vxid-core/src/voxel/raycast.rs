//! Voxel ray casting (Amanatides & Woo, "A Fast Voxel Traversal Algorithm").

use super::VoxelModel;
use crate::math::{Face, IAabb, Ray};
use glam::{IVec3, Vec3};

/// What a picking ray hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// A solid voxel.
    Voxel,
    /// The floor of the editing bounds (virtual voxel at `z = -1`).
    Floor,
}

/// Result of [`raycast`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// The voxel that was hit (for [`HitKind::Floor`], the virtual cell below the floor).
    pub pos: IVec3,
    /// Face of `pos` that the ray entered through.
    pub face: Face,
    /// Ray parameter at the hit.
    pub t: f32,
    /// Kind of hit.
    pub kind: HitKind,
}

impl RayHit {
    /// Cell adjacent to the hit face — where a new voxel would be attached.
    #[inline]
    pub fn adjacent(&self) -> IVec3 {
        self.pos + self.face.normal()
    }
}

/// Casts `ray` (in model voxel space) against the model, then against the floor.
pub fn raycast(model: &VoxelModel, ray: &Ray, max_t: f32) -> Option<RayHit> {
    raycast_voxels(model, ray, max_t).or_else(|| raycast_floor(model.bounds(), ray))
}

/// Intersects the ray with the floor rectangle (`z = 0`) of `bounds`.
pub fn raycast_floor(bounds: IAabb, ray: &Ray) -> Option<RayHit> {
    if ray.dir.z >= 0.0 {
        return None;
    }
    let t = ray.intersect_plane(Vec3::Z, bounds.min.z as f32)?;
    let p = ray.at(t);
    let cell = IVec3::new(p.x.floor() as i32, p.y.floor() as i32, bounds.min.z - 1);
    let inside = cell.x >= bounds.min.x
        && cell.x < bounds.max.x
        && cell.y >= bounds.min.y
        && cell.y < bounds.max.y;
    inside.then_some(RayHit {
        pos: cell,
        face: Face::PosZ,
        t,
        kind: HitKind::Floor,
    })
}

/// Traverses voxels along the ray and returns the first solid one.
pub fn raycast_voxels(model: &VoxelModel, ray: &Ray, max_t: f32) -> Option<RayHit> {
    // Restrict the walk to the union of the editing bounds and the content.
    let mut region = model.bounds();
    if let Some(c) = model.chunk_bounds() {
        region = region.union(&c);
    }
    if region.is_empty() {
        return None;
    }
    let (enter, exit) = ray.intersect_aabb(region.min.as_vec3(), region.max.as_vec3())?;
    let t_start = enter.max(0.0);
    let t_end = exit.min(max_t);
    if t_start > t_end || !t_start.is_finite() || !t_end.is_finite() {
        return None;
    }

    let start = ray.at(t_start + 1e-4);
    let mut cell = start
        .floor()
        .as_ivec3()
        .clamp(region.min, region.max - IVec3::ONE);
    let axis_step = |d: f32| {
        if d > 1e-6 {
            1
        } else if d < -1e-6 {
            -1
        } else {
            0
        }
    };
    let step = IVec3::new(
        axis_step(ray.dir.x),
        axis_step(ray.dir.y),
        axis_step(ray.dir.z),
    );
    if step == IVec3::ZERO {
        return None;
    }
    let axis_delta = |d: f32| {
        if d.abs() > 1e-6 {
            1.0 / d.abs()
        } else {
            f32::INFINITY
        }
    };
    let t_delta = Vec3::new(
        axis_delta(ray.dir.x),
        axis_delta(ray.dir.y),
        axis_delta(ray.dir.z),
    );
    let next_boundary = |c: i32, s: i32| if s > 0 { (c + 1) as f32 } else { c as f32 };
    let mut t_max = Vec3::new(
        axis_t(ray.origin.x, ray.dir.x, next_boundary(cell.x, step.x)).max(t_start),
        axis_t(ray.origin.y, ray.dir.y, next_boundary(cell.y, step.y)).max(t_start),
        axis_t(ray.origin.z, ray.dir.z, next_boundary(cell.z, step.z)).max(t_start),
    );

    // Face through which we entered the first cell.
    let mut face = entry_face_of_box(ray, region, t_start);
    let mut t = t_start;
    for _ in 0..2048 {
        if t > t_end + 1e-4 || !region.contains(cell) {
            return None;
        }
        if model.is_solid(cell) {
            return Some(RayHit {
                pos: cell,
                face,
                t,
                kind: HitKind::Voxel,
            });
        }
        // Advance along the axis with the smallest t_max.
        if t_max.x < t_max.y && t_max.x < t_max.z {
            cell.x += step.x;
            t = t_max.x;
            t_max.x += t_delta.x;
            face = if step.x > 0 { Face::NegX } else { Face::PosX };
        } else if t_max.y < t_max.z {
            cell.y += step.y;
            t = t_max.y;
            t_max.y += t_delta.y;
            face = if step.y > 0 { Face::NegY } else { Face::PosY };
        } else {
            cell.z += step.z;
            t = t_max.z;
            t_max.z += t_delta.z;
            face = if step.z > 0 { Face::NegZ } else { Face::PosZ };
        }
    }
    None
}

#[inline]
fn axis_t(origin: f32, dir: f32, boundary: f32) -> f32 {
    if dir.abs() <= 1e-6 {
        f32::INFINITY
    } else {
        (boundary - origin) / dir
    }
}

/// Which face of `b` the ray enters through at parameter `t`.
fn entry_face_of_box(ray: &Ray, b: IAabb, t: f32) -> Face {
    let p = ray.at(t);
    let min = b.min.as_vec3();
    let max = b.max.as_vec3();
    let candidates = [
        ((p.x - min.x).abs(), Face::NegX),
        ((p.x - max.x).abs(), Face::PosX),
        ((p.y - min.y).abs(), Face::NegY),
        ((p.y - max.y).abs(), Face::PosY),
        ((p.z - min.z).abs(), Face::NegZ),
        ((p.z - max.z).abs(), Face::PosZ),
    ];
    candidates
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|c| c.1)
        .unwrap_or(Face::PosZ)
}

impl VoxelModel {
    /// Conservative bounds covering every allocated chunk (cheap: walks only chunk keys).
    pub fn chunk_bounds(&self) -> Option<IAabb> {
        let mut keys = self.chunk_keys();
        let first = keys.next()?;
        let mut b = IAabb::new(first, first + IVec3::ONE);
        for k in keys {
            b.min = b.min.min(k);
            b.max = b.max.max(k + IVec3::ONE);
        }
        let s = super::CHUNK_SIZE;
        Some(IAabb::new(b.min * s, b.max * s))
    }
}
