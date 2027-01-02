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

/// What the weather's frame is drawn by.
pub(super) struct Host {
    /// Whether the world is a lifelike one: a weather wets and covers it.
    pub lifelike: bool,
    /// Whether a loading screen waits for what the scene is drawn with.
    pub loads: bool,
    /// Whether a display's last frame had something in it that cannot be
    /// drawn wet yet, and snowed on ([`og_render::FrameStats::weather_lacks`]).
    pub lacks: [bool; 2],
}

/// How much of the wetness and of the snow that lie is drawn, 0 to 1. None
/// while something in the picture could only be drawn without, so that it
/// comes everywhere at once, over [`COMES_IN`]; all of it where nothing is
/// waited for.
pub(super) struct Lies {
    shown: [f32; 2],
    tick: u64,
}

/// How long wetness or snow that had to wait takes to come (s).
const COMES_IN: f32 = 2.0;

impl Default for Lies {
    fn default() -> Self {
        Lies {
            shown: [1.0; 2],
            tick: 0,
        }
    }
}

impl Lies {
    /// At `tick`, `seconds` of them being so long, with `there` the wetness
    /// and the snow that lie.
    fn step(&mut self, lacks: [bool; 2], there: [bool; 2], tick: u64, seconds: f32) -> [f32; 2] {
        self.tick = tick;
        for ((shown, lacks), there) in self.shown.iter_mut().zip(lacks).zip(there) {
            *shown = match (there, lacks) {
                (false, _) => f32::from(u8::from(!lacks)),
                (true, true) if *shown == 0.0 => 0.0,
                (true, _) => (*shown + seconds / COMES_IN).min(1.0),
            };
        }
        self.shown
    }
}

/// How deep a distance fog lies over the eye (m), for what it hides of the
/// sky: its density has no top of its own.
const FOG_DEPTH: f32 = 150.0;

/// The share of `fog` that covers the sky high up where it names none
/// (og.Fog.sky -1): what its distance fog hides lying [`FOG_DEPTH`] deep, of
/// what it hides over the 5 km the sky is drawn behind. Height fog ends on
/// its own and is hidden whole by both.
fn lying_overhead(fog: &record::Fog, eye: f32) -> f32 {
    const FAR: f32 = 5000.0;
    let ramp = fog.end - fog.start;
    // A ramp's visibility is its length (`Fog::per_metre`).
    let density = fog.density.max(0.0)
        + if ramp > 0.0 {
            Fog::per_metre(ramp)
        } else {
            0.0
        };
    let over = eye - fog.height;
    let falloff = fog.falloff.max(1e-4);
    let column = fog.height_density.max(0.0)
        * ((-over).max(0.0) + og_core::math::exp(-falloff * over.max(0.0)) / falloff);
    let hidden = |depth: f32| 1.0 - og_core::math::exp(-(density * depth + column));
    // (Never 0, which would leave the horizon clear behind fogged land.)
    (hidden(FOG_DEPTH) / hidden(FAR).max(1e-6)).clamp(0.01, 1.0)
}

/// Fog and weather into `scene`, over the sky already there.
pub(super) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    atmo: &mut AtmoState,
    world_wind: WorldWind,
    host: Host,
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
            sky: if v.sky < 0.0 {
                lying_overhead(&v, scene.frame.camera.position.y)
            } else {
                v.sky
            },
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
        lightning_and_surfaces(world, scene, layouts, (atmo, host.lacks), tick, None);
        scene.atmosphere.weather_ahead = None;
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
    let (state, due) =
        lightning_and_surfaces(world, scene, layouts, (atmo, host.lacks), tick, Some(&look));
    // (Its rain and snow lie where og.WeatherState is, or will be once they
    // fall: `crate::bind::weather::before_tick`. What they take compiles once
    // no loading screen waits for the scene's own. 2D ones are sprites.)
    scene.atmosphere.weather_ahead = (!orthographic).then(|| {
        let lies = !host.loads && (state || w.settles && host.lifelike);
        og_render::WeatherAhead {
            waits: host.loads,
            lies,
            due,
        }
    });
    // Strikes need an og.WeatherState, as the tick that draws them does.
    scene.atmosphere.lightning = drawn.facts.lightning > 0.0 && state;
}

