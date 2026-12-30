//! Built-in startup scene (`10×10×10` voxel cube) and the 6 rigged, keyframe-animated
//! Voxel-ID example models (`Bot-01`, `Paladin`, `Ignis`, `AeroPod`, `Arachno-X`, `AetherCore`).

use glam::{IVec3, UVec3, Vec3};
use serde::{Deserialize, Serialize};
use vxid_anim::channel::Channel;
use vxid_anim::rig::BoneKind;
use vxid_core::palette::{Material, MaterialKind, Palette, Rgba};
use vxid_core::voxel::{PartId, Voxel, VoxelModel};
use vxid_doc::{Document, DocumentMeta};
use vxid_widgets::Icon;

/// Catalog of built-in rigged & keyframe-animated example models shown in the Examples panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExampleModel {
    /// Humanoid cyber robot (`"Bot-01"`) with 6 bones and `Walk` / `Wave` animations.
    CyberBot,
    /// Armored knight (`"Paladin"`) with sword & shield, 6 bones, and `Slash` / `Guard` animations.
    PaladinKnight,
    /// Winged voxel dragon (`"Ignis"`) with 6 bones and `Fly` / `Roar` animations.
    WingedDragon,
    /// Twin-turbine sci-fi hovercraft (`"AeroPod"`) with 5 bones and `Hover` / `Roll` animations.
    HoverCraft,
    /// Quadruped spider mech (`"Arachno-X"`) with turret, 6 bones, and `March` / `Scan` animations.
    MechSpider,
    /// Levitating crystal obelisk (`"AetherCore"`) with rotating rings, 5 bones, and `Pulse` / `Orbit` animations.
    CrystalTotem,
}

impl ExampleModel {
    /// All 6 built-in example models in display order.
    pub const ALL: [ExampleModel; 6] = [
        ExampleModel::CyberBot,
        ExampleModel::PaladinKnight,
        ExampleModel::WingedDragon,
        ExampleModel::HoverCraft,
        ExampleModel::MechSpider,
        ExampleModel::CrystalTotem,
    ];

    /// Display name of the example model.
    pub const fn name(self) -> &'static str {
        match self {
            ExampleModel::CyberBot => "Bot-01",
            ExampleModel::PaladinKnight => "Paladin",
            ExampleModel::WingedDragon => "Ignis",
            ExampleModel::HoverCraft => "AeroPod",
            ExampleModel::MechSpider => "Arachno-X",
            ExampleModel::CrystalTotem => "AetherCore",
        }
    }

    /// Short summary badge (bone count & clip names).
    pub const fn summary(self) -> &'static str {
        match self {
            ExampleModel::CyberBot => "6 Bones · Walk / Wave",
            ExampleModel::PaladinKnight => "6 Bones · Slash / Guard",
            ExampleModel::WingedDragon => "6 Bones · Fly / Roar",
            ExampleModel::HoverCraft => "5 Bones · Hover / Roll",
            ExampleModel::MechSpider => "6 Bones · March / Scan",
            ExampleModel::CrystalTotem => "5 Bones · Pulse / Orbit",
        }
    }

    /// Vector icon representing the example model.
    pub const fn icon(self) -> Icon {
        match self {
            ExampleModel::CyberBot => Icon::WorkspaceAnimate,
            ExampleModel::PaladinKnight => Icon::Bone,
            ExampleModel::WingedDragon => Icon::MagicWand,
            ExampleModel::HoverCraft => Icon::Move,
            ExampleModel::MechSpider => Icon::AutoRig,
            ExampleModel::CrystalTotem => Icon::WorkspaceRender,
        }
    }
}

