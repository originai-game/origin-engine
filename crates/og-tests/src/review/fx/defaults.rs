//! `fx-defaults`: what an effect draws when its author sets nothing, in the
//! shrine court under the day's sun: an emitter of every default field (a
//! small fountain of lit spray), a trail and a beam of every default field
//! (glows), and a decal of every default field (a white mark), each placed
//! and nothing else.

use crate::registry::GfxScene;
use crate::stage::clock::tick_all;
use glam::{Mat4, Vec3};
use og_render::{
    Beam, Camera, Decal, ParticleEmitter, ParticleSystem, RenderScene, Trail, TrailStyle,
};

/// Where the trail's head is at `tick`: a circle over the flags.
fn trail_at(tick: u64) -> Vec3 {
    let t = tick as f32 / 60.0 * 3.0;
    Vec3::new(
        1.6 + t.cos() * 0.6,
        1.2 + (t * 2.0).sin() * 0.2,
        -0.4 + t.sin() * 0.6,
    )
}

pub(super) fn fx_defaults(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    crate::stage::light::afternoon(&mut scene);
    let e = scene.add_emitter(ParticleEmitter::default());
    scene.effects.particles.push(ParticleSystem::new(
        1,
        e,
        Mat4::from_translation(Vec3::new(-1.4, 0.0, -0.6)),
        7,
        0,
    ));
    let style = scene.add_trail_style(TrailStyle::default());
    scene.effects.trails.push(Trail {
        id: 2,
        sampling: true,
        style,
        position: trail_at(0),
        drawn: Vec3::ZERO,
        tick: 0,
    });
    scene.effects.beams.push(Beam {
        start: Vec3::new(-0.2, 0.3, -1.6),
        end: Vec3::new(0.6, 2.2, -1.6),
        ..Default::default()
    });
    scene.effects.decals.push(Decal {
        transform: Mat4::from_translation(Vec3::new(0.2, 0.0, 0.8))
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
            * Mat4::from_scale(Vec3::new(0.8, 0.8, 0.4)),
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 1.6, 4.2),
        target: Vec3::new(0.2, 0.8, -0.6),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 120;
    g.update = Some(defaults_update);
    Ok(())
}

/// Steps the clocks and moves the trail's head.
fn defaults_update(scene: &mut RenderScene, frame: u32) {
    let tick = frame as u64;
    tick_all(scene, tick);
    scene.effects.trails[0].position = trail_at(tick);
}
