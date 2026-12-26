//! The weather drawn: og.Fog with og.Weather's fog as one lit medium, the
//! clouds it closes, its particles, and og.WeatherState's wet, snowed and
//! dusted surfaces and lightning. The weather itself (its drawn facts) and
//! the state step in the tick (`crate::bind::weather`); its wind is already
//! in the world's (`crate::bind::wind::WorldWind::of`).

use super::{AtmoLayouts, AtmoState, rgb};
use crate::bind::forms;
use crate::bind::wind::WorldWind;
use crate::host::wire::{self, record};
use crate::present::extract::read_resource;
use glam::{Mat4, Vec3};
use og_ecs::World;
use og_render::{Fog, ParticleSystem, Projection};

/// The particle system id of the weather, less its weather's id (no
/// entity has it).
const WEATHER_ID: u64 = u64::MAX - 0x5745;

/// Fog and weather into `scene`, over the sky already there.
pub(super) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    atmo: &mut AtmoState,
    world_wind: WorldWind,
) {
    let tick = world.time().tick;
    let orthographic = matches!(
        scene.frame.camera.projection,
        Projection::Orthographic { .. }
    );
    // The declared fog; the weather's adds to it below.
    scene.atmosphere.fog = read_resource::<record::Fog>(world, layouts.fog.as_ref())
        .filter(|v| v.enabled)
        .map(|v| Fog {
            color: rgb(&v.color) * v.scattering.max(0.0),
            density: v.density,
            start: v.start,
            end: v.end,
            height_density: v.height_density,
            height: v.height,
            falloff: v.falloff,
            max_opacity: v.max_opacity,
            sky: v.sky,
            anisotropy: v.anisotropy,
            patches: [
                og_render::FogPatches {
                    amount: v.patches,
                    size: v.patch_size,
                    ..Default::default()
                },
                og_render::FogPatches::NONE,
                og_render::FogPatches::NONE,
            ],
        });
    let Some(w) = read_resource::<record::Weather>(world, layouts.air.weather.as_ref()) else {
        if let Some(c) = scene.atmosphere.clouds {
            c.light_scene(scene);
        }
        lightning_and_surfaces(world, scene, layouts, tick, None);
        return;
    };
    // The weather drawn (og.Weather's drawn fields): after a switch, the
    // new kind building and the one before thinning out.
    let form =
        |bits: u64| forms::on::<record::WeatherForm>(world, layouts.weather_form.as_ref(), bits);
    let drawn = crate::bind::weather::drawn(&w, &form);
    let layer = orthographic.then_some(w.layer);
    let eye = scene.frame.camera.position;
    // What each is made of: its og.WeatherForm's, its clouds the forms it
    // names or their kinds'; else its kind's.
    let body = |bits: u64, kind: wire::WeatherKind| match form(bits) {
        Some(r) => forms::body(&r, |cloud, kind| {
            forms::cloud_of(world, layouts.cloud_form.as_ref(), cloud, kind)
        }),
        None => og_render::WeatherBody::of(forms::weather_kind(kind)),
    };
    let bodies = if w.drawn_intensity < 0.0 {
        [body(w.form, w.kind), og_render::WeatherBody::CLEAR]
    } else {
        [
            body(w.drawn_form, w.drawn_kind),
            body(w.fading_form, w.fading_kind),
        ]
    };
    let look = og_render::weather(
        &drawn,
        [&bodies[0], &bodies[1]],
        world_wind.velocity,
        eye,
        w.radius,
        layer,
    );
    // The sky closes to the weather's cover and the light dims under it
    // and through its air; a deck the weather brought drifts on the
    // world's wind.
    let declared = scene.atmosphere.clouds.is_some();
    look.light_scene(scene);
    if let Some(deck) = scene.atmosphere.clouds.as_mut().filter(|_| !declared) {
        let aloft = world_wind.aloft();
        deck.low.wind += glam::Vec2::new(aloft.x, aloft.z);
        deck.middle.wind += glam::Vec2::new(aloft.x, aloft.z) * 1.5;
        deck.high.wind += glam::Vec2::new(aloft.x, aloft.z) * 2.5;
    }
    // What the weather puts in the air adds to the declared fog.
    if let Some(fog) = look.fog {
        scene.atmosphere.fog = Some(match scene.atmosphere.fog {
            Some(declared) => declared.and(&fog),
            None => fog,
        });
    }
    // Each weather's particles from its own emitter, so the ones in the air
    // stay through a switch and the faded weather's fall out; the emitter is
    // set again only when it changes (its capacity never does, so the
    // particles in the air stay).
    for p in &look.precipitation {
        let handle = match atmo.weather.iter_mut().find(|(id, ..)| *id == p.id) {
            Some((_, was, handle)) => {
                if *was != p.emitter {
                    scene.set_emitter(*handle, p.emitter.clone());
                    *was = p.emitter.clone();
                }
                *handle
            }
            None => {
                let handle = scene.add_emitter(p.emitter.clone());
                atmo.weather.push((p.id, p.emitter.clone(), handle));
                handle
            }
        };
        let cam = &scene.frame.camera;
        let at = if orthographic {
            Vec3::new(cam.position.x, cam.position.y + p.offset.y, 0.0)
        } else {
            p.origin(cam.position, cam.target - cam.position)
        };
        scene.effects.particles.push(ParticleSystem::new(
            WEATHER_ID - p.id,
            handle,
            Mat4::from_translation(at),
            1,
            tick,
        ));
    }
    lightning_and_surfaces(world, scene, layouts, tick, Some(&look));
    // Strikes need an og.WeatherState, as the tick that draws them does.
    scene.atmosphere.lightning =
        drawn.facts.lightning > 0.0 && scene.atmosphere.surface_weather.is_some();
}

