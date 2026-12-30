//! Shared helpers for the integration tests (documents, raw `.vox` builders, GLB parsing).
#![allow(dead_code)]

use glam::{IVec3, UVec3, Vec3};
use vxid_anim::channel::Channel;
use vxid_anim::easing::Interpolation;
use vxid_anim::fcurve::Keyframe;
use vxid_anim::rig::BoneKind;
use vxid_anim::{BoneId, ClipId, GroupId};
use vxid_core::palette::{Material, MaterialKind, Rgba};
use vxid_core::voxel::Voxel;
use vxid_doc::Document;

/// A small rigged robot: static body, an arm (part), a hips helper and a leg (part, child of hips).
pub struct Rigged {
    pub doc: Document,
    pub arm: BoneId,
    pub hips: BoneId,
    pub leg: BoneId,
    pub walk: ClipId,
    pub idle: ClipId,
    pub locomotion: GroupId,
}

pub fn fill(doc: &mut Document, min: IVec3, max: IVec3, color: u8, part: u16) {
    for z in min.z..max.z {
        for y in min.y..max.y {
            for x in min.x..max.x {
                doc.model
                    .set(IVec3::new(x, y, z), Voxel::with_part(color, part));
            }
        }
    }
}

pub fn linear(frame: f32, value: f32) -> Keyframe {
    Keyframe::new(frame, value).with_interpolation(Interpolation::Linear)
}

pub fn rigged_doc() -> Rigged {
    let mut doc = Document::new(UVec3::new(16, 16, 16));
    doc.meta.name = "Robot".into();
    doc.meta.notes = "test robot".into();
    // Static body.
    fill(&mut doc, IVec3::new(6, 6, 4), IVec3::new(10, 10, 10), 10, 0);
    // Arm.
    let arm = doc
        .rig
        .add_bone("Arm", BoneKind::Part, None, Vec3::new(10.0, 8.0, 8.5))
        .unwrap();
    let arm_part = doc.rig.get(arm).unwrap().part;
    fill(
        &mut doc,
        IVec3::new(10, 7, 8),
        IVec3::new(13, 9, 9),
        20,
        arm_part,
    );
    // Hips helper + leg.
    let hips = doc
        .rig
        .add_bone("Hips", BoneKind::Helper, None, Vec3::new(8.0, 8.0, 4.0))
        .unwrap();
    let leg = doc
        .rig
        .add_bone("Leg", BoneKind::Part, Some(hips), Vec3::new(8.0, 8.0, 4.0))
        .unwrap();
    let leg_part = doc.rig.get(leg).unwrap().part;
    fill(
        &mut doc,
        IVec3::new(7, 7, 0),
        IVec3::new(9, 9, 4),
        30,
        leg_part,
    );

    // Palette tweaks.
    doc.palette.set_color(10, Rgba::rgb(200, 40, 40));
    doc.palette.set_color(20, Rgba::rgb(40, 200, 40));
    doc.palette.set_color(30, Rgba::rgb(40, 40, 200));
    *doc.palette.material_mut(20) = Material {
        kind: MaterialKind::Metal,
        metalness: 0.75,
        roughness: 0.2,
        ..Material::default()
    };

    // Clips.
    let locomotion = doc.library.create_group("Locomotion");
    let walk = doc.library.create_clip("Walk", Some(locomotion));
    {
        let c = doc.library.clip_mut(walk).unwrap();
        c.start = 0;
        c.end = 8;
        c.fps = 24.0;
        c.insert_keyframe(arm, Channel::RotY, linear(0.0, 0.0));
        c.insert_keyframe(arm, Channel::RotY, linear(8.0, 90.0));
        c.insert_keyframe(leg, Channel::RotX, linear(0.0, 0.0));
        c.insert_keyframe(leg, Channel::RotX, linear(4.0, 30.0));
        c.insert_keyframe(leg, Channel::RotX, linear(8.0, 0.0));
    }
    let idle = doc.library.create_clip("Idle", None);
    {
        let c = doc.library.clip_mut(idle).unwrap();
        c.start = 0;
        c.end = 12;
        c.fps = 12.0;
        c.insert_keyframe(hips, Channel::LocZ, linear(0.0, 0.0));
        c.insert_keyframe(hips, Channel::LocZ, linear(6.0, 1.0));
        c.insert_keyframe(hips, Channel::LocZ, linear(12.0, 0.0));
        c.insert_keyframe(hips, Channel::ScaleZ, linear(6.0, 1.1));
    }
    doc.library.active = Some(walk);
    Rigged {
        doc,
        arm,
        hips,
        leg,
        walk,
        idle,
        locomotion,
    }
}

/// A document with a single voxel.
pub fn single_voxel_doc(pos: IVec3, color: u8) -> Document {
    let mut doc = Document::new(UVec3::splat(4));
    doc.model.set(pos, Voxel::new(color));
    doc
}

/// Deterministic pseudo random generator (xorshift).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Sorted list of `(position, color)` of a document.
pub fn voxels(doc: &Document) -> Vec<(IVec3, u8)> {
    let mut v: Vec<(IVec3, u8)> = doc.model.iter().map(|(p, v)| (p, v.color)).collect();
    v.sort_by_key(|(p, _)| (p.z, p.y, p.x));
    v
}

