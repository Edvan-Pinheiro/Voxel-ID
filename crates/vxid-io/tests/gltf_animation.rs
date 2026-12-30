//! Exporting `.gltf` with animated bones, clips, and clip groups.

mod common;
use base64::Engine;
use common::*;
use vxid_io::{export, AnimationSelection, ExportOptions, FormatId, IoError};

#[test]
fn gltf_exports_bone_hierarchy_all_clips_and_group_metadata() {
    let r = rigged_doc();
    let opts = ExportOptions::default()
        .with_base_name("robot")
        .with_animation(AnimationSelection::All);
    let files = export(FormatId::Gltf, &r.doc, &opts).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "robot.gltf");

    let json: serde_json::Value = serde_json::from_slice(&files[0].bytes).unwrap();
    let uri = json["buffers"][0]["uri"].as_str().unwrap();
    let b64 = uri
        .strip_prefix("data:application/octet-stream;base64,")
        .unwrap();
    let bin = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .unwrap();
    assert_eq!(
        bin.len(),
        json["buffers"][0]["byteLength"].as_u64().unwrap() as usize
    );

    // Hierarchy: root "Robot" -> ["Arm", "Hips"], and "Hips" -> ["Leg"].
    let root_idx = node_index(&json, "Robot");
    let arm_idx = node_index(&json, "Arm");
    let hips_idx = node_index(&json, "Hips");
    let leg_idx = node_index(&json, "Leg");
    assert_eq!(root_idx, 0);

    let root_children: Vec<usize> = json["nodes"][root_idx]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    assert!(root_children.contains(&arm_idx));
    assert!(root_children.contains(&hips_idx));

    let hips_children: Vec<usize> = json["nodes"][hips_idx]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    assert_eq!(hips_children, vec![leg_idx]);
    // Hips is a helper bone -> no mesh attached.
    assert!(json["nodes"][hips_idx]["mesh"].is_null());
    assert!(json["nodes"][arm_idx]["mesh"].is_number());
    assert!(json["nodes"][leg_idx]["mesh"].is_number());

    // Two animations: "Walk" (in group "Locomotion") and "Idle".
    let anims = json["animations"].as_array().unwrap();
    assert_eq!(anims.len(), 2);

    let walk = anims.iter().find(|a| a["name"] == "Walk").unwrap();
    assert_eq!(walk["extras"]["group"], "Locomotion");
    assert_eq!(walk["extras"]["fps"], 24.0);
    // Walk animates Arm and Leg -> 2 bones × 3 TRS channels = 6 channels & 6 samplers.
    let walk_channels = walk["channels"].as_array().unwrap();
    let walk_samplers = walk["samplers"].as_array().unwrap();
    assert_eq!(walk_channels.len(), 6);
    assert_eq!(walk_samplers.len(), 6);

    // Verify Arm rotation sampler has 9 keyframes (frames 0..=8) and hits 90° at the end.
    let arm_rot_ch = walk_channels
        .iter()
        .find(|c| c["target"]["node"] == arm_idx && c["target"]["path"] == "rotation")
        .unwrap();
    let sampler = &walk_samplers[arm_rot_ch["sampler"].as_u64().unwrap() as usize];
    assert_eq!(sampler["interpolation"], "LINEAR");
    let times = read_floats(&json, &bin, sampler["input"].as_u64().unwrap() as usize);
    assert_eq!(times.len(), 9);
    assert!((times[0] - 0.0).abs() < 1e-6);
    assert!((times[8] - 8.0 / 24.0).abs() < 1e-5);
    let quats = read_floats(&json, &bin, sampler["output"].as_u64().unwrap() as usize);
    assert_eq!(quats.len(), 9 * 4);
    // Frame 0 is identity quaternion (0, 0, 0, 1); frame 8 is 90° rotation -> |w| ≈ cos(45°) ≈ 0.7071.
    assert!((quats[3] - 1.0).abs() < 1e-5);
    assert!((quats[8 * 4 + 3].abs() - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);

    let idle = anims.iter().find(|a| a["name"] == "Idle").unwrap();
    assert!(idle["extras"]["group"].is_null());
    assert_eq!(idle["channels"].as_array().unwrap().len(), 3);
}

#[test]
fn selecting_missing_clip_returns_not_found_error() {
    let r = rigged_doc();
    let opts =
        ExportOptions::default().with_animation(AnimationSelection::Clip(vxid_anim::ClipId(999)));
    let err = export(FormatId::Gltf, &r.doc, &opts).unwrap_err();
    assert!(matches!(err, IoError::NotFound(_)));
}
