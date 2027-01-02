//! Observe scheduled passes, not the pixels produced by different adapters.
use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, Exposure, Fog, IrradianceRegion, LightDesc, LightKind, Material,
    Projection, ReflectionProbe, RenderDesc, RenderScene, RenderTarget, Renderer, SurfaceWeather,
    Tonemap, add_lightning, shapes,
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
        wetness: 0.25,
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
    // Roofs keep off what falls where nothing it leaves is drawn.
    scene.atmosphere.falling = Some(SurfaceWeather::default());
    assert_eq!(draw(&scene), [false, false, true]);
    assert_eq!(draw(&scene), [false; 3]);
    scene.atmosphere.falling = None;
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

/// The map holds foliage at rest: wind redraws it neither for a model's sway
/// nor for a cover's, and a cover that comes, moves or goes does, once.
#[test]
#[ignore = "requires GPU"]
fn shelter_stands_in_the_wind_and_follows_the_crowns() {
    use og_render::{InstanceSet, ScatterDraw, ScatterInstances, TerrainScatter, Wind};
    use og_render_data::instances::Instance;

    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    renderer.set_pass_clock(Some(|| 0.0), false);
    let mut scene = RenderScene::new();
    let shape = shapes::cuboid(Vec3::new(1.0, 4.0, 1.0));
    let count = shape.vertices.len();
    let mesh = scene.add_mesh(shape);
    let material = scene.add_material(Material::default());
    assert!(scene.set_mesh_foliage(
        mesh,
        Some(og_render::meshlet::MeshFoliage {
            leaves: true,
            ..og_render::meshlet::MeshFoliage::trunk(count, 4.0)
        }),
    ));
    scene.add_instance(mesh, material, Mat4::from_translation(Vec3::X * 3.0));
    scene.objects.instances[0].sway = 1.0;
    scene.atmosphere.wind = Some(Wind {
        strength: 0.2,
        ..Default::default()
    });
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        shelter: 32.0,
        ..Default::default()
    });
    let mut drawn = |scene: &mut RenderScene| {
        let mut one = || {
            scene.frame.tick += 1;
            renderer
                .render(scene, &RenderTarget::Offscreen)
                .expect("render");
            renderer.pass_timings().iter().any(|p| p.name == "shelter")
        };
        [one(), one(), one()]
    };
    let once = [true, false, false];
    assert_eq!(drawn(&mut scene), once);
    let tree = Instance::new(Vec3::ZERO, glam::Quat::IDENTITY, Vec3::ONE, 0, 0);
    let set = InstanceSet::new([0.0; 3], vec![tree]);
    scene.world.instance_sets.insert(0, set.into());
    scene.world.scatters.push(ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: TerrainScatter {
            sway: 1.0,
            ..Default::default()
        },
        impostor: None,
        with: None,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: Some(ScatterInstances {
            set: 0,
            kind: 0,
            transform: Mat4::from_translation(Vec3::Z * 4.0),
        }),
    });
    assert_eq!(drawn(&mut scene), once, "a crown came");
    let placed = scene.world.scatters[0].instances.as_mut().unwrap();
    placed.transform = Mat4::from_translation(Vec3::Z * -4.0);
    assert_eq!(drawn(&mut scene), once, "a crown moved");
    scene.world.scatters.clear();
    assert_eq!(drawn(&mut scene), once, "the crown went");
}

/// Over wet ground a roof that moves is drawn over what stands still, kept
/// under it: the picture is a fresh renderer's wherever it went, came to
/// rest or was gone from.
#[test]
#[ignore = "requires GPU"]
fn a_roof_that_moves_leaves_no_shelter_behind() {
    let new = || {
        let mut r = Renderer::new_blocking(&RenderDesc {
            width: 256,
            height: 256,
            // (A capture is then one frame.)
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .expect("renderer");
        r.set_pass_clock(Some(|| 0.0), false);
        r
    };
    let mut scene = RenderScene::new();
    scene.lighting.light.cast_shadows = false;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.frame.camera.position = Vec3::new(1.0, 5.0, 18.0);
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        wetness: 1.0,
        shelter: 64.0,
        ..Default::default()
    });
    let material = scene.add_material(Material {
        base_color: [0.6, 0.6, 0.6, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    let floor = scene.add_mesh(shapes::cuboid(Vec3::new(60.0, 1.0, 60.0)));
    let roof = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 0.2, 3.0)));
    // (Out of the picture's top, so its shelter alone shows.)
    let up = |x: f32, z: f32| Mat4::from_translation(Vec3::new(x, 20.0, z));
    let mut held = new();
    let mut show = |scene: &mut RenderScene, roofs: &[Mat4]| {
        scene.objects.instances.clear();
        scene.add_instance(floor, material, Mat4::from_translation(-0.5 * Vec3::Y));
        for &at in roofs {
            scene.add_instance(roof, material, at);
        }
        scene.frame.tick += 1;
        held.render_capture(scene, &RenderTarget::Offscreen)
            .expect("render");
        let drew = held.pass_timings().iter().any(|p| p.name == "shelter");
        let mut fresh = new();
        fresh
            .render_capture(scene, &RenderTarget::Offscreen)
            .expect("render");
        let [a, b] = [&held, &fresh].map(|r| r.read_offscreen().expect("capture").pixels);
        let off = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(off <= Some(1), "{off:?} at {roofs:?}");
        (drew, b)
    };
    let still = up(-4.0, 2.0);
    let (_, bare) = show(&mut scene, &[]);
    let (_, one) = show(&mut scene, &[still]);
    let shows = one.iter().zip(&bare).filter(|(a, b)| a.abs_diff(**b) > 8);
    assert!(shows.count() > 100, "a roof's shelter shows");
    for i in 0..12 {
        let at = up(i as f32 * 0.7 - 3.0, 4.0 - i as f32 * 0.3);
        assert!(show(&mut scene, &[still, at]).0);
    }
    let rest = up(5.0, 1.0);
    show(&mut scene, &[still, rest]);
    for _ in 0..12 {
        assert!(!show(&mut scene, &[still, rest]).0, "drawn at rest");
    }
    show(&mut scene, &[up(-3.5, 2.0), rest]);
    show(&mut scene, &[up(-3.0, 2.0), rest]);
    show(&mut scene, &[rest]);
    show(&mut scene, &[]);
}

/// A tile that comes to a terrain fades in over some ticks: the same ground
/// drawn finer. The sun's layers catch up with it once, not in every frame.
#[test]
#[ignore = "requires GPU"]
fn a_terrain_tile_fades_in_without_drawing_the_shadows_every_frame() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let field = |lift: f32| og_render::TerrainData {
        heights: (0..257 * 257)
            .map(|i| lift + ((i % 257) as f32 * 0.2).sin())
            .collect(),
        ..og_render::TerrainData::flat(glam::Vec2::splat(256.0), 257, 257)
    };
    let ground = scene.add_terrain(field(0.0));
    scene.world.terrains.push(og_render::Terrain::new(ground));
    let (tiles, _) = scene.terrain_field_tiles(ground).expect("field");
    let layout = *tiles.layout();
    scene.hand_terrain_tiles(ground);
    let tile = |i| Some(std::sync::Arc::new(tiles.tile(i)));
    for i in 0..layout.tile_count() {
        assert!(scene.set_terrain_tile(ground, i, tile(i)));
    }
    scene.frame.camera.position = Vec3::new(0.0, 4.0, 0.0);
    let mut drawn = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        let stats = renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
        (stats.shadow_passes - stats.shadow_cached) as usize
    };
    let cascades = drawn(&mut scene);
    assert!(cascades > 1);
    let rest: Vec<_> = (0..60).map(|_| drawn(&mut scene)).collect();
    assert_eq!(rest[40..], [0; 20]);
    // The finest tiles go and come back: each fades in.
    for i in 0..layout.tile_count() {
        if layout.parent(i).is_some() {
            scene.set_terrain_tile(ground, i, None);
        }
    }
    let gone: usize = (0..60).map(|_| drawn(&mut scene)).sum();
    assert!((1..=cascades).contains(&gone), "{gone} for {cascades}");
    for i in 0..layout.tile_count() {
        scene.set_terrain_tile(ground, i, tile(i));
    }
    let back: usize = (0..90).map(|_| drawn(&mut scene)).sum();
    assert!((1..=3 * cascades).contains(&back), "{back} for {cascades}");
    // A dig draws its ground in its own frame, not over the frames after as a
    // tile that comes does.
    let mut dug = field(0.0);
    let mut heights = dug.heights.to_vec();
    heights[128 * 257 + 100] -= 5.0;
    dug.heights = heights.into();
    let at = glam::Vec2::new(-28.0, 0.0);
    assert!(scene.edit_terrain(ground, dug, at - 1.0, at + 1.0));
    let (tiles, _) = scene.terrain_field_tiles(ground).expect("field");
    let held = scene.terrain_tiles(ground).expect("handed").clone();
    for i in (0..layout.tile_count()).filter(|i| !held.contains_key(i)) {
        scene.set_terrain_tile(ground, i, Some(std::sync::Arc::new(tiles.tile(i))));
    }
    assert!(drawn(&mut scene) >= 1);
    let after: usize = (0..60).map(|_| drawn(&mut scene)).sum();
    assert_eq!(after, 0, "the dig is drawn again after its frame");
    // Another ground is not another level, which one layer a frame catches up
    // with.
    scene.set_terrain(ground, field(1.0));
    assert!(drawn(&mut scene) > 1);
}

/// A pane over bare ground, where nothing grows: a probe that sees both draws
/// the pane after the terrain, and its frame still comes out.
#[test]
#[ignore = "requires GPU"]
fn a_probe_sees_glass_over_bare_terrain() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    let ground = scene.add_terrain(og_render::TerrainData::flat(
        glam::Vec2::splat(64.0),
        65,
        65,
    ));
    scene.world.terrains.push(og_render::Terrain::new(ground));
    let pane = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 4.0, 0.1)));
    let glass = scene.add_material(Material {
        emissive: [1.0; 3],
        alpha_mode: og_render::AlphaMode::Blend,
        ..Default::default()
    });
    scene.add_instance(
        pane,
        glass,
        Mat4::from_translation(Vec3::new(0.0, 2.0, -3.0)),
    );
    let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::splat(8.0));
    room.resolution = 32;
    scene.lighting.reflection_probes.push(room);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.0, 3.0),
        target: Vec3::new(0.0, 2.0, -3.0),
        ..Default::default()
    };
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("render");
    let seen = renderer.read_offscreen().expect("frame");
    let middle = seen.pixels.as_chunks::<4>().0[32 * 64 + 32];
    assert!(middle[0] > 0, "{middle:?}");
}

