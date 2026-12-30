//! [`Document`] → `.vox`: tiling, scene graph, palette, materials and baked animation.

use super::{
    material::material_to_dict, VoxDict, VoxFile, VoxGroup, VoxLayer, VoxMaterial, VoxModelData,
    VoxNode, VoxRotation, VoxShape, VoxShapeModel, VoxTransform, VoxTransformFrame,
    VOX_MAX_MODEL_SIZE,
};
use crate::anim_util::{clip_frames, live_parts, select_single_clip};
use crate::bake::clip_frame_voxels;
use crate::error::IoResult;
use crate::options::ExportOptions;
use glam::{IVec3, UVec3};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use vxid_core::math::IAabb;
use vxid_core::palette::Material;
use vxid_core::voxel::{ColorIndex, PartId};
use vxid_doc::Document;

/// A named group of voxels, possibly animated (one voxel list per frame).
struct Object {
    name: String,
    bounds: IAabb,
    frames: Vec<Vec<(IVec3, ColorIndex)>>,
}

const TILE: i32 = VOX_MAX_MODEL_SIZE as i32;

pub(crate) fn from_document(doc: &Document, opts: &ExportOptions) -> IoResult<VoxFile> {
    let model_bounds = doc.model.bounds();
    let name = if doc.meta.name.trim().is_empty() {
        "model".to_owned()
    } else {
        doc.meta.name.clone()
    };
    let clip = select_single_clip(doc, opts.animation)?.filter(|_| !doc.rig.is_empty());

    let objects: Vec<Object> = if let Some(clip) = clip {
        // Baked animation: the whole posed model per frame.
        let mut frames = Vec::new();
        let mut bounds = model_bounds;
        for f in clip_frames(clip)? {
            let vox: Vec<(IVec3, ColorIndex)> = clip_frame_voxels(doc, clip, f as f32)
                .into_iter()
                .map(|(p, v)| (p, v.color))
                .collect();
            for (p, _) in &vox {
                bounds.include(*p);
            }
            frames.push(vox);
        }
        vec![Object {
            name,
            bounds,
            frames,
        }]
    } else if opts.vox_parts_as_objects && !doc.rig.is_empty() {
        let live = live_parts(doc);
        let mut groups: BTreeMap<PartId, Vec<(IVec3, ColorIndex)>> = BTreeMap::new();
        for (p, v) in doc.model.iter().filter(|(p, _)| model_bounds.contains(*p)) {
            let part = if live.contains(&v.part) { v.part } else { 0 };
            groups.entry(part).or_default().push((p, v.color));
        }
        let mut objs: Vec<Object> = groups
            .into_iter()
            .map(|(part, vox)| {
                let name = if part == 0 {
                    "Body".to_owned()
                } else {
                    doc.rig
                        .bone_for_part(part)
                        .map_or_else(|| format!("Part {part}"), |b| b.name.clone())
                };
                let mut bounds = IAabb::single(vox[0].0);
                for (p, _) in &vox {
                    bounds.include(*p);
                }
                Object {
                    name,
                    bounds,
                    frames: vec![vox],
                }
            })
            .collect();
        if objs.is_empty() {
            objs.push(Object {
                name,
                bounds: model_bounds,
                frames: vec![Vec::new()],
            });
        }
        objs
    } else {
        let vox = doc
            .model
            .iter()
            .filter(|(p, _)| model_bounds.contains(*p))
            .map(|(p, v)| (p, v.color))
            .collect();
        vec![Object {
            name,
            bounds: model_bounds,
            frames: vec![vox],
        }]
    };

    let mut file = VoxFile::default();
    let center = (doc.model.size() / 2).as_ivec3();
    let mut tile_nodes: Vec<(String, IVec3, Vec<VoxShapeModel>)> = Vec::new();

    for obj in &objects {
        let size = obj.bounds.size().max(IVec3::ONE);
        let tiles = (size + IVec3::splat(TILE - 1)) / TILE;
        let multi = tiles.x * tiles.y * tiles.z > 1;
        let tile_of = |p: IVec3| (p - obj.bounds.min) / TILE;
        let mut models_per_tile: BTreeMap<(i32, i32, i32), Vec<VoxShapeModel>> = BTreeMap::new();
        let mut last: FxHashMap<(i32, i32, i32), Vec<[u8; 4]>> = FxHashMap::default();
        for (fi, frame) in obj.frames.iter().enumerate() {
            let mut buckets: FxHashMap<(i32, i32, i32), Vec<[u8; 4]>> = FxHashMap::default();
            for &(p, c) in frame {
                if !obj.bounds.contains(p) || c == 0 {
                    continue;
                }
                let t = tile_of(p);
                let l = p - obj.bounds.min - t * TILE;
                buckets
                    .entry((t.x, t.y, t.z))
                    .or_default()
                    .push([l.x as u8, l.y as u8, l.z as u8, c]);
            }
            for tz in 0..tiles.z {
                for ty in 0..tiles.y {
                    for tx in 0..tiles.x {
                        let key = (tx, ty, tz);
                        let mut vox = buckets.remove(&key).unwrap_or_default();
                        vox.sort_unstable_by_key(|v| (v[2], v[1], v[0]));
                        if last.get(&key) == Some(&vox) {
                            continue; // unchanged since the previous keyframe
                        }
                        let tmin = obj.bounds.min + IVec3::new(tx, ty, tz) * TILE;
                        let tsize = (obj.bounds.min + size - tmin).min(IVec3::splat(TILE));
                        file.models.push(VoxModelData {
                            size: tsize.as_uvec3(),
                            voxels: vox.clone(),
                        });
                        models_per_tile.entry(key).or_default().push(VoxShapeModel {
                            model: (file.models.len() - 1) as i32,
                            frame: fi as u32,
                        });
                        last.insert(key, vox);
                    }
                }
            }
        }
        for ((tx, ty, tz), models) in models_per_tile {
            let tmin = obj.bounds.min + IVec3::new(tx, ty, tz) * TILE;
            let tsize = (obj.bounds.min + size - tmin).min(IVec3::splat(TILE));
            let translation = tmin + tsize / 2 - center;
            let name = if multi {
                format!("{} [{tx},{ty},{tz}]", obj.name)
            } else {
                obj.name.clone()
            };
            tile_nodes.push((name, translation, models));
        }
    }

    // Scene graph: root nTRN(0) → nGRP(1) → { nTRN(2k) → nSHP(2k+1) }.
    let children: Vec<i32> = (0..tile_nodes.len() as i32).map(|k| 2 + 2 * k).collect();
    file.nodes.insert(
        0,
        VoxNode::Transform(VoxTransform {
            attributes: VoxDict::new(),
            child: 1,
            layer: -1,
            frames: vec![VoxTransformFrame::default()],
        }),
    );
    file.nodes.insert(
        1,
        VoxNode::Group(VoxGroup {
            attributes: VoxDict::new(),
            children: children.clone(),
        }),
    );
    for ((name, translation, models), id) in tile_nodes.into_iter().zip(children) {
        file.nodes.insert(
            id,
            VoxNode::Transform(VoxTransform {
                attributes: vec![("_name".into(), name)],
                child: id + 1,
                layer: 0,
                frames: vec![VoxTransformFrame {
                    frame: 0,
                    rotation: VoxRotation::IDENTITY,
                    translation,
                }],
            }),
        );
        file.nodes.insert(
            id + 1,
            VoxNode::Shape(VoxShape {
                attributes: VoxDict::new(),
                models,
            }),
        );
    }
    file.layers.push(VoxLayer {
        id: 0,
        attributes: vec![("_name".into(), "Voxel-ID".into())],
    });

    file.palette = Some(doc.palette.colors().to_vec());
    let def = Material::default();
    for i in 1..=255u8 {
        let m = doc.palette.material(i);
        if *m != def {
            file.materials.push(VoxMaterial {
                id: i as i32,
                properties: material_to_dict(m),
            });
        }
    }
    debug_assert!(file
        .models
        .iter()
        .all(|m| m.size.cmple(UVec3::splat(VOX_MAX_MODEL_SIZE)).all()));
    Ok(file)
}
