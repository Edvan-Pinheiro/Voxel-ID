//! Math primitives used across Voxel-ID.
//!
//! Re-exports [`glam`] and adds voxel specific helpers: integer bounding boxes,
//! axis / face enums and an affine [`Transform`].

pub use glam::{
    ivec3, uvec3, vec2, vec3, vec4, EulerRot, IVec2, IVec3, Mat3, Mat4, Quat, UVec3, Vec2, Vec3,
    Vec4,
};
use serde::{Deserialize, Serialize};

/// One of the three principal axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis {
    /// X axis (red).
    X,
    /// Y axis (green).
    Y,
    /// Z axis (blue, up).
    Z,
}

impl Axis {
    /// All axes in order.
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// Component index (0, 1 or 2).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Unit integer vector along this axis.
    #[inline]
    pub const fn unit(self) -> IVec3 {
        match self {
            Axis::X => IVec3::X,
            Axis::Y => IVec3::Y,
            Axis::Z => IVec3::Z,
        }
    }

    /// The two other axes `(u, v)` forming a right handed basis with `self`.
    #[inline]
    pub const fn others(self) -> (Axis, Axis) {
        match self {
            Axis::X => (Axis::Y, Axis::Z),
            Axis::Y => (Axis::Z, Axis::X),
            Axis::Z => (Axis::X, Axis::Y),
        }
    }
}

/// One of the six faces of a voxel (cube).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Face {
    /// +X
    PosX = 0,
    /// -X
    NegX = 1,
    /// +Y
    PosY = 2,
    /// -Y
    NegY = 3,
    /// +Z (top)
    PosZ = 4,
    /// -Z (bottom)
    NegZ = 5,
}

impl Face {
    /// All faces, ordered by their `u8` value.
    pub const ALL: [Face; 6] = [
        Face::PosX,
        Face::NegX,
        Face::PosY,
        Face::NegY,
        Face::PosZ,
        Face::NegZ,
    ];

    /// Integer outward normal.
    #[inline]
    pub const fn normal(self) -> IVec3 {
        match self {
            Face::PosX => IVec3::new(1, 0, 0),
            Face::NegX => IVec3::new(-1, 0, 0),
            Face::PosY => IVec3::new(0, 1, 0),
            Face::NegY => IVec3::new(0, -1, 0),
            Face::PosZ => IVec3::new(0, 0, 1),
            Face::NegZ => IVec3::new(0, 0, -1),
        }
    }

    /// Floating-point outward normal.
    #[inline]
    pub const fn normal_vec3(self) -> Vec3 {
        match self {
            Face::PosX => Vec3::new(1.0, 0.0, 0.0),
            Face::NegX => Vec3::new(-1.0, 0.0, 0.0),
            Face::PosY => Vec3::new(0.0, 1.0, 0.0),
            Face::NegY => Vec3::new(0.0, -1.0, 0.0),
            Face::PosZ => Vec3::new(0.0, 0.0, 1.0),
            Face::NegZ => Vec3::new(0.0, 0.0, -1.0),
        }
    }

    /// Axis perpendicular to the face.
    #[inline]
    pub const fn axis(self) -> Axis {
        match self {
            Face::PosX | Face::NegX => Axis::X,
            Face::PosY | Face::NegY => Axis::Y,
            Face::PosZ | Face::NegZ => Axis::Z,
        }
    }

    /// `true` for faces pointing towards the positive direction.
    #[inline]
    pub const fn is_positive(self) -> bool {
        matches!(self, Face::PosX | Face::PosY | Face::PosZ)
    }

    /// Opposite face.
    #[inline]
    pub const fn opposite(self) -> Face {
        match self {
            Face::PosX => Face::NegX,
            Face::NegX => Face::PosX,
            Face::PosY => Face::NegY,
            Face::NegY => Face::PosY,
            Face::PosZ => Face::NegZ,
            Face::NegZ => Face::PosZ,
        }
    }

    /// Builds a face from an integer normal (must be axis aligned & unit).
    pub fn from_normal(n: IVec3) -> Option<Face> {
        Face::ALL.into_iter().find(|f| f.normal() == n)
    }

    /// Converts from the raw `u8` representation.
    pub fn from_u8(v: u8) -> Option<Face> {
        Face::ALL.get(v as usize).copied()
    }
}

/// Inclusive-min / exclusive-max integer axis aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IAabb {
    /// Inclusive minimum corner.
    pub min: IVec3,
    /// Exclusive maximum corner.
    pub max: IVec3,
}

impl IAabb {
    /// Creates a box from inclusive `min` and exclusive `max`.
    #[inline]
    pub const fn new(min: IVec3, max: IVec3) -> Self {
        Self { min, max }
    }

    /// Box spanning `[0, size)`.
    #[inline]
    pub fn from_size(size: UVec3) -> Self {
        Self::new(IVec3::ZERO, size.as_ivec3())
    }

    /// Box containing exactly the two (inclusive) corner voxels.
    #[inline]
    pub fn from_corners(a: IVec3, b: IVec3) -> Self {
        Self::new(a.min(b), a.max(b) + IVec3::ONE)
    }