/// The web uploads a scene's textures over some frames, each drawn from a
/// clear one until then: what an alpha test cuts with it casts nothing.
#[test]
#[ignore = "requires GPU"]
fn a_cutout_whose_texture_comes_later_casts_its_shadow_again() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let texture = |alpha: u8| og_render::TextureData {
        width: 1,
        height: 1,
        rgba: vec![255, 255, 255, alpha],
        color_space: og_render::ColorSpace::Srgb,
        mips: og_render::Mips::None,
    };
    let mesh = scene.add_mesh(shapes::sphere(12, 8));
    let maps = [
        og_render::AlphaMode::Mask { cutoff: 0.5 },
        Default::default(),
    ]
    .map(|mode| {
        let map = scene.add_texture(texture(0));
        let material = scene.add_material(Material {
            base_color_texture: Some(map),
            alpha_mode: mode,
            ..Default::default()
        });
        let x = if mode == Default::default() {
            2.0
        } else {
            -2.0
        };
        scene.add_instance(
            mesh,
            material,
            Mat4::from_translation(Vec3::new(x, 0.0, 0.0)),
        );
        map
    });
    let mut drawn = |scene: &RenderScene| {
        let stats = renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
        stats.shadow_passes - stats.shadow_cached
    };
    let mut settle = |scene: &RenderScene| (0..40).map(|_| drawn(scene)).collect::<Vec<_>>();
    assert_eq!(settle(&scene)[30..], [0; 10]);
    let [cut, solid] = maps;
    assert!(scene.set_texture(cut, texture(255)));
    let after = settle(&scene);
    assert!(
        after[0] > 0,
        "the cutout kept the shadow of its clear texture"
    );
    assert_eq!(after[30..], [0; 10]);
    // An opaque caster's shadow is its mesh's alone.
    assert!(scene.set_texture(solid, texture(255)));
    assert_eq!(settle(&scene), [0; 40]);

    // The cascades draw a blended caster and one with a material shader
    // every frame. The shelter's map keeps them while the clock stands.
    // Any of its material's textures may be what a shader cuts by.
    let holes = scene.add_shader(og_render::MaterialShader {
        name: "holes".into(),
        code: "fn fragment(f: FragmentInput, p: Params) -> SurfaceOutput {
  if (tex4(f.uv).a < 0.5) { discard; }
  return standard_surface(f);
}"
        .into(),
        params: Vec::new(),
        mode: og_render::ShaderMode::Full { lit: true },
    });
    let maps = [0, 1, 2].map(|kind| {
        let map = scene.add_texture(texture(0));
        let material = scene.add_material(match kind {
            0 => Material {
                base_color_texture: Some(map),
                alpha_mode: og_render::AlphaMode::Blend,
                ..Default::default()
            },
            _ => Material {
                emissive_texture: Some(map),
                ..Default::default()
            },
        });
        if kind == 1 {
            assert!(scene.set_material_shader(material, Some(holes)));
        }
        let at = Vec3::new(0.0, 0.0, 2.0 * kind as f32);
        scene.add_instance(mesh, material, Mat4::from_translation(at));
        map
    });
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        shelter: 32.0,
        ..Default::default()
    });
    renderer.set_pass_clock(Some(|| 0.0), false);
    let mut sheltered = |scene: &RenderScene| {
        [(); 2].map(|()| {
            renderer
                .render(scene, &RenderTarget::Offscreen)
                .expect("render");
            renderer.pass_timings().iter().any(|p| p.name == "shelter")
        })
    };
    assert_eq!(sheltered(&scene), [true, false]);
    let again = maps.map(|map| {
        assert!(scene.set_texture(map, texture(255)));
        sheltered(&scene)
    });
    // A blended caster's, a shader's, and an opaque one's.
    assert_eq!(again, [[true, false], [true, false], [false; 2]]);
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

/// The face of a long wall away from a strike behind it, which the ground
/// before it alone lights, in the strike's first frame, by the cascades' far
/// probes and by a live region's among others: they take turns, and those
/// whose turn had not come stood as dark bands along it.
#[test]
#[ignore = "requires GPU"]
fn a_strike_lights_every_probe_in_its_first_frame() {
    // Four regions of some 2300 probes, the first before the wall.
    let regions = (0..4).map(|k| IrradianceRegion {
        min: Vec3::new(-30.0, 0.0, -39.0 + 60.0 * k as f32),
        max: Vec3::new(30.0, 10.0, -20.0 + 60.0 * k as f32),
        spacing: 2.2,
        intensity: 1.0,
    });
    for regions in [Vec::new(), regions.collect()] {
        strike_on_a_wall(regions);
    }
}

fn strike_on_a_wall(regions: Vec<IrradianceRegion>) {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 5.0, 0.0),
        target: Vec3::new(0.0, 5.0, -40.0),
        projection: Projection::Perspective {
            fov_y_degrees: 20.0,
        },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    if !regions.is_empty() {
        scene.look.post.gi = None;
    }
    scene.lighting.live_regions = regions;
    let white = scene.add_material(Material {
        base_color: [0.8, 0.8, 0.8, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    for (size, middle) in [
        (Vec3::new(200.0, 1.0, 200.0), Vec3::new(0.0, -0.5, 0.0)),
        (Vec3::new(160.0, 10.0, 1.0), Vec3::new(0.0, 5.0, -40.0)),
    ] {
        let block = scene.add_mesh(shapes::cuboid(size));
        scene.add_instance(block, white, Mat4::from_translation(middle));
    }
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Point,
        position: Vec3::new(0.0, 80.0, -60.0),
        intensity: 10.0,
        range: 1000.0,
        ..Default::default()
    });
    let mut draw = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
    };
    (0..48).for_each(|_| draw(&mut scene));
    scene.lighting.lights[0].intensity = 40_000.0;
    draw(&mut scene);
    let image = renderer.read_offscreen().expect("frame");
    // The light at half the wall's height, eight columns at a time, short of
    // the view's sides, where the last cascade ends.
    let row = &image.pixels.as_chunks::<4>().0[32 * 256 + 32..33 * 256 - 32];
    let light: Vec<u32> = (row.chunks(8))
        .map(|c| c.iter().map(|p| u32::from(p[1])).sum::<u32>() / 8)
        .collect();
    let (least, most) = (light.iter().min().unwrap(), light.iter().max().unwrap());
    assert!(*most > 20 && *least * 2 > *most, "{light:?}");
}

