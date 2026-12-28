//! A narrow spot still lights fog between the froxel columns' centre rays, and a lamp the water about it;
//! and which side of the water the eye sees.

use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, Fog, LightDesc, LightKind, Material, Projection, RenderDesc, RenderScene,
    VolumetricMethod, WaterBody, WaterHeights, WaterMedium, WaterOptics, render_to_rgba, shapes,
};

#[test]
#[ignore = "requires GPU"]
fn a_subfroxel_spot_beam_does_not_disappear_between_columns() {
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::ZERO,
        target: -Vec3::Z,
        projection: Projection::Perspective {
            fov_y_degrees: 60.0,
        },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.atmosphere.fog = Some(Fog {
        density: 0.1,
        color: Vec3::ONE,
        anisotropy: 0.0,
        ..Default::default()
    });
    // At z=-10 the adjacent centre rays lie at y=±0.06415 m.
    // This beam is between them, visible at 640x360 (up to 1.75 pixels
    // across), but no centre ray intersects its cone before its range.
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Spot {
            direction: Vec3::X,
            angle_degrees: 0.007f32.to_degrees(),
            penumbra: 0.5,
        },
        position: Vec3::new(-2.0, 0.032, -10.0),
        intensity: 100_000.0,
        range: 4.0,
        ..Default::default()
    });
    // Frames compared pixel for pixel with the beam on and off: a fixed
    // exposure, and nothing that spreads the beam's light past it (bloom,
    // GI, reflections).
    scene.frame.camera.exposure = og_render::Exposure::Manual { ev: 0.0 };
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    let desc = RenderDesc {
        width: 640,
        height: 360,
        ..Default::default()
    };
    // The display pass dithers even black to 0 or 1. Compare with the
    // same unlit pixel, so neither dither nor a global fog glow can pass
    // for a beam (or fail an outside-cone check).
    scene.lighting.lights[0].intensity = 0.0;
    let dark = render_to_rgba(&desc, &scene).expect("unlit fog frame");
    scene.lighting.lights[0].intensity = 100_000.0;
    let image = render_to_rgba(&desc, &scene).expect("fog frame");
    let lit = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dark.pixels.as_chunks::<4>().0)
        .filter(|(lit, dark)| lit[..3] != dark[..3])
        .count();
    assert!(
        lit > 0,
        "the visible spot beam vanished between centre rays"
    );

    // Every column in this interior stretch crosses the cone. Neither
    // method may lose it between lateral or depth samples; spreading one
    // cell's light across its neighbours does not fill these columns.
    scene.frame.camera.position.y = 0.016;
    scene.frame.camera.target.y = 0.016;
    for method in [VolumetricMethod::Froxel, VolumetricMethod::Raymarch] {
        let image = render_to_rgba(
            &RenderDesc {
                width: 640,
                height: 360,
                volumetric: Some(method),
                ..Default::default()
            },
            &scene,
        )
        .expect("fog frame");
        for x in 300..340 {
            let at = (179 * 640 + x) * 4;
            assert!(
                image.pixels[at..at + 3] != dark.pixels[at..at + 3],
                "{method:?}: the beam vanished in column {x}"
            );
        }
        // Outside the cone, behind its apex, and beyond its finite range
        // stay dark: a global fog glow cannot satisfy the beam check.
        for (x, y) in [(320, 150), (200, 179), (500, 179)] {
            let at = (y * 640 + x) * 4;
            assert_eq!(
                image.pixels[at..at + 3],
                dark.pixels[at..at + 3],
                "{method:?}: {x},{y}"
            );
        }
    }

    // The eye inside a wider cone is the other sign of the intersection
    // quadratic. Clipping must retain its forward half, not reject it.
    scene.lighting.lights[0].position = Vec3::new(0.0, 0.016, 1.0);
    scene.lighting.lights[0].kind = LightKind::Spot {
        direction: -Vec3::Z,
        angle_degrees: 20.0,
        penumbra: 0.5,
    };
    for method in [VolumetricMethod::Froxel, VolumetricMethod::Raymarch] {
        let image = render_to_rgba(
            &RenderDesc {
                width: 640,
                height: 360,
                volumetric: Some(method),
                ..Default::default()
            },
            &scene,
        )
        .expect("fog from inside the cone");
        let at = (179 * 640 + 320) * 4;
        assert!(
            image.pixels[at..at + 3] != dark.pixels[at..at + 3],
            "{method:?}: the eye inside a spot lost its beam"
        );
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_lamp_glows_in_the_water_the_eye_is_in() {
    const SIZE: (u32, u32) = (320, 180);
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, -3.0, 0.0),
        target: Vec3::new(0.0, -3.0, -1.0),
        exposure: og_render::Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.world.water.push(WaterBody {
        optics: WaterMedium::Coastal.optics(),
        ..Default::default()
    });
    scene.lighting.lights.push(LightDesc {
        position: Vec3::new(0.0, -3.0, -4.0),
        range: 1.5,
        ..Default::default()
    });
    // The glow stays where the quality draws no volumetric fog: the surface seen from over it keeps its own.
    for (method, fog) in [
        (VolumetricMethod::Froxel, true),
        (VolumetricMethod::Raymarch, true),
        (VolumetricMethod::Froxel, false),
        (VolumetricMethod::Raymarch, false),
    ] {
        scene.frame.quality.volumetric_fog = fog;
        let mut draw = |intensity: f32| {
            scene.lighting.lights[0].intensity = intensity;
            let desc = RenderDesc {
                width: SIZE.0,
                height: SIZE.1,
                volumetric: Some(method),
                ..Default::default()
            };
            render_to_rgba(&desc, &scene)
                .expect("underwater frame")
                .pixels
        };
        let (dark, lit) = (draw(0.0), draw(200.0));
        // Beside the lamp the ray passes within its range, at the frame's edge it does not.
        let gain = |x: u32| {
            let at = ((SIZE.1 / 2 * SIZE.0 + x) * 4) as usize;
            i32::from(lit[at + 1]) - i32::from(dark[at + 1])
        };
        let (beside, edge) = (gain(SIZE.0 / 2 + 8), gain(4));
        assert!(
            beside > 20,
            "{method:?}, fog {fog}: {beside} beside the lamp"
        );
        assert!(
            edge.abs() <= 1,
            "{method:?}, fog {fog}: {edge} past its range"
        );
    }
}

