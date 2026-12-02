//! Image-based light: environment maps, their backgrounds and blends, grounded projection, sun extraction, the live sky capture.
//!
//! The maps are Poly Haven's Kloofendal Partly Cloudy (pure sky) and
//! Spruit Sunrise, CC0, at 1024×512 (`assets/env/`, their origins in
//! `assets/kit/README.md`), baked by og-render's `bake` as the cook bakes
//! them or loaded uncooked and prefiltered on the GPU. A scene lit by a
//! map alone draws its light at the map's own radiance
//! (`Environment::intensity` 1), as its background is drawn: the props
//! and the sky behind them are the photograph's.

use crate::atmo_scenes::{colonnade, colonnade_camera};
use crate::registry::{GfxScene, SceneDef, Variant};
use crate::sky_scenes::{low_clouds, physical_light};
use crate::stage::assets::asset;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::bake::{BakeDesc, Equirect, bake};
use og_render::{
    Background, Camera, CloudLayer, Clouds, DirectionalLight, EnvironmentMap, EnvironmentMapData,
    Material, PhysicalAtmosphere, RenderScene, StandardMaterial, shapes,
};

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("ibl-map", ibl_map).variants(&[
        Variant::look("blurry", blurry),
        Variant::look("blend", blend),
    ]),
    SceneDef::new("ibl-grounded", ibl_grounded),
    SceneDef::new("ibl-sun", ibl_sun),
    SceneDef::new("ibl-live-sky", ibl_live_sky),
];

/// The face size the scenes bake their maps at: the background is drawn
/// from the map's sharpest level, so it is as sharp as a 40° lens needs.
const BAKED_SIZE: u32 = 256;

/// The HDRI `assets/env/<name>.hdr`: its width, height and linear RGB.
fn hdri_pixels(name: &str) -> Result<(u32, u32, Vec<f32>), String> {
    let rel = format!("env/{name}.hdr");
    let bytes = asset(&rel)?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Hdr)
        .map_err(|e| format!("{rel}: {e}"))?
        .to_rgb32f();
    Ok((img.width(), img.height(), img.into_raw()))
}

/// The HDRI `name` baked as og-cook bakes an environment, its sun taken
/// out into the map's `sun` with `sun`.
fn hdri_map(name: &str, sun: bool) -> Result<EnvironmentMapData, String> {
    let (width, height, rgb) = hdri_pixels(name)?;
    bake(
        &Equirect {
            width,
            height,
            rgb: &rgb,
        },
        &BakeDesc {
            size: BAKED_SIZE,
            samples: 128,
            sun,
            ..Default::default()
        },
    )
}

/// A terrace of the kit's stone and grass below the hills.
fn terrace(scene: &mut RenderScene) {
    let grass = kit::surface_tinted(scene, "grass", [0.86, 1.0, 0.72]);
    let lawn = scene.add_mesh(kit::slab(
        Vec2::splat(-260.0),
        Vec2::splat(260.0),
        -0.02,
        7.0,
    ));
    scene.add_instance(lawn, grass, Mat4::IDENTITY);
    kit::hills(scene, None);
    let flags = kit::surface_tinted(scene, "cobbles", [0.95, 0.92, 0.86]);
    let floor = scene.add_mesh(kit::block(
        Vec3::new(-7.5, -0.3, -3.0),
        Vec3::new(7.5, 0.0, 3.5),
        2.0,
    ));
    scene.add_instance(floor, flags, Mat4::IDENTITY);
}

/// No sun light: the map lights the scene alone, at its own radiance.
fn map_alone(scene: &mut RenderScene) {
    scene.lighting.light = DirectionalLight {
        intensity: 0.0,
        cast_shadows: false,
        ..Default::default()
    };
    scene.lighting.environment.intensity = 1.0;
    scene.lighting.environment.background = Background::Sky;
}