/// The glow a strike leaves in the clouds, too far off for the channel's own
/// light: it comes through no roof, and lights the open ground and the wall
/// that faces it, though the wall stands under its own top.
#[test]
#[ignore = "requires GPU"]
fn a_strikes_glow_stays_out_from_under_a_roof() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 256,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let (eye, target) = (Vec3::new(0.0, 3.0, -20.0), Vec3::new(0.0, 1.0, 0.0));
    scene.frame.camera = Camera {
        position: eye,
        target,
        projection: Projection::Perspective {
            fov_y_degrees: 60.0,
        },
        exposure: Exposure::Manual { ev: 8.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.look.post.gi = None;
    scene.atmosphere.surface_weather = Some(SurfaceWeather::default());
    let white = scene.add_material(Material {
        base_color: [0.8, 0.8, 0.8, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    for (size, middle) in [
        (Vec3::new(200.0, 1.0, 200.0), Vec3::new(0.0, -0.5, 0.0)),
        (Vec3::new(12.0, 0.5, 12.0), Vec3::new(-7.0, 4.0, 0.0)),
        (Vec3::new(8.0, 6.0, 8.0), Vec3::new(7.0, 3.0, 4.0)),
    ] {
        let block = scene.add_mesh(shapes::cuboid(size));
        scene.add_instance(block, white, Mat4::from_translation(middle));
    }
    add_lightning(&mut scene, Vec3::new(0.0, 0.0, -700.0), 600.0, 1, 0.03);
    renderer
        .render(&scene, &RenderTarget::Offscreen)
        .expect("render");
    let image = renderer.read_offscreen().expect("frame");
    let ahead = (target - eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let [roofed, open, wall] = [
        Vec3::new(-7.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -8.0),
        Vec3::new(7.0, 2.0, 0.0),
    ]
    .map(|p| {
        let to = p - eye;
        let span = to.dot(ahead) * 30f32.to_radians().tan();
        let x = 128.0 * (1.0 + to.dot(right) / span);
        let y = 128.0 * (1.0 - to.dot(right.cross(ahead)) / span);
        image.pixels.as_chunks::<4>().0[y as usize * 256 + x as usize][1]
    });
    assert!(
        roofed < 5 && open > 50 && wall > 50,
        "under the roof {roofed}, in the open {open}, on the wall {wall}"
    );
}

/// A strike's channel far off: a cube face's texel is most of a metre wide
/// there, and its light came in between a roof and the wall under it.
#[test]
#[ignore = "requires GPU"]
fn a_far_light_stays_out_from_between_a_roof_and_its_wall() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 256,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.0, -14.0),
        target: Vec3::new(0.0, 2.0, 8.0),
        projection: Projection::Perspective {
            fov_y_degrees: 60.0,
        },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.look.post.gi = None;
    let white = scene.add_material(Material {
        base_color: [0.8, 0.8, 0.8, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    for (size, middle) in [
        (Vec3::new(200.0, 1.0, 200.0), Vec3::new(0.0, -0.5, 0.0)),
        (Vec3::new(24.0, 0.4, 16.8), Vec3::new(0.0, 5.2, 0.0)),
        (Vec3::new(24.0, 5.0, 0.4), Vec3::new(0.0, 2.5, 8.2)),
    ] {
        let block = scene.add_mesh(shapes::cuboid(size));
        scene.add_instance(block, white, Mat4::from_translation(middle));
    }
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Point,
        position: Vec3::new(-60.0, 100.0, -160.0),
        intensity: 200_000.0,
        range: 600.0,
        cast_shadows: true,
        ..Default::default()
    });
    renderer
        .render(&scene, &RenderTarget::Offscreen)
        .expect("render");
    let image = renderer.read_offscreen().expect("frame");
    // Down the wall's middle from the roof, 22 m off, and the ground before it.
    let row = |up: f32, off: f32| (128.0 - 128.0 * up / off / 30f32.to_radians().tan()) as usize;
    let at = |y: usize| image.pixels.as_chunks::<4>().0[y * 256 + 128][1];
    let wall = (row(2.9, 22.0)..row(0.0, 22.0)).map(at).max().unwrap();
    let open = at(row(-2.0, 4.0));
    assert!(
        wall < 5 && open > 50,
        "on the wall {wall}, in the open {open}"
    );
}

/// How wet the ground is at `points` under `cover`, boxes by their size and
/// middle: 0 as dry as under a dry sky, 1 as wet as in the open. The rain falls
/// slanted along x, four metres across in five down.
fn wetness_under(cover: &[(Vec3, Vec3)], eye: Vec3, points: &[Vec3]) -> Vec<f32> {
    let target = points.iter().sum::<Vec3>() / points.len() as f32;
    let draw = |cover: &[(Vec3, Vec3)], wetness: f32| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 512,
            height: 512,
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: eye,
            target,
            projection: Projection::Perspective {
                fov_y_degrees: 90.0,
            },
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        scene.lighting.light.intensity = 0.0;
        scene.look.post.tonemap = Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        scene.look.post.ao = None;
        scene.look.post.gi = None;
        scene.atmosphere.surface_weather = Some(SurfaceWeather {
            wetness,
            fall: Vec3::new(0.8, -1.0, 0.0).normalize(),
            ..Default::default()
        });
        let stone = scene.add_material(Material {
            base_color: [0.6, 0.6, 0.6, 1.0],
            roughness: 1.0,
            ..Default::default()
        });
        let ground = (Vec3::new(80.0, 1.0, 80.0), Vec3::new(0.0, -0.5, 0.0));
        for &(size, middle) in [ground].iter().chain(cover) {
            let block = scene.add_mesh(shapes::cuboid(size));
            scene.add_instance(block, stone, Mat4::from_translation(middle));
        }
        // A lamp that casts no shadow, over the eye.
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: eye,
            intensity: 12.0,
            range: 100.0,
            ..Default::default()
        });
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .expect("render");
        renderer.read_offscreen().expect("frame")
    };
    let [dry, open, under] = [(cover, 0.0), (&[][..], 1.0), (cover, 1.0)].map(|(c, w)| draw(c, w));
    let ahead = (target - eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let linear = |image: &og_render::RgbaImage, p: Vec3| {
        let to = p - eye;
        let at = |along: f32| 256.0 * (1.0 + along / to.dot(ahead));
        let [x, y] = [to.dot(right), -to.dot(right.cross(ahead))].map(at);
        let around = (-3..=3).flat_map(|j| (-3..=3).map(move |i| (i, j)));
        let sum: f32 = around
            .map(|(i, j)| {
                let k = (y as i32 + j) as usize * 512 + (x as i32 + i) as usize;
                (f32::from(image.pixels.as_chunks::<4>().0[k][1]) / 255.0).powf(2.2)
            })
            .sum();
        sum / 49.0
    };
    (points.iter())
        .map(|&p| {
            let [dry, open, under] = [&dry, &open, &under].map(|i| linear(i, p));
            assert!(dry > 1.5 * open, "wet ground is darker: {dry} {open}");
            (dry - under) / (dry - open)
        })
        .collect()
}

/// Rain sways as it falls: a signboard hung over a pavement leaves no dry patch
/// on it, while an awning's middle and a room to the foot of its walls stay dry.
#[test]
#[ignore = "requires GPU"]
fn rain_wets_the_ground_past_a_signboard_and_none_in_a_room() {
    // Where the board's shade lies along the rain's mean way, and round it.
    let grid = |x: std::ops::RangeInclusive<i32>, z: std::ops::RangeInclusive<i32>, step: f32| {
        x.flat_map(|i| (z.clone()).map(move |j| Vec3::new(i as f32, 0.0, j as f32) * step))
            .collect::<Vec<_>>()
    };
    let board = [(Vec3::new(0.2, 0.9, 3.0), Vec3::new(-2.8, 3.5, 0.0))];
    let wet = wetness_under(
        &board,
        Vec3::new(0.0, 3.0, -4.0),
        &grid(-4..=4, -4..=4, 0.25),
    );
    let least = wet.iter().copied().fold(1.0, f32::min);
    assert!(least > 0.8, "under a signboard {least}: {wet:.2?}");
    let awning = [(Vec3::new(6.0, 0.1, 6.0), Vec3::new(-2.4, 3.0, 0.0))];
    let wet = wetness_under(
        &awning,
        Vec3::new(0.0, 2.0, -3.0),
        &grid(-2..=2, -2..=2, 0.5),
    );
    let most = wet.iter().copied().fold(0.0, f32::max);
    assert!(most < 0.05, "under an awning {most}: {wet:.2?}");
    // A ground floor under three more, its walls 20 cm thick.
    let room = [
        (Vec3::new(6.4, 0.2, 6.4), Vec3::new(0.0, 3.1, 0.0)),
        (Vec3::new(6.4, 0.2, 6.4), Vec3::new(0.0, 12.0, 0.0)),
        (Vec3::new(0.2, 12.0, 6.4), Vec3::new(-3.1, 6.0, 0.0)),
        (Vec3::new(0.2, 12.0, 6.4), Vec3::new(3.1, 6.0, 0.0)),
        (Vec3::new(6.0, 12.0, 0.2), Vec3::new(0.0, 6.0, -3.1)),
        (Vec3::new(6.0, 12.0, 0.2), Vec3::new(0.0, 6.0, 3.1)),
    ];
    let wet = wetness_under(
        &room,
        Vec3::new(0.0, 2.6, -0.1),
        &grid(-9..=9, -9..=9, 0.25),
    );
    let most = wet.iter().copied().fold(0.0, f32::max);
    assert!(most < 0.1, "in a room {most}: {wet:.2?}");
}

/// A bare bulb 3.5 cm in radius, which few of the probes' rays meet, lights the
/// ground through them as a lamp of its candela would: no patch of it stays out
/// of its light or is lit white, whatever the probes' spacing.
#[test]
#[ignore = "requires GPU"]
fn a_bulb_lights_the_ground_evenly_at_every_spacing() {
    const BULB: f32 = 1500.0;
    let light = |bulb: bool, lamp: bool, spacing: f32| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 192,
            height: 192,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 6.0, 0.02),
            target: Vec3::ZERO,
            projection: Projection::Perspective {
                fov_y_degrees: 80.0,
            },
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        scene.lighting.light.intensity = 0.0;
        scene.look.post.tonemap = Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        scene.look.post.ao = None;
        scene.look.post.gi = Some(og_render::GlobalIllumination {
            spacing,
            ..Default::default()
        });
        let grey = scene.add_material(Material {
            base_color: [0.5, 0.5, 0.5, 1.0],
            roughness: 1.0,
            ..Default::default()
        });
        let wall = Vec3::new(12.0, 4.0, 0.3);
        for (size, middle) in [
            (Vec3::new(40.0, 1.0, 40.0), Vec3::new(0.0, -0.5, 0.0)),
            (wall, Vec3::new(0.0, 2.0, -5.5)),
            (wall, Vec3::new(0.0, 2.0, 5.5)),
        ] {
            let block = scene.add_mesh(shapes::cuboid(size));
            scene.add_instance(block, grey, Mat4::from_translation(middle));
        }
        let at = Vec3::new(0.35, 2.4, 0.4);
        if bulb {
            let glow = scene.add_material(Material {
                base_color: [0.0, 0.0, 0.0, 1.0],
                emissive: [BULB; 3],
                ..Default::default()
            });
            let ball = scene.add_mesh(shapes::sphere(16, 12));
            let place = Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(0.07));
            scene.add_instance(ball, glow, place);
        }
        if lamp {
            scene.lighting.lights.push(LightDesc {
                kind: LightKind::Point,
                position: at,
                intensity: BULB * std::f32::consts::PI * 0.035 * 0.035,
                range: 60.0,
                ..Default::default()
            });
        }
        for _ in 0..150 {
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("frame");
        let pixels = image.pixels.as_chunks::<4>().0;
        // Its light by squares of 16 pixels.
        let square = |k: usize| {
            let first = k / 12 * 16 * 192 + k % 12 * 16;
            (0..256)
                .map(|i| (f32::from(pixels[first + i / 16 * 192 + i % 16][1]) / 255.0).powf(2.2))
                .sum::<f32>()
                / 256.0
        };
        (0..144).map(square).collect::<Vec<_>>()
    };
    let lamp = light(false, true, 1.0);
    for spacing in [0.8, 1.0, 1.2] {
        let bulb = light(true, false, spacing);
        for (k, (lamp, bulb)) in lamp.iter().zip(&bulb).enumerate() {
            // The corners are too dark for the frame's 8 bits, and right under
            // the bulb the ground takes some of what a probe over it gets.
            let most = if *lamp > 0.04 { 2.0 } else { 1.2 };
            let share = bulb / lamp;
            assert!(
                *lamp < 0.012 || (0.88..most).contains(&share),
                "{spacing} m, square {k}: {bulb} by a bulb, {lamp} by a lamp"
            );
        }
    }
}

