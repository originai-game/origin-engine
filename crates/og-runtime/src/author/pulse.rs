//! `dump_pulse`: one tick's sample of what a player sees and hears change,
//! for playtests and probe clients that check feedback at a tick (a hit's
//! hit stop, trauma and thud, a UI sound's voice and bus): the time scale
//! and hit stop, camera trauma, punch and kick,
//! afterimages, running tweens, particle systems, the playing voices by
//! bus, the named entities' positions, scales and flipbook frames, the
//! UI's elements (bounds and a hash of their text) and the last tick's
//! step and render times. Nothing here changes the world.

use og_ecs::World;
use serde_json::{Value, json};

fn text_hash(s: &str) -> u32 {
    // FNV-1a: cheap and stable across hosts.
    og_core::hash::hash_bytes32(s.bytes())
}

fn round(x: f32) -> f64 {
    (f64::from(x) * 1e4).round() / 1e4
}

/// The sample, as `dump_pulse` writes it.
pub(crate) fn pulse(engine: u32, world: &World) -> Result<Value, String> {
    let eng = crate::engine::engine(engine)?;
    let st = eng.state.borrow();
    let time = world.time();
    let scale = world.time_scale();
    let (trauma, punch, kick) = {
        let rs = eng.render.borrow();
        let cp = rs
            .camera_presentation
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        (cp.trauma, cp.punch, cp.kick)
    };
    let (kx, ky, kz) = (f64::from(kick.x), f64::from(kick.y), f64::from(kick.z));
    let kick_len = (kx * kx + ky * ky + kz * kz).sqrt();
    let (ghosts, tweens) = match st.feel.as_ref() {
        Some(f) => {
            let s = f.shared.lock().unwrap_or_else(|e| e.into_inner());
            (
                s.ghosts.values().map(Vec::len).sum::<usize>(),
                f.tweens.count(),
            )
        }
        None => (0, 0),
    };
    let particles: Vec<u64> = eng
        .render
        .try_borrow()
        .map(|rs| rs.scene.effects.particles.iter().map(|p| p.id).collect())
        .unwrap_or_default();
    let mut voices = Vec::new();
    let mut named = Vec::new();
    for e in world.entities() {
        if let Ok(p) = world.get::<og_audio::AudioPlayback>(e) {
            voices.push(json!([p.voice, p.bus, round(p.gain)]));
        }
    }
    // A flipbook's clip and frame (clip × 1000 + frame; -1 without one).
    let flipbook = world
        .id_by_name("og.Flipbook")
        .ok()
        .zip(st.layouts.get("og.Flipbook"));
    for (e, name) in world.names() {
        if let Ok(t) = world.get::<og_audio::Transform>(e) {
            let anim = flipbook
                .and_then(|(id, layout)| {
                    let b = world.get_bytes(e, id).ok()?;
                    layout.read::<crate::host::wire::record::Flipbook>(&b).ok()
                })
                .map_or(-1.0, |f| f64::from(f.clip) * 1000.0 + f64::from(f.frame));
            named.push(json!([
                name,
                round(t.position.x),
                round(t.position.y),
                round(t.position.z),
                round(t.scale.x),
                round(t.scale.y),
                anim
            ]));
        }
    }
    let ui: Vec<Value> = eng
        .render
        .borrow()
        .ui
        .as_ref()
        .map(|next| {
            next.elements()
                .iter()
                .map(|el| {
                    json!([
                        el.id,
                        round(el.x),
                        round(el.y),
                        round(el.width),
                        round(el.height),
                        if el.text.is_empty() {
                            0
                        } else {
                            text_hash(&el.text)
                        }
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "tick": time.tick,
        "scale": round(scale.scale),
        "hitStop": scale.hit_stop,
        "trauma": round(trauma),
        "punch": round(punch),
        "kick": round(kick_len as f32),
        "ghosts": ghosts,
        "tweens": tweens,
        "particles": particles,
        "voices": voices,
        "named": named,
        "ui": ui,
        "stepMs": (st.step_ms * 1000.0).round() / 1000.0,
        "renderMs": (st.render_ms * 1000.0).round() / 1000.0,
    }))
}

/// Registers `dump_pulse[:path]`.
pub(crate) fn register(probe: &mut og_probe::Probe, engine: u32) {
    let _ = probe.register_dump(
        "dump_pulse",
        og_probe::CommandDesc {
            usage: "dump_pulse[:path]".into(),
            doc: "one tick's feel sample: time scale and hit stop, camera trauma, afterimages, tweens, particle systems, voices by bus, named entities' positions, UI bounds, step and render times".into(),
        },
        0,
        move |world, _args| pulse(engine, world),
    );
}
