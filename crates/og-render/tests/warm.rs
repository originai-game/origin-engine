//! What a warmed renderer (`Renderer::warm`) has ready for the display
//! frames after it.

use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, DebrisPiece, InstanceFx, LakeForm, LakeOutline, LightDesc, Material, RenderDesc,
    RenderScene, RenderTarget, Renderer, SkinData, SkinnedInstance, WaterBody, WaterForm,
    frame_skipped, pipeline_counts, shapes,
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