/// A room captured from a street away is drawn again once the camera's
/// irradiance field lights it, and a last time once that light has settled: it
/// holds what the room does then, and none of the open sky's, which stood in
/// for it.
#[test]
#[ignore = "requires GPU"]
fn a_room_captured_from_afar_is_captured_again_in_its_own_light() {
    let captured = |from: Vec3, settled_first: bool| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 128,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        // (Painted white: light between walls that took none would hardly settle.)
        let wall = scene.add_material(Material {
            base_color: [0.8, 0.8, 0.8, 1.0],
            ..Default::default()
        });
        // A closed room, 8 by 4 by 8.
        for (at, size) in [
            (Vec3::new(0.0, -0.25, 0.0), Vec3::new(9.0, 0.5, 9.0)),
            (Vec3::new(0.0, 4.25, 0.0), Vec3::new(9.0, 0.5, 9.0)),
            (Vec3::new(4.25, 2.0, 0.0), Vec3::new(0.5, 5.0, 9.0)),
            (Vec3::new(-4.25, 2.0, 0.0), Vec3::new(0.5, 5.0, 9.0)),
            (Vec3::new(0.0, 2.0, 4.25), Vec3::new(9.0, 5.0, 0.5)),
            (Vec3::new(0.0, 2.0, -4.25), Vec3::new(9.0, 5.0, 0.5)),
        ] {
            let at = Mat4::from_translation(at) * Mat4::from_scale(size);
            scene.add_instance(slab, wall, at);
        }
        let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::new(8.0, 4.0, 8.0));
        room.resolution = 32;
        scene.lighting.reflection_probes.push(room);
        // The room's own light, which a capture of it has to hold.
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: Vec3::new(2.5, 3.0, 2.5),
            intensity: 10.0,
            range: 12.0,
            ..Default::default()
        });
        let mut stand = |scene: &mut RenderScene, eye: Vec3, frames: usize| {
            scene.frame.camera.position = eye;
            scene.frame.camera.target = eye - Vec3::Z;
            for _ in 0..frames {
                scene.frame.tick += 1;
                renderer
                    .render(scene, &RenderTarget::Offscreen)
                    .expect("render");
            }
            let room = &scene.lighting.reflection_probes[0];
            let ready = renderer.room_ready(room, scene);
            assert!(ready || room.defer_capture, "no capture to show");
            (renderer.room_captures(), renderer.room_keeps(room, scene))
        };
        let (before, keeps) = stand(&mut scene, from, 4);
        assert!(!keeps, "a capture not in the room's light is kept");
        let inside = Vec3::new(0.0, 1.6, 2.0);
        if settled_first {
            scene.lighting.reflection_probes[0].defer_capture = true;
            stand(&mut scene, inside, 400);
            scene.lighting.reflection_probes[0].defer_capture = false;
        }
        let (settled, keeps) = stand(&mut scene, inside, 400);
        assert!(keeps, "a capture in the room's settled light is not kept");
        assert_eq!(
            stand(&mut scene, inside, 400).0,
            settled,
            "it is drawn again at rest"
        );
        let (_, levels) = (renderer.read_reflection_probe(1))
            .expect("a capture")
            .expect("read back");
        let rough = levels.last().expect("levels");
        let light = rough.iter().sum::<f32>() / rough.len() as f32;
        (settled - before, light)
    };
    let (again, afar) = captured(Vec3::new(0.0, 1.6, 400.0), false);
    assert_eq!(again, 2, "captures once inside");
    let (_, settled) = captured(Vec3::new(0.0, 1.6, 2.0), true);
    assert!(
        settled > 0.02 && (0.95..1.05).contains(&(afar / settled)),
        "{afar} captured from afar, {settled} once its light has settled"
    );
}

/// A room's new reflections come in over a second in play, after a camera cut
/// at once, though a light that flickers never lets it settle.
#[test]
#[ignore = "requires GPU"]
fn a_rooms_new_reflections_come_in_without_a_step() {
    // The light on a metal ball by frame, and the captures drawn by then. `cut`:
    // the frames after the last capture at which the camera cuts.
    let seen = |cut: Option<usize>| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 128,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        // (A day the closed room is to take nothing of.)
        scene.lighting.environment.background = Background::Color(Vec3::splat(100.0));
        scene.lighting.light.intensity = 0.0;
        scene.look.post.tonemap = Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        scene.look.post.gi = Some(og_render::GlobalIllumination::default());
        let wall = scene.add_material(Material {
            base_color: [0.8, 0.8, 0.8, 1.0],
            ..Default::default()
        });
        let metal = scene.add_material(Material {
            metallic: 1.0,
            roughness: 0.3,
            ..Default::default()
        });
        let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        for (at, size) in [
            (Vec3::new(0.0, -0.25, 0.0), Vec3::new(9.0, 0.5, 9.0)),
            (Vec3::new(0.0, 4.25, 0.0), Vec3::new(9.0, 0.5, 9.0)),
            (Vec3::new(4.25, 2.0, 0.0), Vec3::new(0.5, 5.0, 9.0)),
            (Vec3::new(-4.25, 2.0, 0.0), Vec3::new(0.5, 5.0, 9.0)),
            (Vec3::new(0.0, 2.0, 4.25), Vec3::new(9.0, 5.0, 0.5)),
            (Vec3::new(0.0, 2.0, -4.25), Vec3::new(9.0, 5.0, 0.5)),
        ] {
            let at = Mat4::from_translation(at) * Mat4::from_scale(size);
            scene.add_instance(slab, wall, at);
        }
        let ball = scene.add_mesh(shapes::sphere(48, 32));
        scene.add_instance(
            ball,
            metal,
            Mat4::from_translation(Vec3::new(0.0, 1.6, -1.0)),
        );
        let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::new(8.0, 4.0, 8.0));
        room.resolution = 32;
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: Vec3::new(2.5, 3.0, 2.5),
            range: 12.0,
            ..Default::default()
        });
        scene.frame.camera.position = Vec3::new(0.0, 1.6, 0.3);
        scene.frame.camera.target = Vec3::new(0.0, 1.6, -1.0);
        scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
        // The pipelines are made by frames that wait for them, another room's
        // capture among them.
        // (This one stands too, or the probes would be lit anew for it.)
        scene.lighting.reflection_probes = vec![
            ReflectionProbe { id: 2, ..room },
            ReflectionProbe {
                defer_capture: true,
                ..room
            },
        ];
        for _ in 0..3 {
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        scene.lighting.reflection_probes = vec![room];
        scene.frame.display = true;
        let mut last = None;
        let mut frames = Vec::new();
        for f in 0..480 {
            scene.frame.tick += 1;
            // A fire's flicker.
            scene.lighting.lights[0].intensity = if f % 7 < 3 { 5.0 } else { 4.9 };
            scene.frame.camera_cut = cut.zip(last).is_some_and(|(cut, last)| f == last + cut);
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
            let image = renderer.read_offscreen().expect("frame");
            let pixels = image.pixels.as_chunks::<4>().0;
            let light = |p: &[u8; 4]| og_core::color::srgb_to_linear(f32::from(p[1]) / 255.0);
            let light = pixels.iter().map(light).sum::<f32>() / pixels.len() as f32;
            let drawn = renderer.room_captures();
            if frames.last().is_some_and(|&(_, was)| was != drawn) {
                last = Some(f);
            }
            frames.push((light, drawn));
        }
        frames
    };
    let eased = seen(None);
    let settled = eased[460..].iter().map(|f| f.0).sum::<f32>() / 20.0;
    let shares: Vec<f32> = eased.iter().map(|f| f.0 / settled).collect();
    let drawn: Vec<usize> = (1..eased.len())
        .filter(|&f| eased[f].1 != eased[f - 1].1)
        .collect();
    println!("captured at {drawn:?}, {settled}: {shares:.3?}");
    assert!(settled > 0.01, "too dark to tell, {settled}");
    let &last = drawn.last().expect("a capture in play");
    assert!(last > 100, "captured at {drawn:?}");
    assert!(
        (shares[last - 1] - 1.0).abs() > 0.04,
        "the last capture brought no light: {shares:.3?}"
    );
    // (Before them the room shows by what its first frames traced.)
    for w in shares[drawn[1] - 2..].windows(2) {
        assert!((w[1] - w[0]).abs() < 0.02, "a step in {shares:.3?}");
    }
    let cut = seen(Some(10));
    let after = cut[last + 10].0 / settled;
    assert!((after - 1.0).abs() < 0.02, "{after} of it at the cut");
}

