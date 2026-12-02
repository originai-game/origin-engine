//! The realtime light volume and a realtime reflection probe in an inn's
//! room.

use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, DirectionalLight, Environment, LightDesc, LightKind, Material, RenderScene,
    shapes,
};

/// The gazing balls' roughness, left to right: a mirror, glossy, rough.
const BALLS: [f32; 3] = [0.02, 0.4, 0.7];

/// A realtime light volume (`RealtimeLightVolume`, `probe_grid.rs`) and a
/// realtime reflection probe (`ProbeMode::Realtime`) capturing the room it
/// lights. A closed room of an inn lit by one lamp under its ceiling
/// (its shadows drawn): limewashed plaster, an ochre-red wall on the left
/// and a green one on the right, a plank floor, ceiling and beams, a
/// stack of crates and an oak barrel; no environment light to speak of
/// (a black background, intensity 0.05: a closed room's), so whatever
/// lights the shade is the lamp's bounce. The light volume fills the room
/// (5 × 3 × 5 probes, ending 0.3 short of the walls, floor and ceiling,
/// which take its light from just outside it) and is relit 8 probes a
/// frame, about five sweeps by the capture: the shade takes the lamp's
/// light off the walls, pink on the left, mint on the right. Three chrome
/// balls on broken columns' stumps across the middle of the frame, of
/// roughness 0.02, 0.4 and 0.7, reflect the room as the probe captures it
/// (every 8 ticks, the clock running as in a game, so it sees the room
/// once the volume has lit it): red on their left, green on their right,
/// the capture blurring with the roughness into the probes' own soft
/// light with no step between them.
pub(super) fn gi_light_volume(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let sphere = scene.add_mesh(shapes::sphere(32, 24));
    // A painted room of an inn: limewashed plaster, an ochre-red wall on
    // the left and a green one on the right (their bounce is what the
    // light volume carries), a plank floor and ceiling.
    let plaster = |s: &mut RenderScene, tint: [f32; 3]| kit::surface_tinted(s, "stone", tint);
    let white = plaster(&mut scene, [1.15, 1.1, 1.0]);
    let red = plaster(&mut scene, [1.3, 0.22, 0.16]);
    let green = plaster(&mut scene, [0.25, 1.0, 0.3]);
    let planks = kit::surface_tinted(&mut scene, "planks", [0.9, 0.82, 0.72]);
    for (mat, min, max) in [
        (
            planks,
            Vec3::new(-3.2, -0.2, -3.2),
            Vec3::new(3.2, 0.0, 3.2),
        ),
        (planks, Vec3::new(-3.2, 3.0, -3.2), Vec3::new(3.2, 3.2, 3.2)),
        (
            white,
            Vec3::new(-3.2, -0.2, -3.2),
            Vec3::new(3.2, 3.2, -3.0),
        ),
        (white, Vec3::new(-3.2, -0.2, 3.0), Vec3::new(3.2, 3.2, 3.2)),
        (red, Vec3::new(-3.2, -0.2, -3.2), Vec3::new(-3.0, 3.2, 3.2)),
        (green, Vec3::new(3.0, -0.2, -3.2), Vec3::new(3.2, 3.2, 3.2)),
    ] {
        let m = scene.add_mesh(kit::block(min, max, 1.6));
        scene.add_instance(m, mat, Mat4::IDENTITY);
    }
    // A dresser-high stack of crates, an oak barrel in the back right
    // corner, beams under the ceiling.
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-0.6, 0.0, -0.9), 0.1, 0.62);
    crate_.place(&mut scene, Vec3::new(-0.55, 0.62, -0.95), -0.12, 0.6);
    kit::prop(&mut scene, "winebarrel").place(&mut scene, Vec3::new(2.1, 0.0, -1.2), 0.7, 1.0);
    for x in [-1.6f32, 0.0, 1.6] {
        let beam = scene.add_mesh(kit::block(
            Vec3::new(x - 0.12, 2.78, -3.0),
            Vec3::new(x + 0.12, 3.0, 3.0),
            1.2,
        ));
        scene.add_instance(beam, planks, Mat4::IDENTITY);
    }
    // Across the frame, clear of the crates and the barrel: gazing balls
    // on broken columns' stumps.
    let stump = kit::prop(&mut scene, "column_broken");
    for (k, roughness) in BALLS.into_iter().enumerate() {
        let x = (k as f32 - 1.0) * 0.8;
        let chrome = scene.add_material(Material {
            base_color: [0.95, 0.95, 0.95, 1.0],
            metallic: 1.0,
            roughness,
            ..Default::default()
        });
        scene.add_instance(
            sphere,
            chrome,
            Mat4::from_translation(Vec3::new(x, 1.115, 0.4)) * Mat4::from_scale(Vec3::splat(0.6)),
        );
        stump.place(&mut scene, Vec3::new(x, 0.0, 0.4), 0.5 + k as f32, 0.95);
    }
    // Over the room, its capture point above the balls (the box's ceiling
    // 0.8 above the room's: a little parallax upwards); 256² a face, about
    // the balls' own pixels' sharpness.
    let mut probe =
        og_render::ReflectionProbe::new(2, Vec3::new(0.0, 1.9, 0.0), Vec3::new(6.0, 3.8, 6.0));
    probe.mode = og_render::ProbeMode::Realtime;
    probe.resolution = 256;
    probe.interval = 8;
    probe.fade = 0.3;
    scene.lighting.reflection_probes.push(probe);
    scene.lighting.light = DirectionalLight {
        intensity: 0.0,
        ..Default::default()
    };
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Point,
        position: Vec3::new(0.0, 2.7, -0.4),
        color: Vec3::new(1.0, 0.9, 0.78),
        intensity: 14.0,
        range: 9.0,
        radius: 0.0,
        cast_shadows: true,
        mobility: og_render::LightMobility::Movable,
    });
    scene.lighting.environment = Environment {
        intensity: 0.05,
        background: Background::Color(Vec3::ZERO),
        ..Default::default()
    };
    scene
        .lighting
        .light_volumes
        .push(og_render::RealtimeLightVolume {
            id: 1,
            min: Vec3::new(-2.7, 0.15, -2.7),
            max: Vec3::new(2.7, 2.75, 2.7),
            fade: 1.35,
            spacing: 1.35,
            updates_per_frame: 8,
            intensity: 1.0,
        });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.6, 2.7),
        target: Vec3::new(0.0, 0.9, -1.5),
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 48;
    g.update = Some(crate::fx_scenes::tick_update);
    Ok(())
}
