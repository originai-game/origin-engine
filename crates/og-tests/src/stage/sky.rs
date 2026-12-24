//! Skies over the colonnade and weather over any scene: the colonnade
//! under Earth's physical sky at an hour ([`physical_sky_scene`]); clouds
//! of one low layer ([`low_clouds`]), a deck of stratocumulus
//! ([`deck_of`]) and a scene under them ([`clouded`]); og.Weather applied
//! as the runtime applies it ([`add_weather`]); and the colonnade in a
//! thunderstorm at night as lightning strikes ([`storm`], [`storm_update`]).

use crate::stage::colonnade::{colonnade, colonnade_camera};
use crate::stage::light::physical_light;
use glam::{Mat4, Vec3};
use og_render::{
    CirrusLayer, CloudKind, CloudLayer, Clouds, DrawnWeather, PhysicalAtmosphere, RenderScene,
    SurfaceWeather, WeatherFacts, WeatherKind,
};

/// The colonnade at `hours` under the sky of `air`, lit by its sun and
/// moon (`stage::light::physical_light`), the sky's own air fading the
/// distance. `into_sun`: the camera turns to face
/// the sun's bearing.
pub fn physical_sky_scene(hours: f32, air: PhysicalAtmosphere, into_sun: bool) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    let s = physical_light(&mut scene, hours, air);
    scene.frame.camera = colonnade_camera();
    if into_sun {
        let bearing = Vec3::new(s.x, 0.0, s.z).normalize_or(Vec3::NEG_Z);
        // Tilted up with the sun (a 15° pitch at most), so a sun up to
        // about 40° high stands in the frame with its glow.
        let lift = (s.y.max(0.0).asin() - 0.05).clamp(0.07, 0.26).tan();
        scene.frame.camera.target =
            scene.frame.camera.position + bearing * 40.0 + Vec3::Y * 40.0 * lift;
    }
    scene
}

/// Clouds of the one low layer `low`, nothing over it.
pub fn low_clouds(low: CloudLayer) -> Clouds {
    Clouds {
        low,
        middle: CloudLayer {
            coverage: 0.0,
            ..CloudLayer::middle()
        },
        high: CirrusLayer {
            coverage: 0.0,
            ..CirrusLayer::default()
        },
        ..Clouds::default()
    }
}

/// A deck of stratocumulus `coverage` over the sky, its base `base` metres
/// up: dark cores and light seams under it.
pub fn deck_of(coverage: f32, base: f32) -> Clouds {
    low_clouds(CloudLayer {
        form: CloudKind::Stratocumulus.form(),
        mix: 0.0,
        coverage,
        base,
        ..CloudLayer::default()
    })
}

/// `scene` under `clouds`, the light dimmed by their cover as the runtime
/// does, the camera tilted up to the sky.
pub fn clouded(mut scene: RenderScene, clouds: Clouds) -> RenderScene {
    clouds.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(clouds);
    scene.frame.camera.target += Vec3::Y * 14.0;
    scene
}

/// Puts `scene` under weather `kind` at `intensity` (its preset's facts,
/// as og.Weather draws them once it has followed the game's), with
/// og.Wind's velocity `wind` (the weather's own wind added along it, +x
/// when it is still), its particles filling `radius` metres about the
/// camera, as og-runtime applies og.Weather: the sky closed to its cover
/// and the light dimmed under it and through its air, its fog added to
/// the scene's, its particles placed over the camera, and what lies on
/// the scene's surfaces (its `surface_weather`, og.WeatherState's part)
/// put under it: the rain on them and the way it falls are the
/// weather's, never a scene's.
pub fn add_weather(
    scene: &mut RenderScene,
    kind: WeatherKind,
    intensity: f32,
    wind: Vec3,
    radius: f32,
) -> og_render::WeatherLook {
    let body = og_render::WeatherBody::of(kind);
    add_weather_of(scene, &kind.form(), &body, intensity, wind, radius)
}

/// [`add_weather`] for a weather a scene declares: its facts `form` and
/// what it is made of, `body`.
pub fn add_weather_of(
    scene: &mut RenderScene,
    form: &og_render::WeatherForm,
    body: &og_render::WeatherBody,
    intensity: f32,
    wind: Vec3,
    radius: f32,
) -> og_render::WeatherLook {
    let drawn = DrawnWeather::now(form, intensity, &WeatherFacts::PRESET);
    let along = Vec3::new(wind.x, 0.0, wind.z)
        .try_normalize()
        .unwrap_or(Vec3::X);
    let wind = wind + along * drawn.facts.wind;
    let eye = scene.frame.camera.position;
    let clear = og_render::WeatherBody::CLEAR;
    let look = og_render::weather(&drawn, [body, &clear], wind, eye, radius, None);
    look.light_scene(scene);
    if let Some(fog) = look.fog {
        scene.atmosphere.fog = Some(match scene.atmosphere.fog {
            Some(declared) => declared.and(&fog),
            None => fog,
        });
    }
    scene.atmosphere.surface_weather = scene
        .atmosphere
        .surface_weather
        .map(|lying| lying.under(&look));
    scene.atmosphere.falling = look.falling();
    for (i, p) in look.precipitation.iter().enumerate() {
        let emitter = scene.add_emitter(p.emitter.clone());
        scene.effects.particles.push(og_render::ParticleSystem::new(
            1 + i as u64,
            emitter,
            Mat4::from_translation(p.origin(
                scene.frame.camera.position,
                scene.frame.camera.target - scene.frame.camera.position,
            )),
            7,
            0,
        ));
    }
    look
}