/// Builds the clean startup document: a `10×10×10` voxel cube centered inside a `24×24×24` working volume.
pub fn build_default_cube_document() -> Document {
    let size = UVec3::new(10, 10, 10);
    let mut model = VoxelModel::new(size).expect("valid startup dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    // Fill a clean 10×10×10 voxel cube with shaded Cobalt Blue (#5) so 3D lighting and face contrast read clearly
    for z in 0..10 {
        for y in 0..10 {
            for x in 0..10 {
                let is_edge = (x == 0 || x == 9) && (y == 0 || y == 9) && (z == 0 || z == 9);
                let col = if is_edge { 1 } else { 5 };
                model.set(IVec3::new(x, y, z), Voxel::new(col));
            }
        }
    }

    let mut doc = Document::from_model(model, palette);
    doc.meta = DocumentMeta {
        name: "Cube-10x10x10".into(),
        notes: "Default 10x10x10 startup voxel cube.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };
    doc.notify_all();
    doc
}

/// Builds any of the 6 rigged & animated example models.
pub fn build_example_document(kind: ExampleModel) -> Document {
    match kind {
        ExampleModel::CyberBot => build_demo_document(),
        ExampleModel::PaladinKnight => build_paladin_document(),
        ExampleModel::WingedDragon => build_dragon_document(),
        ExampleModel::HoverCraft => build_hovercraft_document(),
        ExampleModel::MechSpider => build_spider_document(),
        ExampleModel::CrystalTotem => build_totem_document(),
    }
}

fn configure_studio_palette(palette: &mut Palette) {
    // 1: Brushed Silver / Titanium
    palette.set_color(1, Rgba::rgb(228, 235, 245));
    *palette.material_mut(1) = Material {
        kind: MaterialKind::Metal,
        roughness: 0.30,
        metalness: 0.65,
        ..Material::default()
    };

    // 2: Dark Gunmetal
    palette.set_color(2, Rgba::rgb(58, 66, 82));
    *palette.material_mut(2) = Material {
        kind: MaterialKind::Metal,
        roughness: 0.40,
        metalness: 0.80,
        ..Material::default()
    };

    // 3: Voxel-ID Cyan Glow
    palette.set_color(3, Rgba::rgb(56, 217, 245));
    *palette.material_mut(3) = Material {
        kind: MaterialKind::Emissive,
        roughness: 0.18,
        emission: 0.85,
        ..Material::default()
    };

    // 4: Voxel-ID Orange Glow
    palette.set_color(4, Rgba::rgb(255, 154, 46));
    *palette.material_mut(4) = Material {
        kind: MaterialKind::Emissive,
        roughness: 0.20,
        emission: 0.80,
        ..Material::default()
    };

    // 5: Cobalt Armor Blue
    palette.set_color(5, Rgba::rgb(78, 128, 208));
    *palette.material_mut(5) = Material {
        kind: MaterialKind::Metal,
        roughness: 0.35,
        metalness: 0.55,
        ..Material::default()
    };

    // 6: Royal Gold
    palette.set_color(6, Rgba::rgb(245, 198, 68));
    *palette.material_mut(6) = Material {
        kind: MaterialKind::Metal,
        roughness: 0.22,
        metalness: 0.90,
        ..Material::default()
    };

    // 7: Crimson Plume / Dragon Scale
    palette.set_color(7, Rgba::rgb(220, 58, 68));
    *palette.material_mut(7) = Material {
        kind: MaterialKind::Diffuse,
        roughness: 0.45,
        metalness: 0.15,
        ..Material::default()
    };

    // 8: Translucent Cyan Glass
    palette.set_color(8, Rgba::rgb(120, 230, 255));
    *palette.material_mut(8) = Material {
        kind: MaterialKind::Glass,
        roughness: 0.10,
        transparency: 0.55,
        ior: 1.45,
        ..Material::default()
    };
}

fn fill_box(model: &mut VoxelModel, min: IVec3, max: IVec3, color: u8, part: PartId) {
    for z in min.z..max.z {
        for y in min.y..max.y {
            for x in min.x..max.x {
                model.set(IVec3::new(x, y, z), Voxel::with_part(color, part));
            }
        }
    }
}

/// Builds the `"Bot-01"` humanoid robot demo document.
pub fn build_demo_document() -> Document {
    let size = UVec3::new(32, 32, 32);
    let mut model = VoxelModel::new(size).expect("valid demo dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "Bot-01".into(),
        notes: "Built-in rigged voxel character with Walk and Wave animations.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let body_id = doc
        .rig
        .add_bone("Body", BoneKind::Part, None, Vec3::new(16.0, 16.0, 8.0))
        .expect("add Body bone");
    let head_id = doc
        .rig
        .add_bone(
            "Head",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(16.0, 16.0, 16.0),
        )
        .expect("add Head bone");
    let left_arm_id = doc
        .rig
        .add_bone(
            "LeftArm",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(11.0, 16.0, 15.0),
        )
        .expect("add LeftArm bone");
    let right_arm_id = doc
        .rig
        .add_bone(
            "RightArm",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(21.0, 16.0, 15.0),
        )
        .expect("add RightArm bone");
    let left_leg_id = doc
        .rig
        .add_bone(
            "LeftLeg",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(13.5, 16.0, 8.0),
        )
        .expect("add LeftLeg bone");
    let right_leg_id = doc
        .rig
        .add_bone(
            "RightLeg",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(18.5, 16.0, 8.0),
        )
        .expect("add RightLeg bone");

    let body_part = doc.rig.get(body_id).map_or(1, |b| b.part);
    let head_part = doc.rig.get(head_id).map_or(2, |b| b.part);
    let left_arm_part = doc.rig.get(left_arm_id).map_or(3, |b| b.part);
    let right_arm_part = doc.rig.get(right_arm_id).map_or(4, |b| b.part);
    let left_leg_part = doc.rig.get(left_leg_id).map_or(5, |b| b.part);
    let right_leg_part = doc.rig.get(right_leg_id).map_or(6, |b| b.part);

    // Left & right legs (z = 0..8)
    fill_box(
        &mut model,
        IVec3::new(12, 14, 0),
        IVec3::new(15, 18, 8),
        2,
        left_leg_part,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 13, 0),
        IVec3::new(15, 18, 2),
        5,
        left_leg_part,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 14, 0),
        IVec3::new(20, 18, 8),
        2,
        right_leg_part,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 13, 0),
        IVec3::new(20, 18, 2),
        5,
        right_leg_part,
    );

    // Body / torso (z = 8..16)
    fill_box(
        &mut model,
        IVec3::new(11, 13, 8),
        IVec3::new(21, 19, 16),
        1,
        body_part,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 13, 8),
        IVec3::new(20, 19, 10),
        5,
        body_part,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 13, 11),
        IVec3::new(18, 14, 14),
        4,
        body_part,
    );

    // Left & right arms (z = 9..16)
    fill_box(
        &mut model,
        IVec3::new(8, 14, 9),
        IVec3::new(11, 18, 16),
        5,
        left_arm_part,
    );
    fill_box(
        &mut model,
        IVec3::new(8, 14, 9),
        IVec3::new(11, 18, 11),
        2,
        left_arm_part,
    );
    fill_box(
        &mut model,
        IVec3::new(21, 14, 9),
        IVec3::new(24, 18, 16),
        5,
        right_arm_part,
    );
    fill_box(
        &mut model,
        IVec3::new(21, 14, 9),
        IVec3::new(24, 18, 11),
        2,
        right_arm_part,
    );

    // Head (z = 16..24) + antenna
    fill_box(
        &mut model,
        IVec3::new(11, 12, 16),
        IVec3::new(21, 20, 24),
        1,
        head_part,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 12, 18),
        IVec3::new(20, 13, 21),
        2,
        head_part,
    );
    fill_box(
        &mut model,
        IVec3::new(13, 12, 19),
        IVec3::new(15, 13, 20),
        3,
        head_part,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 12, 19),
        IVec3::new(19, 13, 20),
        3,
        head_part,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 15, 24),
        IVec3::new(17, 17, 26),
        2,
        head_part,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 15, 26),
        IVec3::new(17, 17, 27),
        4,
        head_part,
    );

    doc.model = model;

    let group_id = doc.library.create_group("Locomotion");

    let walk_id = doc.library.create_clip("Walk", Some(group_id));
    if let Some(clip) = doc.library.clip_mut(walk_id) {
        clip.start = 0;
        clip.end = 24;
        clip.fps = 24.0;
        clip.looping = true;

        for &(frame, swing, bob, nod) in &[
            (0.0, 28.0_f32, 0.0_f32, 0.0_f32),
            (6.0, 0.0, 0.6, -4.0),
            (12.0, -28.0, 0.0, 0.0),
            (18.0, 0.0, 0.6, -4.0),
            (24.0, 28.0, 0.0, 0.0),
        ] {
            clip.insert_key(left_leg_id, Channel::RotX, frame, swing);
            clip.insert_key(right_leg_id, Channel::RotX, frame, -swing);
            clip.insert_key(left_arm_id, Channel::RotX, frame, -swing * 0.75);
            clip.insert_key(right_arm_id, Channel::RotX, frame, swing * 0.75);
            clip.insert_key(body_id, Channel::LocZ, frame, bob);
            clip.insert_key(head_id, Channel::RotX, frame, nod);
        }
    }

    let wave_id = doc.library.create_clip("Wave", Some(group_id));
    if let Some(clip) = doc.library.clip_mut(wave_id) {
        clip.start = 0;
        clip.end = 36;
        clip.fps = 24.0;
        clip.looping = true;

        for &(frame, arm_pitch, arm_roll, head_tilt) in &[
            (0.0, 0.0_f32, 0.0_f32, 0.0_f32),
            (8.0, 145.0, -22.0, 8.0),
            (14.0, 145.0, 22.0, 10.0),
            (20.0, 145.0, -22.0, 8.0),
            (26.0, 145.0, 22.0, 10.0),
            (36.0, 0.0, 0.0, 0.0),
        ] {
            clip.insert_key(right_arm_id, Channel::RotX, frame, arm_pitch);
            clip.insert_key(right_arm_id, Channel::RotY, frame, arm_roll);
            clip.insert_key(head_id, Channel::RotY, frame, head_tilt);
        }
    }

    doc.library.active = Some(walk_id);
    doc.notify_all();
    doc
}

