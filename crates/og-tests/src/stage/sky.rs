//! Skies over the colonnade and weather over any scene: the colonnade
//! under Earth's physical sky at an hour ([`physical_sky_scene`]); clouds
//! of one low layer ([`low_clouds`]), a deck of stratocumulus
//! ([`deck_of`]) and a scene under them ([`clouded`]); og.Weather applied
//! as the runtime applies it ([`add_weather`]); and the colonnade in the
//! rain at night as lightning strikes ([`storm`], [`storm_update`]).

use crate::stage::colonnade::{colonnade, colonnade_camera};
use crate::stage::light::physical_light;
use glam::{Mat4, Vec3};
use og_render::{
    CirrusLayer, CloudKind, CloudLayer, Clouds, PhysicalAtmosphere, RenderScene, SurfaceWeather,
};

/// The colonnade at `hours` under the physical sky of `air`, lit by the
/// day-night look made physical (`DayNightLook::with_atmosphere`), the
/// sky's own air fading the distance. `into_sun`: the camera turns to face
/// the sun's bearing.
pub fn physical_sky_scene(hours: f32, air: PhysicalAtmosphere, into_sun: bool) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    let look = physical_light(&mut scene, hours, air);
    scene.frame.camera = colonnade_camera();
    if into_sun {
        let s = look.sun_direction;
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
        kind: CloudKind::Stratocumulus,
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

/// Puts `scene` under weather `kind` (an og-render `WEATHER_*` preset) at
/// `intensity` on `wind`, filling `radius` metres about its camera, as
/// og-runtime applies og.Weather: the sky closed to its cover and the light
/// dimmed once, the weather's fog where the scene declares none, its
/// particles placed over the camera, and what lies on the scene's surfaces
/// (its `surface_weather`, og.WeatherState's part) put under it: the rain
/// on them and the way it falls are the weather's, never a scene's.
pub fn add_weather(
    scene: &mut RenderScene,
    kind: u32,
    intensity: f32,
    wind: Vec3,
    radius: f32,
) -> og_render::WeatherLook {
    let look = og_render::weather(kind, intensity, wind, radius, Vec3::ONE, 1.0, None);
    look.light_scene(scene);
    if scene.atmosphere.fog.is_none() {
        scene.atmosphere.fog = look.fog;
    }
    scene.atmosphere.surface_weather = scene
        .atmosphere
        .surface_weather
        .map(|lying| lying.under(&look));
    if let Some(e) = look.emitter.clone() {
        let emitter = scene.add_emitter(e);
        scene.effects.particles.push(og_render::ParticleSystem::new(
            1,
            emitter,
            Mat4::from_translation(look.origin(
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

/// The wet colonnade in the rain at 22:30 under a closed deck, as
/// og.Weather and og.WeatherState compose it
/// ([`add_weather`]: the rain in the air, the dimmed
/// light, the drops on the puddles over half the ground), the camera low on
/// the road looking down the vista, 0.03 s after a strike 300 m down the
/// way.
pub fn storm() -> RenderScene {
    let mut scene = physical_sky_scene(22.5, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.clouds = Some(deck_of(0.9, 900.0));
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        puddles: 0.5,
        ..SurfaceWeather::default()
    });
    scene.frame.camera.position = Vec3::new(1.5, 1.6, 4.0);
    scene.frame.camera.target = Vec3::new(-1.0, 8.0, -30.0);
    add_weather(&mut scene, og_render::WEATHER_RAIN, 1.0, Vec3::ZERO, 18.0);
    // 300 m down the way, over the arch at its end: near enough that the
    // flash's light (its point light hangs over the root with a 600 m
    // reach) falls on the colonnade's faces towards the camera, so the
    // stone reads in the flash, and the bolt stands in the vista between
    // the rows. The bolt is a ribbon in the scene: past the default 1 km
    // far plane it would be clipped.
    scene.frame.camera.far = 4000.0;
    let _ = UNSTRUCK.set(Unstruck {
        environment: scene.lighting.environment.intensity,
        light: scene.lighting.light,
        clouds: scene.atmosphere.clouds.as_ref().map(|c| c.flash),
        lights: scene.lighting.lights.len(),
        ribbons: scene.effects.ribbons.len(),
    });
    og_render::add_lightning(&mut scene, STRIKE_AT, STRIKE_TOP, 3, STRIKE_SECONDS);
    scene
}

/// The storm's strike: 300 m down the way, over the arch at its end, from
/// a cloud base 900 m up, drawn `STRIKE_SECONDS` after it struck.
const STRIKE_AT: Vec3 = Vec3::new(-20.0, 0.0, -300.0);
const STRIKE_TOP: f32 = 900.0;
const STRIKE_SECONDS: f32 = 0.03;
/// Seconds between the storm's strikes after its frame: a flash lasts
/// 0.6 s and the storm's night without one is unlit, so they come close,
/// three in two seconds (a two-second clip loops on the same strike's age).
const STRIKE_EVERY: f32 = 2.0 / 3.0;

/// What a strike changes in the storm, as it stood before its strike.
struct Unstruck {
    environment: f32,
    light: og_render::DirectionalLight,
    clouds: Option<glam::Vec4>,
    lights: usize,
    ribbons: usize,
}

/// The storm before its strike (the same for every build of it).
static UNSTRUCK: std::sync::OnceLock<Unstruck> = std::sync::OnceLock::new();

/// `weather-lightning`'s frames: the rain's ticks, and after the scene's
/// own frames (its strike as drawn, `STRIKE_SECONDS` in) the strike going
/// on a 60th of a second a frame, the double flash and the bolt dying,
/// another strike (the next bolt) every `STRIKE_EVERY` seconds.
pub fn storm_update(scene: &mut RenderScene, frame: u32) {
    crate::stage::clock::tick_update(scene, frame);
    let settled = WEATHER_FRAMES - 1;
    let Some(base) = UNSTRUCK.get().filter(|_| frame > settled) else {
        return;
    };
    scene.lighting.environment.intensity = base.environment;
    scene.lighting.light = base.light;
    if let (Some(c), Some(flash)) = (scene.atmosphere.clouds.as_mut(), base.clouds) {
        c.flash = flash;
    }
    scene.lighting.lights.truncate(base.lights);
    scene.effects.ribbons.truncate(base.ribbons);
    let t = STRIKE_SECONDS + (frame - settled) as f32 / scene.frame.tick_rate.max(1.0);
    let n = (t / STRIKE_EVERY).floor();
    og_render::add_lightning(
        scene,
        STRIKE_AT,
        STRIKE_TOP,
        3 + n as u32,
        t - n * STRIKE_EVERY,
    );
}