/// Frames a weather scene runs before its capture.
pub const WEATHER_FRAMES: u32 = 240;

/// The wet colonnade in a thunderstorm at 22:30, as og.Weather and
/// og.WeatherState compose it ([`add_weather`]: the storm's own deck of
/// nimbostratus and cumulonimbus, its rain in the air, its gusty gale, the
/// drops on the puddles over half the ground), the camera low on the road
/// looking down the vista. Unstruck as built: the night settles (the
/// exposure adapts to it) and the strike comes at [`STRIKE_FRAME`]
/// ([`storm_update`]), so the frame drawn is a dark-adapted eye's
/// [`STRIKE_SECONDS`] into a strike 300 m down the way.
pub fn storm() -> RenderScene {
    let mut scene = physical_sky_scene(22.5, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        puddles: 0.5,
        ..SurfaceWeather::default()
    });
    scene.frame.camera.position = Vec3::new(1.5, 1.6, 4.0);
    scene.frame.camera.target = Vec3::new(-1.0, 8.0, -30.0);
    add_weather(&mut scene, WeatherKind::Storm, 1.0, Vec3::ZERO, 18.0);
    // 300 m down the way, over the arch at its end: near enough that the
    // channel's light (from 100 m up it, a 600 m reach) falls on the
    // colonnade's faces towards the camera, so the stone reads in the
    // flash, and the bolt stands in the vista between the rows. The bolt
    // is a ribbon in the scene: past the default 1 km far plane it would
    // be clipped.
    scene.frame.camera.far = 4000.0;
    let _ = UNSTRUCK.set(Unstruck {
        clouds: scene.atmosphere.clouds.as_ref().map(|c| c.flash),
        lights: scene.lighting.lights.len(),
        ribbons: scene.effects.ribbons.len(),
    });
    scene
}

/// The storm's strike: 300 m down the way, over the arch at its end, from
/// the deck's base, drawn `STRIKE_SECONDS` after it struck.
const STRIKE_AT: Vec3 = Vec3::new(-20.0, 0.0, -300.0);
const STRIKE_SECONDS: f32 = 0.03;
/// The frame the storm's first strike comes at: [`STRIKE_SECONDS`] before
/// the scene's last frame (at 60 frames a second), after the night has
/// settled.
pub const STRIKE_FRAME: u32 = WEATHER_FRAMES - 1 - (STRIKE_SECONDS * 60.0 + 0.5) as u32;
/// Seconds between the storm's strikes after its frame: a flash lasts
/// 0.6 s and the storm's night without one is unlit, so they come close,
/// three in two seconds (a two-second clip loops on the same strike's age).
const STRIKE_EVERY: f32 = 2.0 / 3.0;

/// What a strike changes in the storm, as it stood before its strike.
struct Unstruck {
    clouds: Option<glam::Vec4>,
    lights: usize,
    ribbons: usize,
}

/// The storm before its strike (the same for every build of it).
static UNSTRUCK: std::sync::OnceLock<Unstruck> = std::sync::OnceLock::new();

/// `weather-lightning`'s frames: the rain's ticks, the night unstruck
/// until [`STRIKE_FRAME`], then the strike going on a 60th of a second a
/// frame (the scene's own last frame `STRIKE_SECONDS` in), the double
/// flash and the bolt dying, another strike (the next bolt) every
/// `STRIKE_EVERY` seconds, each from the deck's base as og-runtime draws
/// it.
pub fn storm_update(scene: &mut RenderScene, frame: u32) {
    crate::stage::clock::tick_update(scene, frame);
    let Some(base) = UNSTRUCK.get() else {
        return;
    };
    if let (Some(c), Some(flash)) = (scene.atmosphere.clouds.as_mut(), base.clouds) {
        c.flash = flash;
    }
    scene.lighting.lights.truncate(base.lights);
    scene.effects.ribbons.truncate(base.ribbons);
    if frame < STRIKE_FRAME {
        return;
    }
    let t = (frame - STRIKE_FRAME) as f32 / scene.frame.tick_rate.max(1.0);
    let n = (t / STRIKE_EVERY).floor();
    let top = scene.atmosphere.clouds.map_or(STRIKE_AT.y + 600.0, |c| {
        c.low_base().max(STRIKE_AT.y + 50.0)
    });
    og_render::add_lightning(scene, STRIKE_AT, top, 3 + n as u32, t - n * STRIKE_EVERY);
}
