//! What a warmed renderer (`Renderer::warm`) has ready for the display
//! frames after it.

use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    AlphaMode, Antialias, Background, Camera, DebrisPiece, DrawnWeather, Exposure, InstanceFx,
    LakeForm, LakeOutline, LensRain, LightDesc, Material, MaterialShader, ParticleEmitter,
    ParticleSystem, QualityPreset, RenderDesc, RenderScene, RenderTarget, Renderer, ShaderMode,
    SkinData, SkinnedInstance, StandardMaterial, SurfaceWeather, WaterBody, WaterForm,
    WaterReflection, WeatherAhead, WeatherBody, WeatherKind, frame_skipped, pipeline_counts,
    shapes, traffic, weather,
};

const SIZE: u32 = 128;

/// The mean red of the scene's next frame.
fn draw(renderer: &mut Renderer, scene: &mut RenderScene) -> f32 {
    scene.frame.tick += 1;
    renderer.render(scene, &RenderTarget::Offscreen).unwrap();
    let pixels = renderer.read_offscreen().unwrap().pixels;
    let sum: u32 = pixels.chunks(4).map(|c| u32::from(c[0])).sum();
    sum as f32 / (SIZE * SIZE) as f32
}

#[test]
#[ignore = "requires GPU"]
fn a_first_lamp_leaves_what_is_drawn_in_place_until_its_pipelines_are_made() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let white = scene.add_material(Material::default());
    scene.add_instance(slab, white, Mat4::from_translation(Vec3::Y * -2.0));
    scene.lighting.light.intensity = 0.0;
    scene.lighting.environment.intensity = 0.2;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    scene.frame.awaited = true;
    for _ in 0..3 {
        // More than one: what is compiled ahead starts after the second frame.
        for _ in 0..4 {
            draw(&mut renderer, &mut scene);
        }
        settle();
    }
    while renderer.warm(false) {}
    settle();
    for _ in 0..8 {
        draw(&mut renderer, &mut scene);
    }
    let before = draw(&mut renderer, &mut scene);
    scene.lighting.lights.push(LightDesc {
        position: Vec3::new(0.0, 0.5, 1.0),
        intensity: 40.0,
        range: 10.0,
        ..Default::default()
    });
    let asked = pipeline_counts().0;
    for _ in 0..4 {
        let now = draw(&mut renderer, &mut scene);
        assert_eq!(frame_skipped(), 0, "a draw was left out");
        assert!(now > before - 1.0, "the slab went dark: {before} to {now}");
    }
    assert!(
        pipeline_counts().0 > asked,
        "the lamp's own were made ahead"
    );
    settle();
    let mut lit = 0.0;
    for _ in 0..8 {
        lit = draw(&mut renderer, &mut scene);
    }
    assert!(lit > before + 4.0, "the lamp shows: {before} to {lit}");
}

/// Waits for every pipeline asked for so far.
fn settle() {
    while pipeline_counts().0 != pipeline_counts().1 {
        std::thread::yield_now();
    }
}

/// A clear night after a cloudy day draws its sky with a pipeline the day
/// had no use for: the ground takes the night's light once that is made.
#[test]
#[ignore = "requires GPU"]
fn the_first_clear_night_lights_the_ground_though_its_sky_compiles() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let white = scene.add_material(Material::default());
    scene.add_instance(slab, white, Mat4::IDENTITY);
    scene.lighting.light.intensity = 0.0;
    scene.lighting.environment.background = Background::Procedural;
    scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, 0.8, 0.6);
    scene.atmosphere.clouds = Some(Default::default());
    scene.frame.camera = Camera {
        position: Vec3::Y * 4.0,
        target: Vec3::ZERO,
        up: Vec3::NEG_Z,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut shown = |scene: &mut RenderScene| {
        for _ in 0..3 {
            for _ in 0..4 {
                draw(&mut renderer, scene);
            }
            settle();
        }
        draw(&mut renderer, scene)
    };
    let day = shown(&mut scene);
    scene.atmosphere.clouds = None;
    scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, -0.8, 0.6);
    let night = shown(&mut scene);
    assert!(
        day > 20.0 && night < 0.25 * day,
        "{day} by day, {night} by night"
    );
}