/// A cooked environment map's light and background: a sculpture terrace
/// under a partly cloudy sky, two rows of five spheres on stone plinths,
/// roughness 0 to 1 from left to right, polished brass in front and white
/// marble behind on taller plinths, set between the front ones, lit by
/// the sky's map alone (no sun light), the map turned 0.6 rad and drawn
/// behind them (the background is the map's sharpest level). The brass
/// row shows the prefiltered levels from mirror to rough, the marble the
/// irradiance.
fn ibl_map(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let map = scene.add_environment_map(hdri_map("kloofendal", false)?);
    terrace(&mut scene);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    let sphere = scene.add_mesh(shapes::sphere(48, 32));
    for row in 0..2 {
        let (z, plinth, shift) = if row == 0 {
            (1.2, 0.5, 0.0)
        } else {
            (-1.6, 1.9, 1.1)
        };
        for i in 0..5 {
            let roughness = i as f32 / 4.0;
            let m = scene.add_material(if row == 0 {
                Material {
                    base_color: [1.0, 0.7, 0.36, 1.0],
                    metallic: 1.0,
                    roughness,
                    ..Default::default()
                }
            } else {
                Material {
                    base_color: [0.82, 0.8, 0.76, 1.0],
                    metallic: 0.0,
                    roughness,
                    ..Default::default()
                }
            });
            let x = -4.4 + i as f32 * 2.2 - shift * 0.5;
            let base = scene.add_mesh(kit::block(
                Vec3::new(x - 0.55, 0.0, z - 0.55),
                Vec3::new(x + 0.55, plinth, z + 0.55),
                1.6,
            ));
            scene.add_instance(base, stone, Mat4::IDENTITY);
            scene.add_instance(
                sphere,
                m,
                Mat4::from_translation(Vec3::new(x, plinth + 0.8, z))
                    * Mat4::from_scale(Vec3::splat(1.6)),
            );
        }
    }
    map_alone(&mut scene);
    scene.lighting.environment_map = Some(EnvironmentMap {
        rotation: 0.6,
        ..EnvironmentMap::new(map)
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.0, 11.5),
        target: Vec3::new(0.0, 2.1, 0.0),
        projection: og_render::Projection::Perspective {
            fov_y_degrees: 40.0,
        },
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `ibl-map` with its background blurred half way
/// (`Environment::background_blurriness` 0.5, three.js
/// `backgroundBlurriness`): the spheres lit exactly as there, the sky
/// behind them drawn from a rougher prefiltered level.
fn blurry(g: &mut GfxScene) -> Result<(), String> {
    g.scene.lighting.environment.background_blurriness = 0.5;
    Ok(())
}

/// `ibl-map` half way through a blend (`EnvironmentBlend`) from the day's
/// sky to a sunrise over a meadow: light and background both mixed.
fn blend(g: &mut GfxScene) -> Result<(), String> {
    let to = g.scene.add_environment_map(hdri_map("spruit", false)?);
    if let Some(m) = &mut g.scene.lighting.environment_map {
        m.blend = Some(og_render::EnvironmentBlend { to, weight: 0.5 });
    }
    Ok(())
}

/// An environment's image loaded uncooked, resampled and GGX-prefiltered
/// on the GPU (`RenderScene::add_environment_equirect`), and drawn on a
/// grounded dome (`Environment::ground`, three.js GroundedSkybox): a camp
/// on a meadow at sunrise, its ground the photograph's own meadow
/// projected onto a dome 1.5 m high and 40 m round, centred on the
/// origin. An oak barrel, crates, a boulder and a chrome gazing ball on a
/// broken column stand on it, seen from 1.6 m up and lit by the map alone
/// (its irradiance gathered from its rows as og.load.environmentData
/// gathers it); the ball mirrors the dome and the sky round it.
fn ibl_grounded(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let (w, h, rgb) = hdri_pixels("spruit")?;
    let mut irradiance = og_render::EquirectIrradiance::new(w, h);
    for (y, row) in rgb.chunks(w as usize * 3).enumerate() {
        irradiance.add_row(y as u32, row);
    }
    let texels = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| og_render::rgb9e5(*c))
        .collect();
    let map = scene.add_environment_equirect(
        og_render::EnvironmentEquirect {
            width: w,
            height: h,
            texels,
            size: 512,
        },
        irradiance.finish(),
    )?;
    kit::prop(&mut scene, "winebarrel").place(&mut scene, Vec3::new(-1.6, 0.0, 0.2), 0.6, 1.0);
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-2.6, 0.0, -0.6), 0.3, 0.62);
    crate_.place(&mut scene, Vec3::new(-2.55, 0.62, -0.62), -0.2, 0.6);
    kit::boulder(&mut scene).place(&mut scene, Vec3::new(2.2, -0.2, -0.8), 2.0, 1.1);
    kit::prop(&mut scene, "column_broken").place(&mut scene, Vec3::new(0.3, 0.0, 0.0), 0.4, 0.9);
    let chrome = scene.add_material(Material {
        base_color: [0.95, 0.93, 0.88, 1.0],
        metallic: 1.0,
        roughness: 0.05,
        ..Default::default()
    });
    let sphere = scene.add_mesh(shapes::sphere(48, 32));
    scene.add_instance(
        sphere,
        chrome,
        Mat4::from_translation(Vec3::new(0.3, 1.35, 0.0)) * Mat4::from_scale(Vec3::splat(0.9)),
    );
    map_alone(&mut scene);
    scene.lighting.environment.ground = Some(og_render::GroundProjection {
        height: 1.5,
        radius: 40.0,
        center: Vec3::ZERO,
        ..Default::default()
    });
    scene.lighting.environment_map = Some(EnvironmentMap::new(map));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.6, 5.5),
        target: Vec3::new(0.0, 0.7, 0.0),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// A clear-day map's sun taken out by the bake (`BakeDesc::sun`, og-cook's
