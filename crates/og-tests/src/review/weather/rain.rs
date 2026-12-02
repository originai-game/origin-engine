//! `weather-rain`: rain on a street at dusk, and the same street drying
//! after it (`@drying`).

use super::ground::{bx, mottled, relief};
use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, LightDesc, LightKind, PhysicalAtmosphere, RenderScene, StandardMaterial,
    SurfaceWeather, shapes,
};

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
/// og.WeatherState compose them (`atmo_scenes::add_weather`), on an old
/// town's street at dusk. Down the middle the soaked setts, their hollows
/// holding rippling puddles that mirror the lit lamps and the house fronts
/// through SSR (the screen's reflection, the dusk sky being dim); the
/// pavements' concrete, its relief map filling with water in its low parts
/// first; on the right a lacquered car whose clearcoat sheds the water
/// (the model's KHR_materials_clearcoat, no pores to fill); the lamps'
/// bulbs excluded from the weather (`StandardMaterial.weathering` 0). On
/// the left a market stall stands on the pavement, open to the street:
/// the rain, slanted 20 degrees by a 4 m/s wind across the street, leaves
/// the ground under its roof dry in a patch shifted downwind (+x, onto the
/// setts) of the roof (the weather's shelter map seen along the fall).
/// The rain's streaks fill the view over the frames (`WEATHER_FRAMES`).
pub(super) fn weather_rain(g: &mut GfxScene) -> Result<(), String> {
    g.scene = street(Weather::Rain);
    g.frames = crate::atmo_scenes::WEATHER_FRAMES;
    g.update = Some(crate::fx_scenes::tick_update);
    Ok(())
}

/// `weather-rain@drying`: the street with no rain falling, wetness under
/// one and still puddles: the high spots of the setts and the concrete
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
    crate::sky_scenes::physical_light(scene, hours, PhysicalAtmosphere::EARTH);
    scene.atmosphere.clouds = Some(crate::sky_scenes::deck_of(coverage, 900.0));
}

/// An old town's street at dusk: setts between kerbed pavements, ochre
/// townhouses shoulder to shoulder on both sides, iron lamps lit along the
/// kerbs, a little lacquered city car parked by one and a market stall on
/// the left pavement, under `weather`.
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
    let setts = kit::surface_tinted(&mut scene, "cobbles", [0.8, 0.78, 0.76]);
    let road = scene.add_mesh(kit::slab(
        Vec2::new(-4.0, -120.0),
        Vec2::new(4.0, 12.0),
        0.0,
        2.0,
    ));
    scene.add_instance(road, setts, Mat4::IDENTITY);
    let concrete = StandardMaterial {
        color: Vec3::new(0.42, 0.41, 0.39),
        map: scene.add_texture(mottled([0.9, 0.9, 0.88], 7)).slot(),
        aoMap: scene.add_texture(relief(13)).slot(),
        aoMapIntensity: 0.4,
        roughness: 0.92,
        ..Default::default()
    };
    let house = kit::prop(&mut scene, "townhouse");
    let lamp = kit::prop(&mut scene, "streetlamp");
    let bulb = scene.add_mesh(shapes::sphere(12, 8));
    let glow = scene.add_standard_material(StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.72, 0.45),
        emissiveIntensity: 12.0,
        weathering: 0.0,
        ..Default::default()
    });
    for side in [-1.0f32, 1.0] {
        // The pavement, its kerb 15 cm up.
        bx(
            &mut scene,
            Vec3::new(2.4, 0.15, 132.0),
            Vec3::new(side * 5.2, 0.075, -54.0),
            concrete,
        );
        // The houses' fronts on the pavement's back edge, facing the
        // street, each a little taller or lower than its neighbour.
        for k in 0..16 {
            let z = 6.0 - 7.8 * k as f32 + if side > 0.0 { 3.4 } else { 0.0 };
            let height = 11.5 + 2.5 * ((k as f32 * 2.3 + side).sin() * 0.5 + 0.5);
            house.place(
                &mut scene,
                Vec3::new(side * 8.75, 0.15, z),
                -side * std::f32::consts::FRAC_PI_2,
                height,
            );
        }
        for k in 0..5 {
            // An iron lamp on the kerb, its lantern lit.
            let z = -2.0 - 14.0 * k as f32 + if side > 0.0 { 7.0 } else { 0.0 };
            let foot = Vec3::new(side * 4.4, 0.15, z);
            lamp.place(&mut scene, foot, 0.0, 4.2);
            let at = foot + Vec3::Y * 3.35;
            scene.add_instance(
                bulb,
                glow,
                Mat4::from_scale_rotation_translation(Vec3::splat(0.16), Quat::IDENTITY, at),
            );
            scene.lighting.lights.push(LightDesc {
                kind: LightKind::Point,
                position: at - Vec3::new(side * 0.3, 0.2, 0.0),
                color: Vec3::new(1.0, 0.72, 0.45),
                intensity: 40.0,
                range: 18.0,
                radius: 0.0,
                cast_shadows: false,
                mobility: og_render::LightMobility::Movable,
            });
        }
    }
    // A lacquered city car parked by the kerb: its clearcoat sealed, no
    // pores to fill (the model's own KHR_materials_clearcoat).
    kit::prop(&mut scene, "car").place(&mut scene, Vec3::new(2.6, 0.0, -11.0), 1.62, 1.45);
    // The market stall (`sky_scenes::canopy`, built facing +z over x -4..4,
    // z -9..-3) turned to face the street from the left pavement, between
    // its lamps: its roof over x -7..-1, z -13..-5.
    let stall = scene.objects.instances.len();
    crate::sky_scenes::canopy(&mut scene, false);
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
            crate::atmo_scenes::add_weather(
                &mut scene,
                og_render::WEATHER_RAIN,
                1.0,
                Vec3::new(4.0, 0.0, 0.0),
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
