//! Crowds at scale: thousands of walkers playing one baked walk on the
//! GPU-driven crowd path.

use crate::registry::GfxScene;
use crate::stage::ground::terrain;
use crate::stage::textures::hash01;
use crate::stage::walker::{CROWD_FRAMES, walker_clip, walker_mesh};
use glam::{Mat4, Vec3};
use og_render::{Camera, Material, RenderScene, shapes};

/// `crowd`: 5,000 walkers on a plaza, every one moving along its loop and
/// stepping each frame ([`walk_crowd`]), culled, given its level (three
/// mesh levels) and drawn on the GPU, under TAA and a sun casting their
/// shadows, four buildings standing among them as occluders; seen from
/// 9 m up at the plaza's near edge looking across it.
pub(super) fn crowd(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crowd_scene(5_000);
    g.update = Some(walk_crowd);
    Ok(())
}

/// `crowd@20k`: 20,000 walkers.
pub(super) fn crowd_20k(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crowd_scene(20_000);
    Ok(())
}

/// `crowd@50k`: 50,000 walkers.
pub(super) fn crowd_50k(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crowd_scene(50_000);
    Ok(())
}

/// Metres a walker covers a second.
const CROWD_SPEED: f32 = 1.3;

/// Walker `i`'s place, heading and walk phase at second `t`: on a jittered
/// grid `side` walkers wide, 1.3 m apart, walking a short loop about its
/// cell (a circle of 1.5 m), so the crowd stays put and every transform
/// changes every frame.
fn walker_at(i: u32, side: u32, t: f32) -> (Mat4, f32) {
    let (x, z) = ((i % side) as f32, (i / side) as f32);
    let half = side as f32 * 0.5;
    let cell = Vec3::new(
        (x - half + hash01(i, 1) * 0.6) * 1.3,
        0.0,
        -(z + hash01(i, 2) * 0.6) * 1.3,
    );
    let r = 1.5;
    let dir = if hash01(i, 3) < 0.5 { 1.0 } else { -1.0 };
    let a = hash01(i, 4) * std::f32::consts::TAU + dir * t * CROWD_SPEED / r;
    let at = cell + Vec3::new(a.cos(), 0.0, a.sin()) * r * 0.3;
    // Facing along the circle's tangent.
    let heading = -a - dir * std::f32::consts::FRAC_PI_2;
    let scale = 0.9 + hash01(i, 5) * 0.2;
    let stride = 1.4 * scale;
    let phase = (hash01(i, 6) + t * CROWD_SPEED / stride).rem_euclid(1.0);
    (
        Mat4::from_translation(at)
            * Mat4::from_rotation_y(heading)
            * Mat4::from_scale(Vec3::splat(scale)),
        phase,
    )
}

/// `count` walkers on a plaza (one crowd, three levels: 16 sides and 4
/// rings, about 1,900 triangles, then 8 and 2, then 4 and 1) and four
/// buildings among them, a sun from the upper right.
fn crowd_scene(count: u32) -> RenderScene {
    let mut scene = RenderScene::new();
    let side = (count as f32).sqrt().ceil().max(1.0) as u32;
    let depth = count.div_ceil(side) as f32 * 1.3;
    terrain(&mut scene, (side as f32 * 1.3).max(depth) * 2.0 + 40.0);
    // Each level's error is the chord error of its thickest part (the
    // chest, 0.17 m): r (1 - cos(pi / sides)), its rounding ends a little
    // more.
    let levels: Vec<og_render::MeshHandle> = [(16, 4), (8, 2), (4, 1)]
        .iter()
        .map(|&(sides, rings)| {
            let (mesh, skin) = walker_mesh(sides, rings);
            scene.add_skinned_mesh(mesh, skin)
        })
        .collect();
    let cloth = scene.add_material(Material {
        base_color: [1.0; 4],
        roughness: 0.7,
        ..Default::default()
    });
    scene.objects.baked_clips.push(walker_clip(CROWD_FRAMES));
    let block = scene.add_mesh(shapes::cuboid(Vec3::new(12.0, 14.0, 12.0)));
    let stone = scene.add_material(Material {
        base_color: [0.62, 0.58, 0.52, 1.0],
        roughness: 0.85,
        ..Default::default()
    });
    for (x, z) in [(-0.3, 0.15), (0.25, 0.3), (-0.1, 0.55), (0.35, 0.75)] {
        scene.add_instance(
            block,
            stone,
            Mat4::from_translation(Vec3::new(x * side as f32 * 1.3, 7.0, -z * depth)),
        );
    }
    scene.objects.crowds.push(og_render::Crowd {
        parts: vec![og_render::CrowdPart {
            levels,
            material: cloth,
            level_materials: Vec::new(),
        }],
        errors: vec![0.0, 0.02, 0.06],
        center: Vec3::new(0.0, 0.9, 0.0),
        radius: 0.95,
        members: (0..count)
            .map(|i| {
                let (at, phase) = walker_at(i, side, 0.0);
                og_render::CrowdMember::new(at, 0, phase * (CROWD_FRAMES - 1) as f32)
            })
            .collect(),
        ..Default::default()
    });
    scene.lighting.light.direction_to_light = Vec3::new(0.5, 0.8, 0.35);
    scene.lighting.light.cast_shadows = true;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 9.0, 6.0),
        target: Vec3::new(0.0, 0.0, -depth * 0.35),
        ..Default::default()
    };
    scene
}

/// Advances every walker by a frame at 60 frames a second: its place on
/// its loop, its heading and its walk's frame, the frame before kept for
/// TAA.
fn walk_crowd(scene: &mut RenderScene, frame: u32) {
    let Some(crowd) = scene.objects.crowds.first_mut() else {
        return;
    };
    let count = crowd.members.len() as u32;
    let side = (count as f32).sqrt().ceil().max(1.0) as u32;
    let t = (frame + 1) as f32 / 60.0;
    for (i, m) in crowd.members.iter_mut().enumerate() {
        let (at, phase) = walker_at(i as u32, side, t);
        let b = &mut m.pose;
        b.previous_frame = b.frame;
        b.previous_transform = m.transform;
        b.frame = phase * (CROWD_FRAMES - 1) as f32;
        m.transform = at;
    }
}