/// A sky with clouds and one without have each a pipeline of their own. The
/// first dusk to lose its clouds and the first morning to gain some still
/// draw a sky while the other's is made, and light the ground by it.
#[test]
#[ignore = "requires GPU"]
fn a_sky_and_its_light_show_while_its_clouds_come_or_go() {
    let day = |scene: &mut RenderScene| {
        scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, 0.8, 0.6);
        scene.atmosphere.clouds = Some(Default::default());
        scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    };
    let dusk = |scene: &mut RenderScene| {
        scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, -0.12, 0.99);
        scene.atmosphere.clouds = None;
        scene.frame.camera.exposure = Exposure::Manual { ev: 10.0 };
    };
    // A clock set from noon to ten at night.
    let night = |scene: &mut RenderScene| {
        scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, -0.8, 0.6);
        scene.atmosphere.clouds = None;
        // A moon, as bright beside the sun as it is.
        scene.lighting.light.intensity = 3.0e-6;
        scene.frame.camera.exposure = Exposure::Manual { ev: 20.0 };
    };
    // While the second sky's pipelines are made, and after.
    let shown = |first: &dyn Fn(&mut RenderScene), then: &dyn Fn(&mut RenderScene), up: f32| {
        let mut scene = RenderScene::new();
        let white = scene.add_material(Material::default());
        let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
        scene.add_instance(slab, white, Mat4::IDENTITY);
        scene.lighting.light.intensity = 0.0;
        scene.lighting.environment.background = Background::Procedural;
        scene.frame.camera = Camera {
            position: Vec3::Y * 4.0,
            target: Vec3::new(0.0, 4.0 + up, 0.0),
            up: Vec3::NEG_Z,
            ..Default::default()
        };
        first(&mut scene);
        scene.frame.display = true;
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..3 {
            for _ in 0..4 {
                draw(&mut renderer, &mut scene);
            }
            settle();
        }
        then(&mut scene);
        let mut waiting = Vec::new();
        for _ in 0..8 {
            let now = draw(&mut renderer, &mut scene);
            if pipeline_counts().0 != pipeline_counts().1 {
                waiting.push(now);
            }
        }
        for _ in 0..3 {
            settle();
            draw(&mut renderer, &mut scene);
        }
        let after = (0..24).fold(0.0, |_, _| draw(&mut renderer, &mut scene));
        assert!(waiting.len() > 3, "its sky was made before");
        assert!(after > 20.0, "{after} after");
        (waiting, after)
    };
    for up in [1.0, -1.0] {
        // All of the dusk's sky, and of the night's, is in the day's.
        for dark in [&dusk as &dyn Fn(&mut RenderScene), &night] {
            let (waiting, after) = shown(&day, dark, up);
            for now in waiting {
                assert!(
                    (now - after).abs() < 0.2 * after,
                    "dark {now}, then {after}"
                );
            }
        }
        // The dusk's has none of the day's clouds: a blue sky, dark in red.
        let (waiting, after) = shown(&dusk, &day, up);
        for now in waiting {
            assert!(now > 0.15 * after, "day {now}, then {after}");
        }
    }
}

/// The probes settle on the day's sky while the first clear night's compiles:
/// they let go of it once the night's comes, or it outshines the moon.
#[test]
#[ignore = "requires GPU"]
fn the_first_clear_night_leaves_no_day_in_the_probes() {
    let night = |scene: &mut RenderScene| {
        scene.atmosphere.clouds = None;
        scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, -0.8, 0.6);
        // A moon, as bright beside the sun as it is.
        scene.lighting.light.intensity = 3.0e-6;
        scene.frame.camera.exposure = Exposure::Manual { ev: 18.0 };
    };
    let shown = |days: usize| {
        let mut scene = RenderScene::new();
        let white = scene.add_material(Material::default());
        for (size, y) in [((60.0, 0.2, 60.0), 0.0), ((6.0, 4.0, 0.4), 2.0)] {
            let block = scene.add_mesh(shapes::cuboid(size.into()));
            let at = Vec3::new(0.0, y, -1.5 * y);
            scene.add_instance(block, white, Mat4::from_translation(at));
        }
        scene.lighting.environment.background = Background::Procedural;
        scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, 0.8, 0.6);
        scene.atmosphere.clouds = Some(Default::default());
        scene.look.post.gi = Some(og_render::GlobalIllumination::default());
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 5.0, 5.0),
            target: Vec3::new(0.0, 0.5, -1.0),
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.frame.display = true;
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for frame in 0..days {
            draw(&mut renderer, &mut scene);
            if frame == 8 {
                settle();
            }
        }
        night(&mut scene);
        for _ in 0..8 {
            draw(&mut renderer, &mut scene);
        }
        settle();
        (0..120).fold(0.0, |_, _| draw(&mut renderer, &mut scene))
    };
    let (alone, after) = (shown(0), shown(100));
    assert!(
        alone > 20.0 && (after - alone).abs() < 0.05 * alone,
        "{alone} by night, {after} after a day"
    );
}