/// 2. Armored Knight (`"Paladin"`) with runeblade, shield, plumed helm, and `Slash` / `Guard` clips.
fn build_paladin_document() -> Document {
    let size = UVec3::new(32, 32, 32);
    let mut model = VoxelModel::new(size).expect("valid dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "Paladin".into(),
        notes: "Armored knight with glowing runeblade and shield.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let torso_id = doc
        .rig
        .add_bone("Torso", BoneKind::Part, None, Vec3::new(16.0, 16.0, 8.0))
        .unwrap();
    let helm_id = doc
        .rig
        .add_bone(
            "Helm",
            BoneKind::Part,
            Some(torso_id),
            Vec3::new(16.0, 16.0, 17.0),
        )
        .unwrap();
    let sword_arm_id = doc
        .rig
        .add_bone(
            "SwordArm",
            BoneKind::Part,
            Some(torso_id),
            Vec3::new(10.0, 16.0, 15.0),
        )
        .unwrap();
    let shield_arm_id = doc
        .rig
        .add_bone(
            "ShieldArm",
            BoneKind::Part,
            Some(torso_id),
            Vec3::new(22.0, 16.0, 15.0),
        )
        .unwrap();
    let left_leg_id = doc
        .rig
        .add_bone(
            "LeftGreave",
            BoneKind::Part,
            Some(torso_id),
            Vec3::new(13.5, 16.0, 8.0),
        )
        .unwrap();
    let right_leg_id = doc
        .rig
        .add_bone(
            "RightGreave",
            BoneKind::Part,
            Some(torso_id),
            Vec3::new(18.5, 16.0, 8.0),
        )
        .unwrap();

    let p_torso = doc.rig.get(torso_id).unwrap().part;
    let p_helm = doc.rig.get(helm_id).unwrap().part;
    let p_sword = doc.rig.get(sword_arm_id).unwrap().part;
    let p_shield = doc.rig.get(shield_arm_id).unwrap().part;
    let p_lleg = doc.rig.get(left_leg_id).unwrap().part;
    let p_rleg = doc.rig.get(right_leg_id).unwrap().part;

    // Greaves
    fill_box(
        &mut model,
        IVec3::new(12, 14, 0),
        IVec3::new(15, 18, 8),
        1,
        p_lleg,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 13, 0),
        IVec3::new(15, 18, 2),
        6,
        p_lleg,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 14, 0),
        IVec3::new(20, 18, 8),
        1,
        p_rleg,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 13, 0),
        IVec3::new(20, 18, 2),
        6,
        p_rleg,
    );

    // Cuirass + Gold belt + Cape
    fill_box(
        &mut model,
        IVec3::new(11, 13, 8),
        IVec3::new(21, 19, 17),
        1,
        p_torso,
    );
    fill_box(
        &mut model,
        IVec3::new(11, 13, 8),
        IVec3::new(21, 19, 10),
        6,
        p_torso,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 12, 11),
        IVec3::new(18, 13, 15),
        6,
        p_torso,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 19, 4),
        IVec3::new(20, 21, 16),
        7,
        p_torso,
    );

    // Helm + Gold visor cross + Crimson plume
    fill_box(
        &mut model,
        IVec3::new(12, 12, 17),
        IVec3::new(20, 20, 24),
        1,
        p_helm,
    );
    fill_box(
        &mut model,
        IVec3::new(13, 11, 19),
        IVec3::new(19, 12, 21),
        6,
        p_helm,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 11, 20),
        IVec3::new(18, 12, 21),
        3,
        p_helm,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 14, 24),
        IVec3::new(17, 21, 28),
        7,
        p_helm,
    );

    // Sword Arm + Glowing Runeblade
    fill_box(
        &mut model,
        IVec3::new(8, 14, 10),
        IVec3::new(11, 18, 17),
        1,
        p_sword,
    );
    fill_box(
        &mut model,
        IVec3::new(7, 14, 14),
        IVec3::new(11, 18, 17),
        6,
        p_sword,
    );
    fill_box(
        &mut model,
        IVec3::new(8, 6, 10),
        IVec3::new(10, 14, 12),
        6,
        p_sword,
    ); // hilt
    fill_box(
        &mut model,
        IVec3::new(8, 8, 12),
        IVec3::new(10, 10, 28),
        3,
        p_sword,
    ); // cyan blade

    // Shield Arm + Tower Shield
    fill_box(
        &mut model,
        IVec3::new(21, 14, 10),
        IVec3::new(24, 18, 17),
        1,
        p_shield,
    );
    fill_box(
        &mut model,
        IVec3::new(24, 11, 7),
        IVec3::new(26, 19, 19),
        5,
        p_shield,
    );
    fill_box(
        &mut model,
        IVec3::new(25, 13, 10),
        IVec3::new(27, 17, 16),
        6,
        p_shield,
    );

    doc.model = model;
    let grp = doc.library.create_group("Combat");

    let slash = doc.library.create_clip("Slash", Some(grp));
    if let Some(c) = doc.library.clip_mut(slash) {
        c.start = 0;
        c.end = 24;
        for &(f, sword_rx, torso_rz, shield_rx) in &[
            (0.0, 0.0_f32, 0.0_f32, 0.0_f32),
            (7.0, -55.0, -18.0, 20.0),
            (13.0, 85.0, 22.0, -15.0),
            (24.0, 0.0, 0.0, 0.0),
        ] {
            c.insert_key(sword_arm_id, Channel::RotX, f, sword_rx);
            c.insert_key(torso_id, Channel::RotZ, f, torso_rz);
            c.insert_key(shield_arm_id, Channel::RotX, f, shield_rx);
        }
    }

    let guard = doc.library.create_clip("Guard", Some(grp));
    if let Some(c) = doc.library.clip_mut(guard) {
        c.start = 0;
        c.end = 30;
        for &(f, sh_ry, helm_rx) in &[
            (0.0, 0.0_f32, 0.0_f32),
            (12.0, -35.0, 8.0),
            (30.0, 0.0, 0.0),
        ] {
            c.insert_key(shield_arm_id, Channel::RotY, f, sh_ry);
            c.insert_key(helm_id, Channel::RotX, f, helm_rx);
        }
    }

    doc.library.active = Some(slash);
    doc.notify_all();
    doc
}