/// A closed hall longer than the probes reach from one end: its reflections
/// hold none of the open sky, seen from there or once they light all of it.
#[test]
#[ignore = "requires GPU"]
fn a_dark_hall_walked_into_keeps_no_sky_in_its_reflections() {
    let captured = |stands: &[f32]| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 128,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.lighting.environment.background = Background::Color(Vec3::splat(16.0));
        scene.lighting.light.intensity = 0.0;
        scene.look.post.gi = Some(og_render::GlobalIllumination {
            spacing: 1.0,
            ..Default::default()
        });
        let mut stand = |scene: &mut RenderScene, x: f32, frames: usize| {
            scene.frame.camera.position = Vec3::new(x, 1.6, 0.0);
            scene.frame.camera.target = Vec3::new(x, 1.6, -1.0);
            for _ in 0..frames {
                scene.frame.tick += 1;
                renderer
                    .render(scene, &RenderTarget::Offscreen)
                    .expect("render");
            }
        };
        let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        // Dark, so what the probes start from does not bounce on for long.
        let wall = scene.add_material(Material {
            base_color: [0.2, 0.2, 0.2, 1.0],
            ..Default::default()
        });
        for (at, size) in [
            (Vec3::new(0.0, -0.5, 0.0), Vec3::new(50.0, 1.0, 10.0)),
            (Vec3::new(0.0, 4.5, 0.0), Vec3::new(50.0, 1.0, 10.0)),
            (Vec3::new(24.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
            (Vec3::new(-24.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
            (Vec3::new(0.0, 2.0, 4.5), Vec3::new(50.0, 6.0, 1.0)),
            (Vec3::new(0.0, 2.0, -4.5), Vec3::new(50.0, 6.0, 1.0)),
        ] {
            let at = Mat4::from_translation(at) * Mat4::from_scale(size);
            scene.add_instance(slab, wall, at);
        }
        let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::new(48.0, 4.0, 8.0));
        room.resolution = 32;
        scene.lighting.reflection_probes.push(room);
        for &x in stands {
            stand(&mut scene, x, 300);
        }
        let (_, levels) = (renderer.read_reflection_probe(1))
            .expect("a capture")
            .expect("read back");
        levels[0].iter().copied().fold(0.0, f32::max)
    };
    for stands in [&[-23.0][..], &[-23.0, 0.0]] {
        let sky = captured(stands);
        println!("a dark hall from {stands:?}: {sky}");
        assert!(sky < 0.002, "{sky} of the sky, from {stands:?}");
    }
}

/// A sealed passage longer than the probes reach: what they do not hold of it
/// is no open ground, neither to their rays nor to a room's reflections.
#[test]
#[ignore = "requires GPU"]
fn a_passage_past_the_probes_brings_no_sky_into_a_room() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = Background::Color(Vec3::splat(16.0));
    scene.lighting.light.intensity = 0.0;
    scene.look.post.gi = Some(og_render::GlobalIllumination {
        spacing: 0.5,
        ..Default::default()
    });
    let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let wall = scene.add_material(Material {
        base_color: [0.5, 0.5, 0.5, 1.0],
        ..Default::default()
    });
    // From 4 m behind the eye to 96 m before it.
    for (at, size) in [
        (Vec3::new(46.0, -0.5, 0.0), Vec3::new(102.0, 1.0, 10.0)),
        (Vec3::new(46.0, 4.5, 0.0), Vec3::new(102.0, 1.0, 10.0)),
        (Vec3::new(96.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
        (Vec3::new(-4.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
        (Vec3::new(46.0, 2.0, 4.5), Vec3::new(102.0, 6.0, 1.0)),
        (Vec3::new(46.0, 2.0, -4.5), Vec3::new(102.0, 6.0, 1.0)),
    ] {
        let at = Mat4::from_translation(at) * Mat4::from_scale(size);
        scene.add_instance(slab, wall, at);
    }
    let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::new(8.0, 4.0, 8.0));
    room.resolution = 64;
    scene.lighting.reflection_probes.push(room);
    scene.frame.camera.position = Vec3::new(0.0, 1.6, 0.0);
    scene.frame.camera.target = Vec3::new(1.0, 1.6, 0.0);
    // (Only the coarsest probes hold the whole room: they settle last.)
    for _ in 0..600 {
        scene.frame.tick += 1;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let room = &scene.lighting.reflection_probes[0];
    assert!(
        renderer.room_keeps(room, &scene),
        "the probes hold the room"
    );
    let (_, levels) = (renderer.read_reflection_probe(1))
        .expect("a capture")
        .expect("read back");
    let brightest = levels[0].iter().copied().fold(0.0, f32::max);
    let mean = levels[0].iter().sum::<f32>() / levels[0].len() as f32;
    println!("past the probes: brightest {brightest}, mean {mean}");
    assert!(brightest < 0.01, "{brightest} of a sky of 16");
}

/// A sealed hall by day, however it came to stand there: its reflections keep
/// none of the sky, nor of the sun.
#[test]
#[ignore = "requires GPU"]
fn a_hall_that_comes_by_day_keeps_none_of_it_in_its_reflections() {
    // `before`: the frames of an empty world first, or of bare `ground`;
    // `fade`: those the hall fades in for; `eye`: where it is seen from, along x.
    let kept = |sky: Background, sun: f32, ground: bool, before: usize, fade: usize, eye: f32| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 128,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.lighting.environment.background = sky;
        scene.lighting.light.intensity = sun;
        scene.look.post.gi = Some(og_render::GlobalIllumination {
            spacing: 1.0,
            ..Default::default()
        });
        scene.frame.camera.position = Vec3::new(eye, 1.6, 0.0);
        scene.frame.camera.target = Vec3::new(4.0, 1.6, 0.0);
        let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        let wall = scene.add_material(Material {
            base_color: [0.6, 0.6, 0.6, 1.0],
            ..Default::default()
        });
        if ground {
            let at = Mat4::from_translation(Vec3::new(0.0, -1.5, 0.0));
            let at = at * Mat4::from_scale(Vec3::new(40.0, 1.0, 40.0));
            scene.add_instance(slab, wall, at);
        }
        for frame in 0..before + 300 {
            if frame == before {
                for (at, size) in [
                    (Vec3::new(0.0, -0.5, 0.0), Vec3::new(14.0, 1.0, 10.0)),
                    (Vec3::new(0.0, 4.5, 0.0), Vec3::new(14.0, 1.0, 10.0)),
                    (Vec3::new(6.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
                    (Vec3::new(-6.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
                    (Vec3::new(0.0, 2.0, 4.5), Vec3::new(14.0, 6.0, 1.0)),
                    (Vec3::new(0.0, 2.0, -4.5), Vec3::new(14.0, 6.0, 1.0)),
                ] {
                    let at = Mat4::from_translation(at) * Mat4::from_scale(size);
                    scene.add_instance(slab, wall, at);
                }
                let mut room = ReflectionProbe::new(1, Vec3::Y * 2.0, Vec3::new(12.0, 4.0, 8.0));
                room.resolution = 32;
                scene.lighting.reflection_probes.push(room);
            }
            for i in scene.objects.instances.iter_mut().skip(usize::from(ground)) {
                let shown = (frame - before + 1) as f32 / (fade + 1) as f32;
                i.fx.reveal = shown.min(1.0);
            }
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let (_, levels) = (renderer.read_reflection_probe(1))
            .expect("a capture")
            .expect("read back");
        levels[0].iter().copied().fold(0.0, f32::max)
    };
    let sky = Background::Color(Vec3::splat(16.0));
    let left = kept(sky, 0.0, false, 40, 0, -4.0);
    assert!(left < 0.02, "after an empty world: {left}");
    let left = [-4.0, -12.0].map(|eye| kept(sky, 0.0, true, 400, 0, eye));
    println!("where the ground lay bare, from within and without: {left:?}");
    assert!(left[0] < 0.005, "round the eye: {left:?}");
    assert!(left[1] < 0.05, "beside the eye: {left:?}");
    let left = kept(Background::Color(Vec3::ZERO), 50.0, false, 0, 24, -4.0);
    assert!(left < 0.1, "fading in under the sun: {left}");
}

/// In play a room's capture is spread, a face a frame and one room at a time,
/// and shown once all six faces are of one view; a frame of a loading scene
/// draws them all at once.
#[test]
#[ignore = "requires GPU"]
fn rooms_are_captured_a_face_a_frame_in_play() {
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
    // The pipelines are made by a frame that waits for them.
    let mut draw = |scene: &RenderScene| {
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
        let drawn = (renderer.pass_timings().iter()).any(|p| p.name == "reflection-probes");
        (drawn, renderer.room_captures())
    };
    let room = |id: u64, x: f32| {
        let mut room = ReflectionProbe::new(id, Vec3::new(x, 1.0, 0.0), Vec3::splat(6.0));
        room.resolution = 32;
        room
    };
    scene.lighting.reflection_probes = vec![room(1, 0.0)];
    assert_eq!(draw(&scene), (true, 1));
    scene.frame.display = true;
    scene.frame.loading = true;
    scene.lighting.reflection_probes = vec![room(2, 1.0), room(3, 2.0)];
    assert_eq!(draw(&scene), (true, 3), "all at once while loading");
    scene.frame.loading = false;
    assert_eq!(draw(&scene), (false, 3));
    scene.lighting.reflection_probes = vec![room(4, 3.0), room(5, 4.0)];
    let mut count = |scene: &RenderScene, n| (0..n).map(|_| draw(scene)).collect::<Vec<_>>();
    let mut six = vec![(true, 3); 5];
    six.push((true, 4));
    assert_eq!(count(&scene, 6), six, "one room");
    // It moves with half its next cube drawn: that starts over.
    assert_eq!(count(&scene, 3), [(true, 4); 3]);
    scene.lighting.reflection_probes[1].position.x += 1.0;
    let mut six = vec![(true, 4); 5];
    six.push((true, 5));
    assert_eq!(count(&scene, 6), six, "the other, from where it now is");
    assert_eq!(draw(&scene), (false, 5));
}

/// The brightest an eye sees in a hollow of `size` round `middle`, sealed in
/// 60 m of rock under `sky`, at an exposure of `ev`, through a pane as clear as
/// air; of 255. And the brightest a reflection probe there holds.
fn in_the_rock(middle: Vec3, size: Vec3, sky: Background, ev: f32) -> (u8, f32) {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: middle - Vec3::X * (0.4 * size.x),
        target: middle + Vec3::new(size.x, -0.3 * size.y, 0.2 * size.z),
        near: 0.02,
        exposure: Exposure::Manual { ev },
        ..Default::default()
    };
    scene.lighting.environment.background = sky;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.look.post.gi = Some(og_render::GlobalIllumination {
        spacing: 2.0,
        ..Default::default()
    });
    // Dark, so what the probes start from does not bounce on for long.
    let rock = scene.add_material(Material {
        base_color: [0.2, 0.2, 0.2, 1.0],
        roughness: 0.6,
        ..Default::default()
    });
    const THICK: f32 = 60.0;
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let around = size + 2.0 * THICK;
        let wall = scene.add_mesh(shapes::cuboid(around + axis * (THICK - around)));
        for side in [-0.5, 0.5] {
            let at = middle + axis * (side * (THICK + size.dot(axis)));
            scene.add_instance(wall, rock, Mat4::from_translation(at));
        }
    }
    let pane = scene.add_mesh(shapes::cuboid(Vec3::new(0.01, size.y, size.z)));
    let clear = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 0.01],
        alpha_mode: og_render::AlphaMode::Blend,
        ..Default::default()
    });
    let before = middle + Vec3::X * (0.2 * size.x);
    scene.add_instance(pane, clear, Mat4::from_translation(before));
    let mut room = ReflectionProbe::new(1, middle, size);
    room.resolution = 32;
    scene.lighting.reflection_probes.push(room);
    for _ in 0..160 {
        scene.frame.tick += 1;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("frame");
    let pixels = image.pixels.as_chunks::<4>().0;
    let seen = pixels.iter().map(|p| p[1].max(p[2])).max().unwrap();
    let (_, levels) = (renderer.read_reflection_probe(1))
        .expect("a capture")
        .expect("read back");
    let reflected = levels[0].iter().copied().fold(0.0, f32::max);
    println!("in the rock: {seen} of 255, {reflected} reflected");
    (seen, reflected)
}

/// The floor and the wall of a hall that lie between one and two cells inside
/// the coarsest probes, past all others: those tell their light, and the sky
/// adds none.
#[test]
#[ignore = "requires GPU"]
fn a_hall_as_deep_as_the_probes_is_dark() {
    // The coarsest probes, 8 m apart, stand from 40 m under the eye to 16 m over it.
    let sky = Background::Color(Vec3::splat(16.0));
    let (seen, _) = in_the_rock(Vec3::ZERO, Vec3::new(30.0, 56.0, 30.0), sky, 0.0);
    assert!(seen < 8, "{seen} of 255");
}

/// The reflections of a hall taken high over an eye that looks at its floor,
/// where the coarsest probes already fade into the open: they hold none of its
/// sky.
#[test]
#[ignore = "requires GPU"]
fn a_high_halls_reflections_hold_no_sky() {
    const HIGH: f32 = 11.2;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = Background::Color(Vec3::splat(16.0));
    scene.lighting.light.intensity = 0.0;
    scene.look.post.gi = Some(og_render::GlobalIllumination {
        spacing: 1.0,
        ..Default::default()
    });
    scene.frame.camera.position = Vec3::new(-4.0, 1.6, 0.0);
    scene.frame.camera.target = Vec3::new(0.0, 0.6, 0.0);
    let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    // Dark, so what the probes start from does not bounce on for long.
    let wall = scene.add_material(Material {
        base_color: [0.2, 0.2, 0.2, 1.0],
        ..Default::default()
    });
    let (middle, side) = (0.5 * HIGH, HIGH + 2.0);
    for (at, size) in [
        (Vec3::new(0.0, -0.5, 0.0), Vec3::new(14.0, 1.0, 10.0)),
        (Vec3::new(0.0, HIGH + 0.5, 0.0), Vec3::new(14.0, 1.0, 10.0)),
        (Vec3::new(6.5, middle, 0.0), Vec3::new(1.0, side, 10.0)),
        (Vec3::new(-6.5, middle, 0.0), Vec3::new(1.0, side, 10.0)),
        (Vec3::new(0.0, middle, 4.5), Vec3::new(14.0, side, 1.0)),
        (Vec3::new(0.0, middle, -4.5), Vec3::new(14.0, side, 1.0)),
    ] {
        let at = Mat4::from_translation(at) * Mat4::from_scale(size);
        scene.add_instance(slab, wall, at);
    }
    let mut room = ReflectionProbe::new(1, Vec3::Y * middle, Vec3::new(12.0, HIGH, 8.0));
    room.resolution = 32;
    scene.lighting.reflection_probes.push(room);
    for _ in 0..300 {
        scene.frame.tick += 1;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let captures = renderer.room_captures();
    assert!(captures > 1, "captured in the probes' light: {captures}");
    let (_, levels) = (renderer.read_reflection_probe(1))
        .expect("a capture")
        .expect("read back");
    let sky = levels[0].iter().copied().fold(0.0, f32::max);
    println!("a high hall's reflections: {sky}, {captures} captures");
    assert!(sky < 0.002, "{sky} of a sky of 16");
}

/// What stands past the probes is lit as the last air they know on the way to
/// it: the end of a sealed passage is dark, and a wall out in the open takes
/// the whole sky, seen through a hut's doorway or from the open.
#[test]
#[ignore = "requires GPU"]
fn past_the_probes_a_passage_is_dark_and_the_open_is_not() {
    // The middle of what an eye at x = 0 sees of the wall 90 m on, past `boxes`.
    let seen = |sky: f32, boxes: &[(Vec3, Vec3)]| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 1.6, 0.0),
            target: Vec3::new(1.0, 1.6, 0.0),
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::splat(sky));
        scene.lighting.light.intensity = 0.0;
        scene.look.post.tonemap = Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        scene.look.post.ao = None;
        scene.look.post.gi = Some(og_render::GlobalIllumination {
            spacing: 0.5,
            ..Default::default()
        });
        let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
        let wall = scene.add_material(Material {
            base_color: [0.5, 0.5, 0.5, 1.0],
            ..Default::default()
        });
        let end = (Vec3::new(90.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0));
        for &(at, size) in boxes.iter().chain([&end]) {
            let at = Mat4::from_translation(at) * Mat4::from_scale(size);
            scene.add_instance(slab, wall, at);
        }
        for _ in 0..200 {
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("frame");
        image.pixels[(32 * 64 + 32) * 4 + 1]
    };
    // A floor, a roof, two sides and a back from x = -5 to `to`.
    let hollow = |to: f32| {
        let (middle, long) = (0.5 * (to - 5.0), to + 5.0);
        [
            (Vec3::new(middle, -0.5, 0.0), Vec3::new(long, 1.0, 10.0)),
            (Vec3::new(middle, 4.5, 0.0), Vec3::new(long, 1.0, 10.0)),
            (Vec3::new(middle, 2.0, 4.5), Vec3::new(long, 6.0, 1.0)),
            (Vec3::new(middle, 2.0, -4.5), Vec3::new(long, 6.0, 1.0)),
            (Vec3::new(-4.5, 2.0, 0.0), Vec3::new(1.0, 6.0, 10.0)),
        ]
    };
    let passage = seen(16.0, &hollow(91.0));
    assert!(passage < 8, "{passage} of 255 at the passage's end");
    let (open, hut) = (seen(0.4, &[]), seen(0.4, &hollow(20.0)));
    assert!(open > 30, "{open} of 255 in the open");
    assert!(
        open.abs_diff(hut) <= 2,
        "{hut} through the hut, {open} without"
    );
}

/// A ledge high on the far wall of a sealed hall, half a metre under the day:
/// every probe before its top is out in it, and does not see the ledge.
#[test]
#[ignore = "requires GPU"]
fn a_ledge_under_a_thin_roof_takes_none_of_the_day() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(-14.0, 3.3, 0.0),
        target: Vec3::new(15.0, 2.9, 0.0),
        projection: Projection::Perspective {
            fov_y_degrees: 14.0,
        },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::splat(8000.0));
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.look.post.gi = Some(og_render::GlobalIllumination {
        spacing: 1.0,
        ..Default::default()
    });
    let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    // Dark, so what the probes start from does not bounce on for long.
    let stone = scene.add_material(Material {
        base_color: [0.2, 0.2, 0.2, 1.0],
        ..Default::default()
    });
    for (at, size) in [
        (Vec3::new(0.0, -0.5, 0.0), Vec3::new(34.0, 1.0, 10.0)),
        (Vec3::new(0.0, 3.65, 0.0), Vec3::new(34.0, 0.5, 10.0)),
        (Vec3::new(15.5, 2.0, 0.0), Vec3::new(1.0, 5.0, 10.0)),
        (Vec3::new(-15.5, 2.0, 0.0), Vec3::new(1.0, 5.0, 10.0)),
        (Vec3::new(0.0, 2.0, 4.5), Vec3::new(34.0, 5.0, 1.0)),
        (Vec3::new(0.0, 2.0, -4.5), Vec3::new(34.0, 5.0, 1.0)),
        (Vec3::new(14.7, 2.9, 0.0), Vec3::new(0.6, 0.2, 8.0)),
    ] {
        let at = Mat4::from_translation(at) * Mat4::from_scale(size);
        scene.add_instance(slab, stone, at);
    }
    for _ in 0..400 {
        scene.frame.tick += 1;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("frame");
    let pixels = image.pixels.as_chunks::<4>().0;
    let most = pixels.iter().map(|p| p[1]).max().unwrap();
    assert!(most < 8, "{most} of 255");
}

/// The air in a cave is lit by what comes in: none, in one that is sealed,
/// however bright the day over it. Not before its rock, nor before a pane, nor
/// in its reflections.
#[test]
#[ignore = "requires GPU"]
fn the_air_in_a_cave_takes_none_of_the_sky() {
    let hall = Vec3::new(80.0, 9.0, 40.0);
    let (seen, reflected) = in_the_rock(Vec3::Y * 1.3, hall, Background::Procedural, 9.0);
    assert!(seen < 8, "{seen} of 255");
    assert!(reflected < 0.0001, "{reflected} reflected");
}

/// A room a window hardly lights, by day, seen as auto exposure shows it: the
/// room, and through the window the sky and what stands before it, neither
/// burnt out nor spread over the wall round it. The day is as bright from out
/// there as it ever was.
#[test]
#[ignore = "requires GPU"]
fn the_day_shows_through_a_rooms_window() {
    const SIZE: u32 = 256;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = Background::Procedural;
    scene.look.post.gi = Some(og_render::GlobalIllumination::default());
    scene.look.post.bloom = Some(og_render::Bloom::default());
    let mut board = |albedo: f32| {
        scene.add_material(Material {
            base_color: [albedo, albedo, albedo, 1.0],
            roughness: 1.0,
            ..Default::default()
        })
    };
    let (wall, post) = (board(0.4), board(0.02));
    let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    // 8 by 4 by 8 m, with a window 2 m wide and 1.5 m high, on a plain, and a
    // post out before it.
    for (at, size, material) in [
        (
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(400.0, 0.5, 400.0),
            wall,
        ),
        (Vec3::new(0.0, 4.25, 0.0), Vec3::new(9.0, 0.5, 9.0), wall),
        (Vec3::new(4.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0), wall),
        (Vec3::new(-4.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0), wall),
        (Vec3::new(0.0, 2.0, 4.25), Vec3::new(9.0, 4.0, 0.5), wall),
        (Vec3::new(2.75, 2.0, -4.25), Vec3::new(3.5, 4.0, 0.5), wall),
        (Vec3::new(-2.75, 2.0, -4.25), Vec3::new(3.5, 4.0, 0.5), wall),
        (Vec3::new(0.0, 0.5, -4.25), Vec3::new(2.0, 1.0, 0.5), wall),
        (Vec3::new(0.0, 3.25, -4.25), Vec3::new(2.0, 1.5, 0.5), wall),
        (Vec3::new(0.3, 2.0, -7.0), Vec3::new(0.4, 4.0, 0.4), post),
    ] {
        let at = Mat4::from_translation(at) * Mat4::from_scale(size);
        scene.add_instance(slab, material, at);
    }
    let mut view = |eye: Vec3, bloom: bool, outside: f32| {
        scene.look.post.exposure_meter.outside = outside;
        scene.look.post.bloom = bloom.then(og_render::Bloom::default);
        scene.frame.camera = Camera {
            position: eye,
            target: eye - Vec3::Z,
            projection: Projection::Perspective {
                fov_y_degrees: 60.0,
            },
            exposure: Exposure::Auto {
                compensation: 0.0,
                min_ev: -20.0,
                max_ev: 20.0,
                adapt_speed_up: 0.0,
                adapt_speed_down: 0.0,
            },
            ..Default::default()
        };
        for f in 0..240 {
            scene.frame.camera_cut = f == 0;
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("frame");
        // The shade of the frame where the world's point `p` is.
        move |p: Vec3| {
            let to = p - eye;
            let half = SIZE as f32 / 2.0;
            let at = |along: f32| half * (1.0 + along / -to.z / 30f32.to_radians().tan());
            let (x, y) = (at(to.x) as usize, at(-to.y) as usize);
            i32::from(image.pixels.as_chunks::<4>().0[y * SIZE as usize + x][1])
        }
    };
    let eye = Vec3::new(0.0, 1.6, 2.5);
    let (sky, stands) = (Vec3::new(-0.6, 2.3, -4.0), Vec3::new(0.18, 1.75, -4.0));
    let beside = Vec3::new(1.25, 1.75, -4.0);
    let room = view(eye, true, 1.0);
    let plain = view(eye, false, 1.0);
    let (day, dark) = (room(sky), room(stands));
    let burnt = view(eye, true, 0.0)(sky);
    let (glow, bare) = (room(beside), plain(beside));
    println!(
        "through the window: the sky {day}, a post {dark}; the wall beside it {glow}, {bare} without bloom"
    );
    assert!(
        day < 250 && day > dark + 25 && dark > bare && glow < bare + 20,
        "the sky {day}, a post before it {dark}, the wall by the window {glow}, {bare} without bloom"
    );
    assert!(burnt > 250, "with one exposure the sky is {burnt}");
}

/// Two houses stand 0.3 m apart, less than the probes: every one near is in a
/// house, and none sees between them. An eye does, and the day comes in there.
#[test]
#[ignore = "requires GPU"]
fn a_gap_between_houses_too_narrow_for_a_probe_is_lit() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 256,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let eye = Vec3::new(0.6, 1.5, -3.0);
    scene.frame.camera = Camera {
        position: eye,
        target: eye + Vec3::Z,
        projection: Projection::Perspective {
            fov_y_degrees: 30.0,
        },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ONE);
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.look.post.gi = Some(og_render::GlobalIllumination {
        spacing: 1.0,
        ..Default::default()
    });
    let plaster = scene.add_material(Material {
        base_color: [0.6, 0.6, 0.6, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    // Each a hollow box, its walls 0.2 m thick: from the gap 4 m aside, 4 m
    // high and 6 m deep, its front at z = 0.
    let size = Vec3::new(4.0, 4.0, 6.0);
    for aside in [0.35 - 0.5 * size.x, 0.65 + 0.5 * size.x] {
        let middle = Vec3::new(aside, 0.5 * size.y, 0.5 * size.z);
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let wall = scene.add_mesh(shapes::cuboid(size + axis * (0.2 - size)));
            for side in [-0.5, 0.5] {
                let at = middle + axis * (side * (size - 0.2));
                scene.add_instance(wall, plaster, Mat4::from_translation(at));
            }
        }
    }
    for _ in 0..160 {
        scene.frame.tick += 1;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("frame");
    let light = |p: Vec3| {
        let to = p - eye;
        let at = |along: f32| 128.0 * (1.0 + along / to.z / 15f32.to_radians().tan());
        // Looking along z, x grows to the left.
        let k = at(-to.y) as usize * 256 + at(-to.x) as usize;
        (f32::from(image.pixels.as_chunks::<4>().0[k][1]) / 255.0).powf(2.2)
    };
    let front = light(Vec3::new(0.0, 1.5, 0.0));
    let between = [0.3, 0.6, 0.9].map(|deep| light(Vec3::new(0.35, 1.5, deep)));
    assert!(
        front > 0.05 && between.iter().all(|&l| l > 0.05 * front && l < front),
        "between them {between:?}, on the front {front}"
    );
}

/// The camera cuts from far outside into a room with one window, and out again,
/// then into a sealed hall longer than the probes reach, and down it.
/// Each view is about as bright in its first frame as once it has settled, and no
/// frame between steps: neither the room's faces as captured from outside, in the open
/// sky's light, nor probes that have none yet are shown.
#[test]
#[ignore = "requires GPU"]
fn a_cut_into_a_room_shows_it_in_its_own_light_at_once() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = Background::Color(Vec3::ONE);
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = Some(og_render::GlobalIllumination::default());
    let board = scene.add_material(Material {
        base_color: [0.5, 0.5, 0.5, 1.0],
        roughness: 0.4,
        ..Default::default()
    });
    let slab = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    // 8 by 4 by 8 m, with a window 2 m wide and 1.5 m high, on a plain. Its
    // walls stand between the probes, a metre apart.
    let corner = Vec3::new(0.4, 0.4, 0.3);
    for (at, size) in [
        (Vec3::new(0.0, -0.25, 0.0), Vec3::new(400.0, 0.5, 400.0)),
        (Vec3::new(0.0, 4.25, 0.0), Vec3::new(9.0, 0.5, 9.0)),
        (Vec3::new(4.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0)),
        (Vec3::new(-4.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0)),
        (Vec3::new(0.0, 2.0, 4.25), Vec3::new(9.0, 4.0, 0.5)),
        (Vec3::new(2.75, 2.0, -4.25), Vec3::new(3.5, 4.0, 0.5)),
        (Vec3::new(-2.75, 2.0, -4.25), Vec3::new(3.5, 4.0, 0.5)),
        (Vec3::new(0.0, 0.5, -4.25), Vec3::new(2.0, 1.0, 0.5)),
        (Vec3::new(0.0, 3.25, -4.25), Vec3::new(2.0, 1.5, 0.5)),
    ] {
        let at = Mat4::from_translation(corner + at) * Mat4::from_scale(size);
        scene.add_instance(slab, board, at);
    }
    // 48 m long, lit by lamps alone.
    let hall = corner + Vec3::Z * 150.0;
    for (at, size) in [
        (Vec3::new(0.0, 4.25, 0.0), Vec3::new(49.0, 0.5, 9.0)),
        (Vec3::new(24.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0)),
        (Vec3::new(-24.25, 2.0, 0.0), Vec3::new(0.5, 4.0, 9.0)),
        (Vec3::new(0.0, 2.0, 4.25), Vec3::new(49.0, 4.0, 0.5)),
        (Vec3::new(0.0, 2.0, -4.25), Vec3::new(49.0, 4.0, 0.5)),
    ] {
        let at = Mat4::from_translation(hall + at) * Mat4::from_scale(size);
        scene.add_instance(slab, board, at);
    }
    for x in [-18.0, -6.0, 6.0, 18.0] {
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: hall + Vec3::new(x, 3.0, 0.0),
            intensity: 1.0,
            range: 12.0,
            ..Default::default()
        });
    }
    for (id, at, length) in [(1, corner, 8.0), (2, hall, 48.0)] {
        let mut room = ReflectionProbe::new(id, at + Vec3::Y * 2.0, Vec3::new(length, 4.0, 8.0));
        room.resolution = 32;
        scene.lighting.reflection_probes.push(room);
    }
    // Exposed for the sky outside and for the dim room within.
    let mut view = |eye: Vec3, target: Vec3, ev: f32| -> Vec<f32> {
        scene.frame.camera.exposure = Exposure::Manual { ev };
        scene.frame.camera.position = eye;
        scene.frame.camera.target = target;
        let frame = |f| {
            scene.frame.camera_cut = f == 0;
            scene.frame.tick += 1;
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
            let image = renderer.read_offscreen().expect("frame");
            let pixels = image.pixels.as_chunks::<4>().0;
            let light = |p: &[u8; 4]| og_core::color::srgb_to_linear(f32::from(p[1]) / 255.0);
            pixels.iter().map(light).sum::<f32>() / pixels.len() as f32
        };
        (0..240).map(frame).collect()
    };
    let (inside, far) = (
        corner + Vec3::new(3.0, 1.6, 3.0),
        Vec3::new(-60.0, 42.0, 60.0),
    );
    view(far, Vec3::ZERO, -1.0);
    for (name, seen) in [
        ("in", view(inside, corner + Vec3::new(-3.0, 1.0, -1.0), 5.0)),
        ("out", view(far, Vec3::ZERO, -1.0)),
        (
            "hall",
            view(hall + Vec3::new(-22.0, 1.6, 0.0), hall + Vec3::Y * 1.6, 5.0),
        ),
        (
            "down the hall",
            view(
                hall + Vec3::new(1.0, 1.6, 0.0),
                hall + Vec3::new(24.0, 1.6, 0.0),
                5.0,
            ),
        ),
    ] {
        let settled = seen[200..].iter().sum::<f32>() / 40.0;
        let shares: Vec<f32> = seen.iter().map(|l| l / settled).collect();
        println!("{name}: {settled}, first {:?}", &shares[..8]);
        assert!(settled > 0.01, "{name}: too dark to tell, {settled}");
        assert!(
            (0.7..1.2).contains(&shares[0]),
            "{name}: first {shares:?} of the settled light"
        );
        assert!(
            shares.windows(2).all(|w| (w[1] - w[0]).abs() < 0.12),
            "{name}: a step in {shares:?}"
        );
    }
}

/// A block that stood before a board in a closed room goes: the board is lit in
/// the first frame without it, and comes to what it is in a room that had none.
#[test]
#[ignore = "requires GPU"]
fn a_block_that_moves_away_leaves_no_dark_behind() {
    let seen = |blocked: bool| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 1.5, -5.0),
            target: Vec3::new(0.0, 1.5, 0.0),
            projection: Projection::Perspective {
                fov_y_degrees: 20.0,
            },
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.light.intensity = 0.0;
        scene.look.post.tonemap = Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.ssr = None;
        scene.look.post.ao = None;
        scene.look.post.gi = Some(og_render::GlobalIllumination {
            spacing: 1.0,
            ..Default::default()
        });
        let plaster = scene.add_material(Material {
            base_color: [0.7, 0.7, 0.7, 1.0],
            roughness: 1.0,
            ..Default::default()
        });
        // Six metres to a wall either way, and as high; the lamp is past the board.
        for (axis, size) in [
            (Vec3::X, Vec3::new(1.0, 8.0, 14.0)),
            (Vec3::Y, Vec3::new(14.0, 1.0, 14.0)),
            (Vec3::Z, Vec3::new(14.0, 8.0, 1.0)),
        ] {
            let wall = scene.add_mesh(shapes::cuboid(size));
            for side in [-1.0, 1.0] {
                let off = if axis == Vec3::Y { 3.5 } else { 6.5 };
                let at = Vec3::Y * 3.0 + axis * (side * off);
                scene.add_instance(wall, plaster, Mat4::from_translation(at));
            }
        }
        let board = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 3.0, 0.2)));
        scene.add_instance(board, plaster, Mat4::from_translation(Vec3::Y * 1.5));
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: Vec3::new(0.0, 3.0, 4.0),
            range: 20.0,
            intensity: 40.0,
            ..Default::default()
        });
        let block = scene.add_mesh(shapes::cuboid(Vec3::new(8.0, 5.0, 3.6)));
        let stood = scene.objects.instances.len();
        let mut light = [0.0f32; 2];
        for stands in [blocked, false] {
            scene.objects.instances.truncate(stood);
            if stands {
                let at = Vec3::new(0.0, 2.5, -2.0);
                scene.add_instance(block, plaster, Mat4::from_translation(at));
            }
            for frame in 0..160 {
                scene.frame.tick += 1;
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .expect("render");
                if !stands && [0, 159].contains(&frame) {
                    let image = renderer.read_offscreen().expect("frame");
                    let (pixels, _) = image.pixels.as_chunks::<4>();
                    let sum: f32 = (pixels.iter())
                        .map(|p| (f32::from(p[1]) / 255.0).powf(2.2))
                        .sum();
                    light[usize::from(frame > 0)] = sum / pixels.len() as f32;
                }
            }
        }
        light
    };
    let ([first, after], [_, never]) = (seen(true), seen(false));
    assert!(
        never > 0.01 && first > 0.2 * never && after > 0.75 * never,
        "{first}, then {after} where a block stood, {never} where none did"
    );
}