/// A cheaper quality (automatic quality's step) shades corners in passes the
/// frames before it had no use for, as does a first occlusion: until those are made, what the sun does
/// not reach keeps its light.
#[test]
#[ignore = "requires GPU"]
fn a_quality_step_or_a_first_occlusion_leaves_the_shade_its_light() {
    type Change = fn(&mut RenderScene);
    let step: [Change; 2] = [
        |_| {},
        |s| s.frame.quality = s.frame.quality.capped(QualityPreset::Medium),
    ];
    let first: [Change; 2] = [
        |s| {
            s.look.post.ao = None;
            s.frame.quality.ssgi = false;
        },
        |s| s.look.post.ao = Some(Default::default()),
    ];
    for [start, change] in [step, first] {
        shade_keeps_its_light(start, change);
    }
}

fn shade_keeps_its_light(start: fn(&mut RenderScene), change: fn(&mut RenderScene)) {
    let mut scene = RenderScene::new();
    let white = scene.add_material(Material::default());
    for (size, y) in [((60.0, 0.2, 60.0), 0.0), ((12.0, 8.0, 2.0), 4.0)] {
        let block = scene.add_mesh(shapes::cuboid(size.into()));
        scene.add_instance(block, white, Mat4::from_translation(Vec3::Y * y));
    }
    // The side of the block away from the sun, over the whole picture.
    scene.lighting.environment.background = Background::Procedural;
    scene.lighting.environment.sky.sun_direction = Vec3::new(0.0, 0.5, -0.8);
    scene.lighting.light.direction_to_light = Vec3::new(0.0, 0.5, -0.8).normalize();
    scene.atmosphere.clouds = Some(Default::default());
    scene.look.post.ao = Some(Default::default());
    scene.look.post.gi = Some(Default::default());
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 4.0, 5.0),
        target: Vec3::new(0.0, 4.0, 0.0),
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.frame.display = true;
    start(&mut scene);
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..3 {
        for _ in 0..40 {
            draw(&mut renderer, &mut scene);
        }
        settle();
    }
    let before = draw(&mut renderer, &mut scene);
    change(&mut scene);
    let asked = pipeline_counts().0;
    let mut frames = Vec::new();
    for _ in 0..6 {
        frames.push(draw(&mut renderer, &mut scene));
    }
    let made = pipeline_counts().0 - asked;
    settle();
    for _ in 0..40 {
        frames.push(draw(&mut renderer, &mut scene));
    }
    assert!(made > 0, "its passes were made before");
    for now in frames {
        assert!(now > 0.8 * before, "the shade went dark: {before} to {now}");
    }
}

#[test]
#[ignore = "requires GPU"]
fn what_starts_to_fade_stays_whole_until_its_pipelines_are_made() {
    let mut scene = RenderScene::new();
    let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(2.0)));
    let black = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        ..Default::default()
    });
    scene.add_instance(cube, black, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    scene.frame.awaited = true;
    for _ in 0..3 {
        for _ in 0..4 {
            draw(&mut renderer, &mut scene);
        }
        settle();
    }
    while renderer.warm(false) {}
    settle();
    let shown = |renderer: &mut Renderer, scene: &mut RenderScene, reveal: f32| {
        scene.objects.instances[0].fx.reveal = reveal;
        let mut mean = 0.0;
        for _ in 0..12 {
            mean = draw(renderer, scene);
        }
        mean
    };
    let whole = shown(&mut renderer, &mut scene, 1.0);
    let asked = pipeline_counts().0;
    scene.objects.instances[0].fx.reveal = 0.5;
    let first = draw(&mut renderer, &mut scene);
    assert!(pipeline_counts().0 > asked, "its fade was made before");
    assert_eq!(frame_skipped(), 0, "a draw was left out");
    settle();
    let half = shown(&mut renderer, &mut scene, 0.5);
    let none = shown(&mut renderer, &mut scene, 0.0);
    let part = |v: f32| (v - none) / (whole - none);
    assert!((whole - none).abs() > 20.0, "{whole}, {none}");
    assert!(part(first) > 0.95, "{whole}, {first}, {none}");
    assert!((0.1..0.9).contains(&part(half)), "{whole}, {half}, {none}");
}

