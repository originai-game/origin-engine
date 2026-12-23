//! The scenes' clock: every clock of a scene moved to a tick at once
//! ([`tick_all`]), and the update that ticks it with its frames
//! ([`tick_update`]).

use og_render::RenderScene;

/// Advances every clock of the scene to `tick`: the scene's, each particle
/// system's and each trail's.
pub fn tick_all(scene: &mut RenderScene, tick: u64) {
    scene.frame.tick = tick;
    blow(scene);
    for p in &mut scene.effects.particles {
        p.tick = tick;
    }
    for t in &mut scene.effects.trails {
        t.tick = tick;
    }
}

/// The scene's wind has blown steadily up to its tick, as a world's has
/// (og.WindState).
pub fn blow(scene: &mut RenderScene) {
    let frame = &scene.frame;
    scene.atmosphere.wind_drift = (scene.atmosphere.wind.as_ref())
        .map_or(Default::default(), |w| {
            og_render::WindDrift::steady(w, frame.tick, frame.tick_rate)
        });
}

/// Ticks the scene's clocks to the frame (60 ticks per second).
pub fn tick_update(scene: &mut RenderScene, frame: u32) {
    tick_all(scene, frame as u64);
}