/// 3. Winged Dragon (`"Ignis"`) with articulated wings, tail, head, and `Fly` / `Roar` clips.
fn build_dragon_document() -> Document {
    let size = UVec3::new(36, 36, 32);
    let mut model = VoxelModel::new(size).expect("valid dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "Ignis".into(),
        notes: "Winged voxel dragon with articulated wings and tail.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let body_id = doc
        .rig
        .add_bone("Body", BoneKind::Part, None, Vec3::new(18.0, 18.0, 14.0))
        .unwrap();
    let head_id = doc
        .rig
        .add_bone(
            "Head",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(18.0, 11.0, 18.0),
        )
        .unwrap();
    let lwing_id = doc
        .rig
        .add_bone(
            "LeftWing",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(14.0, 17.0, 17.0),
        )
        .unwrap();
    let rwing_id = doc
        .rig
        .add_bone(
            "RightWing",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(22.0, 17.0, 17.0),
        )
        .unwrap();
    let tail_id = doc
        .rig
        .add_bone(
            "Tail",
            BoneKind::Part,
            Some(body_id),
            Vec3::new(18.0, 24.0, 13.0),
        )
        .unwrap();
    let flame_id = doc
        .rig
        .add_bone(
            "FlameCore",
            BoneKind::Part,
            Some(head_id),
            Vec3::new(18.0, 6.0, 18.0),
        )
        .unwrap();

    let p_body = doc.rig.get(body_id).unwrap().part;
    let p_head = doc.rig.get(head_id).unwrap().part;
    let p_lwing = doc.rig.get(lwing_id).unwrap().part;
    let p_rwing = doc.rig.get(rwing_id).unwrap().part;
    let p_tail = doc.rig.get(tail_id).unwrap().part;
    let p_flame = doc.rig.get(flame_id).unwrap().part;

    // Body + magma belly + legs
    fill_box(
        &mut model,
        IVec3::new(14, 11, 10),
        IVec3::new(22, 24, 18),
        7,
        p_body,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 11, 10),
        IVec3::new(21, 23, 12),
        4,
        p_body,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 13, 5),
        IVec3::new(16, 16, 10),
        2,
        p_body,
    );
    fill_box(
        &mut model,
        IVec3::new(20, 13, 5),
        IVec3::new(22, 16, 10),
        2,
        p_body,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 20, 5),
        IVec3::new(16, 23, 10),
        2,
        p_body,
    );
    fill_box(
        &mut model,
        IVec3::new(20, 20, 5),
        IVec3::new(22, 23, 10),
        2,
        p_body,
    );

    // Head + Gold horns + Glowing eyes
    fill_box(
        &mut model,
        IVec3::new(15, 6, 16),
        IVec3::new(21, 12, 22),
        7,
        p_head,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 9, 22),
        IVec3::new(17, 13, 26),
        6,
        p_head,
    );
    fill_box(
        &mut model,
        IVec3::new(19, 9, 22),
        IVec3::new(21, 13, 26),
        6,
        p_head,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 6, 19),
        IVec3::new(16, 8, 20),
        4,
        p_head,
    );
    fill_box(
        &mut model,
        IVec3::new(20, 6, 19),
        IVec3::new(21, 8, 20),
        4,
        p_head,
    );

    // Fire breath orb
    fill_box(
        &mut model,
        IVec3::new(16, 2, 17),
        IVec3::new(20, 6, 20),
        4,
        p_flame,
    );

    // Left & Right Wings
    fill_box(
        &mut model,
        IVec3::new(2, 13, 16),
        IVec3::new(14, 23, 18),
        7,
        p_lwing,
    );
    fill_box(
        &mut model,
        IVec3::new(2, 13, 17),
        IVec3::new(14, 15, 19),
        6,
        p_lwing,
    );
    fill_box(
        &mut model,
        IVec3::new(22, 13, 16),
        IVec3::new(34, 23, 18),
        7,
        p_rwing,
    );
    fill_box(
        &mut model,
        IVec3::new(22, 13, 17),
        IVec3::new(34, 15, 19),
        6,
        p_rwing,
    );

    // Tail + glowing tip
    fill_box(
        &mut model,
        IVec3::new(16, 24, 11),
        IVec3::new(20, 33, 15),
        7,
        p_tail,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 32, 12),
        IVec3::new(19, 35, 16),
        4,
        p_tail,
    );

    doc.model = model;
    let grp = doc.library.create_group("Dragon");

    let fly = doc.library.create_clip("Fly", Some(grp));
    if let Some(c) = doc.library.clip_mut(fly) {
        c.start = 0;
        c.end = 24;
        for &(f, flap, bob, tail_rx) in &[
            (0.0, 38.0_f32, 0.0_f32, -14.0_f32),
            (6.0, 0.0, 1.2, 0.0),
            (12.0, -38.0, 2.0, 16.0),
            (18.0, 0.0, 0.8, 0.0),
            (24.0, 38.0, 0.0, -14.0),
        ] {
            c.insert_key(lwing_id, Channel::RotY, f, flap);
            c.insert_key(rwing_id, Channel::RotY, f, -flap);
            c.insert_key(body_id, Channel::LocZ, f, bob);
            c.insert_key(tail_id, Channel::RotX, f, tail_rx);
        }
    }

    let roar = doc.library.create_clip("Roar", Some(grp));
    if let Some(c) = doc.library.clip_mut(roar) {
        c.start = 0;
        c.end = 30;
        for &(f, head_rx, flame_s) in &[
            (0.0, 0.0_f32, 1.0_f32),
            (12.0, -25.0, 1.8),
            (30.0, 0.0, 1.0),
        ] {
            c.insert_key(head_id, Channel::RotX, f, head_rx);
            c.insert_key(flame_id, Channel::ScaleX, f, flame_s);
            c.insert_key(flame_id, Channel::ScaleY, f, flame_s);
            c.insert_key(flame_id, Channel::ScaleZ, f, flame_s);
        }
    }

    doc.library.active = Some(fly);
    doc.notify_all();
    doc
}

