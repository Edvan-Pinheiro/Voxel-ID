//! Clip, library (groups) and player tests.

use glam::{vec3, Vec3};
use vxid_anim::channel::Channel;
use vxid_anim::library::AnimationLibrary;
use vxid_anim::player::{LoopMode, PlayState, PlaybackTarget, Player};
use vxid_anim::pose::BonePose;
use vxid_anim::rig::{BoneKind, Rig};

#[test]
fn clip_keys_and_evaluation() {
    let mut rig = Rig::new();
    let bone = rig
        .add_bone("Arm", BoneKind::Part, None, Vec3::ZERO)
        .unwrap();
    let mut lib = AnimationLibrary::new();
    let id = lib.create_clip("Wave", None);
    let clip = lib.clip_mut(id).unwrap();
    let rest = BonePose::REST;
    let raised = BonePose {
        rotation: vec3(0.0, 0.0, 90.0),
        ..rest
    };
    clip.key_pose(bone, &rest, 0.0, &[Channel::RotZ]);
    clip.key_pose(bone, &raised, 12.0, &[Channel::RotZ]);
    clip.key_pose(bone, &rest, 24.0, &[Channel::RotZ]);
    assert_eq!(clip.key_frames(None), vec![0.0, 12.0, 24.0]);
    assert!(clip.has_key(bone, 12.0));
    let p = clip.evaluate_bone(bone, 12.0);
    assert!((p.rotation.z - 90.0).abs() < 1e-3);
    assert_eq!(p.scale, Vec3::ONE, "unkeyed channels stay at rest");
    let pose = clip.evaluate(&rig, 6.0);
    let z = pose.get(bone).rotation.z;
    assert!(z > 0.0 && z < 90.0);

    assert_eq!(clip.move_keys(None, 24.0, 30.0), 1);
    assert_eq!(clip.key_frames(None), vec![0.0, 12.0, 30.0]);
    assert_eq!(clip.remove_keys_at(Some(bone), 12.0), 1);
    clip.fit_range_to_keys();
    assert_eq!((clip.start, clip.end), (0, 30));
}

#[test]
fn library_crud_and_groups() {
    let mut lib = AnimationLibrary::new();
    let g = lib.create_group("Locomotion");
    let walk = lib.create_clip("Walk", Some(g));
    let run = lib.create_clip("Run", Some(g));
    let idle = lib.create_clip("Idle", None);
    assert_eq!(lib.clips_in_group(Some(g)).count(), 2);
    assert_eq!(lib.clips_in_group(None).count(), 1);
    assert_eq!(lib.active, Some(idle));

    let dup = lib.duplicate_clip(walk).unwrap();
    assert_eq!(lib.clip(dup).unwrap().name, "Walk.001");
    assert_eq!(lib.rename_clip(dup, "Run").unwrap(), "Run.001");

    assert!(lib.move_clip_to_group(idle, Some(g)));
    let (group, _, affected) = lib.remove_group(g, false).unwrap();
    assert_eq!(group.name, "Locomotion");
    assert_eq!(affected.len(), 4);
    assert!(lib.clips().iter().all(|c| c.group.is_none()));

    let (removed, idx) = lib.remove_clip(run).unwrap();
    assert_eq!(lib.clips().len(), 3);
    lib.restore_clip(removed, idx);
    assert_eq!(lib.clips().len(), 4);
    assert_eq!(lib.clips()[idx].id, run);
}

#[test]
fn player_loop_once_pingpong() {
    let mut lib = AnimationLibrary::new();
    let id = lib.create_clip("A", None);
    {
        let c = lib.clip_mut(id).unwrap();
        c.start = 0;
        c.end = 10;
        c.fps = 10.0;
    }
    let mut p = Player::new();
    p.play(&lib);
    assert_eq!(p.state(), PlayState::Playing);
    p.tick(&lib, 0.5);
    assert!((p.frame - 5.0).abs() < 1e-4);
    p.tick(&lib, 0.7); // 12 → loops to 2
    assert!((p.frame - 2.0).abs() < 1e-3, "{}", p.frame);

    p.loop_mode = LoopMode::Once;
    p.tick(&lib, 5.0);
    assert_eq!(p.frame, 10.0);
    assert_eq!(p.state(), PlayState::Paused);

    p.stop(&lib);
    assert_eq!(p.frame, 0.0);
    p.loop_mode = LoopMode::PingPong;
    p.play(&lib);
    p.tick(&lib, 1.2); // 12 → bounces to 8, now reversing
    assert!((p.frame - 8.0).abs() < 1e-3);
    p.tick(&lib, 0.3);
    assert!((p.frame - 5.0).abs() < 1e-3);
}

#[test]
fn player_group_playlist() {
    let mut lib = AnimationLibrary::new();
    let g = lib.create_group("Combo");
    let a = lib.create_clip("A", Some(g));
    let b = lib.create_clip("B", Some(g));
    for id in [a, b] {
        let c = lib.clip_mut(id).unwrap();
        c.end = 10;
        c.fps = 10.0;
    }
    let mut p = Player::new();
    p.set_target(&lib, PlaybackTarget::Group(g));
    assert_eq!(p.current_clip(), Some(a));
    p.play(&lib);
    p.tick(&lib, 1.1);
    assert_eq!(p.current_clip(), Some(b), "advances to the next clip");
    p.tick(&lib, 1.1);
    assert_eq!(p.current_clip(), Some(a), "wraps around (looping clips)");
}

#[test]
fn player_step_and_seek() {
    let mut lib = AnimationLibrary::new();
    lib.create_clip("A", None);
    let mut p = Player::new();
    p.play(&lib);
    p.step(&lib, 3);
    assert_eq!(p.frame, 3.0);
    assert_eq!(p.state(), PlayState::Paused);
    p.step(&lib, -10);
    assert_eq!(p.frame, 0.0, "clamped to the range");
    p.seek(7.5);
    assert_eq!(p.frame, 7.5);
}