/// What stands over the water is seen from under it through the water between
/// the surface and the eye once, as what hangs just under the surface is.
#[test]
#[ignore = "requires GPU"]
fn a_lamp_over_the_water_is_dimmed_by_the_water_under_it_once() {
    const SIDE: u32 = 64;
    let shown = |height: f32| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, -1.0, 0.0),
            target: Vec3::new(0.0, 0.0, -0.1),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        scene.lighting.light.intensity = 0.0;
        scene.look.post.bloom = None;
        scene.look.post.gi = None;
        scene.look.post.ssr = None;
        scene.world.water.push(WaterBody {
            optics: WaterOptics {
                absorption: Vec3::ONE,
                scattering: Vec3::ZERO,
            },
            ..Default::default()
        });
        let panel = scene.add_mesh(shapes::cuboid(Vec3::new(8.0, 0.02, 8.0)));
        let glowing = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: [0.5; 3],
            ..Default::default()
        });
        scene.add_instance(panel, glowing, Mat4::from_translation(Vec3::Y * height));
        let desc = RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        };
        let image = render_to_rgba(&desc, &scene).expect("underwater frame");
        image.pixels[((SIDE / 2 * SIDE + SIDE / 2) * 4 + 1) as usize]
    };
    let (over, under) = (shown(0.1), shown(-0.1));
    assert!(under > 60, "{under} under the surface");
    assert!(over > under / 5 * 4, "{over} over it, {under} under it");
}

/// An eye looking straight up out of clear water sees the sky, less the
/// little the surface mirrors.
#[test]
#[ignore = "requires GPU"]
fn the_sky_shows_through_the_water_from_under_it() {
    const SIDE: u32 = 64;
    let shown = |water: bool| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, -1.0, 0.0),
            target: Vec3::new(0.0, 0.0, -0.1),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.light.intensity = 0.0;
        scene.look.post.bloom = None;
        if water {
            scene.world.water.push(WaterBody {
                optics: WaterOptics {
                    absorption: Vec3::ZERO,
                    scattering: Vec3::ZERO,
                },
                ..Default::default()
            });
        }
        let desc = RenderDesc {
            width: SIDE,
            height: SIDE,
            ..Default::default()
        };
        let image = render_to_rgba(&desc, &scene).expect("the sky from under water");
        image.pixels[((SIDE / 2 * SIDE + SIDE / 2) * 4 + 2) as usize]
    };
    let (open, through) = (shown(false), shown(true));
    assert!(open > 60, "the open sky: {open}");
    assert!(
        through > open / 5 * 4,
        "{through} through the water, {open} without"
    );
}

/// The planet hides the clouds beyond it, from an eye on the ground and under it
/// as from one standing over it.
#[test]
#[ignore = "requires GPU"]
fn the_ground_hides_the_clouds_on_the_planets_far_side() {
    let below = |y: f32| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::Y * y,
            target: Vec3::new(0.0, y - 0.6, -1.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.atmosphere.clouds = Some(Default::default());
        scene.look.post.bloom = None;
        let desc = RenderDesc {
            width: 128,
            height: 128,
            ..Default::default()
        };
        let image = render_to_rgba(&desc, &scene).expect("the ground under clouds");
        image.pixels[128 * 64 * 4..].to_vec()
    };
    let standing = below(2.0);
    for y in [0.0, -5.0] {
        let off = below(y)
            .iter()
            .zip(&standing)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(off <= Some(4), "{off:?} from {y} m");
    }
}

