//! `.vox` → [`Document`]: scene graph flattening and objects-as-parts.

use super::{
    dict_get, is_hidden, material::material_from_dict, VoxFile, VoxNode, VoxTransformFrame, FMT,
};
use crate::error::{IoError, IoResult};
use crate::options::ImportOptions;
use glam::{IVec3, Mat3, Mat4, Quat, UVec3, Vec3};
use rustc_hash::FxHashSet;
use std::collections::BTreeSet;
use vxid_anim::channel::Channel;
use vxid_anim::easing::Interpolation;
use vxid_anim::fcurve::Keyframe;
use vxid_anim::rig::BoneKind;
use vxid_anim::BoneId;
use vxid_core::math::quat_to_euler_deg;
use vxid_core::palette::Palette;
use vxid_core::voxel::{Voxel, VoxelModel, MAX_DIMENSION};
use vxid_doc::Document;

/// Maximum nesting of the scene graph.
const MAX_DEPTH: usize = 256;
/// Maximum number of node visits (guards against exponential DAG instancing).
const MAX_VISITS: usize = 1 << 20;
/// Maximum number of voxel placements while flattening.
const MAX_PLACEMENTS: u64 = 1 << 28;

/// Integer affine transform `world = m · v + t` (column vectors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Affine {
    m: [[i64; 3]; 3],
    t: [i64; 3],
}

impl Affine {
    const IDENTITY: Affine = Affine {
        m: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
        t: [0, 0, 0],
    };

    fn translation(t: [i64; 3]) -> Self {
        Affine {
            t,
            ..Self::IDENTITY
        }
    }

    fn from_frame(f: &VoxTransformFrame) -> Self {
        let rows = f
            .rotation
            .rows()
            .unwrap_or([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);
        let mut m = [[0i64; 3]; 3];
        // world_j = Σ_i rows[i][j] · v_i  ⇒  m[j][i] = rows[i][j]
        for (i, row) in rows.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                m[j][i] = val as i64;
            }
        }
        let t = f.translation;
        Affine {
            m,
            t: [t.x as i64, t.y as i64, t.z as i64],
        }
    }

    fn rotate(&self, v: [i64; 3]) -> [i64; 3] {
        let mut o = [0i64; 3];
        for (j, out) in o.iter_mut().enumerate() {
            *out = (0..3).fold(0i64, |acc, i| {
                acc.saturating_add(self.m[j][i].saturating_mul(v[i]))
            });
        }
        o
    }

    fn apply(&self, v: [i64; 3]) -> [i64; 3] {
        let r = self.rotate(v);
        [
            r[0].saturating_add(self.t[0]),
            r[1].saturating_add(self.t[1]),
            r[2].saturating_add(self.t[2]),
        ]
    }

    /// `self ∘ child`.
    fn then(&self, child: &Affine) -> Affine {
        let mut m = [[0i64; 3]; 3];
        for (j, row) in m.iter_mut().enumerate() {
            for (i, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| self.m[j][k] * child.m[k][i]).sum();
            }
        }
        Affine {
            m,
            t: self.apply(child.t),
        }
    }

    fn to_mat4(self) -> Mat4 {
        let col = |i: usize| {
            Vec3::new(
                self.m[0][i] as f32,
                self.m[1][i] as f32,
                self.m[2][i] as f32,
            )
        };
        Mat4::from_cols(
            col(0).extend(0.0),
            col(1).extend(0.0),
            col(2).extend(0.0),
            Vec3::new(self.t[0] as f32, self.t[1] as f32, self.t[2] as f32).extend(1.0),
        )
    }
}

fn pick_frame(frames: &[VoxTransformFrame], frame: u32) -> Option<&VoxTransformFrame> {
    frames
        .iter()
        .filter(|f| f.frame <= frame)
        .max_by_key(|f| f.frame)
        .or_else(|| frames.iter().min_by_key(|f| f.frame))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Group,
    Shape { model: usize },
}

#[derive(Debug, Clone)]
struct Item {
    kind: Kind,
    name: Option<String>,
    /// Index of the enclosing group item (objects-as-parts only).
    parent: Option<usize>,
    /// `nTRN` ids from the root down to this item.
    path: Vec<i32>,
    affine: Affine,
}

struct Collector<'a> {
    file: &'a VoxFile,
    opts: &'a ImportOptions,
    items: Vec<Item>,
    visits: usize,
    stack: Vec<i32>,
    hidden_layers: FxHashSet<i32>,
}

