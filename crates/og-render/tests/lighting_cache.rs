//! Observe scheduled passes, not the pixels produced by different adapters.
use glam::{Mat4, Vec3};
use og_render::{
    Fog, Material, ReflectionProbe, RenderDesc, RenderScene, RenderTarget, Renderer,
    SurfaceWeather, shapes,
};

#[test]
#[ignore = "requires GPU"]
fn incident_light_and_depth_follow_their_own_inputs() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    renderer.set_pass_clock(Some(|| 0.0), false);
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(shapes::sphere(12, 8));
    let material = scene.add_material(Material::default());
    scene.add_instance(mesh, material, Mat4::IDENTITY);
    let mut room = ReflectionProbe::new(1, Vec3::Y, Vec3::splat(6.0));
    room.resolution = 32;
    scene.lighting.reflection_probes.push(room);
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        shelter: 32.0,
        ..Default::default()
    });
    let mut draw = |scene: &RenderScene| {
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
        ["live-sky", "reflection-probes", "shelter"]
            .map(|name| renderer.pass_timings().iter().any(|p| p.name == name))
    };
    assert_eq!(draw(&scene), [true, true, true]);
    assert_eq!(draw(&scene), [false; 3]);
    scene.frame.tick += 1;
    scene.atmosphere.surface_weather.as_mut().unwrap().wetness = 0.5;
    scene.objects.instances[0].fx.flash = 0.75;
    scene.lighting.reflection_probes[0].intensity = 0.5;
    assert_eq!(draw(&scene), [false; 3]);
    scene.objects.instances[0].transform = Mat4::from_rotation_y(0.5);
    assert_eq!(draw(&scene), [false, false, true]);
    scene.lighting.reflection_probes[0].defer_capture = true;
    scene.lighting.reflection_probes[0].position.x += 1.0;
    assert_eq!(draw(&scene), [false; 3]);
    scene.lighting.reflection_probes[0].defer_capture = false;
    assert_eq!(draw(&scene), [false, true, false]);
    let light = scene.lighting.environment.sky.sun_light;
    scene.lighting.environment.sky.sun_light = light * 1.0006;
    assert_eq!(draw(&scene), [false; 3]);
    scene.lighting.environment.sky.sun_light = light * 1.0012;
    // Spread over some frames, then at rest.
    let spread = (0..32)
        .map(|_| draw(&scene))
        .take_while(|drawn| *drawn != [false; 3])
        .inspect(|drawn| assert_eq!(*drawn, [true, false, false]))
        .count();
    assert!((2..32).contains(&spread), "{spread} frames");
    assert_eq!(draw(&scene), [false; 3]);
    scene.lighting.environment.sky.sun_light = light * 0.01;
    assert_eq!(draw(&scene), [true, true, false]);
    assert_eq!(draw(&scene), [false; 3]);
    scene.lighting.reflection_probes[0].mode = og_render::ProbeMode::Realtime;
    scene.lighting.reflection_probes[0].interval = 2;
    assert!(draw(&scene)[1]);
    scene.frame.tick += 1;
    assert!(!draw(&scene)[1]);
    scene.frame.tick += 1;
    assert!(draw(&scene)[1]);
    scene.atmosphere.surface_weather = None;
    assert_eq!(draw(&scene), [false; 3]);
    // The capture draws the sky without the fog.
    scene.atmosphere.fog = Some(Fog::default());
    assert!(!draw(&scene)[0]);
    scene.atmosphere.clouds = Some(Default::default());
    assert!(draw(&scene)[0]);
    assert!(!draw(&scene)[0]);
    scene.atmosphere.clouds.as_mut().unwrap().seed += 1;
    assert!(draw(&scene)[0]);
    assert!(!draw(&scene)[0]);
}

#[test]
#[ignore = "requires GPU"]
fn shelter_stands_while_the_camera_walks_and_turns_levels() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    renderer.set_pass_clock(Some(|| 0.0), false);
    let mut scene = RenderScene::new();
    let (fine, coarse) = (
        scene.add_mesh(shapes::sphere(24, 16)),
        scene.add_mesh(shapes::sphere(12, 8)),
    );
    let (bark, card) = (
        scene.add_material(Material::default()),
        scene.add_material(Material::default()),
    );
    scene.set_mesh_levels(&[(fine, bark), (coarse, card)]);
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        shelter: 32.0,
        ..Default::default()
    });
    // Cells of 4 m: the camera starts inside one.
    scene.frame.camera.position = Vec3::new(1.0, 1.0, 1.0);
    let mut drawn = |scene: &mut RenderScene, levels: &[(_, _, f32)]| {
        scene.objects.instances.clear();
        for &(mesh, material, reveal) in levels {
            scene.add_instance(mesh, material, Mat4::IDENTITY);
            let fx = &mut scene.objects.instances.last_mut().unwrap().fx;
            (fx.reveal, fx.fade_out) = (reveal, mesh == coarse && levels.len() > 1);
        }
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
        renderer.pass_timings().iter().any(|p| p.name == "shelter")
    };
    assert!(drawn(&mut scene, &[(coarse, card, 1.0)]));
    assert!(!drawn(&mut scene, &[(coarse, card, 1.0)]));
    for shown in [0.0, 0.25, 0.5, 0.75] {
        let fade = [(fine, bark, shown), (coarse, card, 1.0 - shown)];
        assert!(!drawn(&mut scene, &fade), "drawn at {shown} of a fade");
    }
    assert!(!drawn(&mut scene, &[(fine, bark, 1.0)]));
    scene.frame.camera.position = Vec3::new(2.5, 2.5, 3.5);
    assert!(!drawn(&mut scene, &[(fine, bark, 1.0)]));
    scene.frame.camera.position.y = 4.5;
    assert!(drawn(&mut scene, &[(fine, bark, 1.0)]));
    // Another surface, and none, are not another level.
    assert!(drawn(&mut scene, &[(fine, card, 1.0)]));
    assert!(drawn(&mut scene, &[]));
}

#[test]
#[ignore = "requires GPU"]
fn realtime_faces_restore_the_background_without_redrawing_it() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.quality.msaa_samples = 1;
    scene.lighting.light.cast_shadows = false;
    scene.look.post.ao = None;
    let mut probe = ReflectionProbe::new(1, Vec3::ZERO, Vec3::splat(12.));
    probe.mode = og_render::ProbeMode::Realtime;
    probe.interval = 1;
    probe.resolution = 64;
    scene.lighting.reflection_probes.push(probe);
    let wall = scene.add_mesh(shapes::cuboid(Vec3::new(0.2, 5., 5.)));
    let material = scene.add_material(Material::default());
    scene.add_instance(wall, material, Mat4::from_translation(Vec3::X * 4.));
    let mut draw = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("capture")
            .draw_calls
    };
    draw(&mut scene);
    let held = draw(&mut scene);
    scene.lighting.environment.sky.sun_light *= 0.05;
    let changed = draw(&mut scene);
    assert!(
        changed >= held + 6,
        "all six sky tiles must refresh together"
    );
    assert!(draw(&mut scene) + 6 <= changed);
    scene.objects.instances[0].transform = Mat4::from_translation(Vec3::Z * 4.);
    let moving = draw(&mut scene);
    assert!(moving > held, "the wall must leave the cached draws");
}