/// A wave that stands over the eye is seen from above: it mirrors the sky, not
/// the dark water a surface seen from under it does.
#[test]
#[ignore = "requires GPU"]
fn a_wave_higher_than_the_eye_is_not_seen_from_below() {
    const SIDE: u32 = 64;
    const POINTS: u32 = 33;
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 0.0),
        target: Vec3::new(0.0, 1.0, -4.0),
        exposure: og_render::Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::splat(0.5));
    scene.lighting.light.intensity = 0.0;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    // A step 2 m high rises from 3 m ahead to 5 m.
    let rows = (0..POINTS).map(|k| k as f32 * 16.0 / (POINTS - 1) as f32 - 8.0);
    let heights =
        rows.flat_map(|z| std::iter::repeat_n((-z - 3.0).clamp(0.0, 2.0), POINTS as usize));
    scene.world.water.push(WaterBody {
        optics: WaterOptics {
            absorption: Vec3::splat(20.0),
            scattering: Vec3::ZERO,
        },
        heights: Some(WaterHeights {
            resolution: POINTS,
            size: 16.0,
            heights: heights.collect(),
        }),
        ..Default::default()
    });
    let desc = RenderDesc {
        width: SIDE,
        height: SIDE,
        ..Default::default()
    };
    let image = render_to_rgba(&desc, &scene).expect("a wave over the eye");
    let at = |row: u32| image.pixels[((row * SIDE + SIDE / 2) * 4 + 1) as usize];
    let (sky, wave) = (at(2), at(SIDE / 2));
    assert!(sky > 60, "the sky over the wave: {sky}");
    assert!(wave > sky / 4, "{wave} in the wave, {sky} over it");
}

#[test]
#[ignore = "requires GPU"]
fn blown_dust_thins_out_only_under_a_roof_behind_a_wall() {
    let roof = (Vec3::new(8.0, 0.2, 8.0), Vec3::new(0.0, 2.9, -3.0));
    let wall = |x| (Vec3::new(0.2, 2.8, 8.0), Vec3::new(x, 1.4, -3.0));
    // How brightly a lamp's glow in the dust shows, dust blowing towards +x
    // through what `blocks` stand on the ground.
    let glow = |method, blocks: &[(Vec3, Vec3)]| {
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: 1.3 * Vec3::Y,
            target: Vec3::new(0.0, 1.3, -3.0),
            exposure: og_render::Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        scene.lighting.light.intensity = 0.0;
        scene.lighting.light.cast_shadows = false;
        scene.look.post.tonemap = og_render::Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.gi = None;
        scene.look.post.ssr = None;
        scene.lighting.lights.push(LightDesc {
            position: Vec3::new(0.0, 1.3, -3.0),
            range: 1.2,
            intensity: 4.0,
            ..Default::default()
        });
        scene.atmosphere.blown = Some(14.0 * Vec3::X);
        scene.atmosphere.fog = Some(Fog {
            density: 0.1,
            color: Vec3::ONE,
            patches: [
                og_render::FogPatches {
                    blown: true,
                    ..Default::default()
                },
                og_render::FogPatches::NONE,
                og_render::FogPatches::NONE,
            ],
            ..Default::default()
        });
        let black = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            roughness: 1.0,
            ..Default::default()
        });
        let ground = (Vec3::new(60.0, 1.0, 60.0), -0.5 * Vec3::Y);
        for &(size, middle) in [ground].iter().chain(blocks) {
            let block = scene.add_mesh(shapes::cuboid(size));
            scene.add_instance(block, black, Mat4::from_translation(middle));
        }
        let desc = RenderDesc {
            width: 160,
            height: 90,
            volumetric: Some(method),
            ..Default::default()
        };
        let image = render_to_rgba(&desc, &scene).expect("dusty frame");
        let linear = |v: u8| (f32::from(v) / 255.0).powf(2.2);
        let pixels = image.pixels.as_chunks::<4>().0;
        pixels.iter().map(|p| linear(p[1])).sum::<f32>() / pixels.len() as f32
    };
    for method in [VolumetricMethod::Froxel, VolumetricMethod::Raymarch] {
        let open = glow(method, &[]);
        assert!(open > 0.005, "{method:?}: no glow in the open: {open}");
        for (what, blocks, least, most) in [
            ("under a roof", &[roof][..], 0.9, 1.1),
            ("behind a wall", &[wall(-4.0)], 0.9, 1.1),
            ("a roof and a wall downwind", &[roof, wall(4.0)], 0.9, 1.1),
            ("a roof and a wall upwind", &[roof, wall(-4.0)], 0.05, 0.3),
        ] {
            let share = glow(method, blocks) / open;
            println!("{method:?}, {what}: {share:.3} of the dust in the open");
            assert!(
                (least..most).contains(&share),
                "{method:?}, {what}: {share}"
            );
        }
    }
}