/// A long box turned an eighth about: the ground along it shows what its
/// probe saw, and the ground beside it, within the box along the world's
/// axes that holds it, does not.
#[test]
#[ignore = "requires GPU"]
fn a_turned_rooms_reflection_stays_in_its_walls() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::Y * 6.0,
        target: Vec3::ZERO,
        up: Vec3::NEG_Z,
        projection: Projection::Perspective {
            fov_y_degrees: 90.0,
        },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    let metal = scene.add_material(Material {
        metallic: 1.0,
        roughness: 0.4,
        ..Default::default()
    });
    let lamp = scene.add_material(Material {
        emissive: [1.0; 3],
        ..Default::default()
    });
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(100.0, 1.0, 100.0)));
    for (material, y) in [(metal, -0.5), (lamp, 12.0)] {
        scene.add_instance(slab, material, Mat4::from_translation(Vec3::Y * y));
    }
    let turn = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
    let mut room = ReflectionProbe::new(1, Vec3::Y, Vec3::new(6.0, 2.5, 2.0));
    room.rotation = turn;
    room.resolution = 32;
    let mut drawn = |scene: &mut RenderScene| {
        for _ in 0..4 {
            scene.frame.tick += 1;
            renderer
                .render_capture(scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        renderer.read_offscreen().expect("frame")
    };
    let without = drawn(&mut scene);
    scene.lighting.reflection_probes.push(room);
    let with = drawn(&mut scene);
    let changed = |along: Vec3| {
        let p = turn * along;
        let [x, y] = [p.x, p.z].map(|v| (64.0 * (1.0 + v / 6.0)) as usize);
        let [a, b] = [&without, &with].map(|i| i.pixels.as_chunks::<4>().0[y * 128 + x][1]);
        a.abs_diff(b)
    };
    let inside = [Vec3::ZERO, Vec3::X * 2.4, Vec3::X * -2.4].map(changed);
    let beside = [Vec3::Z * 2.4, Vec3::Z * -2.4].map(changed);
    assert!(
        inside.iter().min() > Some(&8) && beside.iter().max() < Some(&2),
        "{inside:?} inside, {beside:?} beside"
    );
}

/// Facing away from a low sun, the first band alone can exceed the mean.
/// An open field limits that band, but must not tint the reflected sky.
/// Where brown walls hide the same sky, the reflection takes their colour.
#[test]
#[ignore = "requires GPU"]
fn a_mirror_opposite_a_bright_sun_takes_the_colour_of_sky_or_shelter() {
    let mut sky = og_render::EquirectIrradiance::new(64, 32);
    let mut texels = Vec::new();
    for y in 0..32 {
        let mut row = [[0.2, 0.3, 0.4]; 64];
        if (15..=16).contains(&y) {
            row[15..17].fill([400.0, 200.0, 50.0]); // -Z
        }
        sky.add_row(y, row.as_flattened());
        texels.extend(row.map(og_render::rgb9e5));
    }
    let sh = sky.finish();
    let mut scene = RenderScene::new();
    let map = scene
        .add_environment_equirect(
            og_render::EnvironmentEquirect {
                width: 64,
                height: 32,
                size: 64,
                texels,
            },
            sh,
        )
        .unwrap();
    scene.lighting.environment_map = Some(og_render::EnvironmentMap {
        map,
        rotation: 0.0,
        background_intensity: 1.0,
        blend: None,
    });
    scene.lighting.environment.intensity = 1.0;
    scene.lighting.light.intensity = 0.0;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.bloom = None;
    scene.look.post.tonemap = Tonemap::None;
    scene.frame.camera = Camera {
        position: Vec3::Z * 3.0,
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 4.0, 0.1)));
    let metal = scene.add_material(Material {
        metallic: 1.0,
        roughness: 0.08,
        ..Default::default()
    });
    scene.add_instance(slab, metal, Mat4::IDENTITY);
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .unwrap();
    let mut reflected = |scene: &RenderScene| {
        renderer
            .render_capture(scene, &RenderTarget::Offscreen)
            .unwrap();
        renderer.read_offscreen().unwrap().pixels.as_chunks::<4>().0[32 * 64 + 32]
    };
    let sky = reflected(&scene);
    let probe = std::array::from_fn(|i| {
        let mean = sh[0][i] * 0.282_095;
        [0.0, 0.0, (sh[2][i] * 0.488_603).max(-mean), mean]
    });
    scene.lighting.baked.volumes.push(og_render::ProbeVolume {
        min: Vec3::splat(-4.0),
        max: Vec3::splat(4.0),
        counts: [5; 3],
        probes: vec![probe; 125].into(),
    });
    let open = reflected(&scene);
    assert!(
        sky[0] > 20 && (0..3).all(|i| sky[i].abs_diff(open[i]) < 4),
        "sky {sky:?}, field {open:?}"
    );

    // Dim warm light from every direction, well below the sky's mean.
    let walls = [0.16, 0.04, 0.01].map(|v| [0.0, 0.0, 0.0, v]);
    scene.lighting.baked.volumes[0].probes = vec![walls; 125].into();
    let [red, green, blue, _] = reflected(&scene);
    assert!(
        red > green && green > blue && red > blue.saturating_mul(2),
        "brown room under blue sky {sky:?} reflected [{red}, {green}, {blue}]"
    );
}