/// A shader's lit pipeline is the longest to make: a solid material's is one,
/// drawn whole or fading in, so a fade does not wait for another.
#[test]
#[ignore = "requires GPU"]
fn a_material_shader_fades_with_the_lit_pipeline_it_is_whole_with() {
    let mut scene = RenderScene::new();
    let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(2.0)));
    let red = scene.add_material(Material::default());
    let shader = scene.add_shader(MaterialShader {
        name: "red".into(),
        code: "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
                 return vec4<f32>(1.0, 0.0, 0.0, c.a);
               }"
        .into(),
        params: Vec::new(),
        mode: ShaderMode::Hooks,
    });
    assert!(scene.set_material_shader(red, Some(shader)));
    scene.add_instance(cube, red, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    scene.frame.awaited = true;
    let mut shown = |scene: &mut RenderScene, reveal: f32| {
        scene.objects.instances[0].fx.reveal = reveal;
        let mut mean = 0.0;
        for _ in 0..3 {
            for _ in 0..4 {
                mean = draw(&mut renderer, scene);
            }
            settle();
        }
        mean
    };
    let whole = shown(&mut scene, 1.0);
    traffic::set_clock(Some(|| 0.0));
    let half = shown(&mut scene, 0.5);
    let lit = (traffic::made().iter())
        .filter(|m| m.label == "pbr")
        .count();
    traffic::set_clock(None);
    let none = shown(&mut scene, 0.0);
    assert_eq!(lit, 0, "the fade made a lit pipeline of its own");
    let part = (half - none) / (whole - none);
    assert!((0.1..0.9).contains(&part), "{whole}, {half}, {none}");
}

#[test]
#[ignore = "requires GPU"]
fn a_warmed_display_draws_the_first_lamp_on_water_and_the_first_waterline_at_once() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let black = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        ..Default::default()
    });
    scene.add_instance(slab, black, Mat4::from_translation(Vec3::Y * -2.0));
    scene.world.water.push(WaterBody {
        form: WaterForm::Lake(LakeForm {
            outline: LakeOutline::Rect(Vec2::splat(40.0)),
            ..Default::default()
        }),
        ..Default::default()
    });
    scene.lighting.light.intensity = 0.0;
    scene.lighting.environment.intensity = 0.01;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    // TAA, the default: the water has pipelines of its own there.
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..2 {
        // More than one: what is compiled ahead starts after the second frame.
        for _ in 0..4 {
            draw(&mut renderer, &mut scene);
        }
        settle();
    }
    while renderer.warm(true) {}
    settle();
    let dark = draw(&mut renderer, &mut scene);
    scene.lighting.lights.push(LightDesc {
        position: Vec3::new(0.0, 0.5, 1.0),
        intensity: 40.0,
        range: 10.0,
        ..Default::default()
    });
    let first = draw(&mut renderer, &mut scene);
    settle();
    let mut lit = first;
    for _ in 0..8 {
        lit = draw(&mut renderer, &mut scene);
    }
    assert!(lit > dark + 4.0, "the lamp shows: {dark} to {lit}");
    assert!(first - dark > 0.5 * (lit - dark), "{dark}, {first}, {lit}");

    scene.frame.camera.position.y = 0.0;
    draw(&mut renderer, &mut scene);
    assert_eq!(frame_skipped(), 0, "the waterline is drawn");
}

#[test]
#[ignore = "requires GPU"]
fn a_warmed_display_fades_its_first_character_without_a_new_pipeline() {
    let mut scene = RenderScene::new();
    let body = shapes::cuboid(Vec3::ONE);
    let count = body.vertices.len();
    let skin = SkinData {
        joints: vec![[0; 4]; count],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
    };
    let mesh = scene.add_skinned_mesh(body, skin);
    let material = scene.add_material(Material::default());
    scene
        .objects
        .joint_palettes
        .push(vec![Mat4::IDENTITY].into());
    scene
        .objects
        .skinned_instances
        .push(SkinnedInstance::new(mesh, material, Mat4::IDENTITY, 0));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..4 {
        draw(&mut renderer, &mut scene);
    }
    while renderer.warm(true) {}
    settle();
    draw(&mut renderer, &mut scene);
    settle();
    let made = pipeline_counts().0;
    scene.objects.skinned_instances[0].fx = InstanceFx {
        reveal: 0.5,
        ..Default::default()
    };
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made);
}