/// 4. Sci-Fi Hovercraft (`"AeroPod"`) with glass canopy, twin turbines, and `Hover` / `Roll` clips.
fn build_hovercraft_document() -> Document {
    let size = UVec3::new(32, 32, 24);
    let mut model = VoxelModel::new(size).expect("valid dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "AeroPod".into(),
        notes: "Twin-turbine sci-fi hovercraft with glass cockpit canopy.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let hull_id = doc
        .rig
        .add_bone("Hull", BoneKind::Part, None, Vec3::new(16.0, 16.0, 9.0))
        .unwrap();
    let canopy_id = doc
        .rig
        .add_bone(
            "Canopy",
            BoneKind::Part,
            Some(hull_id),
            Vec3::new(16.0, 13.0, 12.0),
        )
        .unwrap();
    let lturb_id = doc
        .rig
        .add_bone(
            "LeftTurbine",
            BoneKind::Part,
            Some(hull_id),
            Vec3::new(8.0, 16.0, 9.0),
        )
        .unwrap();
    let rturb_id = doc
        .rig
        .add_bone(
            "RightTurbine",
            BoneKind::Part,
            Some(hull_id),
            Vec3::new(24.0, 16.0, 9.0),
        )
        .unwrap();
    let fin_id = doc
        .rig
        .add_bone(
            "RearFin",
            BoneKind::Part,
            Some(hull_id),
            Vec3::new(16.0, 24.0, 12.0),
        )
        .unwrap();

    let p_hull = doc.rig.get(hull_id).unwrap().part;
    let p_canopy = doc.rig.get(canopy_id).unwrap().part;
    let p_lturb = doc.rig.get(lturb_id).unwrap().part;
    let p_rturb = doc.rig.get(rturb_id).unwrap().part;
    let p_fin = doc.rig.get(fin_id).unwrap().part;

    // Main Fuselage Hull
    fill_box(
        &mut model,
        IVec3::new(11, 6, 7),
        IVec3::new(21, 25, 12),
        1,
        p_hull,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 5, 8),
        IVec3::new(20, 7, 10),
        3,
        p_hull,
    ); // front headlights
    fill_box(
        &mut model,
        IVec3::new(13, 25, 8),
        IVec3::new(19, 27, 11),
        4,
        p_hull,
    ); // rear exhaust glow

    // Translucent Glass Canopy
    fill_box(
        &mut model,
        IVec3::new(12, 10, 12),
        IVec3::new(20, 20, 16),
        8,
        p_canopy,
    );

    // Left & Right Tilt Turbines
    fill_box(
        &mut model,
        IVec3::new(4, 12, 7),
        IVec3::new(10, 21, 12),
        2,
        p_lturb,
    );
    fill_box(
        &mut model,
        IVec3::new(5, 21, 8),
        IVec3::new(9, 23, 11),
        3,
        p_lturb,
    );
    fill_box(
        &mut model,
        IVec3::new(22, 12, 7),
        IVec3::new(28, 21, 12),
        2,
        p_rturb,
    );
    fill_box(
        &mut model,
        IVec3::new(23, 21, 8),
        IVec3::new(27, 23, 11),
        3,
        p_rturb,
    );

    // Rear stabilizer fin
    fill_box(
        &mut model,
        IVec3::new(15, 21, 12),
        IVec3::new(17, 27, 19),
        5,
        p_fin,
    );

    doc.model = model;
    let grp = doc.library.create_group("Flight");

    let hover = doc.library.create_clip("Hover", Some(grp));
    if let Some(c) = doc.library.clip_mut(hover) {
        c.start = 0;
        c.end = 24;
        for &(f, z, tilt) in &[
            (0.0, 0.0_f32, -12.0_f32),
            (12.0, 1.8, 12.0),
            (24.0, 0.0, -12.0),
        ] {
            c.insert_key(hull_id, Channel::LocZ, f, z);
            c.insert_key(lturb_id, Channel::RotX, f, tilt);
            c.insert_key(rturb_id, Channel::RotX, f, tilt);
        }
    }

    let roll = doc.library.create_clip("Roll", Some(grp));
    if let Some(c) = doc.library.clip_mut(roll) {
        c.start = 0;
        c.end = 36;
        for &(f, ry, fin_rz) in &[
            (0.0, 0.0_f32, 0.0_f32),
            (12.0, 28.0, -20.0),
            (24.0, -28.0, 20.0),
            (36.0, 0.0, 0.0),
        ] {
            c.insert_key(hull_id, Channel::RotY, f, ry);
            c.insert_key(fin_id, Channel::RotZ, f, fin_rz);
        }
    }

    doc.library.active = Some(hover);
    doc.notify_all();
    doc
}

