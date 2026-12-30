//! Helpers shared by the exporters: clip selection and part normalization.

use crate::error::{IoError, IoResult};
use crate::options::AnimationSelection;
use rustc_hash::FxHashSet;
use std::borrow::Cow;
use vxid_anim::clip::AnimationClip;
use vxid_anim::rig::BoneKind;
use vxid_core::voxel::{PartId, Voxel, VoxelModel};
use vxid_doc::Document;

/// Upper bound of sampled frames per clip (guards against absurd ranges).
pub(crate) const MAX_FRAMES: i64 = 100_000;

/// Clips selected for multi-clip formats (glTF).
pub(crate) fn select_clips(
    doc: &Document,
    sel: AnimationSelection,
) -> IoResult<Vec<&AnimationClip>> {
    let lib = &doc.library;
    Ok(match sel {
        AnimationSelection::None => Vec::new(),
        AnimationSelection::All => lib.clips().iter().collect(),
        AnimationSelection::Active => lib
            .active_clip()
            .or_else(|| lib.clips().first())
            .into_iter()
            .collect(),
        AnimationSelection::Clip(id) => {
            vec![lib
                .clip(id)
                .ok_or_else(|| IoError::NotFound(format!("clip {id}")))?]
        }
    })
}

/// Clip selected for single-clip formats (`.vox`, `.usda`).
pub(crate) fn select_single_clip(
    doc: &Document,
    sel: AnimationSelection,
) -> IoResult<Option<&AnimationClip>> {
    let sel = if sel == AnimationSelection::All {
        AnimationSelection::Active
    } else {
        sel
    };
    Ok(select_clips(doc, sel)?.into_iter().next())
}

/// Integer frames of the playback range of a clip (`start..=end`, at least one).
pub(crate) fn clip_frames(clip: &AnimationClip) -> IoResult<std::ops::RangeInclusive<i32>> {
    let end = clip.end.max(clip.start);
    if (end as i64 - clip.start as i64) >= MAX_FRAMES {
        return Err(IoError::limit(
            "animation",
            format!("clip '{}' has too many frames", clip.name),
        ));
    }
    Ok(clip.start..=end)
}

/// Frames per second of a clip, guarded against zero / non-finite values.
pub(crate) fn clip_fps(clip: &AnimationClip) -> f32 {
    if clip.fps.is_finite() && clip.fps > 0.0 {
        clip.fps
    } else {
        24.0
    }
}

/// Parts that are actually animated by the rig: part bones reachable from the
/// hierarchy root (the same bones [`vxid_anim::rig::Rig::part_matrices`] poses).
pub(crate) fn live_parts(doc: &Document) -> FxHashSet<PartId> {
    doc.rig
        .hierarchy_order()
        .into_iter()
        .filter_map(|id| doc.rig.get(id))
        .filter(|b| b.kind == BoneKind::Part && b.part != 0)
        .map(|b| b.part)
        .collect()
}

/// The model where every voxel whose part has no live bone is moved to the
/// static body (part 0). Borrowed when nothing needs to change.
pub(crate) fn normalized_model(doc: &Document) -> Cow<'_, VoxelModel> {
    let live = live_parts(doc);
    let orphan = |p: PartId| p != 0 && !live.contains(&p);
    if !doc.model.iter().any(|(_, v)| orphan(v.part)) {
        return Cow::Borrowed(&doc.model);
    }
    let mut m = doc.model.clone();
    let fix: Vec<_> = m.iter().filter(|(_, v)| orphan(v.part)).collect();
    for (p, v) in fix {
        m.set(p, Voxel::new(v.color));
    }
    Cow::Owned(m)
}
