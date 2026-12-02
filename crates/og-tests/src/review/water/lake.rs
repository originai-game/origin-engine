//! The island's lake: its planar reflection and the shadows on it
//! (`water-lake`), and the view from under it (`water-underwater`).

use crate::registry::GfxScene;
use crate::review::terrain::island::{camera_at, island_terrain};
use crate::terrain_scenes::{LAKE, LAKE_LEVEL, afternoon, island_height};
use glam::{Mat4, Vec2, Vec3};
use og_render::{RenderScene, Water};

/// The lake scenes' island: the terrain under the afternoon, four kit
/// boulders on the meadow.
fn island_scene() -> RenderScene {
    let mut scene = island_terrain();
    let boulder = crate::stage::kit::boulder(&mut scene);
    for (i, (x, z)) in [
        (-96.0f32, 120.0f32),
        (-104.0, 128.0),
        (-88.0, 133.0),
        (-110.0, 112.0),
    ]
    .iter()
    .enumerate()
    {
        let r = 1.2 + i as f32 * 0.5;
        let y = island_height(*x, *z);
        // Half a metre sunk per metre of height, so it sits in the meadow.
        boulder.place(
            &mut scene,
            Vec3::new(*x, y - 0.2 * r, *z),
            1.9 * i as f32,
            r * 1.6,
        );
    }
    afternoon(&mut scene);
    scene
}

/// The lake's surface (its own water, above the sea's level).
fn lake(scene: &mut RenderScene, w: Water) {
    scene.world.water.push(Water {
        transform: Mat4::from_translation(Vec3::new(LAKE.x, LAKE_LEVEL, LAKE.y)),
        size: Vec2::splat(360.0),
        segments: 1,
        shallow: Vec3::new(0.5, 0.78, 0.74),
        deep: Vec3::new(0.02, 0.08, 0.1),
        depth_fade: 3.0,
        wave_scale: 0.35,
        wave_strength: 0.25,
        ..w
    });
}

/// The lake's jetty: a plank deck 2.6 m wide running 80 m out from the
/// western shallows, 1 m over the water on piles in pairs, a lamp at its
/// end with crates and barrels by it.
fn jetty(scene: &mut RenderScene) {
    use crate::stage::kit;
    let (from, to) = (
        Vec2::new(LAKE.x - 60.0, LAKE.y + 110.0),
        Vec2::new(LAKE.x + 10.0, LAKE.y + 80.0),
    );
    let d = (to - from).normalize();
    let frame = Mat4::from_translation(Vec3::new(from.x, 0.0, from.y))
        * Mat4::from_rotation_y((-d.y).atan2(d.x));
    let at = |x: f32, z: f32| frame.transform_point3(Vec3::new(x, 0.0, z));
    let yaw = (-d.y).atan2(d.x);
    let planks = kit::surface_tinted(scene, "planks", [0.72, 0.6, 0.48]);
    let top = LAKE_LEVEL + 1.1;
    let deck = scene.add_mesh(kit::block(
        Vec3::new(-14.0, top - 0.2, -1.3),
        Vec3::new(80.0, top, 1.3),
        2.0,
    ));
    scene.add_instance(deck, planks, frame);
    let piles = kit::surface_tinted(scene, "planks", [0.45, 0.36, 0.28]);
    for i in -1..7 {
        let x = i as f32 * 76.0 / 6.0;
        for z in [-1.15f32, 1.15] {
            let pile = scene.add_mesh(kit::block(
                Vec3::new(x - 0.16, LAKE_LEVEL - 6.0, z - 0.16),
                Vec3::new(x + 0.16, top + 0.9, z + 0.16),
                1.0,
            ));
            scene.add_instance(pile, piles, frame);
        }
    }
    kit::prop(scene, "streetlamp").place(scene, at(78.5, -0.9) + Vec3::Y * top, yaw, 3.6);
    let crate_ = kit::prop(scene, "crate");
    crate_.place(scene, at(72.0, 0.6) + Vec3::Y * top, yaw + 0.3, 0.8);
    crate_.place(scene, at(73.0, 0.5) + Vec3::Y * top, yaw - 0.2, 0.8);
    crate_.place(
        scene,
        at(72.5, 0.55) + Vec3::Y * (top + 0.8),
        yaw + 0.6,
        0.8,
    );
    let barrel = kit::prop(scene, "barrel");
    barrel.place(scene, at(75.0, -0.6) + Vec3::Y * top, 0.0, 1.0);
    barrel.place(scene, at(40.0, 0.7) + Vec3::Y * top, 0.0, 1.0);
}

/// `water-lake`: `Water.planar_reflection` (the scene drawn again, mirrored
/// in the surface's plane, at half resolution) and `Water.shadows` (the
/// sun's cascades on the surface). The lake from its south shore: the
/// mountains and the sky mirrored in it, a plank jetty on paired piles
/// running out over the water from the western shallows, its deck, piles,
/// lamp and crates mirrored and their shadows on the water beside them.
pub fn lake_scene(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_scene();
    lake(
        &mut scene,
        Water {
            planar_reflection: 0.5,
            shadows: 1.0,
            ..Default::default()
        },
    );
    jetty(&mut scene);
    let eye = Vec3::new(LAKE.x + 30.0, LAKE_LEVEL + 3.0, LAKE.y + 105.0);
    scene.frame.camera = camera_at(
        eye,
        Vec3::new(LAKE.x - 40.0, LAKE_LEVEL + 40.0, LAKE.y - 300.0),
    );
    g.scene = scene;
    Ok(())
}

/// `water-underwater`: the view from under a water (`Water.underwater_density`
/// fog, `media.wgsl`'s shafts of sunlight through it) with its caustics on
/// the bed (`Water.caustics`). Under the lake 3 m down, looking up towards
/// the sun: its light coming down in shafts from the bright side of Snell's
/// window, the sky through the window and the water's colour mirrored
/// outside it, the water darker below the shafts than above, the caustics
/// where they reach the bed, the jetty's piles standing down into it.
pub fn underwater(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_scene();
    lake(
        &mut scene,
        Water {
            caustics: 1.0,
            caustics_scale: 0.7,
            underwater_density: 0.06,
            ..Default::default()
        },
    );
    jetty(&mut scene);
    // The caustics' and the surface's waves 1.5 s in.
    scene.frame.tick = 90;
    let sun = scene.lighting.light.direction_to_light.normalize();
    let eye = Vec3::new(LAKE.x - 40.0, LAKE_LEVEL - 3.2, LAKE.y + 70.0);
    scene.frame.camera = camera_at(
        eye,
        eye + Vec3::new(sun.x, 0.0, sun.z).normalize() * 20.0 + Vec3::Y * 5.0,
    );
    g.scene = scene;
    Ok(())
}