/// og.WeatherState drawn: the lit surfaces' wetness, puddles and snow,
/// and the latest lightning strike for 0.6 s after its tick (a double
/// flash in the clouds and over the land, a bolt from the cloud base to
/// the ground). The surfaces lie under `falling`, the weather now (its
/// rain ripples the puddles, the shelter looks along its fall); roofs keep
/// it off in a world without og.WeatherState too. A pure
/// function of the world's state.
fn lightning_and_surfaces(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    tick: u64,
    falling: Option<&og_render::WeatherLook>,
) {
    scene.atmosphere.surface_weather = None;
    scene.atmosphere.lightning = false;
    scene.atmosphere.falling = falling.and_then(|look| look.falling());
    scene.atmosphere.blown = falling.and_then(|look| look.blown());
    let Some(st) = read_resource::<record::WeatherState>(world, layouts.weather_state.as_ref())
    else {
        return;
    };
    let lying = og_render::SurfaceWeather {
        wetness: st.wetness,
        puddles: st.puddles,
        snow: st.snow_depth / st.snow_cover.max(1e-3),
        shelter: st.shelter_size,
        // (Thinner than this it moves one pixel in two hundred by two levels
        // of 255, and would cost what a storm's does until rain washes the
        // last of it off.)
        dust: if st.dust < 1.0 / 256.0 { 0.0 } else { st.dust },
        dust_color: rgb(&st.dust_color),
        snow_depth: st.snow_depth,
        ..Default::default()
    };
    scene.atmosphere.surface_weather = Some(falling.map_or(lying, |look| lying.under(look)));
    let strikes = st.strikes;
    if strikes == 0 {
        return;
    }
    let elapsed = (tick as u32).wrapping_sub(st.last_strike);
    // Guard against a rewind/restore whose tick lies ahead of the wrapped u32.
    if tick < u64::from(st.last_strike) && u64::from(st.last_strike) - tick < (1u64 << 31) {
        return;
    }
    let since = world.time().seconds(u64::from(elapsed));
    let at = st.strike_position;
    let top = scene
        .atmosphere
        .clouds
        .map_or(at.y + 600.0, |c| c.low_base().max(at.y + 50.0));
    og_render::add_lightning(scene, at, top, strikes, since as f32);
}