impl Collector<'_> {
    fn visit(
        &mut self,
        id: i32,
        affine: Affine,
        parent: Option<usize>,
        path: &mut Vec<i32>,
        name: Option<String>,
    ) -> IoResult<()> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(IoError::limit(FMT, "scene graph too deep"));
        }
        if self.stack.contains(&id) {
            return Err(IoError::invalid(
                FMT,
                format!("cycle in scene graph at node {id}"),
            ));
        }
        self.visits += 1;
        if self.visits > MAX_VISITS {
            return Err(IoError::limit(FMT, "scene graph too large"));
        }
        let Some(node) = self.file.nodes.get(&id) else {
            log::warn!("vox: missing scene node {id}");
            return Ok(());
        };
        self.stack.push(id);
        let res = self.visit_node(id, node, affine, parent, path, name);
        self.stack.pop();
        res
    }

    fn visit_node(
        &mut self,
        id: i32,
        node: &VoxNode,
        affine: Affine,
        parent: Option<usize>,
        path: &mut Vec<i32>,
        name: Option<String>,
    ) -> IoResult<()> {
        let include_hidden = self.opts.vox_include_hidden;
        match node {
            VoxNode::Transform(t) => {
                if !include_hidden
                    && (is_hidden(&t.attributes) || self.hidden_layers.contains(&t.layer))
                {
                    return Ok(());
                }
                let local = pick_frame(&t.frames, self.opts.vox_frame)
                    .map(Affine::from_frame)
                    .unwrap_or(Affine::IDENTITY);
                let a = affine.then(&local);
                let nm = dict_get(&t.attributes, "_name")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
                path.push(id);
                let r = self.visit(t.child, a, parent, path, nm);
                path.pop();
                r
            }
            VoxNode::Group(g) => {
                let is_root = path.len() <= 1;
                let me = if self.opts.vox_objects_as_parts && !is_root {
                    self.items.push(Item {
                        kind: Kind::Group,
                        name,
                        parent,
                        path: path.clone(),
                        affine,
                    });
                    Some(self.items.len() - 1)
                } else {
                    parent
                };
                for &c in &g.children {
                    self.visit(c, affine, me, path, None)?;
                }
                Ok(())
            }
            VoxNode::Shape(s) => {
                let frame = self.opts.vox_frame;
                let pick = s
                    .models
                    .iter()
                    .filter(|m| m.frame <= frame)
                    .max_by_key(|m| m.frame)
                    .or_else(|| s.models.iter().min_by_key(|m| m.frame));
                let Some(m) = pick else { return Ok(()) };
                match usize::try_from(m.model)
                    .ok()
                    .filter(|&i| i < self.file.models.len())
                {
                    Some(model) => {
                        self.items.push(Item {
                            kind: Kind::Shape { model },
                            name,
                            parent,
                            path: path.clone(),
                            affine,
                        });
                    }
                    None => log::warn!("vox: shape {id} references missing model {}", m.model),
                }
                Ok(())
            }
        }
    }
}

fn frame_affine(file: &VoxFile, path: &[i32], frame: u32) -> Affine {
    path.iter()
        .fold(Affine::IDENTITY, |acc, id| match file.nodes.get(id) {
            Some(VoxNode::Transform(t)) => acc.then(
                &pick_frame(&t.frames, frame)
                    .map(Affine::from_frame)
                    .unwrap_or(Affine::IDENTITY),
            ),
            _ => acc,
        })
}