#[test]
#[ignore = "requires GPU"]
fn a_warmed_display_throws_and_dissolves_its_first_debris_without_a_new_pipeline() {
    let mut scene = RenderScene::new();
    let stone = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let grey = scene.add_material(Material::default());
    scene.add_instance(stone, grey, Mat4::IDENTITY);
    scene.objects.prepare_debris = true;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 4.0),
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..4 {
        draw(&mut renderer, &mut scene);
    }
    while renderer.warm(true) {}
    settle();
    draw(&mut renderer, &mut scene);
    settle();
    let made = pipeline_counts().0;
    let piece = scene.objects.instances.len() as u32;
    scene.add_instance(stone, grey, Mat4::from_translation(Vec3::X));
    scene.objects.debris.push(DebrisPiece {
        id: 1,
        tick: scene.frame.tick,
        clock: None,
        position: Vec3::X,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
        velocity: Vec3::Y,
        angular_velocity: Vec3::ZERO,
        points: vec![Vec3::splat(-0.5), Vec3::splat(0.5)],
        friction: 0.6,
        restitution: 0.1,
        reach: 4.0,
        instances: vec![(piece, Mat4::IDENTITY)],
    });
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "thrown");
    let fx = &mut scene.objects.instances[piece as usize].fx;
    fx.reveal = 0.5;
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "fading");
    scene.objects.instances[piece as usize].fx.grain = 0.2;
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "dissolving");
}

/// A script's frames wait for the exact pipelines of their picture, which
/// the full ones a player's frame falls back on do not spare it.
#[test]
#[ignore = "requires GPU"]
fn a_warmed_script_fades_and_dissolves_its_first_body_without_a_new_pipeline() {
    let mut scene = RenderScene::new();
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let grey = scene.add_material(Material::default());
    for x in [-1.5, 1.5] {
        scene.add_instance(cube, grey, Mat4::from_translation(Vec3::X * x));
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 5.0),
        ..Default::default()
    };
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..4 {
        draw(&mut renderer, &mut scene);
    }
    while renderer.warm(true) {}
    settle();
    draw(&mut renderer, &mut scene);
    settle();
    let made = pipeline_counts().0;
    scene.objects.instances[1].fx.reveal = 0.5;
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "fading");
    scene.objects.instances[1].fx.grain = 0.2;
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "dissolving");
}

/// The last muddy body washes clean, then leaves: nothing beside it is drawn
/// with other pipelines for that.
#[test]
#[ignore = "requires GPU"]
fn the_last_body_to_carry_mud_leaves_a_warmed_script_without_a_new_pipeline() {
    let mut scene = RenderScene::new();
    let body = shapes::cuboid(Vec3::ONE);
    let count = body.vertices.len();
    let skin = SkinData {
        joints: vec![[0; 4]; count],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
    };
    let cube = scene.add_mesh(body.clone());
    let mesh = scene.add_skinned_mesh(body, skin);
    let grey = scene.add_material(Material::default());
    scene.add_instance(cube, grey, Mat4::from_translation(Vec3::X * -1.5));
    scene
        .objects
        .joint_palettes
        .push(vec![Mat4::from_translation(Vec3::X * 1.5)].into());
    let mut muddy = SkinnedInstance::new(mesh, grey, Mat4::IDENTITY, 0);
    muddy.fx.worn = 1;
    scene.objects.skinned_instances.push(muddy);
    scene.objects.worn.push(og_render::Worn {
        mud: 1.0,
        mud_line: 0.5,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 5.0),
        ..Default::default()
    };
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..4 {
        draw(&mut renderer, &mut scene);
    }
    while renderer.warm(true) {}
    settle();
    draw(&mut renderer, &mut scene);
    settle();
    let made = pipeline_counts().0;
    scene.objects.skinned_instances[0].fx.worn = 0;
    scene.objects.worn.clear();
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "washed clean");
    scene.objects.skinned_instances.clear();
    draw(&mut renderer, &mut scene);
    assert_eq!(pipeline_counts().0, made, "gone");
}

