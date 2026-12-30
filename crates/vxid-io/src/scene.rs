//! Export scene shared by the mesh exporters (glTF, USD, OBJ, PLY).
//!
//! The scene mirrors the rig with **pivot-based nodes**:
//!
//! * node 0 is the root (document) holding the static body mesh;
//! * every bone (in hierarchy order) becomes a node whose rest translation is
//!   `pivot − parent pivot`; its mesh vertices are stored relative to its pivot.
//!
//! With that layout a bone pose `T(pivot)·T(loc)·R·S·T(−pivot)` maps to the
//! node TRS `translation = rest + loc`, `rotation = R`, `scale = S`, which is
//! exactly what glTF / USD animate.

use crate::anim_util::{clip_fps, clip_frames, normalized_model};
use crate::error::IoResult;
use crate::options::{ExportOptions, PivotMode};
use glam::{Quat, Vec3};
use rustc_hash::FxHashMap;
use vxid_anim::clip::AnimationClip;
use vxid_anim::rig::BoneKind;
use vxid_anim::BoneId;
use vxid_core::voxel::VoxelModel;
use vxid_doc::Document;
use vxid_mesh::{mesh_model, MeshOptions, PartFilter, TriMesh};

/// A node of the export scene.
#[derive(Debug, Clone)]
pub(crate) struct SceneNode {
    pub name: String,
    pub bone: Option<BoneId>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Absolute pivot in export voxel space (pivot offset applied; root = 0).
    pub pivot: Vec3,
    /// Rest translation relative to the parent node (voxel units, Z-up).
    pub rest_translation: Vec3,
    /// Mesh with positions relative to `pivot` (voxel units, Z-up).
    pub mesh: Option<TriMesh>,
}

/// The pivot-based node hierarchy of a document.
#[derive(Debug, Clone)]
pub(crate) struct Scene {
    pub nodes: Vec<SceneNode>,
    pub bone_nodes: FxHashMap<BoneId, usize>,
}

pub(crate) fn mesh_options(opts: &ExportOptions) -> MeshOptions {
    MeshOptions {
        ambient_occlusion: opts.bake_ao,
        greedy: opts.greedy,
    }
}

/// Offset added to model coordinates according to [`PivotMode`].
pub(crate) fn pivot_offset(model: &VoxelModel, mode: PivotMode) -> Vec3 {
    match mode {
        PivotMode::Origin => Vec3::ZERO,
        PivotMode::BottomCenter => {
            let b = model.content_bounds().unwrap_or_else(|| model.bounds());
            let c = b.center();
            -Vec3::new(c.x, c.y, b.min.z as f32)
        }
    }
}

fn non_empty(m: TriMesh) -> Option<TriMesh> {
    (!m.is_empty()).then_some(m)
}

impl Scene {
    pub fn build(doc: &Document, opts: &ExportOptions) -> Scene {
        let model = normalized_model(doc);
        let model: &VoxelModel = &model;
        let mopts = mesh_options(opts);
        let offset = pivot_offset(model, opts.pivot);
        let root_name = if doc.meta.name.trim().is_empty() {
            "Model".to_owned()
        } else {
            doc.meta.name.clone()
        };
        let mut body = TriMesh::from_quads(&mesh_model(model, PartFilter::Only(0), mopts));
        body.translate(offset);
        let mut nodes = vec![SceneNode {
            name: root_name,
            bone: None,
            parent: None,
            children: Vec::new(),
            pivot: Vec3::ZERO,
            rest_translation: Vec3::ZERO,
            mesh: non_empty(body),
        }];
        let mut bone_nodes = FxHashMap::default();
        for id in doc.rig.hierarchy_order() {
            let Some(bone) = doc.rig.get(id) else {
                continue;
            };
            let parent = bone
                .parent
                .and_then(|p| bone_nodes.get(&p).copied())
                .unwrap_or(0);
            let pivot = bone.pivot + offset;
            let mesh = if bone.kind == BoneKind::Part && bone.part != 0 {
                let mut m =
                    TriMesh::from_quads(&mesh_model(model, PartFilter::Only(bone.part), mopts));
                m.translate(-bone.pivot);
                non_empty(m)
            } else {
                None
            };
            let index = nodes.len();
            nodes.push(SceneNode {
                name: bone.name.clone(),
                bone: Some(id),
                parent: Some(parent),
                children: Vec::new(),
                pivot,
                rest_translation: pivot - nodes[parent].pivot,
                mesh,
            });
            nodes[parent].children.push(index);
            bone_nodes.insert(id, index);
        }
        Scene { nodes, bone_nodes }
    }
}

