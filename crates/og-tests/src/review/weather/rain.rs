//! `weather-rain`: rain on a street at dusk, and the same street drying
//! after it (`@drying`).

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::square::{high_street, light_lanterns};
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, PhysicalAtmosphere, RenderScene, SurfaceWeather};

/// What the street is under.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Weather {
    /// Rain on a 4 m/s wind, the deck closed over it.
    Rain,
    /// Half an hour after the rain under a clearing deck: still puddles on
    /// a street drying from its high spots, no rain falling.
    Drying,
}

/// `weather-rain`: rain, wet surfaces and their shelter, as og.Weather and
/// og.WeatherState compose them (`crate::stage::sky::add_weather`), on the
/// old town's high street at dusk (`crate::stage::square::high_street`). Down the middle the soaked setts, their hollows
/// holding rippling puddles that mirror the lit lamps and the house fronts
/// through SSR (the screen's reflection, the dusk sky being dim); the
/// pavements' flags, their relief filling with water in its low parts
/// first; on the right a lacquered car whose clearcoat sheds the water
/// (the model's KHR_materials_clearcoat, no pores to fill); the lamps'
/// bulbs excluded from the weather (`StandardMaterial.weathering` 0). On
/// the left a market stall stands on the pavement, open to the street:
/// the rain (4 mm an hour, its 1.2 mm drops falling 4.7 m/s), slanted some
/// 23 degrees by its own 2 m/s breeze across the street (+x: no og.Wind),
/// leaves the ground under its roof dry in a patch shifted downwind (onto
/// the setts) of the roof (the weather's shelter map seen along the fall).
/// The rain's streaks fill the view over the frames (`WEATHER_FRAMES`).
pub(super) fn weather_rain(g: &mut GfxScene) -> Result<(), String> {
    g.scene = street(Weather::Rain);
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-rain@drying`: the street with no rain falling, wetness under
/// one and still puddles: the high spots of the setts and the flags
/// dry first, the hollows and the puddles' shores stay dark, and the
/// still puddles mirror the lamps and the sky (SSR reads the frame
/// before: [`crate::SSR_FRAMES`]).
pub(super) fn drying(g: &mut GfxScene) -> Result<(), String> {
    g.scene = street(Weather::Drying);
    g.frames = crate::SSR_FRAMES;
    g.update = None;
    Ok(())
}

/// An overcast physical sky at `hours`.
fn overcast(scene: &mut RenderScene, hours: f32, coverage: f32) {
    crate::stage::light::physical_light(scene, hours, PhysicalAtmosphere::EARTH);
    scene.atmosphere.clouds = Some(crate::stage::sky::deck_of(coverage, 900.0));
}

/// The old town's high street at dusk, its iron lamps lit along the kerbs,
/// a little lacquered city car parked by one and a market stall on the
/// left pavement, under `weather`.
fn street(weather: Weather) -> RenderScene {
    let mut scene = RenderScene::new();
    overcast(
        &mut scene,
        18.5,
        match weather {
            Weather::Rain => 0.8,
            Weather::Drying => 0.55,
        },
    );
    // The street's lamps lit, their lanterns bright under the dusk.
    let lanterns = high_street(&mut scene, 100.0);
    light_lanterns(&mut scene, &lanterns, 40.0, 0, 12.0);
    // A lacquered city car parked by the kerb: its clearcoat sealed, no
    // pores to fill (the model's own KHR_materials_clearcoat).
    kit::prop(&mut scene, "car").place(&mut scene, Vec3::new(2.6, 0.0, -11.0), 1.62, 1.45);
    // The market stall (`crate::stage::square::canopy`, built facing +z over x -4..4,
    // z -9..-3) turned to face the street from the left pavement, between
    // its lamps: its roof over x -7..-1, z -13..-5.
    let stall = scene.objects.instances.len();
    crate::stage::square::canopy(&mut scene, false);
    let onto_pavement = Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(2.0, 0.0, -9.0),
    );
    for i in &mut scene.objects.instances[stall..] {
        i.transform = onto_pavement * i.transform;
    }
    scene.frame.camera = Camera {
        position: Vec3::new(-1.4, 1.6, 6.0),
        target: Vec3::new(0.8, 2.4, -30.0),
        ..Default::default()
    };
    match weather {
        Weather::Rain => {
            scene.atmosphere.surface_weather = Some(SurfaceWeather {
                wetness: 1.0,
                puddles: 0.75,
                puddle_size: 2.5,
                ..SurfaceWeather::default()
            });
            crate::stage::sky::add_weather(
                &mut scene,
                og_render::WeatherKind::Rain,
                1.0,
                Vec3::ZERO,
                18.0,
            );
        }
        Weather::Drying => {
            scene.atmosphere.surface_weather = Some(SurfaceWeather {
                wetness: 0.45,
                puddles: 0.6,
                puddle_size: 2.5,
                ..SurfaceWeather::default()
            });
            // Lit under its deck as the runtime lights a clouded scene.
            if let Some(clouds) = scene.atmosphere.clouds {
                clouds.light_scene(&mut scene);
            }
        }
    }
    scene
}