/// Flattens a parsed file into a document.
pub(crate) fn to_document(file: &VoxFile, opts: &ImportOptions) -> IoResult<Document> {
    // 1. Collect shape instances (and groups when building parts).
    let mut col = Collector {
        file,
        opts,
        items: Vec::new(),
        visits: 0,
        stack: Vec::new(),
        hidden_layers: file
            .layers
            .iter()
            .filter(|l| l.hidden())
            .map(|l| l.id)
            .collect(),
    };
    if file.nodes.contains_key(&0) {
        col.visit(0, Affine::IDENTITY, None, &mut Vec::new(), None)?;
    } else {
        // Legacy files without scene graph: every model sits at the origin.
        for (i, m) in file.models.iter().enumerate() {
            let h = [
                (m.size.x / 2) as i64,
                (m.size.y / 2) as i64,
                (m.size.z / 2) as i64,
            ];
            col.items.push(Item {
                kind: Kind::Shape { model: i },
                name: None,
                parent: None,
                path: Vec::new(),
                affine: Affine::translation(h),
            });
        }
    }
    let items = col.items;

    // 2. World bounds of every shape box.
    let half = |s: UVec3| [(s.x / 2) as i64, (s.y / 2) as i64, (s.z / 2) as i64];
    let mut lo = [i64::MAX; 3];
    let mut hi = [i64::MIN; 3];
    for it in &items {
        let Kind::Shape { model } = it.kind else {
            continue;
        };
        let s = file.models[model].size;
        let h = half(s);
        let a = [-h[0], -h[1], -h[2]];
        let b = [
            s.x as i64 - h[0] - 1,
            s.y as i64 - h[1] - 1,
            s.z as i64 - h[2] - 1,
        ];
        for corner in 0..8 {
            let c = [
                if corner & 1 == 0 { a[0] } else { b[0] },
                if corner & 2 == 0 { a[1] } else { b[1] },
                if corner & 4 == 0 { a[2] } else { b[2] },
            ];
            let w = it.affine.apply(c);
            for k in 0..3 {
                lo[k] = lo[k].min(w[k]);
                hi[k] = hi[k].max(w[k]);
            }
        }
    }

    let mut palette = match &file.palette {
        Some(p) => Palette::from_colors(p.clone()),
        None => Palette::magicavoxel_default(),
    };
    for m in &file.materials {
        if let Ok(i) = u8::try_from(m.id) {
            if i != 0 {
                *palette.material_mut(i) = material_from_dict(&m.properties);
            }
        }
    }

    if lo[0] > hi[0] {
        // No visible shape at all.
        let mut doc = Document::new(UVec3::splat(vxid_core::voxel::DEFAULT_DIMENSION));
        doc.palette = palette;
        return Ok(doc);
    }

    let mut size = [0u32; 3];
    for k in 0..3 {
        let span = hi[k].saturating_sub(lo[k]).saturating_add(1);
        if span > MAX_DIMENSION as i64 {
            log::warn!("vox: scene span {span} exceeds {MAX_DIMENSION} on axis {k}, cropping");
        }
        size[k] = span.clamp(1, MAX_DIMENSION as i64) as u32;
    }
    let shift = lo;
    let size = UVec3::from_array(size);
    let model = VoxelModel::new(size).map_err(|e| IoError::invalid(FMT, e.to_string()))?;
    let mut doc = Document::from_model(model, palette);
    let shift_f = Vec3::new(shift[0] as f32, shift[1] as f32, shift[2] as f32);

    // 3. Bones (objects as parts).
    let mut bones: Vec<Option<BoneId>> = vec![None; items.len()];
    if opts.vox_objects_as_parts {
        let (mut groups, mut objects) = (0, 0);
        for (i, it) in items.iter().enumerate() {
            let parent = it.parent.and_then(|p| bones[p]);
            let t = Vec3::new(
                it.affine.t[0] as f32,
                it.affine.t[1] as f32,
                it.affine.t[2] as f32,
            );
            let (kind, pivot, default_name) = match it.kind {
                Kind::Group => {
                    groups += 1;
                    (
                        BoneKind::Helper,
                        t + Vec3::splat(0.5) - shift_f,
                        format!("Group {groups}"),
                    )
                }
                Kind::Shape { model } => {
                    objects += 1;
                    let s = file.models[model].size;
                    let h = half(s);
                    let local = s.as_vec3() * 0.5
                        - Vec3::new(h[0] as f32, h[1] as f32, h[2] as f32)
                        - Vec3::splat(0.5);
                    let m = it.affine.to_mat4();
                    let pivot = m.transform_point3(local) + Vec3::splat(0.5) - shift_f;
                    (BoneKind::Part, pivot, format!("Object {objects}"))
                }
            };
            let name = it.name.clone().unwrap_or(default_name);
            match doc.rig.add_bone(name, kind, parent, pivot) {
                Ok(id) => bones[i] = Some(id),
                Err(e) => {
                    log::warn!(
                        "vox: cannot create more bones ({e}); remaining objects stay static"
                    );
                    break;
                }
            }
        }
    }

    // 4. Voxels.
    let mut placed: u64 = 0;
    let size_i = size.as_ivec3();
    for (i, it) in items.iter().enumerate() {
        let Kind::Shape { model } = it.kind else {
            continue;
        };
        let data = &file.models[model];
        placed += data.voxels.len() as u64;
        if placed > MAX_PLACEMENTS {
            return Err(IoError::limit(FMT, "too many voxels"));
        }
        let part = bones[i].and_then(|b| doc.rig.get(b)).map_or(0, |b| b.part);
        let h = half(data.size);
        for v in &data.voxels {
            if v[3] == 0
                || v[0] as u32 >= data.size.x
                || v[1] as u32 >= data.size.y
                || v[2] as u32 >= data.size.z
            {
                continue;
            }
            let local = [v[0] as i64 - h[0], v[1] as i64 - h[1], v[2] as i64 - h[2]];
            let w = it.affine.apply(local);
            let p = [w[0] - shift[0], w[1] - shift[1], w[2] - shift[2]];
            if (0..3).all(|k| p[k] >= 0 && p[k] < size_i[k] as i64) {
                let pos = IVec3::new(p[0] as i32, p[1] as i32, p[2] as i32);
                doc.model.set(pos, Voxel::with_part(v[3], part));
            }
        }
    }

    // 5. Transform keyframes → animation clip.
    if opts.vox_objects_as_parts && opts.vox_import_animation {
        import_animation(file, opts, &items, &bones, shift_f, &mut doc);
    }
    Ok(doc)
}