// ------------------------------------------------------------- raw .vox bytes

pub fn vox_string(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as i32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

pub fn vox_dict(pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(pairs.len() as i32).to_le_bytes());
    for (k, v) in pairs {
        vox_string(&mut out, k);
        vox_string(&mut out, v);
    }
    out
}

pub fn i32s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn chunk(id: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(id);
    out.extend_from_slice(&(content.len() as i32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(content);
    out
}

pub fn vox_file(version: u32, children: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = children.concat();
    let mut out = Vec::new();
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&(body.len() as i32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

pub fn size_chunk(x: i32, y: i32, z: i32) -> Vec<u8> {
    chunk(b"SIZE", &i32s(&[x, y, z]))
}

pub fn xyzi_chunk(voxels: &[[u8; 4]]) -> Vec<u8> {
    let mut c = (voxels.len() as i32).to_le_bytes().to_vec();
    for v in voxels {
        c.extend_from_slice(v);
    }
    chunk(b"XYZI", &c)
}

/// `nTRN` with one frame per `(frame_attrs)` entry.
pub fn ntrn(
    id: i32,
    attrs: &[(&str, &str)],
    child: i32,
    layer: i32,
    frames: &[&[(&str, &str)]],
) -> Vec<u8> {
    let mut c = i32s(&[id]);
    c.extend(vox_dict(attrs));
    c.extend(i32s(&[child, -1, layer, frames.len() as i32]));
    for f in frames {
        c.extend(vox_dict(f));
    }
    chunk(b"nTRN", &c)
}

pub fn ngrp(id: i32, children: &[i32]) -> Vec<u8> {
    let mut c = i32s(&[id]);
    c.extend(vox_dict(&[]));
    c.extend(i32s(&[children.len() as i32]));
    c.extend(i32s(children));
    chunk(b"nGRP", &c)
}

/// `nSHP` with `(model, frame)` pairs (`frame = None` → no `_f`).
pub fn nshp(id: i32, models: &[(i32, Option<u32>)]) -> Vec<u8> {
    let mut c = i32s(&[id]);
    c.extend(vox_dict(&[]));
    c.extend(i32s(&[models.len() as i32]));
    for (m, f) in models {
        c.extend(i32s(&[*m]));
        match f {
            Some(f) => c.extend(vox_dict(&[("_f", &f.to_string())])),
            None => c.extend(vox_dict(&[])),
        }
    }
    chunk(b"nSHP", &c)
}

// ------------------------------------------------------------------- GLB

pub struct Glb {
    pub json: serde_json::Value,
    pub bin: Vec<u8>,
    pub json_chunk_len: usize,
}

pub fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

pub fn parse_glb(bytes: &[u8]) -> Glb {
    assert_eq!(&bytes[0..4], b"glTF");
    assert_eq!(u32_at(bytes, 4), 2);
    assert_eq!(u32_at(bytes, 8) as usize, bytes.len());
    let jlen = u32_at(bytes, 12) as usize;
    assert_eq!(u32_at(bytes, 16), 0x4E4F534A);
    let js = &bytes[20..20 + jlen];
    let json: serde_json::Value = serde_json::from_slice(js).expect("valid JSON chunk");
    let mut bin = Vec::new();
    let rest = 20 + jlen;
    if rest < bytes.len() {
        let blen = u32_at(bytes, rest) as usize;
        assert_eq!(u32_at(bytes, rest + 4), 0x004E4942);
        bin = bytes[rest + 8..rest + 8 + blen].to_vec();
        assert_eq!(rest + 8 + blen, bytes.len());
    }
    Glb {
        json,
        bin,
        json_chunk_len: jlen,
    }
}

/// Reads the float components of an accessor.
pub fn read_floats(json: &serde_json::Value, bin: &[u8], accessor: usize) -> Vec<f32> {
    let a = &json["accessors"][accessor];
    assert_eq!(a["componentType"], 5126);
    let comps = match a["type"].as_str().unwrap() {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        t => panic!("unexpected type {t}"),
    };
    let count = a["count"].as_u64().unwrap() as usize;
    let view = &json["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
    let off = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    (0..count * comps)
        .map(|i| f32::from_le_bytes(bin[off + i * 4..off + i * 4 + 4].try_into().unwrap()))
        .collect()
}

pub fn read_u32s(json: &serde_json::Value, bin: &[u8], accessor: usize) -> Vec<u32> {
    let a = &json["accessors"][accessor];
    assert_eq!(a["componentType"], 5125);
    let count = a["count"].as_u64().unwrap() as usize;
    let view = &json["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
    let off = view["byteOffset"].as_u64().unwrap_or(0) as usize;
    (0..count).map(|i| u32_at(bin, off + i * 4)).collect()
}

pub fn node_index(json: &serde_json::Value, name: &str) -> usize {
    json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|n| n["name"] == name)
        .unwrap_or_else(|| panic!("node {name} not found"))
}
