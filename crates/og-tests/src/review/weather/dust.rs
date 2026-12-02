//! `weather-dust`: dust lying on an oasis hamlet's yard; `weather-sandstorm`:
//! the hamlet in a sandstorm.

use super::ground::{bx, ground, mottled, relief};
use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::mesh::put;
use glam::{Mat4, Vec3};
use og_render::{Camera, PhysicalAtmosphere, RenderScene, StandardMaterial, SurfaceWeather};

/// `weather-dust`: `SurfaceWeather.dust` on an oasis hamlet's yard in the
/// late afternoon after a dust storm. Sand lies on what faces up (the
/// adobe houses' flat roofs, the crates' and barrels' lids, the low
/// sandstone walls' tops) and drifts into the yard's low parts (its relief
/// map), while every wall's face keeps its own colour; in front, a
/// once-polished steel drum and a blue glazed tile are dulled by it (the
/// dust takes their gloss). Palms lean over the houses.
pub(super) fn weather_dust(g: &mut GfxScene) -> Result<(), String> {
    g.scene = desert();
    Ok(())
}

/// `weather-sandstorm`: the same yard, its dust lying, in og.Weather's
/// sandstorm at intensity 1 (no og.Wind, no og.Fog): a wall of sand on a
/// 16 m/s gale, 200 m to see, thickest in its lowest tens of metres, the
/// low sun dim and diffuse through it, puffs of sand flying past the
/// camera. Its particles fill the view over the frames (`WEATHER_FRAMES`).
pub(super) fn sandstorm(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = desert();
    crate::stage::sky::add_weather(
        &mut scene,
        og_render::WeatherKind::Sandstorm,
        1.0,
        Vec3::ZERO,
        18.0,
    );
    g.scene = scene;
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

fn desert() -> RenderScene {
    let mut scene = RenderScene::new();
    crate::stage::light::physical_light(&mut scene, 16.8, PhysicalAtmosphere::EARTH);
    let packed = StandardMaterial {
        color: Vec3::new(1.15, 0.95, 0.72),
        map: scene.add_texture(mottled([0.55, 0.42, 0.3], 41)).slot(),
        aoMap: scene.add_texture(relief(43)).slot(),
        aoMapIntensity: 0.5,
        roughness: 0.9,
        ..Default::default()
    };
    ground(&mut scene, 400.0, 40.0, packed);
    let sandstone = StandardMaterial {
        color: Vec3::new(0.5, 0.3, 0.2),
        map: scene.add_texture(mottled([0.95, 0.9, 0.85], 47)).slot(),
        roughness: 0.85,
        ..Default::default()
    };
    // The yard's low walls and a well kerb.
    for (size, at) in [
        (Vec3::new(7.0, 0.9, 0.5), Vec3::new(-4.5, 0.45, -3.5)),
        (Vec3::new(0.5, 0.9, 5.0), Vec3::new(4.8, 0.45, -6.0)),
        (Vec3::new(1.6, 0.6, 1.6), Vec3::new(0.6, 0.3, -9.0)),
    ] {
        bx(&mut scene, size, at, sandstone);
    }
    let adobe = kit::prop(&mut scene, "adobe");
    // The skirt the model stands on sinks into the yard.
    for (x, z, yaw, h) in [
        (-4.6f32, -11.5f32, 0.25f32, 4.2f32),
        (3.6, -14.5, -0.35, 4.6),
        (-12.0, -18.0, 0.6, 4.0),
        (11.0, -20.0, -0.7, 3.8),
    ] {
        adobe.place(&mut scene, Vec3::new(x, -0.15, z), yaw, h);
    }
    let palm = kit::prop(&mut scene, "palm");
    for (x, z, yaw, h) in [
        (-0.8f32, -15.5f32, 0.4f32, 7.5f32),
        (7.5, -11.0, 2.2, 6.4),
        (-8.5, -9.0, 4.0, 7.0),
        (-16.0, -24.0, 1.1, 8.0),
        (15.0, -26.0, 5.0, 7.2),
    ] {
        palm.place(&mut scene, Vec3::new(x, 0.0, z), yaw, h);
    }
    let crate_ = kit::prop(&mut scene, "crate");
    let barrel = kit::prop(&mut scene, "barrel");
    crate_.place(&mut scene, Vec3::new(2.4, 0.0, -7.0), 0.3, 0.6);
    crate_.place(&mut scene, Vec3::new(2.5, 0.6, -7.05), 0.1, 0.6);
    crate_.place(&mut scene, Vec3::new(3.6, 0.0, -6.4), -0.4, 0.6);
    barrel.place(&mut scene, Vec3::new(-2.8, 0.0, -8.4), 0.0, 1.0);
    barrel.place(&mut scene, Vec3::new(-3.6, 0.0, -7.6), 1.4, 1.0);
    // A polished steel drum standing in the yard, a glazed tile slab.
    let drum =
        og_render::geometry::primitives::cylinder(&og_render::geometry::primitives::Cylinder {
            radius_top: 0.35,
            radius_bottom: 0.35,
            height: 0.95,
            radial_segments: 48,
            ..Default::default()
        });
    put(
        &mut scene,
        drum,
        StandardMaterial {
            color: Vec3::new(0.8, 0.8, 0.82),
            metalness: 1.0,
            roughness: 0.2,
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(-1.4, 0.475, -5.2)),
    );
    bx(
        &mut scene,
        Vec3::new(1.4, 0.1, 1.4),
        Vec3::new(1.0, 0.05, -4.6),
        StandardMaterial {
            color: Vec3::new(0.05, 0.25, 0.45),
            roughness: 0.1,
            ..Default::default()
        },
    );
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        dust: 0.8,
        dust_color: Vec3::new(0.86, 0.74, 0.56),
        ..SurfaceWeather::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(1.0, 3.2, 3.0),
        target: Vec3::new(-0.3, 1.6, -12.0),
        ..Default::default()
    };
    // The yard turned to face away from the low sun in the west, which
    // stands behind the camera's left shoulder: what the dust lies on
    // faces the light. Seen against the sun the yard lies in the long
    // shadows of the houses and palms, lit by the sky alone, and the dust
    // the frame is about does not read.
    let turn = Mat4::from_rotation_y(-2.29);
    for i in &mut scene.objects.instances {
        i.transform = turn * i.transform;
    }
    let camera = &mut scene.frame.camera;
    camera.position = turn.transform_point3(camera.position);
    camera.target = turn.transform_point3(camera.target);
    scene
}