    /// Box containing a single voxel.
    #[inline]
    pub fn single(p: IVec3) -> Self {
        Self::new(p, p + IVec3::ONE)
    }

    /// Size along each axis (zero when empty).
    #[inline]
    pub fn size(&self) -> IVec3 {
        (self.max - self.min).max(IVec3::ZERO)
    }

    /// Number of voxels inside the box.
    #[inline]
    pub fn volume(&self) -> u64 {
        let s = self.size();
        s.x as u64 * s.y as u64 * s.z as u64
    }

    /// `true` when the box contains no voxel.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.volume() == 0
    }

    /// Point containment test.
    #[inline]
    pub fn contains(&self, p: IVec3) -> bool {
        p.cmpge(self.min).all() && p.cmplt(self.max).all()
    }

    /// Smallest box containing both boxes.
    #[inline]
    pub fn union(&self, o: &IAabb) -> IAabb {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        IAabb::new(self.min.min(o.min), self.max.max(o.max))
    }

    /// Grows the box to include point `p`.
    #[inline]
    pub fn include(&mut self, p: IVec3) {
        *self = self.union(&IAabb::single(p));
    }

    /// Intersection of two boxes (may be empty).
    #[inline]
    pub fn intersect(&self, o: &IAabb) -> IAabb {
        IAabb::new(self.min.max(o.min), self.max.min(o.max))
    }

    /// Geometric center in voxel units.
    #[inline]
    pub fn center(&self) -> Vec3 {
        (self.min.as_vec3() + self.max.as_vec3()) * 0.5
    }

    /// Iterates every voxel coordinate inside the box (x fastest).
    pub fn iter(&self) -> impl Iterator<Item = IVec3> + '_ {
        let (min, max) = (self.min, self.max);
        (min.z..max.z).flat_map(move |z| {
            (min.y..max.y).flat_map(move |y| (min.x..max.x).map(move |x| IVec3::new(x, y, z)))
        })
    }
}

/// Translation / rotation / scale transform (TRS), the same decomposition used
/// by glTF, USD and Blender objects.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Translation.
    pub translation: Vec3,
    /// Rotation quaternion.
    pub rotation: Quat,
    /// Non-uniform scale.
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    /// Identity transform.
    pub const IDENTITY: Transform = Transform {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Pure translation.
    pub fn from_translation(t: Vec3) -> Self {
        Self {
            translation: t,
            ..Self::IDENTITY
        }
    }

    /// Builds a transform from euler angles in **degrees** (XYZ order, like Blender's default).
    pub fn from_euler_deg(translation: Vec3, euler_deg: Vec3, scale: Vec3) -> Self {
        Self {
            translation,
            rotation: euler_deg_to_quat(euler_deg),
            scale,
        }
    }

    /// 4x4 matrix representation.
    #[inline]
    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Decomposes a matrix into TRS.
    pub fn from_mat4(m: &Mat4) -> Self {
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }

    /// Linear interpolation (slerp for rotation).
    pub fn lerp(&self, o: &Transform, t: f32) -> Transform {
        Transform {
            translation: self.translation.lerp(o.translation, t),
            rotation: self.rotation.slerp(o.rotation, t),
            scale: self.scale.lerp(o.scale, t),
        }
    }
}

/// Converts XYZ euler angles in degrees to a quaternion.
///
/// Blender's "XYZ Euler" mode applies X first, then Y, then Z (extrinsic),
/// which corresponds to `Rz * Ry * Rx`.
#[inline]
pub fn euler_deg_to_quat(e: Vec3) -> Quat {
    let r = e * (std::f32::consts::PI / 180.0);
    Quat::from_rotation_z(r.z) * Quat::from_rotation_y(r.y) * Quat::from_rotation_x(r.x)
}

/// Inverse of [`euler_deg_to_quat`].
#[inline]
pub fn quat_to_euler_deg(q: Quat) -> Vec3 {
    let (z, y, x) = q.to_euler(EulerRot::ZYX);
    Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI)
}

/// A ray in 3D space (used for picking).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Origin.
    pub origin: Vec3,
    /// Normalized direction.
    pub dir: Vec3,
}

impl Ray {
    /// Creates a ray, normalizing the direction.
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self {
            origin,
            dir: dir.normalize_or_zero(),
        }
    }

    /// Point at parameter `t`.
    #[inline]
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }

    /// Slab test against a float AABB. Returns `(t_enter, t_exit)`.
    pub fn intersect_aabb(&self, min: Vec3, max: Vec3) -> Option<(f32, f32)> {
        let inv = self.dir.recip();
        let t0 = (min - self.origin) * inv;
        let t1 = (max - self.origin) * inv;
        let tmin = t0.min(t1);
        let tmax = t0.max(t1);
        let enter = tmin.max_element();
        let exit = tmax.min_element();
        (exit >= enter.max(0.0)).then_some((enter, exit))
    }

    /// Intersection with the plane `dot(n, p) = d`. Returns the ray parameter.
    pub fn intersect_plane(&self, n: Vec3, d: f32) -> Option<f32> {
        let denom = n.dot(self.dir);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (d - n.dot(self.origin)) / denom;
        (t >= 0.0).then_some(t)
    }
}