/// Per-frame local TRS of one animated node.
#[derive(Debug, Clone)]
pub(crate) struct NodeTrack {
    pub node: usize,
    pub translations: Vec<Vec3>,
    pub rotations: Vec<Quat>,
    pub scales: Vec<Vec3>,
}

/// A clip sampled once per integer frame.
#[derive(Debug, Clone)]
pub(crate) struct SampledClip {
    /// Frame numbers (`start..=end`).
    pub frames: Vec<i32>,
    /// Seconds from the clip start for every frame.
    pub times: Vec<f32>,
    pub tracks: Vec<NodeTrack>,
}

/// Samples the node TRS of every bone animated by `clip`.
pub(crate) fn sample_clip(scene: &Scene, clip: &AnimationClip) -> IoResult<SampledClip> {
    let fps = clip_fps(clip);
    let frames: Vec<i32> = clip_frames(clip)?.collect();
    let times = frames
        .iter()
        .map(|f| (f - clip.start) as f32 / fps)
        .collect();
    let mut tracks = Vec::new();
    for bone in clip.animated_bones() {
        let Some(&node) = scene.bone_nodes.get(&bone) else {
            continue;
        };
        let rest = scene.nodes[node].rest_translation;
        let mut t = NodeTrack {
            node,
            translations: Vec::with_capacity(frames.len()),
            rotations: Vec::with_capacity(frames.len()),
            scales: Vec::with_capacity(frames.len()),
        };
        let mut prev = Quat::IDENTITY;
        for &f in &frames {
            let pose = clip.evaluate_bone(bone, f as f32);
            let mut q = pose.rotation_quat().normalize();
            if q.dot(prev) < 0.0 {
                q = -q; // keep the shortest path for LINEAR (slerp) interpolation
            }
            prev = q;
            t.translations.push(rest + pose.location);
            t.rotations.push(q);
            t.scales.push(pose.scale);
        }
        tracks.push(t);
    }
    Ok(SampledClip {
        frames,
        times,
        tracks,
    })
}

/// Unit / axis conversion from Voxel-ID space (voxels, Z-up) to an output space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Space {
    pub scale: f32,
    pub y_up: bool,
}

impl Space {
    pub fn new(scale: f32, y_up: bool) -> Self {
        Self { scale, y_up }
    }

    /// Axis conversion `(x, y, z) → (x, z, −y)` when Y-up.
    #[inline]
    pub fn axis(&self, v: Vec3) -> Vec3 {
        if self.y_up {
            Vec3::new(v.x, v.z, -v.y)
        } else {
            v
        }
    }

    /// Converts a position / translation (scaled).
    #[inline]
    pub fn point(&self, v: Vec3) -> Vec3 {
        self.axis(v * self.scale)
    }

    /// Converts a direction (not scaled).
    #[inline]
    pub fn dir(&self, v: Vec3) -> Vec3 {
        self.axis(v)
    }

    /// Converts a rotation (`C·q·C⁻¹`).
    #[inline]
    pub fn quat(&self, q: Quat) -> Quat {
        if self.y_up {
            Quat::from_xyzw(q.x, q.z, -q.y, q.w)
        } else {
            q
        }
    }

    /// Converts a non-uniform scale (axis permutation only).
    #[inline]
    pub fn scale3(&self, s: Vec3) -> Vec3 {
        if self.y_up {
            Vec3::new(s.x, s.z, s.y)
        } else {
            s
        }
    }
}