fn import_animation(
    file: &VoxFile,
    opts: &ImportOptions,
    items: &[Item],
    bones: &[Option<BoneId>],
    shift: Vec3,
    doc: &mut Document,
) {
    let animated =
        |id: &i32| matches!(file.nodes.get(id), Some(VoxNode::Transform(t)) if t.frames.len() > 1);
    let mut keys: BTreeSet<u32> = BTreeSet::new();
    for it in items {
        for id in it.path.iter().filter(|id| animated(id)) {
            if let Some(VoxNode::Transform(t)) = file.nodes.get(id) {
                keys.extend(t.frames.iter().map(|f| f.frame));
            }
        }
    }
    if keys.len() < 2 {
        return;
    }
    let c = Vec3::splat(0.5) - shift;
    // Rig-space delta of an item at `frame` relative to the imported frame.
    let delta = |it: &Item, frame: u32| -> Mat4 {
        let wf = frame_affine(file, &it.path, frame).to_mat4();
        let w0 = frame_affine(file, &it.path, opts.vox_frame).to_mat4();
        Mat4::from_translation(c) * wf * w0.inverse() * Mat4::from_translation(-c)
    };

    let mut tracks: Vec<(BoneId, Vec<(u32, Vec3, Vec3)>)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let Some(bone_id) = bones[i] else { continue };
        if !it.path.last().is_some_and(animated) {
            continue;
        }
        let Some(pivot) = doc.rig.get(bone_id).map(|b| b.pivot) else {
            continue;
        };
        let parent = it.parent.filter(|&p| bones[p].is_some()).map(|p| &items[p]);
        let mut samples = Vec::new();
        let mut prev = Vec3::ZERO;
        let mut ok = true;
        for &f in &keys {
            let mut local = delta(it, f);
            if let Some(p) = parent {
                local = delta(p, f).inverse() * local;
            }
            let r = Mat3::from_mat4(local);
            if r.determinant() < 0.0 {
                log::warn!("vox: mirrored animation frame cannot be imported as a rotation");
                ok = false;
                break;
            }
            let q = Quat::from_mat3(&r).normalize();
            let mut euler = quat_to_euler_deg(q);
            for k in 0..3 {
                while euler[k] - prev[k] > 180.0 {
                    euler[k] -= 360.0;
                }
                while euler[k] - prev[k] < -180.0 {
                    euler[k] += 360.0;
                }
            }
            prev = euler;
            let loc = local.w_axis.truncate() - pivot + r * pivot;
            samples.push((f, loc, euler));
        }
        if ok {
            tracks.push((bone_id, samples));
        }
    }
    if tracks.is_empty() {
        return;
    }
    let id = doc.library.create_clip("Animation", None);
    let Some(clip) = doc.library.clip_mut(id) else {
        return;
    };
    let first = *keys.first().unwrap_or(&0) as i32;
    let last = *keys.last().unwrap_or(&0) as i32;
    clip.start = first;
    clip.end = last.max(first + 1);
    let key = |f: u32, v: f32| Keyframe::new(f as f32, v).with_interpolation(Interpolation::Linear);
    for (bone, samples) in tracks {
        for (f, loc, rot) in samples {
            for (ch, v) in [
                (Channel::LocX, loc.x),
                (Channel::LocY, loc.y),
                (Channel::LocZ, loc.z),
                (Channel::RotX, rot.x),
                (Channel::RotY, rot.y),
                (Channel::RotZ, rot.z),
            ] {
                clip.insert_keyframe(bone, ch, key(f, v));
            }
        }
    }
}
