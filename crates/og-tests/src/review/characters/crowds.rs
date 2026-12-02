//! Crowds of baked walkers (`fx_scenes::walker_parts`, one walk baked on
//! the GPU): skinned instances culled by their posed boxes and the
//! occlusion test, and `og_render::Crowd`'s levels and walking cards down
//! an avenue.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::textures::hash01;
use crate::stage::walker::{CROWD_FRAMES, walker_clip, walker_parts};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, JointPalette, MaterialHandle, RenderScene, SkinnedInstance, StandardMaterial, shapes,
};

/// Outfits of muted cloth: (trousers, shirt).
const OUTFITS: [([f32; 3], [f32; 3]); 6] = [
    ([0.16, 0.18, 0.28], [0.62, 0.22, 0.16]),
    ([0.30, 0.24, 0.18], [0.18, 0.32, 0.55]),
    ([0.12, 0.12, 0.13], [0.78, 0.72, 0.58]),
    ([0.45, 0.42, 0.36], [0.22, 0.42, 0.26]),
    ([0.20, 0.26, 0.40], [0.55, 0.45, 0.18]),
    ([0.26, 0.22, 0.20], [0.30, 0.30, 0.34]),
];
/// Skin in three tones.
const SKINS: [[f32; 3]; 3] = [[0.86, 0.66, 0.52], [0.52, 0.36, 0.26], [0.7, 0.5, 0.38]];

/// The walker in three pieces (trousers: hips and legs; shirt: chest and
/// upper arms; skin: head and forearms), so an outfit colours them by its
/// materials.
const PIECES: [&[usize]; 3] = [&[0, 3, 4, 5, 6], &[1, 7, 9], &[2, 8, 10]];

/// A matte cloth (or skin) material of colour `c`.
fn cloth(scene: &mut RenderScene, c: [f32; 3], roughness: f32) -> MaterialHandle {
    scene.add_material(og_render::Material {
        base_color: [c[0], c[1], c[2], 1.0],
        roughness,
        ..Default::default()
    })
}

/// A red banner's cloth, sheened.
fn banner_cloth(scene: &mut RenderScene) -> MaterialHandle {
    scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.5, 0.06, 0.05),
        roughness: 0.85,
        sheen: 0.6,
        sheenColor: Vec3::new(0.9, 0.5, 0.4),
        ..Default::default()
    })
}