/// `sun extract`) into the map's `sun`, which drives the directional light
/// (direction, colour, intensity) and its shadows: the colonnade's ruins
/// on a terrace under the partly cloudy sky, a column, a broken one, a
/// boulder and three spheres (rough brass, white marble, red lacquer) on
/// the flags, lit as by the whole map, the sun's shadows cast from them.
fn ibl_sun(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let baked = hdri_map("kloofendal", true)?;
    let sun = baked.sun;
    let map = scene.add_environment_map(baked);
    terrace(&mut scene);
    kit::prop(&mut scene, "column").place(&mut scene, Vec3::new(-2.6, 0.0, -1.2), 0.3, 4.2);
    kit::prop(&mut scene, "column_broken").place(&mut scene, Vec3::new(3.4, 0.0, -1.6), 1.1, 1.8);
    kit::boulder(&mut scene).place(&mut scene, Vec3::new(5.5, -0.2, 1.0), 0.7, 1.0);
    let sphere = scene.add_mesh(shapes::sphere(48, 32));
    let looks = [
        ([0.95, 0.78, 0.5, 1.0], 1.0, 0.35),
        ([0.82, 0.8, 0.76, 1.0], 0.0, 0.5),
        ([0.7, 0.06, 0.04, 1.0], 0.0, 0.15),
    ];
    for (i, (base_color, metallic, roughness)) in looks.into_iter().enumerate() {
        let m = scene.add_material(Material {
            base_color,
            metallic,
            roughness,
            ..Default::default()
        });
        let r = 0.6;
        let at = Vec3::new(-0.9 + i as f32 * 1.6, r, -0.4 * (i as f32 - 1.0).abs());
        scene.add_instance(
            sphere,
            m,
            Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(2.0 * r)),
        );
    }
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::from_array(sun.direction),
        color: Vec3::from_array(sun.color),
        intensity: sun.intensity,
        max_shadow_distance: 30.0,
        ..Default::default()
    };
    scene.lighting.environment.intensity = 1.0;
    scene.lighting.environment.background = Background::Sky;
    scene.lighting.environment_map = Some(EnvironmentMap::new(map));
    scene.frame.camera = Camera {
        position: Vec3::new(-0.6, 1.9, 7.5),
        target: Vec3::new(0.2, 1.0, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// The image-based light following the sky (`FramePass::LiveSky`, the sky
/// capture of a `Background::Procedural` scene with no environment map):
/// a mirrored orb 2.8 m across sunk to its middle in the colonnade's road
/// at 14:00 under the physical sky, seen from above, under broken
/// rose-tinted cloud lit as the runtime lights a clouded scene. The dome
/// faces the sky over and behind the camera, out of the frame, where no
/// screen-space ray finds anything and no probe is placed: only the live
/// capture brings those clouds, in their tint, into it (its rim shows the
/// capture's ground). The air is lit from below by the road the orb lies
/// in (its cobbles' mean colour), not Earth's mean grey, so the orb's
/// lower half shows a ground like the one round it. 150 s into the
/// wind's drift. `clouds` false draws the same layer at no coverage.
pub fn live_sky_scene(clouds: bool) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    physical_light(&mut scene, 14.0, PhysicalAtmosphere::EARTH);
    let sphere = scene.add_mesh(shapes::sphere(64, 32));
    let chrome = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.95),
        metalness: 1.0,
        roughness: 0.02,
        ..Default::default()
    });
    let at = Vec3::new(0.0, 0.0, -1.0);
    scene.add_instance(
        sphere,
        chrome,
        Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(2.8)),
    );
    scene.frame.camera = colonnade_camera();
    scene.frame.camera.position = Vec3::new(1.6, 3.4, 4.6);
    scene.frame.camera.target = at + Vec3::new(0.0, 1.3, -1.5);
    let cover = Clouds {
        color: Vec3::new(1.0, 0.6, 0.62),
        ..low_clouds(CloudLayer {
            coverage: if clouds { 0.55 } else { 0.0 },
            ..CloudLayer::default()
        })
    };
    cover.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(cover);
    scene
}

/// [`live_sky_scene`] under its clouds.
fn ibl_live_sky(g: &mut GfxScene) -> Result<(), String> {
    g.scene = live_sky_scene(true);
    Ok(())
}
