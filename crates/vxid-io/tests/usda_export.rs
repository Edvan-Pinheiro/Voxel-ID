//! OpenUSD ASCII (`.usda`) export verification: stage header, Xform hierarchy, Mesh prims, timeSamples.

mod common;
use common::*;
use vxid_io::usd::export_usda;
use vxid_io::{export, AnimationSelection, ExportOptions, FormatId};

#[test]
fn usda_contains_stage_metadata_hierarchy_meshes_and_time_samples() {
    let r = rigged_doc();
    let opts = ExportOptions::default()
        .with_base_name("robot")
        .with_voxel_size(0.25)
        .with_animation(AnimationSelection::Active);
    let files = export(FormatId::Usda, &r.doc, &opts).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "robot.usda");
    let text = String::from_utf8(files[0].bytes.clone()).unwrap();

    // Header & stage metadata.
    assert!(text.starts_with("#usda 1.0\n(\n"));
    assert!(text.contains("defaultPrim = \"Robot\""));
    assert!(text.contains("metersPerUnit = 0.25"));
    assert!(text.contains("upAxis = \"Z\""));
    assert!(text.contains("timeCodesPerSecond = 24"));
    assert!(text.contains("framesPerSecond = 24"));
    assert!(text.contains("startTimeCode = 0"));
    assert!(text.contains("endTimeCode = 8"));

    // Xform hierarchy & Mesh prims.
    assert!(text.contains("def Xform \"Robot\""));
    assert!(text.contains("def Mesh \"Body\""));
    assert!(text.contains("def Xform \"Arm\""));
    assert!(text.contains("def Xform \"Hips\""));
    assert!(text.contains("def Xform \"Leg\""));
    assert!(text.contains("def Mesh \"Mesh\""));
    assert!(text.contains("int[] faceVertexCounts = [4,"));
    assert!(text.contains("color3f[] primvars:displayColor = ["));
    assert!(text.contains("interpolation = \"uniform\""));

    // Animated timeSamples on Arm and Leg.
    assert!(text.contains("float3 xformOp:translate.timeSamples = { 0:"));
    assert!(text.contains("quatf xformOp:orient.timeSamples = { 0: (1, 0, 0, 0)"));
    assert!(text.contains("float3 xformOp:scale.timeSamples = { 0: (1, 1, 1)"));
    assert!(text.contains("uniform token[] xformOpOrder = [\"xformOp:translate\", \"xformOp:orient\", \"xformOp:scale\"]"));
}

#[test]
fn usda_with_baked_ao_switches_display_color_to_vertex_interpolation() {
    let r = rigged_doc();
    let opts = ExportOptions::default()
        .with_animation(AnimationSelection::None)
        .with_bake_ao(true);
    let text = export_usda(&r.doc, &opts).unwrap();
    assert!(!text.contains("timeSamples"));
    assert!(text.contains("interpolation = \"vertex\""));
}