/// `characters-culling`: the GPU culling of skinned instances
/// (`SkinnedInstance` with a `BakedPose`, not `og_render::Crowd`), by the
/// occlusion test and by each instance's posed box. Pilgrims queue at the
/// foot of a town wall 30 m wide and 10 m tall at z -2.6: 7 × 5 walkers
/// playing one baked walk at their own frames, rows 1.6 m apart, the front
/// two rows before the wall and the back three behind it, hidden by the
/// occlusion test (the wall runs past the frame's top and sides: the test
/// reads up to 2 × 2 texels of the depth pyramid round a box's rectangle,
/// so a wall whose top ran just above the crowd would leave sky in them
/// and hide nothing). Before the gate stands a guard whose palette carries
/// him 12 m from where his bind pose stands (out of view there): culled by
/// his posed box, he is drawn.
pub(super) fn characters_culling(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let cobbles = kit::surface(&mut scene, "cobbles");
    let ground = scene.add_mesh(kit::slab(
        Vec2::new(-40.0, -40.0),
        Vec2::new(40.0, 30.0),
        0.0,
        2.4,
    ));
    scene.add_instance(ground, cobbles, Mat4::IDENTITY);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.92, 0.88, 0.8]);
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-15.0, 0.0, -2.8),
        Vec3::new(15.0, 10.0, -2.4),
        2.6,
    ));
    scene.add_instance(wall, stone, Mat4::IDENTITY);
    // Buttresses and a plinth along the wall's foot.
    for x in [-9.0f32, 9.0] {
        let b = scene.add_mesh(kit::block(
            Vec3::new(x - 0.7, 0.0, -2.4),
            Vec3::new(x + 0.7, 10.0, -1.9),
            2.6,
        ));
        scene.add_instance(b, stone, Mat4::IDENTITY);
    }
    // The gate: oak doors in a stone frame behind the guard.
    let planks = kit::surface_tinted(&mut scene, "planks", [0.7, 0.55, 0.42]);
    let doors = scene.add_mesh(kit::block(
        Vec3::new(-1.6, 0.0, -2.42),
        Vec3::new(1.6, 3.8, -2.3),
        1.4,
    ));
    scene.add_instance(doors, planks, Mat4::IDENTITY);
    for (min, max) in [
        (Vec3::new(-2.1, 0.0, -2.4), Vec3::new(-1.6, 4.3, -2.15)),
        (Vec3::new(1.6, 0.0, -2.4), Vec3::new(2.1, 4.3, -2.15)),
        (Vec3::new(-2.1, 3.8, -2.4), Vec3::new(2.1, 4.3, -2.15)),
    ] {
        let jamb = scene.add_mesh(kit::block(min, max, 1.2));
        scene.add_instance(jamb, stone, Mat4::IDENTITY);
    }
    // Banners either side of the gate.
    let red = banner_cloth(&mut scene);
    let banner = scene.add_mesh(shapes::cuboid(Vec3::new(1.2, 3.2, 0.04)));
    for x in [-4.2f32, 4.2] {
        scene.add_instance(
            banner,
            red,
            Mat4::from_translation(Vec3::new(x, 6.4, -2.36)),
        );
    }
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-6.4, 0.0, -1.7), 0.3, 0.7);
    crate_.place(&mut scene, Vec3::new(-5.7, 0.0, -1.9), -0.2, 0.7);
    crate_.place(&mut scene, Vec3::new(-6.1, 0.7, -1.85), 0.6, 0.7);
    kit::prop(&mut scene, "barrel").place(&mut scene, Vec3::new(6.0, 0.0, -1.8), 0.4, 1.0);

    // Each piece drawn white and coloured by its outfit's material.
    let pieces: Vec<_> = PIECES
        .iter()
        .map(|parts| {
            let (mesh, skin) = walker_parts(16, 4, parts, true);
            scene.add_skinned_mesh(mesh, skin)
        })
        .collect();
    let outfits: Vec<[MaterialHandle; 3]> = OUTFITS
        .iter()
        .enumerate()
        .map(|(k, &(trousers, shirt))| {
            [
                cloth(&mut scene, trousers, 0.85),
                cloth(&mut scene, shirt, 0.75),
                cloth(&mut scene, SKINS[k % SKINS.len()], 0.6),
            ]
        })
        .collect();
    scene.objects.baked_clips.push(walker_clip(CROWD_FRAMES));
    for z in 0..5 {
        for x in 0..7 {
            let k = z * 7 + x;
            let f = (k as f32 * 0.37) % 1.0 * (CROWD_FRAMES - 1) as f32;
            let jitter = ((k * 37 % 11) as f32 / 10.0 - 0.5) * 0.4;
            let heading = if (k * 13) % 3 == 0 {
                -std::f32::consts::FRAC_PI_2
            } else {
                std::f32::consts::FRAC_PI_2
            } + jitter * 0.6;
            let at = Mat4::from_translation(Vec3::new(
                (x as f32 - 3.0) * 1.4 + jitter,
                0.0,
                -(z as f32) * 1.6,
            )) * Mat4::from_rotation_y(heading);
            let outfit = outfits[(k * 5 + z) % outfits.len()];
            for (&mesh, material) in pieces.iter().zip(outfit) {
                let mut inst = SkinnedInstance::new(mesh, material, at, 0);
                inst.baked = Some(og_render::BakedPose {
                    clip: 0,
                    frame: f,
                    previous_clip: 0,
                    previous_frame: f,
                    previous_transform: at,
                });
                scene.objects.skinned_instances.push(inst);
            }
        }
    }
    // The guard: his bind pose 12 m to the left (out of view), his
    // palette moving every joint 12 m right, to the gate.
    let joints = walker_clip(2).joints as usize;
    scene.objects.joint_palettes.push(JointPalette::from(vec![
        Mat4::from_translation(Vec3::new(
            12.0, 0.0, 0.0
        ));
        joints
    ]));
    let guard = [
        cloth(&mut scene, [0.12, 0.12, 0.14], 0.5),
        cloth(&mut scene, [0.55, 0.06, 0.05], 0.7),
        cloth(&mut scene, SKINS[0], 0.6),
    ];
    for (&mesh, material) in pieces.iter().zip(guard) {
        scene.objects.skinned_instances.push(SkinnedInstance::new(
            mesh,
            material,
            Mat4::from_translation(Vec3::new(-12.0, 0.0, 2.2)),
            0,
        ));
    }
    physical_light_under(&mut scene, Vec3::new(0.6, 0.45, 0.65));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.6, 8.0),
        target: Vec3::new(0.0, 1.4, -2.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `characters-crowd`: `og_render::Crowd`'s three mesh levels, its
/// walking cards (`CrowdImpostor`) and its occlusion test in one frame. A
/// festival day on the old town's avenue, seen from 7 m up: about 2,100
/// walkers in twelve outfits from 4 m to 160 m away (the full mesh near,
/// both coarser levels further, cards past about 37 m) between rows of
/// townhouses and lamps, the stone gate 60 m down hiding the crowd behind
/// its piers and lintel, a low sun from the right casting long shadows
/// across them.
pub(super) fn characters_crowd(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::ground::meadow(&mut scene, None, 0.0, None);
    let cobbles = kit::surface(&mut scene, "cobbles");
    let avenue = scene.add_mesh(kit::slab(
        Vec2::new(-26.0, -200.0),
        Vec2::new(26.0, 20.0),
        0.01,
        2.4,
    ));
    scene.add_instance(avenue, cobbles, Mat4::IDENTITY);
    lod_crowd(&mut scene);
    // Townhouses facing the avenue down both sides, every 19 m.
    let house = kit::prop(&mut scene, "townhouse");
    for k in 0..9 {
        let z = -6.0 - k as f32 * 19.0;
        house.place(
            &mut scene,
            Vec3::new(-21.0, 0.0, z),
            std::f32::consts::FRAC_PI_2,
            16.0,
        );
        house.place(
            &mut scene,
            Vec3::new(21.0, 0.0, z),
            -std::f32::consts::FRAC_PI_2,
            16.0,
        );
    }
    let lamp = kit::prop(&mut scene, "streetlamp");
    for k in 0..12 {
        let z = -2.0 - k as f32 * 12.0;
        lamp.place(&mut scene, Vec3::new(-16.2, 0.0, z), 0.0, 4.2);
        lamp.place(&mut scene, Vec3::new(16.2, 0.0, z), 0.0, 4.2);
    }
    // The gate across the avenue at 60 m: two piers and a lintel of
    // dressed stone, a red banner on each pier.
    let stone = kit::surface_tinted(&mut scene, "stone", [0.92, 0.88, 0.8]);
    for (min, max) in [
        (Vec3::new(-16.0, 0.0, -61.0), Vec3::new(-7.0, 12.0, -59.0)),
        (Vec3::new(7.0, 0.0, -61.0), Vec3::new(16.0, 12.0, -59.0)),
        (Vec3::new(-16.0, 12.0, -61.0), Vec3::new(16.0, 15.0, -59.0)),
    ] {
        let block = scene.add_mesh(kit::block(min, max, 2.6));
        scene.add_instance(block, stone, Mat4::IDENTITY);
    }
    let red = banner_cloth(&mut scene);
    let banner = scene.add_mesh(shapes::cuboid(Vec3::new(2.4, 7.0, 0.06)));
    for x in [-11.5f32, 11.5] {
        scene.add_instance(
            banner,
            red,
            Mat4::from_translation(Vec3::new(x, 7.0, -58.95)),
        );
    }
    physical_light_under(&mut scene, Vec3::new(0.8, 0.45, 0.25));
    scene.frame.camera = Camera {
        position: Vec3::new(2.0, 7.0, 4.0),
        target: Vec3::new(0.0, 0.0, -60.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 12;
    Ok(())
}

/// [`characters_crowd`]'s crowd: about 2,100 walkers in twelve outfits on a
/// 24 x 100 grid down the avenue from z -4 (1.3 m by 1.6 m cells), each
/// crowd at three mesh levels and walking cards past about 37 m.
fn lod_crowd(scene: &mut RenderScene) {
    // Each piece at three levels.
    let pieces: Vec<Vec<og_render::MeshHandle>> = PIECES
        .iter()
        .map(|parts| {
            [(16, 4), (8, 2), (4, 1)]
                .iter()
                .map(|&(sides, rings)| {
                    let (mesh, skin) = walker_parts(sides, rings, parts, true);
                    scene.add_skinned_mesh(mesh, skin)
                })
                .collect()
        })
        .collect();
    scene.objects.baked_clips.push(walker_clip(CROWD_FRAMES));
    // The six outfits, skin in two tones.
    let skin: Vec<_> = SKINS[..2].iter().map(|&c| cloth(scene, c, 0.6)).collect();
    let outfits: Vec<og_render::Crowd> = (0..OUTFITS.len() * skin.len())
        .map(|k| {
            let (o, t) = (k % OUTFITS.len(), k / OUTFITS.len());
            let (trousers, shirt) = OUTFITS[o];
            let materials = [
                cloth(scene, trousers, 0.85),
                cloth(scene, shirt, 0.75),
                skin[t],
            ];
            og_render::Crowd {
                parts: pieces
                    .iter()
                    .zip(materials)
                    .map(|(levels, material)| og_render::CrowdPart {
                        levels: levels.clone(),
                        material,
                        level_materials: Vec::new(),
                    })
                    .collect(),
                errors: vec![0.0, 0.02, 0.06],
                center: Vec3::new(0.0, 0.9, 0.0),
                radius: 0.95,
                // Past about 37 m (the coarsest mesh's error under a
                // pixel), cards baked from the full mesh walking, seen
                // from 8 degrees up: the crowd's far end through the gate.
                impostor: Some(og_render::CrowdImpostor {
                    clip: 0,
                    elevation: 8.0,
                    ..Default::default()
                }),
                ..Default::default()
            }
        })
        .collect();
    scene.objects.crowds = outfits;
    // People on a loose grid with gaps: a cell in eight empty, each off
    // its cell's centre by up to 0.45 of a cell. Most walk along the
    // avenue (either way, within 25 degrees of it), the rest anyhow; each
    // its own size (±8 %), shade of its outfit and place in the walk.
    let (cols, rows) = (24u32, 100u32);
    let outfits = scene.objects.crowds.len() as u32;
    for i in 0..cols * rows {
        if hash01(i, 9) < 0.125 {
            continue;
        }
        let (x, z) = ((i % cols) as f32, (i / cols) as f32);
        let at = Vec3::new(
            (x - (cols - 1) as f32 * 0.5 + (hash01(i, 1) - 0.5) * 0.9) * 1.3,
            0.0,
            -4.0 - (z + (hash01(i, 2) - 0.5) * 0.9) * 1.6,
        );
        let heading = if hash01(i, 4) < 0.7 {
            let way = if hash01(i, 10) < 0.5 {
                0.0
            } else {
                std::f32::consts::PI
            };
            way + (hash01(i, 3) - 0.5) * 50f32.to_radians()
        } else {
            hash01(i, 3) * std::f32::consts::TAU
        };
        let scale = 0.92 + hash01(i, 5) * 0.16;
        let m = Mat4::from_translation(at)
            * Mat4::from_rotation_y(heading)
            * Mat4::from_scale(Vec3::splat(scale));
        let mut member =
            og_render::CrowdMember::new(m, 0, hash01(i, 6) * (CROWD_FRAMES - 1) as f32);
        let shade = 0.78 + hash01(i, 7) * 0.22;
        member.fx.tint = Vec3::new(shade, shade * (0.97 + hash01(i, 8) * 0.03), shade);
        let outfit = ((hash01(i, 11) * outfits as f32) as u32).min(outfits - 1);
        scene.objects.crowds[outfit as usize].members.push(member);
    }
}