/// One that only fades and one that burns away, of one material, are drawn
/// one after the other, each with its own cut: the second as when it is alone.
#[test]
#[ignore = "requires GPU"]
fn a_body_burns_away_by_its_own_surface_beside_one_that_fades() {
    let right = |looks: &[(f32, f32)]| {
        let mut scene = RenderScene::new();
        let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        let grey = scene.add_standard_material(og_render::StandardMaterial {
            alphaTest: 0.5,
            ..Default::default()
        });
        for &(x, grain) in looks {
            scene.add_instance(cube, grey, Mat4::from_translation(Vec3::X * x));
            scene.objects.instances.last_mut().unwrap().fx = InstanceFx {
                reveal: 0.5,
                grain,
                ..Default::default()
            };
        }
        // Nothing of the left one's light reaches the right.
        scene.lighting.light.cast_shadows = false;
        scene.look.post.gi = None;
        scene.look.post.ao = None;
        scene.look.post.bloom = None;
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 0.0, 5.0),
            ..Default::default()
        };
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        draw(&mut renderer, &mut scene);
        let pixels = renderer.read_offscreen().unwrap().pixels;
        (pixels.chunks(SIZE as usize * 4))
            .flat_map(|row| row[row.len() / 2..].to_vec())
            .collect::<Vec<u8>>()
    };
    let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    let alone = right(&[(1.5, 0.3)]);
    assert_eq!(differ(&right(&[(-1.5, 0.0), (1.5, 0.3)]), &alone), 0);
    assert!(
        differ(&right(&[(1.5, 0.0)]), &alone) > 100,
        "the two cut alike"
    );
}

/// Automatic quality draws smaller in the middle of play, resolved by an
/// upscaler no frame had a use for: they go on without waiting for it.
#[test]
#[ignore = "requires GPU"]
fn a_smaller_render_never_holds_a_display_frame_for_its_upscaler() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let white = scene.add_material(Material::default());
    scene.add_instance(slab, white, Mat4::IDENTITY);
    scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: Antialias::Taa,
        ..Default::default()
    })
    .expect("a GPU adapter");
    for _ in 0..3 {
        for _ in 0..4 {
            draw(&mut renderer, &mut scene);
        }
        settle();
    }
    let before = draw(&mut renderer, &mut scene);
    let asked = pipeline_counts().0;
    renderer.set_render_scale(0.6);
    for _ in 0..3 {
        for _ in 0..4 {
            scene.frame.tick += 1;
            let stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
            assert!(stats.compile_wait_us < 500, "{} us", stats.compile_wait_us);
        }
        settle();
        let now = draw(&mut renderer, &mut scene);
        assert!((now - before).abs() < 0.1 * before, "{before} to {now}");
    }
    assert!(
        pipeline_counts().0 > asked,
        "its pipelines were made before"
    );
}

/// Rain with its drops on the lens, what a system simulates in compute and a
/// lake that comes to mirror a body each draw with pipelines the frames
/// before them had no use for: a display frame goes on without what they draw.
#[test]
#[ignore = "requires GPU"]
fn weather_and_a_mirror_never_hold_a_display_frame_for_their_pipelines() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let grey = scene.add_material(Material::default());
    scene.add_instance(slab, grey, Mat4::from_translation(Vec3::Y * -1.0));
    let body = shapes::cuboid(Vec3::new(0.6, 2.0, 0.6));
    let skin = SkinData {
        joints: vec![[0; 4]; body.vertices.len()],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; body.vertices.len()],
    };
    let body = scene.add_skinned_mesh(body, skin);
    // Its own picture draws with the physical pipelines, a mirror's does not.
    let coated = scene.add_standard_material(StandardMaterial {
        clearcoat: 1.0,
        ..Default::default()
    });
    (scene.objects.joint_palettes).push(vec![Mat4::IDENTITY].into());
    (scene.objects.skinned_instances).push(SkinnedInstance::new(body, coated, Mat4::IDENTITY, 0));
    let sparks = scene.add_emitter(sparks());
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 6.0),
        ..Default::default()
    };
    scene.look.post.lens_rain = Some(LensRain { amount: 1.0 });
    scene.world.water.push(WaterBody {
        reflection: WaterReflection::Auto,
        form: WaterForm::Lake(LakeForm {
            outline: LakeOutline::Rect(Vec2::splat(40.0)),
            ..Default::default()
        }),
        ..Default::default()
    });
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut played = |scene: &mut RenderScene, change: &str| {
        let asked = pipeline_counts().0;
        for _ in 0..3 {
            for _ in 0..4 {
                scene.frame.tick += 1;
                for s in &mut scene.effects.particles {
                    s.tick = scene.frame.tick;
                }
                let stats = renderer.render(scene, &RenderTarget::Offscreen).unwrap();
                let waited = stats.compile_wait_us;
                assert!(change.is_empty() || waited < 500, "{change}: {waited} us");
            }
            settle();
        }
        assert!(pipeline_counts().0 > asked, "{change}: made before");
    };
    played(&mut scene, "");
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        rain: 1.0,
        wetness: 1.0,
        ..Default::default()
    });
    played(&mut scene, "rain");
    let tick = scene.frame.tick;
    (scene.effects.particles).push(ParticleSystem::new(1, sparks, Mat4::IDENTITY, 7, tick));
    played(&mut scene, "particles");
    scene.world.water[0].reflection = WaterReflection::Planar;
    played(&mut scene, "a mirror");
}