/// Copies whose material's shader may move them cast anew each frame, one by
/// one: a cascade leaves out those whose shadow falls on nothing in view, and
/// the picture is as if it drew them all.
#[test]
#[ignore = "requires GPU"]
fn a_shaded_covers_cascades_leave_out_the_copies_that_shade_nothing_in_view() {
    use og_render::{Antialias, InstanceSet, ScatterDraw, ScatterInstances, StandardMaterial};
    use og_render_data::instances::Instance;

    // One post in view and another.
    let posts = |other: Option<Vec3>, sun: Vec3, all: bool| {
        let mut scene = RenderScene::new();
        let ground = scene.add_mesh(shapes::cuboid(Vec3::new(80.0, 0.2, 80.0)));
        let white = scene.add_standard_material(StandardMaterial::default());
        scene.add_instance(ground, white, Mat4::from_translation(Vec3::Y * -0.1));
        let mut post = shapes::cuboid(Vec3::new(0.5, 4.0, 0.5));
        for v in &mut post.vertices {
            v.position[1] += 2.0;
        }
        let mesh = scene.add_mesh(post);
        let material = scene.add_standard_material(StandardMaterial::default());
        let shader = scene.add_shader(og_render::MaterialShader {
            name: "leans".into(),
            code: "fn vertex_offset(h: Hook, p: Params) -> vec3<f32> {
                     return vec3<f32>(0.05 * h.local.y * sin(h.time), 0.0, 0.0);
                   }"
            .into(),
            params: Vec::new(),
            mode: Default::default(),
        });
        assert!(scene.set_material_shader(material, Some(shader)));
        let at = std::iter::once(Vec3::Z * -8.0).chain(other);
        let copies = at.map(|at| Instance::new(at, glam::Quat::IDENTITY, Vec3::ONE, 0, 0));
        let set = InstanceSet::new([0.0; 3], copies.collect());
        scene.world.instance_sets.insert(0, set.into());
        scene.world.scatters.push(ScatterDraw {
            id: 1,
            terrain: 0,
            mesh,
            material,
            scatter: Default::default(),
            impostor: None,
            with: None,
            lods: Default::default(),
            lod_materials: Default::default(),
            instances: Some(ScatterInstances {
                set: 0,
                kind: 0,
                transform: Mat4::IDENTITY,
            }),
        });
        scene.frame.camera.position = Vec3::Y * 2.0;
        scene.frame.camera.target = Vec3::new(0.0, 0.0, -8.0);
        scene.lighting.light.direction_to_light = sun.normalize();
        scene.lighting.light.cast_shadows = true;
        scene.frame.quality.shadow_cascades = 2;
        // (What is kept between frames is not clipped to the view.)
        scene.frame.quality.shadow_cascades_sliced = all;
        scene
    };
    let desc = RenderDesc {
        width: 128,
        height: 96,
        antialias: Antialias::Off,
        ..Default::default()
    };
    let draw = |scene: RenderScene| {
        let mut renderer = Renderer::new_blocking(&desc).expect("a GPU adapter");
        let mut stats = renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("renders");
        renderer.finish_stats(&mut stats);
        let lists = renderer.scatter_counts().expect("counts").scatters[0].1;
        let cast = lists.cascades.map(|c| c.map(|c| c.kept));
        (renderer.read_offscreen().expect("reads back").pixels, cast)
    };
    // Behind the camera, its shadow falling into view and away from it; and
    // far aside, its shadow crossing each side of the view behind the camera.
    let behind = Vec3::Z * 9.0;
    for (other, sun, casts) in [
        (behind, Vec3::new(0.0, 0.3, 1.0), 2),
        (behind, Vec3::new(0.0, 0.3, -1.0), 1),
        (Vec3::new(-24.0, 0.0, 26.0), Vec3::new(-1.0, 0.2, 0.3), 1),
    ] {
        let (picture, cast) = draw(posts(Some(other), sun, false));
        assert_eq!(cast[1], Some(casts), "sun {sun}: {cast:?}");
        let (whole, cast) = draw(posts(Some(other), sun, true));
        assert_eq!(cast[1], Some(2), "sun {sun}: {cast:?}");
        assert!(picture == whole, "sun {sun}: a shadow is missing");
        // The second post's shadow: what it darkens in view.
        let (alone, _) = draw(posts(None, sun, false));
        let darker = (alone.chunks(4).zip(picture.chunks(4)))
            .filter(|(a, b)| a[1] > b[1].saturating_add(20))
            .count();
        println!("sun {sun}: {darker} pixels darker for the second post");
        assert_eq!(darker > 100, casts == 2, "sun {sun}: {darker} pixels");
    }
}
