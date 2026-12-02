//! The weather drawn: og.Fog (plain or volumetric), og.Weather's
//! particles, fog and dimming, and og.WeatherState's wet, snowed and
//! dusted surfaces and lightning. The state itself steps in the tick
//! (`crate::bind::weather`).

use super::sky::FogTint;
use super::{AtmoLayouts, AtmoState, rgb};
use crate::bind::wind::WorldWind;
use crate::host::wire::record;
use crate::present::extract::read_resource;
use glam::{Mat4, Vec3};
use og_ecs::World;
use og_render::{Fog, ParticleSystem, Projection};

/// The particle system id of the weather, less its kind (no entity has
/// it).
const WEATHER_ID: u64 = u64::MAX - 0x5745;

/// Fog and weather into `scene`, over the sky already there.
pub(super) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    atmo: &mut AtmoState,
    world_wind: WorldWind,
    fog_tint: FogTint,
) {
    scene.atmosphere.fog = None;
    scene.atmosphere.volumetric_fog = None;
    let tick = world.time().tick;
    let orthographic = matches!(
        scene.frame.camera.projection,
        Projection::Orthographic { .. }
    );
    // Fog, declared or from the weather.
    if let Some(v) = read_resource::<record::Fog>(world, layouts.fog.as_ref())
        && v.enabled
    {
        let mut fog = Fog {
            color: rgb(&v.color),
            density: v.density,
            start: v.start,
            end: v.end,
            height_density: v.height_density,
            height: v.height,
            falloff: v.falloff,
            sun_color: rgb(&v.sun_color),
            sun_power: v.sun_power,
            max_opacity: v.max_opacity,
            sky: v.sky,
        };
        if let Some((t, sun)) = fog_tint {
            fog.color = fog.color.lerp(t, 0.75);
            if let Some(sun) = sun {
                fog.sun_color = sun;
            }
        }
        // Fog.volumetric: its colour is the scattering albedo, lit by
        // the sun, lamps and environment, not a self-emitting haze.
        if v.volumetric {
            scene.atmosphere.volumetric_fog = Some(og_render::VolumetricFog {
                color: fog.color,
                density: fog.density,
                start: fog.start,
                end: fog.end,
                max_opacity: fog.max_opacity,
                height: fog.height,
                height_density: fog.height_density,
                falloff: fog.falloff,
                scattering: v.scattering,
                anisotropy: v.anisotropy,
                distance: v.volumetric_distance,
            });
        }
        scene.atmosphere.fog = Some(fog);
    }
    // Lightning builds storm towers into the low layer, before the light
    // is dimmed under the cover.
    if let Some(st) = read_resource::<record::WeatherState>(world, layouts.weather_state.as_ref())
        && let Some(c) = scene.atmosphere.clouds.as_mut()
    {
        c.storm(st.lightning / 6.0);
    }
    let weather = read_resource::<record::Weather>(world, layouts.weather.as_ref());
    if weather.is_none()
        && let Some(c) = scene.atmosphere.clouds
    {
        c.light_scene(scene);
    }
    let mut falling = None;
    if let Some(w) = weather {
        // The weather drawn (og.Weather's drawn fields): after a switch,
        // the new kind building and the one before thinning out.
        let drawn = crate::bind::weather::drawn(&w);
        let layer = orthographic.then_some(w.layer);
        let wind = w.wind + world_wind.velocity;
        let look_of = |kind: u32, intensity: f32| {
            og_render::weather(kind, intensity, wind, w.radius, rgb(&w.tint), w.dim, layer)
        };
        let building = look_of(drawn.kind, drawn.intensity);
        let fading = look_of(drawn.fading_kind, drawn.fading_intensity);
        let both = drawn.intensity + drawn.fading_intensity;
        let share = if both > 0.0 {
            drawn.fading_intensity / both
        } else {
            0.0
        };
        let look = building.clone().and(&fading, share);
        // The sky closes to the weather's cover and the light dims once;
        // a deck the weather brought drifts on the world's wind.
        let declared = scene.atmosphere.clouds.is_some();
        look.light_scene(scene);
        if let Some(deck) = scene.atmosphere.clouds.as_mut().filter(|_| !declared) {
            let aloft = world_wind.aloft();
            deck.low.wind += glam::Vec2::new(aloft.x, aloft.z);
            deck.middle.wind += glam::Vec2::new(aloft.x, aloft.z) * 1.5;
            deck.high.wind += glam::Vec2::new(aloft.x, aloft.z) * 2.5;
        }
        if scene.atmosphere.fog.is_none()
            && let Some(mut fog) = look.fog
        {
            if let Some((t, sun)) = fog_tint {
                fog.color = fog.color.lerp(t, 0.5);
                if let Some(sun) = sun {
                    fog.sun_color = sun;
                }
            }
            scene.atmosphere.fog = Some(fog);
        }
        // Each kind's particles from its own emitter, so the ones in the
        // air stay through a switch and the faded kind's fall out.
        for (kind, intensity, l) in [
            (drawn.kind, drawn.intensity, &building),
            (drawn.fading_kind, drawn.fading_intensity, &fading),
        ] {
            let Some(emitter) = &l.emitter else {
                continue;
            };
            // The emitter is set again only when its inputs change (its
            // intensity changes its emission alone, so the particles in
            // the air stay).
            let key: Vec<u32> = [
                intensity,
                wind.x,
                wind.y,
                wind.z,
                w.radius,
                layer.map_or(f32::NAN, |l| l as f32),
            ]
            .iter()
            .map(|x| x.to_bits())
            .chain([w.tint.r.to_bits(), w.tint.g.to_bits(), w.tint.b.to_bits()])
            .collect();
            let handle = match atmo.weather.iter_mut().find(|(k, ..)| *k == kind) {
                Some((_, was, handle)) => {
                    if *was != key {
                        scene.set_emitter(*handle, emitter.clone());
                        *was = key;
                    }
                    *handle
                }
                None => {
                    let handle = scene.add_emitter(emitter.clone());
                    atmo.weather.push((kind, key, handle));
                    handle
                }
            };
            let cam = &scene.frame.camera;
            let at = l.origin(cam.position, cam.target - cam.position);
            let at = if orthographic {
                Vec3::new(cam.position.x, cam.position.y + l.offset.y, 0.0)
            } else {
                at
            };
            scene.effects.particles.push(ParticleSystem::new(
                WEATHER_ID - u64::from(kind),
                handle,
                Mat4::from_translation(at),
                1,
                tick,
            ));
        }
        falling = Some(look);
    }

    lightning_and_surfaces(world, scene, layouts, tick, falling.as_ref());
}

/// og.WeatherState drawn: the lit surfaces' wetness, puddles and snow,
/// and the latest lightning strike for 0.6 s after its tick (a double
/// flash of the sky's light, a bolt from the cloud base to the ground and
/// a bright light where it lands). The surfaces lie under `falling`, the
/// weather now (its rain ripples the puddles, the shelter looks along its
/// fall). A pure function of the world's state.
fn lightning_and_surfaces(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    tick: u64,
    falling: Option<&og_render::WeatherLook>,
) {
    scene.atmosphere.surface_weather = None;
    let Some(st) = read_resource::<record::WeatherState>(world, layouts.weather_state.as_ref())
    else {
        return;
    };
    let lying = og_render::SurfaceWeather {
        wetness: st.wetness,
        puddles: st.puddles,
        snow: st.snow_depth / st.snow_cover.max(1e-3),
        shelter: st.shelter_size,
        dust: st.dust,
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