/// A scene whose weather may turn asks behind its own pipelines for what rain
/// and snow are drawn with. Once those are made, no frame goes without any of
/// it when they come.
#[test]
#[ignore = "requires GPU"]
fn the_first_rain_and_snow_draw_with_what_was_made_before_them() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let cube = shapes::cuboid(Vec3::new(1.0, 2.0, 1.0));
    let skin = SkinData {
        joints: vec![[0; 4]; cube.vertices.len()],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; cube.vertices.len()],
    };
    let body = scene.add_skinned_mesh(cube.clone(), skin);
    let cube = scene.add_mesh(cube);
    let grey = scene.add_material(Material::default());
    scene.add_instance(slab, grey, Mat4::from_translation(Vec3::Y * -1.0));
    scene.add_instance(cube, grey, Mat4::IDENTITY);
    (scene.objects.joint_palettes).push(vec![Mat4::IDENTITY].into());
    let at = Mat4::from_translation(Vec3::X * 2.0);
    (scene.objects.skinned_instances).push(SkinnedInstance::new(body, grey, at, 0));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 6.0),
        ..Default::default()
    };
    scene.look.post.lens_rain = Some(LensRain { amount: 1.0 });
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut made = |scene: &mut RenderScene, ahead| {
        scene.atmosphere.weather_ahead = ahead;
        for _ in 0..4 {
            for _ in 0..4 {
                draw(&mut renderer, scene);
            }
            settle();
        }
        pipeline_counts().1
    };
    let ahead = |waits| {
        Some(WeatherAhead {
            waits,
            lies: !waits,
            due: false,
        })
    };
    let alone = made(&mut scene, None);
    let covered = made(&mut scene, ahead(true));
    assert_eq!(covered, alone, "compiled while a loading screen waits");
    assert!(made(&mut scene, ahead(false)) > alone);
    // (Their list of each pixel's fragments comes with the first of them: made
    // before the scene's own, it slowed what draws that.)
    let held = renderer.gpu_memory().parts;
    assert!(!held.iter().any(|p| p.0 == "transparency" && p.1 > 0));
    let rain = SurfaceWeather {
        rain: 1.0,
        wetness: 1.0,
        ..Default::default()
    };
    let snow = SurfaceWeather {
        snow: 1.0,
        snow_depth: 0.1,
        ..Default::default()
    };
    for (kind, lies) in [(WeatherKind::Rain, rain), (WeatherKind::Snow, snow)] {
        let now = DrawnWeather::now(&kind.form(), 1.0, &Default::default());
        let bodies = [&WeatherBody::of(kind), &WeatherBody::CLEAR];
        let falls = weather(&now, bodies, Vec3::ZERO, Vec3::ZERO, 18.0, None);
        scene.effects.particles = (falls.precipitation.iter())
            .map(|p| {
                let emitter = scene.add_emitter(p.emitter.clone());
                ParticleSystem::new(p.id, emitter, Mat4::IDENTITY, 1, 0)
            })
            .collect();
        scene.atmosphere.surface_weather = Some(lies);
        for _ in 0..8 {
            for s in &mut scene.effects.particles {
                s.tick = scene.frame.tick + 1;
            }
            draw(&mut renderer, &mut scene);
            assert_eq!(frame_skipped(), 0, "{kind:?}: drawn without something");
        }
    }
}

