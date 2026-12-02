//! The island's lake (og.Water with og.Lake): its reflections from each
//! source (`water-lake` the default's, `@planar`, `@high`, `@probe`) and
//! the shadows on it, and the view from under it (`water-underwater`, with
//! `@waterline`).
//!
//! The lake is `terrain-mid`'s ([`island_lake`]: og.Water's and og.Lake's
//! defaults but its size, the basin's 360 m square). What the variants set
//! is what they show: `@planar` og.Water.reflection `planar`, `@high` the
//! high water preset, `@probe` screen-space reflections off and a
//! reflection probe round the jetty.

use crate::registry::GfxScene;
use crate::review::terrain::island::{camera_at, island_lake, island_terrain};
use crate::stage::island::{LAKE, LAKE_LEVEL, island_height};
use crate::stage::light::afternoon;
use glam::{Mat4, Vec2, Vec3};
use og_render::{QualityPreset, ReflectionProbe, RenderScene, WaterReflection};

/// The lake scenes' island: the terrain under the afternoon, four kit
/// boulders on the meadow, the lake.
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
    scene.world.water.push(island_lake());
    scene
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

/// `water-lake`: the lake's reflections from what the default quality
/// gives a calm body (`WaterReflection::Auto` at the medium water preset:
/// the screen's reflections over the reflection probes and the sky) and
/// the sun's shadows on it. The lake from its south shore: the mountains
/// and the sky mirrored in it, a plank jetty on paired piles running out
/// over the water from the western shallows, its deck, piles, lamp and
/// crates mirrored and their shadows on the water beside them.
pub fn lake_scene(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_scene();
    jetty(&mut scene);
    let eye = Vec3::new(LAKE.x + 30.0, LAKE_LEVEL + 3.0, LAKE.y + 105.0);
    scene.frame.camera = camera_at(
        eye,
        Vec3::new(LAKE.x - 40.0, LAKE_LEVEL + 40.0, LAKE.y - 300.0),
    );
    g.scene = scene;
    Ok(())
}

/// `water-lake@planar`: og.Water.reflection `planar`: the scene drawn
/// again mirrored in the lake's plane, what reaches off the screen (the
/// sky over the camera, the jetty's undersides) included.
pub fn planar(g: &mut GfxScene) -> Result<(), String> {
    g.scene.world.water[0].reflection = WaterReflection::Planar;
    Ok(())
}

/// `water-lake@high`: the high water preset, whose `Auto` gives the
/// largest calm body in view the planar reflection by itself, and blurs
/// the refraction by depth.
pub fn high(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.quality.water = QualityPreset::High;
    Ok(())
}

/// `water-lake@probe`: no screen-space reflections (`RenderQuality::ssr`
/// off): the lake mirrors a reflection probe's box round the jetty (its
/// capture drawn the first frame) and the sky's capture beyond it.
pub fn probe(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    scene.frame.quality.ssr = false;
    let mut p = ReflectionProbe::new(
        9,
        Vec3::new(LAKE.x - 25.0, LAKE_LEVEL + 4.0, LAKE.y + 95.0),
        Vec3::new(100.0, 20.0, 60.0),
    );
    p.fade = 10.0;
    scene.lighting.reflection_probes.push(p);
    Ok(())
}

/// `water-underwater`: the view from under a water (the fog its medium
/// makes, the sun's shafts through it, Snell's window) with its caustics
/// on the bed. Under the lake 5 m down, some 2.5 m over its bed, looking
/// up towards the sun and the jetty 13 m off (the lake's water lets the
/// eye see a dozen metres or so): the sun's light coming down in shafts
/// from the bright side of Snell's window at the top, the sky through the
/// window and the water's own colour mirrored outside it, the water
/// darker below the shafts than above, the jetty's piles and the bed
/// fading into the water with distance, the caustics where they reach
/// the bed.
pub fn underwater(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_scene();
    jetty(&mut scene);
    // The caustics' and the surface's waves 1.5 s in.
    scene.frame.tick = 90;
    let sun = scene.lighting.light.direction_to_light.normalize();
    let toward = Vec3::new(sun.x, 0.0, sun.z).normalize();
    let eye = Vec3::new(LAKE.x - 40.0, LAKE_LEVEL - 5.0, LAKE.y + 70.0) + toward * 22.0;
    scene.frame.camera = camera_at(eye, eye + toward * 20.0 + Vec3::Y * 6.5);
    g.scene = scene;
    Ok(())
}

/// `water-underwater@waterline`: the eye at the lake's surface, looking
/// level along it towards the jetty: the frame split by the waterline,
/// the piles above it and under it, the surface's underside over the
/// water below.
pub fn waterline(g: &mut GfxScene) -> Result<(), String> {
    let eye = Vec3::new(LAKE.x - 10.0, LAKE_LEVEL + 0.02, LAKE.y + 70.0);
    g.scene.frame.camera = camera_at(eye, Vec3::new(LAKE.x - 25.0, LAKE_LEVEL, LAKE.y + 95.0));
    Ok(())
}