/// 5. Quadruped Spider Mech (`"Arachno-X"`) with rotating plasma turret and 4 legs.
fn build_spider_document() -> Document {
    let size = UVec3::new(32, 32, 24);
    let mut model = VoxelModel::new(size).expect("valid dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "Arachno-X".into(),
        notes: "Quadruped spider mech with rotating turret and March/Scan clips.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let chassis_id = doc
        .rig
        .add_bone("Chassis", BoneKind::Part, None, Vec3::new(16.0, 16.0, 8.0))
        .unwrap();
    let turret_id = doc
        .rig
        .add_bone(
            "Turret",
            BoneKind::Part,
            Some(chassis_id),
            Vec3::new(16.0, 16.0, 12.0),
        )
        .unwrap();
    let fl_id = doc
        .rig
        .add_bone(
            "FrontLeftLeg",
            BoneKind::Part,
            Some(chassis_id),
            Vec3::new(11.0, 12.0, 8.0),
        )
        .unwrap();
    let fr_id = doc
        .rig
        .add_bone(
            "FrontRightLeg",
            BoneKind::Part,
            Some(chassis_id),
            Vec3::new(21.0, 12.0, 8.0),
        )
        .unwrap();
    let rl_id = doc
        .rig
        .add_bone(
            "RearLeftLeg",
            BoneKind::Part,
            Some(chassis_id),
            Vec3::new(11.0, 20.0, 8.0),
        )
        .unwrap();
    let rr_id = doc
        .rig
        .add_bone(
            "RearRightLeg",
            BoneKind::Part,
            Some(chassis_id),
            Vec3::new(21.0, 20.0, 8.0),
        )
        .unwrap();

    let p_ch = doc.rig.get(chassis_id).unwrap().part;
    let p_tu = doc.rig.get(turret_id).unwrap().part;
    let p_fl = doc.rig.get(fl_id).unwrap().part;
    let p_fr = doc.rig.get(fr_id).unwrap().part;
    let p_rl = doc.rig.get(rl_id).unwrap().part;
    let p_rr = doc.rig.get(rr_id).unwrap().part;

    // Armored Chassis
    fill_box(
        &mut model,
        IVec3::new(11, 11, 6),
        IVec3::new(21, 21, 12),
        2,
        p_ch,
    );
    fill_box(
        &mut model,
        IVec3::new(13, 10, 8),
        IVec3::new(19, 11, 10),
        4,
        p_ch,
    );

    // Rotating Turret + Twin Cyan Plasma Barrels
    fill_box(
        &mut model,
        IVec3::new(13, 13, 12),
        IVec3::new(19, 19, 17),
        1,
        p_tu,
    );
    fill_box(
        &mut model,
        IVec3::new(14, 7, 14),
        IVec3::new(15, 13, 16),
        3,
        p_tu,
    );
    fill_box(
        &mut model,
        IVec3::new(17, 7, 14),
        IVec3::new(18, 13, 16),
        3,
        p_tu,
    );

    // 4 Articulated Spider Legs
    fill_box(
        &mut model,
        IVec3::new(5, 8, 6),
        IVec3::new(11, 11, 9),
        5,
        p_fl,
    );
    fill_box(
        &mut model,
        IVec3::new(5, 8, 0),
        IVec3::new(8, 11, 7),
        2,
        p_fl,
    );

    fill_box(
        &mut model,
        IVec3::new(21, 8, 6),
        IVec3::new(27, 11, 9),
        5,
        p_fr,
    );
    fill_box(
        &mut model,
        IVec3::new(24, 8, 0),
        IVec3::new(27, 11, 7),
        2,
        p_fr,
    );

    fill_box(
        &mut model,
        IVec3::new(5, 21, 6),
        IVec3::new(11, 24, 9),
        5,
        p_rl,
    );
    fill_box(
        &mut model,
        IVec3::new(5, 21, 0),
        IVec3::new(8, 24, 7),
        2,
        p_rl,
    );

    fill_box(
        &mut model,
        IVec3::new(21, 21, 6),
        IVec3::new(27, 24, 9),
        5,
        p_rr,
    );
    fill_box(
        &mut model,
        IVec3::new(24, 21, 0),
        IVec3::new(27, 24, 7),
        2,
        p_rr,
    );

    doc.model = model;
    let grp = doc.library.create_group("Patrol");

    let march = doc.library.create_clip("March", Some(grp));
    if let Some(c) = doc.library.clip_mut(march) {
        c.start = 0;
        c.end = 24;
        for &(f, s, tz) in &[
            (0.0, 24.0_f32, -25.0_f32),
            (12.0, -24.0, 25.0),
            (24.0, 24.0, -25.0),
        ] {
            c.insert_key(fl_id, Channel::RotZ, f, s);
            c.insert_key(rr_id, Channel::RotZ, f, s);
            c.insert_key(fr_id, Channel::RotZ, f, -s);
            c.insert_key(rl_id, Channel::RotZ, f, -s);
            c.insert_key(turret_id, Channel::RotZ, f, tz);
        }
    }

    let scan = doc.library.create_clip("Scan", Some(grp));
    if let Some(c) = doc.library.clip_mut(scan) {
        c.start = 0;
        c.end = 36;
        for &(f, tz) in &[(0.0, 0.0_f32), (12.0, -65.0), (24.0, 65.0), (36.0, 0.0)] {
            c.insert_key(turret_id, Channel::RotZ, f, tz);
        }
    }

    doc.library.active = Some(march);
    doc.notify_all();
    doc
}

/// 6. Levitating Crystal Obelisk (`"AetherCore"`) with counter-rotating rings and glowing core.
fn build_totem_document() -> Document {
    let size = UVec3::new(32, 32, 32);
    let mut model = VoxelModel::new(size).expect("valid dimensions");
    let mut palette = Palette::voxel_id_default();
    configure_studio_palette(&mut palette);

    let mut doc = Document::from_model(model.clone(), palette);
    doc.meta = DocumentMeta {
        name: "AetherCore".into(),
        notes: "Floating crystal obelisk with counter-rotating rings.".into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
    };

    let base_id = doc
        .rig
        .add_bone("Pedestal", BoneKind::Part, None, Vec3::new(16.0, 16.0, 3.0))
        .unwrap();
    let core_id = doc
        .rig
        .add_bone(
            "CoreCrystal",
            BoneKind::Part,
            Some(base_id),
            Vec3::new(16.0, 16.0, 16.0),
        )
        .unwrap();
    let inner_id = doc
        .rig
        .add_bone(
            "InnerRing",
            BoneKind::Part,
            Some(core_id),
            Vec3::new(16.0, 16.0, 16.0),
        )
        .unwrap();
    let outer_id = doc
        .rig
        .add_bone(
            "OuterRing",
            BoneKind::Part,
            Some(core_id),
            Vec3::new(16.0, 16.0, 16.0),
        )
        .unwrap();
    let crown_id = doc
        .rig
        .add_bone(
            "Crown",
            BoneKind::Part,
            Some(core_id),
            Vec3::new(16.0, 16.0, 25.0),
        )
        .unwrap();

    let p_base = doc.rig.get(base_id).unwrap().part;
    let p_core = doc.rig.get(core_id).unwrap().part;
    let p_inner = doc.rig.get(inner_id).unwrap().part;
    let p_outer = doc.rig.get(outer_id).unwrap().part;
    let p_crown = doc.rig.get(crown_id).unwrap().part;

    // Stepped Stone & Gold Pedestal
    fill_box(
        &mut model,
        IVec3::new(8, 8, 0),
        IVec3::new(24, 24, 3),
        2,
        p_base,
    );
    fill_box(
        &mut model,
        IVec3::new(11, 11, 3),
        IVec3::new(21, 21, 6),
        6,
        p_base,
    );

    // Glowing Cyan Core Crystal
    fill_box(
        &mut model,
        IVec3::new(14, 14, 10),
        IVec3::new(18, 18, 22),
        3,
        p_core,
    );
    fill_box(
        &mut model,
        IVec3::new(13, 13, 13),
        IVec3::new(19, 19, 19),
        8,
        p_core,
    );

    // Gold Inner Ring
    fill_box(
        &mut model,
        IVec3::new(10, 15, 10),
        IVec3::new(22, 17, 22),
        6,
        p_inner,
    );
    fill_box(
        &mut model,
        IVec3::new(12, 14, 12),
        IVec3::new(20, 18, 20),
        0,
        0,
    );
    // Re-fill core after carving ring interior
    fill_box(
        &mut model,
        IVec3::new(14, 14, 10),
        IVec3::new(18, 18, 22),
        3,
        p_core,
    );

    // Outer Floating Ring
    fill_box(
        &mut model,
        IVec3::new(7, 7, 15),
        IVec3::new(25, 9, 17),
        1,
        p_outer,
    );
    fill_box(
        &mut model,
        IVec3::new(7, 23, 15),
        IVec3::new(25, 25, 17),
        1,
        p_outer,
    );
    fill_box(
        &mut model,
        IVec3::new(7, 9, 15),
        IVec3::new(9, 23, 17),
        4,
        p_outer,
    );
    fill_box(
        &mut model,
        IVec3::new(23, 9, 15),
        IVec3::new(25, 23, 17),
        4,
        p_outer,
    );

    // Floating Crown
    fill_box(
        &mut model,
        IVec3::new(13, 13, 24),
        IVec3::new(19, 19, 26),
        6,
        p_crown,
    );
    fill_box(
        &mut model,
        IVec3::new(15, 15, 26),
        IVec3::new(17, 17, 29),
        4,
        p_crown,
    );

    doc.model = model;
    let grp = doc.library.create_group("Arcane");

    let pulse = doc.library.create_clip("Pulse", Some(grp));
    if let Some(c) = doc.library.clip_mut(pulse) {
        c.start = 0;
        c.end = 36;
        for &(f, z, r_in, r_out) in &[
            (0.0, 0.0_f32, 0.0_f32, 0.0_f32),
            (18.0, 2.0, 180.0, -180.0),
            (36.0, 0.0, 360.0, -360.0),
        ] {
            c.insert_key(core_id, Channel::LocZ, f, z);
            c.insert_key(inner_id, Channel::RotX, f, r_in);
            c.insert_key(outer_id, Channel::RotZ, f, r_out);
            c.insert_key(crown_id, Channel::RotZ, f, -r_out);
        }
    }

    doc.library.active = Some(pulse);
    doc.notify_all();
    doc
}