/// What is new to the picture waits for the pipelines that will draw it, and
/// asks for no others: as many where the screen's occlusion darkens it.
#[test]
#[ignore = "requires GPU"]
fn a_newcomer_asks_only_for_what_draws_it() {
    let asked = [None, Some(Default::default())].map(|ao| {
        let mut scene = RenderScene::new();
        let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(2.0)));
        let grey = scene.add_material(Material::default());
        scene.add_instance(cube, grey, Mat4::IDENTITY);
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 1.5, 8.0),
            ..Default::default()
        };
        scene.look.post.ao = ao;
        scene.look.post.gi = None;
        scene.frame.quality.global_illumination = false;
        scene.frame.quality.contact_shadows = false;
        scene.frame.display = true;
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        for _ in 0..4 {
            for _ in 0..4 {
                draw(&mut renderer, &mut scene);
            }
            settle();
        }
        let before = pipeline_counts().0;
        let holed = scene.add_material(Material {
            alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
            ..Default::default()
        });
        scene.add_instance(cube, holed, Mat4::from_translation(Vec3::X * 2.5));
        // (None read back: its own are still being made as the next is drawn.)
        for _ in 0..4 {
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        }
        let asked = pipeline_counts().0 - before;
        settle();
        asked
    });
    assert!(asked[0] > 0, "its pipelines were made before");
    assert_eq!(asked[1], asked[0]);
}

/// The first rain, drawn without its drops on the lens while their pipelines
/// are made, leaves the picture as bright as it was: what one display frame
/// goes without does not spoil the light the next one reads from its image.
#[test]
#[ignore = "requires GPU"]
fn a_frame_that_goes_without_a_draw_keeps_the_next_ones_light() {
    let mut scene = RenderScene::new();
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let cube = scene.add_mesh(shapes::cuboid(Vec3::new(1.0, 2.0, 1.0)));
    let white = scene.add_material(Material::default());
    scene.add_instance(slab, white, Mat4::from_translation(Vec3::Y * -1.0));
    scene.add_instance(cube, white, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 6.0),
        ..Default::default()
    };
    scene.look.post.lens_rain = Some(LensRain { amount: 1.0 });
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut mean = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let without = frame_skipped() > 0;
        let picture = renderer.read_offscreen().unwrap().pixels;
        let sum: u64 = picture.iter().map(|&v| u64::from(v)).sum();
        (sum as f32 / picture.len() as f32, without)
    };
    let mut before = 0.0;
    for _ in 0..3 {
        for _ in 0..20 {
            before = mean(&mut scene).0;
        }
        settle();
    }
    // Its rain alone: a wet ground would darken the picture.
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        rain: 1.0,
        ..Default::default()
    });
    let mut without = 0;
    for _ in 0..8 {
        let (now, skipped) = mean(&mut scene);
        if !skipped {
            break;
        }
        without += 1;
        assert!((now - before).abs() < 0.01 * before, "{before} to {now}");
    }
    assert!(without > 2, "its pipelines were made before");
}

fn sparks() -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 300,
        rate: 90.0,
        lifetime: [1.0, 2.0],
        speed: [1.0, 3.0],
        ..Default::default()
    }
}

/// Two systems whose first ticks a display drew without their pipelines, and
/// the same two stepped by a renderer that waited for them.
#[test]
#[ignore = "requires GPU"]
fn particles_that_waited_for_their_pipelines_stand_where_they_would_have() {
    let stepped = |display: bool| {
        let mut scene = RenderScene::new();
        let sparks = [0, 1].map(|k| {
            scene.add_emitter(ParticleEmitter {
                max_particles: 300 + 100 * k,
                ..sparks()
            })
        });
        scene.frame.display = display;
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            ..Default::default()
        })
        .expect("a GPU adapter");
        // The first frame waits whatever it is.
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        for (id, emitter) in (1..).zip(sparks) {
            let at = Mat4::from_translation(Vec3::X * id as f32);
            (scene.effects.particles).push(ParticleSystem::new(id, emitter, at, id, 0));
        }
        let mut late = false;
        for tick in 1..40 {
            scene.frame.tick = tick;
            for s in &mut scene.effects.particles {
                s.tick = tick;
            }
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
            late |= frame_skipped() > 0;
            if tick == 30 {
                settle();
            }
        }
        assert_eq!(late, display, "whether its first ticks went undrawn");
        [1, 2].map(|id| renderer.read_particles(id).expect("simulated in compute"))
    };
    let (waited, late) = (stepped(false), stepped(true));
    for (waited, late) in waited.iter().zip(&late) {
        assert!(waited.iter().any(|p| p.pos_age[1].abs() > 0.5), "none flew");
        for (a, b) in waited.iter().zip(late) {
            assert_eq!(a.pos_age, b.pos_age);
        }
    }
}