/// og.WeatherState drawn: the lit surfaces' wetness, puddles and snow,
/// and the latest lightning strike for 0.6 s after its tick (a double
/// flash in the clouds and over the land, a bolt from the cloud base to
/// the ground). The surfaces lie under `falling`, the weather now (its
/// rain ripples the puddles, the shelter looks along its fall); roofs keep
/// it off in a world without og.WeatherState too. A pure function of the
/// world's state, but for what of it has to wait on a display ([`Lies`]).
/// Returns whether there is an og.WeatherState, and whether any waits.
fn lightning_and_surfaces(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AtmoLayouts,
    (atmo, lacks): (&mut AtmoState, [bool; 2]),
    tick: u64,
    falling: Option<&og_render::WeatherLook>,
) -> (bool, bool) {
    scene.atmosphere.surface_weather = None;
    scene.atmosphere.lightning = false;
    scene.atmosphere.falling = falling.and_then(|look| look.falling());
    scene.atmosphere.blown = falling.and_then(|look| look.blown());
    let Some(st) = read_resource::<record::WeatherState>(world, layouts.weather_state.as_ref())
    else {
        return (false, false);
    };
    let there = [st.wetness.max(st.puddles) > 0.0, st.snow_depth > 0.0];
    let passed = world.time().seconds(tick.saturating_sub(atmo.lies.tick)) as f32;
    let [wet, snowed] = atmo.lies.step(lacks, there, tick, passed);
    let due = there[0] && wet == 0.0 || there[1] && snowed == 0.0;
    let lying = og_render::SurfaceWeather {
        wetness: st.wetness * wet,
        puddles: st.puddles * wet,
        snow: st.snow_depth * snowed / st.snow_cover.max(1e-3),
        shelter: st.shelter_size,
        // (Thinner than this it moves one pixel in two hundred by two levels
        // of 255, and would cost what a storm's does until rain washes the
        // last of it off.)
        dust: if st.dust < 1.0 / 256.0 { 0.0 } else { st.dust },
        dust_color: rgb(&st.dust_color),
        snow_depth: st.snow_depth * snowed,
        ..Default::default()
    };
    // (Without anything wet to draw the surfaces stay dry under the rain.)
    if wet > 0.0 || lying.snow + lying.dust > 0.0 {
        scene.atmosphere.surface_weather = Some(falling.map_or(lying, |look| lying.under(look)));
    }
    let strikes = st.strikes;
    if strikes == 0 {
        return (true, due);
    }
    let elapsed = (tick as u32).wrapping_sub(st.last_strike);
    // Guard against a rewind/restore whose tick lies ahead of the wrapped u32.
    if tick < u64::from(st.last_strike) && u64::from(st.last_strike) - tick < (1u64 << 31) {
        return (true, due);
    }
    let since = world.time().seconds(u64::from(elapsed));
    let at = st.strike_position;
    let top = scene
        .atmosphere
        .clouds
        .map_or(at.y + 600.0, |c| c.low_base().max(at.y + 50.0));
    og_render::add_lightning(scene, at, top, strikes, since as f32);
    (true, due)
}

#[test]
fn what_had_to_wait_comes_in_from_nothing_and_the_rest_is_there_at_once() {
    let tenth = |lies: &mut Lies, lacks, there| lies.step([false, lacks], [true, there], 0, 0.1)[1];
    // Nothing is waited for: a first frame has all that lies.
    assert_eq!(Lies::default().step([true; 2], [true; 2], 0, 0.1), [1.0; 2]);
    // It begins while something cannot show it: none, until all can.
    let mut lies = Lies::default();
    for _ in 0..30 {
        assert_eq!(tenth(&mut lies, true, false), 0.0);
        assert_eq!(tenth(&mut lies, true, true), 0.0);
    }
    let came: Vec<f32> = (0..21).map(|_| tenth(&mut lies, false, true)).collect();
    assert!(
        came[0] > 0.0 && came.is_sorted() && came[18] < 1.0,
        "{came:?}"
    );
    assert_eq!(came[20], 1.0);
    // What comes into view later, still lacking its own, takes none away.
    assert_eq!(tenth(&mut lies, true, true), 1.0);
    // And where nothing lacks it, the next snow shows from its first flake.
    assert_eq!(tenth(&mut lies, false, false), 1.0);
    assert_eq!(tenth(&mut lies, false, true), 1.0);
}

#[test]
fn a_fog_that_names_no_share_of_the_sky_hides_it_by_how_thick_it_is() {
    let over = |density, end, height_density, eye| {
        let fog = record::Fog {
            density,
            end,
            height_density,
            falloff: 0.05,
            ..Default::default()
        };
        assert!(fog.sky < 0.0);
        lying_overhead(&fog, eye)
    };
    // Haze over a far view, by density or by a ramp, leaves the sky; a fog one sees 150 m in does not.
    let (haze, thick) = (over(0.0007, 0.0, 0.0, 2.0), over(0.02, 0.0, 0.0, 2.0));
    assert!(haze > 0.0 && haze < 0.15 && thick > 0.9, "{haze} {thick}");
    assert!(over(0.0, 4000.0, 0.0, 2.0) < 0.15 && over(0.0, 150.0, 0.0, 2.0) > 0.9);
    // Height fog has its own top: all that lies over the eye covers the sky, from in it and from above.
    assert_eq!(over(0.0, 0.0, 0.01, 2.0), 1.0);
    assert_eq!(over(0.0, 0.0, 0.01, 60.0), 1.0);
}
