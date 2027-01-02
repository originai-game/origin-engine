//! Clustered and static geometry pools.
use glam::{Mat4, Vec3};
use og_render::meshlet::{Cluster, ClusterLevel, MeshClusters};
use og_render::{
    Camera, Exposure, InstanceFx, Material, MeshData, RenderDesc, RenderScene, RenderTarget,
    Renderer, Vertex,
};

#[test]
#[ignore = "requires GPU"]
fn replacing_a_static_mesh_updates_slab_and_keeps_indirect_run() {
    use og_render::Caps;
    for indirect_per_draw in [false, true] {
        let mut r = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 128,
            indirect_per_draw,
            shadow_cascades: 1,
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .unwrap();
        let mut scene = RenderScene::new();
        scene.lighting.light.cast_shadows = false;
        // Isolate the caster submission from screen-space contact passes.
        scene.frame.quality.contact_shadows = false;
        scene.look.post.outline = Some(og_render::Outline::default());
        scene.frame.camera.position = Vec3::Z * 3.0;
        scene.frame.camera.target = Vec3::ZERO;
        let mut triangle = MeshData::default();
        for position in [[-0.1, -0.1, 0.0], [0.1, -0.1, 0.0], [0.0, 0.1, 0.0]] {
            triangle.vertices.push(Vertex {
                position,
                normal: [0.0, 0.0, 1.0],
                ..Default::default()
            });
        }
        triangle.indices = vec![0, 1, 2];
        let mut meshes = Vec::new();
        for i in 0..10 {
            let mesh = scene.add_mesh(triangle.clone());
            let material = scene.add_material(Material::default());
            scene.add_instance(
                mesh,
                material,
                Mat4::from_translation(Vec3::X * (i as f32 - 4.5) * 0.2),
            );
            meshes.push(mesh);
        }
        let draw =
            |r: &mut Renderer, s: &RenderScene| r.render(s, &RenderTarget::Offscreen).unwrap();
        draw(&mut r, &scene);
        let before = draw(&mut r, &scene);
        let before_pixels = r.read_offscreen().unwrap().pixels;
        scene.lighting.light.cast_shadows = true;
        let shadow = draw(&mut r, &scene);
        scene.lighting.light.cast_shadows = false;
        triangle.indices.reverse();
        assert!(scene.set_mesh(meshes[4], triangle.clone()));
        let after = draw(&mut r, &scene);
        let after_pixels = r.read_offscreen().unwrap().pixels;
        // Replacing a mesh with a larger one (free + realloc inside the slab)
        // must also keep the multi-draw indirect run coalesced.
        let mut larger = MeshData::default();
        for position in [
            [-0.1, -0.1, 0.0],
            [0.1, -0.1, 0.0],
            [0.0, 0.1, 0.0],
            [-0.1, 0.1, 0.0],
            [0.1, 0.1, 0.0],
            [0.0, -0.1, 0.0],
        ] {
            larger.vertices.push(Vertex {
                position,
                normal: [0.0, 0.0, 1.0],
                ..Default::default()
            });
        }
        larger.indices = vec![0, 1, 2, 3, 5, 4];
        assert!(scene.set_mesh(meshes[4], larger));
        let resized = draw(&mut r, &scene);
        let resized_pixels = r.read_offscreen().unwrap().pixels;
        let pooled = !indirect_per_draw
            && r.info().caps.contains(
                Caps::COMPUTE
                    | Caps::INDIRECT
                    | Caps::VERTEX_STORAGE
                    | Caps::BINDLESS_TEXTURES
                    | Caps::MULTI_DRAW_INDIRECT_COUNT
                    | Caps::INDIRECT_FIRST_INSTANCE,
            );
        assert_eq!(before.prepass_draws, if pooled { 1 } else { 10 });
        assert_eq!(shadow.shadow_passes, 1);
        assert_eq!(
            shadow.draw_calls - before.draw_calls,
            if pooled { 1 } else { 10 }
        );
        // Slab updates (both in-place and reallocated) stay coalesced in one indirect run.
        assert_eq!(after.prepass_draws, if pooled { 1 } else { 10 });
        assert_eq!(after.draw_calls, before.draw_calls);
        assert_eq!(resized.prepass_draws, if pooled { 1 } else { 10 });
        assert_eq!(resized.draw_calls, before.draw_calls);
        // Reversed winding and larger replacement must visibly change GPU output.
        assert_ne!(
            before_pixels, after_pixels,
            "in-place slab update must take effect on the GPU"
        );
        assert_ne!(
            after_pixels, resized_pixels,
            "reallocated slab update must take effect on the GPU"
        );
    }
}

#[test]
#[ignore = "requires GPU"]
fn equal_depth_meshlets_choose_the_same_triangle_across_frames() {
    let mut mesh = MeshData::default();
    let mut clusters = Vec::new();
    // More than two rounds of the 64-thread cull: cluster 128 is handled
    // by thread zero, not the last thread to append in a wave.
    for i in 0..129 {
        for position in [[-0.1, -0.1, 0.0], [0.1, -0.1, 0.0], [0.0, 0.1, 0.0]] {
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(Vertex {
                position,
                normal: [0.0, 0.0, 1.0],
                ..Default::default()
            });
        }
        clusters.push(Cluster {
            first: i * 3,
            triangles: 1,
            radius: 0.15,
            cone_cutoff: 1.0,
            ..Default::default()
        });
    }
    let mut indices = mesh.indices.clone();
    og_render::meshlet::share_corners([(&clusters[..], &mut indices[..])]);
    let clustered = MeshClusters {
        levels: vec![ClusterLevel {
            count: mesh.indices.len() as u32,
            clusters: 0..129,
            ..Default::default()
        }],
        indices,
        clusters,
        ..Default::default()
    };
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(mesh);
    assert!(scene.set_mesh_clusters(mesh, Some(clustered)));
    let material = scene.add_material(Material::default());
    for i in 0..65 {
        scene.add_instance(mesh, material, Mat4::IDENTITY);
        scene.objects.instances.last_mut().unwrap().fx = InstanceFx {
            flash: 1.0,
            flash_color: if i == 64 { Vec3::Y } else { Vec3::X },
            ..Default::default()
        };
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 3.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene.lighting.light.cast_shadows = false;
    // Frames compared byte for byte: nothing that reads the frame before
    // (TAA, screen-space reflections, GI, and the meter: a metered frame
    // is pre-exposed by the exposure of the one before it).
    scene.look.post.ssr = None;
    scene.look.post.gi = None;
    scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("renderer");
    let mut previous = None;
    for _ in 0..3 {
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
        let image = renderer.read_offscreen().expect("capture");
        let center = &image.pixels[(64 * 128 + 64) * 4..][..4];
        assert!(
            center[1] > center[0] + 20,
            "last instance must win: {center:?}"
        );
        if let Some(before) = previous {
            assert_eq!(image.pixels, before);
        }
        previous = Some(image.pixels);
    }
}

#[test]
#[ignore = "requires GPU"]
fn foliage_motion_follows_shown_frames_across_restore() {
    let mut scene = RenderScene::new();
    let mut tree = MeshData::default();
    for position in [[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 2.0, 0.0]] {
        tree.vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
    tree.indices = vec![0, 1, 2];
    let mesh = scene.add_mesh(tree);
    assert!(scene.set_mesh_clusters(
        mesh,
        Some(MeshClusters {
            indices: vec![0, 1 | 1 << 24, 2 | 2 << 24],
            levels: vec![ClusterLevel {
                count: 3,
                clusters: 0..1,
                ..Default::default()
            }],
            clusters: vec![Cluster {
                triangles: 1,
                radius: 2.0,
                cone_cutoff: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        })
    ));
    assert!(scene.set_mesh_foliage(
        mesh,
        Some(og_render::meshlet::MeshFoliage {
            vertices: vec![
                og_render::foliage::FoliageVertex {
                    branch: [0.0, 0.0, 0.0, 1.0],
                    leaf: [0.0; 4]
                };
                3
            ],
            top: 2.0,
            ..Default::default()
        })
    ));
    let material = scene.add_material(Material::default());
    scene.add_instance(mesh, material, Mat4::IDENTITY);
    scene.objects.instances[0].sway = 1.0;
    scene.atmosphere.wind = Some(og_render::Wind {
        strength: 0.5,
        ..Default::default()
    });
    let blow = |s: &mut RenderScene| {
        let wind = s.atmosphere.wind.unwrap();
        s.atmosphere.wind_drift =
            og_render::WindDrift::steady(&wind, s.frame.tick, s.frame.tick_rate);
    };
    scene.frame.camera.position = Vec3::new(0.0, 1.0, 4.0);
    scene.frame.camera.target = Vec3::Y;
    scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    scene.look.post.bloom = None;
    // The post marks what moves in red, read back as it was written.
    scene.look.post.tonemap = og_render::Tonemap::None;
    let vectors = scene.add_post(og_render::PostShader {
        name: "foliage motion".into(), params: vec![],
        code: "fn post(f: PostInput, p: Params) -> vec4f { let v = textureLoad(gbuffer_tex, texel_of(f.uv), 0).zw; return vec4f(select(0.0, 1.0, length(v) > 0.00001), 0.0, 0.0, 1.0); }".into(),
    });
    scene.look.custom_post.push(vectors);
    scene.frame.tick_rate = 30.0;
    scene.frame.tick = 30;
    blow(&mut scene);
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    let draw = |r: &mut Renderer, s: &RenderScene| {
        r.render(s, &RenderTarget::Offscreen).unwrap();
        r.read_offscreen().unwrap().pixels
    };
    draw(&mut renderer, &scene);
    scene.frame.tick += 1;
    scene.frame.interpolation = Some(0.5);
    blow(&mut scene);
    let half = draw(&mut renderer, &scene);
    let saved = renderer.save_state();
    scene.frame.interpolation = Some(1.0);
    let full = draw(&mut renderer, &scene);
    let moving = |image: &[u8]| {
        image
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 100 && p[1] < 32)
            .count()
    };
    assert!(
        moving(&half) > 0 && moving(&full) > 0,
        "both half-ticks move"
    );
    assert_eq!(moving(&draw(&mut renderer, &scene)), 0, "frozen frame");
    assert_eq!(renderer.restore_state(saved), og_render::Restored::Whole);
    assert_eq!(
        draw(&mut renderer, &scene),
        full,
        "replayed second half-tick"
    );
}

#[test]
#[ignore = "requires GPU"]
fn mesh_uploads_defer_under_display_budget_and_upload_whole_offscreen() {
    let mut small_data = MeshData::default();
    for position in [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.0, 0.5, 0.0]] {
        small_data.vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
    small_data.indices = vec![0, 1, 2];

    // Exceeds DEFAULT_UPLOAD_BUDGET (16 MiB) on its own (> 16 MiB of Vertex data).
    let big_data = MeshData {
        vertices: vec![
            Vertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                ..Default::default()
            };
            262_145
        ],
        indices: vec![0, 1, 2],
    };

    let mut scene = RenderScene::new();
    scene.lighting.light.cast_shadows = false;
    scene.frame.camera.position = Vec3::new(0.0, 0.0, 5.0);
    scene.frame.camera.target = Vec3::ZERO;
    // Register `big` first to also verify distance prioritization puts closer `small` first.
    let big = scene.add_mesh(big_data);
    let small = scene.add_mesh(small_data.clone());
    let material = scene.add_material(Material::default());
    scene.add_instance(small, material, Mat4::IDENTITY);
    scene.add_instance(
        big,
        material,
        Mat4::from_translation(Vec3::new(0.0, 0.0, -50.0)),
    );

    scene.frame.display = true;
    let desc = RenderDesc {
        width: 64,
        height: 64,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    };
    let mut r = Renderer::new_blocking(&desc).unwrap();
    // (A renderer's first frame is planned before it is drawn, and uploads
    // in both.)
    r.render(&RenderScene::new(), &RenderTarget::Offscreen)
        .unwrap();
    r.render(&scene, &RenderTarget::Offscreen).unwrap();
    assert!(
        r.mesh_uploaded(&scene, small),
        "closer small mesh must upload on frame 1"
    );
    assert!(
        !r.mesh_uploaded(&scene, big),
        "oversized distant mesh must defer behind display upload budget on frame 1"
    );
    // A nearby procedural mesh changes on every tick while the first frame loads.
    small_data.vertices[0].position[0] -= 0.1;
    assert!(scene.set_mesh(small, small_data));
    r.render(&scene, &RenderTarget::Offscreen).unwrap();
    assert!(
        r.mesh_uploaded(&scene, big),
        "deferred mesh must upload via soft progress on frame 2"
    );
    r.render(&scene, &RenderTarget::Offscreen).unwrap();
    assert!(r.mesh_uploaded(&scene, small));
    assert_eq!(og_render::meshes_deferred(), 0);

    scene.frame.display = false;
    let mut r2 = Renderer::new_blocking(&desc).unwrap();
    r2.render(&scene, &RenderTarget::Offscreen).unwrap();
    assert!(
        r2.mesh_uploaded(&scene, small) && r2.mesh_uploaded(&scene, big),
        "non-display frame must upload all meshes immediately"
    );
}

/// A mesh added where one was removed is not on the GPU until its own upload:
/// put off, it draws nothing, and not the former's vertices, skin or
/// clusters. A mesh revised in place draws its old form until the new one is
/// there, and one that is there without a skin is still refused as skinned.
#[test]
#[ignore = "requires GPU"]
fn a_mesh_put_off_in_a_removed_ones_slot_draws_nothing_of_it() {
    use Kind::*;
    // A wall across the view, the one thing in it.
    fn put(scene: &mut RenderScene, kind: Kind) -> og_render::MeshHandle {
        let wall = og_render::shapes::cuboid(Vec3::new(4.0, 4.0, 0.2));
        let (count, mut indices) = (wall.vertices.len(), wall.indices.clone());
        let mesh = match kind {
            Skinned => scene.add_skinned_mesh(
                wall,
                og_render::SkinData {
                    joints: vec![[0; 4]; count],
                    weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
                },
            ),
            _ => scene.add_mesh(wall),
        };
        if kind == Clustered {
            let clusters = vec![Cluster {
                triangles: indices.len() as u32 / 3,
                radius: 4.0,
                cone_cutoff: 1.0,
                ..Default::default()
            }];
            og_render::meshlet::share_corners([(&clusters[..], &mut indices[..])]);
            let clustered = MeshClusters {
                levels: vec![ClusterLevel {
                    count: indices.len() as u32,
                    drawn: indices.len() as u32,
                    clusters: 0..1,
                    ..Default::default()
                }],
                indices,
                clusters,
                ..Default::default()
            };
            assert!(scene.set_mesh_clusters(mesh, Some(clustered)));
        }
        let white = scene.add_standard_material(og_render::StandardMaterial::basic(Vec3::ONE));
        scene.objects.instances.clear();
        scene.objects.skinned_instances.clear();
        if kind == Skinned {
            let posed = og_render::SkinnedInstance::new(mesh, white, Mat4::IDENTITY, 0);
            scene.objects.skinned_instances.push(posed);
        } else {
            scene.add_instance(mesh, white, Mat4::IDENTITY);
        }
        mesh
    }
    let mut scene = RenderScene::new();
    scene.flat();
    scene.objects.joint_palettes = vec![vec![Mat4::IDENTITY].into()];
    scene.frame.camera.position = Vec3::Z * 5.0;
    scene.frame.camera.target = Vec3::ZERO;
    // More than a frame's budget, nearer than the wall, and nothing to see.
    let take_the_budget = |scene: &mut RenderScene| {
        let mesh = scene.add_mesh(MeshData {
            vertices: vec![Vertex::default(); 262_145],
            indices: vec![0, 1, 2],
        });
        let white = scene.add_standard_material(og_render::StandardMaterial::basic(Vec3::ONE));
        scene.add_instance(mesh, white, Mat4::from_translation(Vec3::Z * 4.0));
        mesh
    };
    let mut r = Renderer::new_blocking(&RenderDesc {
        width: 32,
        height: 32,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("a GPU adapter");
    // Whether a frame shows the wall: one for the display puts uploads off,
    // any other waits for its uploads and pipelines.
    let mut shows = |scene: &mut RenderScene, display: bool| {
        scene.frame.display = display;
        let drawn = r.render(scene, &RenderTarget::Offscreen);
        drawn.map_err(|e| e.to_string())?;
        Ok::<bool, String>(r.read_offscreen().expect("reads").pixels[(16 * 32 + 16) * 4] > 128)
    };
    for kind in [Plain, Clustered, Skinned] {
        let mesh = put(&mut scene, kind);
        assert_eq!(shows(&mut scene, false), Ok(true), "{kind:?}");
        assert!(scene.remove_mesh(mesh));
    }
    // (`between`: a frame is drawn with the slot empty.)
    let cases = [
        (Plain, Skinned, false),
        (Plain, Skinned, true),
        (Skinned, Skinned, false),
        (Plain, Plain, false),
        (Skinned, Plain, false),
        (Clustered, Plain, false),
        (Plain, Clustered, false),
    ];
    for (former, next, between) in cases {
        let old = put(&mut scene, former);
        assert_eq!(shows(&mut scene, false), Ok(true));
        assert!(scene.remove_mesh(old));
        if between {
            scene.objects.instances.clear();
            scene.objects.skinned_instances.clear();
            assert_eq!(shows(&mut scene, true), Ok(false));
        }
        let new = put(&mut scene, next);
        assert_eq!(new.index(), old.index(), "the slot is used again");
        let large = take_the_budget(&mut scene);
        let put_off = shows(&mut scene, true);
        assert_eq!(put_off, Ok(false), "{next:?} put off after {former:?}");
        assert_eq!(shows(&mut scene, false), Ok(true), "{next:?}, uploaded");
        assert!(scene.remove_mesh(large) && scene.remove_mesh(new));
    }

    let live = put(&mut scene, Plain);
    assert_eq!(shows(&mut scene, false), Ok(true));
    assert!(scene.set_mesh(live, og_render::shapes::cuboid(Vec3::splat(0.01))));
    take_the_budget(&mut scene);
    assert_eq!(
        shows(&mut scene, true),
        Ok(true),
        "the old form of a live mesh"
    );
    assert_eq!(shows(&mut scene, false), Ok(false), "its new one");

    // One that is there and has no skin is refused, not left out.
    let white = scene.add_standard_material(og_render::StandardMaterial::basic(Vec3::ONE));
    let posed = og_render::SkinnedInstance::new(live, white, Mat4::IDENTITY, 0);
    scene.objects.skinned_instances.push(posed);
    let refused = shows(&mut scene, false).expect_err("a skinned instance without a skin");
    assert!(refused.contains("neither a skin"), "{refused}");
}

/// Two balls of one mesh and one untextured material, which a device that
/// merges draws would draw in one: what the right one carries of itself
/// (`Worn`) shows on it, and the left one stays as it was; high up too, where
/// the frame's zero moves to them.
#[test]
#[ignore = "requires GPU"]
fn a_thing_wears_its_own_weather_beside_one_of_its_mesh_that_does_not() {
    // The light the middle of each ball shows, left and right.
    let balls = |worn: Option<og_render::Worn>, y: f32| {
        let mut r = Renderer::new_blocking(&RenderDesc {
            width: 128,
            height: 64,
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .expect("a GPU adapter");
        let mut scene = RenderScene::new();
        let ball = scene.add_mesh(og_render::shapes::sphere(24, 16));
        let clay = scene.add_material(Material {
            base_color: [0.5, 0.3, 0.15, 1.0],
            roughness: 0.9,
            ..Default::default()
        });
        for x in [-1.0, 1.0] {
            scene.add_instance(
                ball,
                clay,
                Mat4::from_translation(Vec3::new(x, y, 0.0)) * Mat4::from_scale(Vec3::splat(2.0)),
            );
        }
        if let Some(worn) = worn {
            scene.objects.worn = vec![worn];
            scene.objects.instances[1].fx.worn = 1;
        }
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, y + 2.0, 4.0),
            target: Vec3::Y * y,
            ..Default::default()
        };
        scene.rebase(Vec3::Y * y, &mut og_render::OriginMemo::default());
        for _ in 0..3 {
            r.render(&scene, &RenderTarget::Offscreen).expect("renders");
        }
        let image = r.read_offscreen().expect("reads");
        let (pixels, _) = image.pixels.as_chunks::<4>();
        [49, 79].map(|x| {
            (24..40)
                .flat_map(|row| &pixels[row * 128 + x - 4..row * 128 + x + 4])
                .map(|p| p[..3].iter().map(|c| f64::from(*c)).sum::<f64>())
                .sum::<f64>()
        })
    };
    let dry = [0.0, 8192.0].map(|y| balls(None, y));
    let none = og_render::Worn::default();
    let (rain, water) = (
        og_render::Worn { rain: 1.0, ..none },
        og_render::Worn {
            dipped: 1.0,
            ..none
        },
    );
    let (snow, mud) = (
        og_render::Worn { snow: 1.0, ..none },
        og_render::Worn {
            mud: 1.0,
            mud_wet: 1.0,
            ..none
        },
    );
    for (what, worn, darker) in [
        ("rain", rain, true),
        ("water to its shoulders", water, true),
        ("snow", snow, false),
        ("mud to its shoulders", mud, true),
    ] {
        let shares = |dry: [f64; 2], y: f32| {
            let lines = og_render::Worn {
                line: y + 0.5,
                mud_line: y + 0.5,
                ..worn
            };
            let with = balls(Some(lines), y);
            [with[0] / dry[0], with[1] / dry[1]]
        };
        let (low, high) = (shares(dry[0], 0.0), shares(dry[1], 8192.0));
        assert!(
            (low[0] - 1.0).abs() < 0.02,
            "{what}: the one without changed: {low:?}"
        );
        assert!(
            if darker { low[1] < 0.95 } else { low[1] > 1.1 },
            "{what} does not show: {low:?}"
        );
        assert!(
            (0..2).all(|i| (high[i] - low[i]).abs() < 0.02),
            "{what} shows otherwise high up: {low:?}, {high:?}"
        );
    }
}

/// A crowd's member shows the mud it carries, as a mesh and as a card, where
/// nothing else in the frame carries any.
#[test]
#[ignore = "requires GPU"]
fn a_crowds_member_wears_its_own_mud_as_a_mesh_and_as_a_card() {
    let light = |card: bool, mud: f32| {
        let mut r = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .expect("a GPU adapter");
        let mut scene = RenderScene::new();
        let body = og_render::shapes::cuboid(Vec3::ONE);
        let count = body.vertices.len();
        let skin = og_render::SkinData {
            joints: vec![[0; 4]; count],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
        };
        let mesh = scene.add_skinned_mesh(body, skin);
        let pale = scene.add_material(Material {
            base_color: [0.8, 0.8, 0.8, 1.0],
            roughness: 0.9,
            ..Default::default()
        });
        scene.objects.baked_clips.push(og_render::BakedClip {
            joints: 1,
            frames: vec![Mat4::IDENTITY; 2].into(),
            of: None,
        });
        let mut member = og_render::CrowdMember::new(Mat4::IDENTITY, 0, 0.0);
        member.fx.worn = 1;
        scene.objects.worn = vec![og_render::Worn {
            mud,
            mud_line: 10.0,
            mud_wet: mud,
            ..Default::default()
        }];
        scene.objects.crowds = vec![og_render::Crowd {
            parts: vec![og_render::CrowdPart {
                levels: vec![mesh],
                material: pale,
                level_materials: Vec::new(),
            }],
            errors: vec![0.0],
            radius: 0.9,
            impostor: card.then(Default::default),
            members: vec![member],
            ..Default::default()
        }];
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 0.4, 3.0),
            target: Vec3::ZERO,
            ..Default::default()
        };
        for _ in 0..3 {
            r.render(&scene, &RenderTarget::Offscreen).expect("renders");
        }
        let image = r.read_offscreen().expect("reads");
        let (pixels, _) = image.pixels.as_chunks::<4>();
        (28..36)
            .flat_map(|row| &pixels[row * 64 + 28..row * 64 + 36])
            .map(|p| p[..3].iter().map(|c| f64::from(*c)).sum::<f64>())
            .sum::<f64>()
    };
    for card in [false, true] {
        let (clean, muddy) = (light(card, 0.0), light(card, 1.0));
        assert!(
            muddy < clean * 0.8,
            "card {card}: {clean} clean, {muddy} muddy"
        );
    }
}

/// A sun's layer keeps what stands still under it and draws what sways over
/// that each frame. A swaying tree that draws as clusters is shaded where it
/// stands now, not also where it stood when the layer was kept.
#[test]
#[ignore = "requires GPU"]
fn a_swaying_clustered_tree_casts_one_shadow() {
    let mut scene = RenderScene::new();
    // Enough still triangles that its layers are kept.
    let mut ground = MeshData::default();
    const SIDE: u32 = 256;
    for i in 0..(SIDE + 1) * (SIDE + 1) {
        let at = |v: u32| (v as f32 / SIDE as f32 - 0.5) * 12.0;
        ground.vertices.push(Vertex {
            position: [at(i % (SIDE + 1)), 0.0, at(i / (SIDE + 1))],
            normal: [0.0, 1.0, 0.0],
            ..Default::default()
        });
    }
    for z in 0..SIDE {
        for x in 0..SIDE {
            let a = z * (SIDE + 1) + x;
            let b = a + SIDE + 1;
            ground.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let mut tree = MeshData::default();
    for position in [[-0.4, 0.0, 0.0], [0.4, 0.0, 0.0], [0.0, 3.0, 0.0]] {
        tree.vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
    tree.indices = vec![0, 1, 2];
    let (ground, tree) = (scene.add_mesh(ground), scene.add_mesh(tree));
    assert!(scene.set_mesh_clusters(
        tree,
        Some(MeshClusters {
            indices: vec![0, 1 | 1 << 24, 2 | 2 << 24],
            levels: vec![ClusterLevel {
                count: 3,
                clusters: 0..1,
                ..Default::default()
            }],
            clusters: vec![Cluster {
                triangles: 1,
                radius: 4.0,
                cone_cutoff: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        })
    ));
    assert!(scene.set_mesh_foliage(
        tree,
        Some(og_render::meshlet::MeshFoliage {
            vertices: vec![
                og_render::foliage::FoliageVertex {
                    branch: [0.0, 0.0, 0.0, 1.0],
                    leaf: [0.0; 4]
                };
                3
            ],
            top: 3.0,
            ..Default::default()
        })
    ));
    let material = scene.add_material(Material::default());
    scene.add_instance(ground, material, Mat4::IDENTITY);
    scene.add_instance(tree, material, Mat4::IDENTITY);
    scene.objects.instances[1].sway = 1.0;
    scene.lighting.light.direction_to_light = Vec3::new(0.3, 0.6, 0.9).normalize();
    scene.frame.camera.position = Vec3::new(0.0, 9.0, -3.0);
    scene.frame.camera.target = Vec3::new(0.0, 0.0, -2.0);
    scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    scene.look.post.bloom = None;
    scene.frame.tick_rate = 30.0;
    let renderer = || {
        Renderer::new_blocking(&RenderDesc {
            width: 256,
            height: 256,
            antialias: og_render::Antialias::Off,
            ..Default::default()
        })
        .unwrap()
    };
    let mut blow = |r: &mut Renderer, tick: u64| {
        scene.frame.tick = tick;
        let wind = og_render::Wind {
            strength: 3.0,
            ..Default::default()
        };
        scene.atmosphere.wind = Some(wind);
        scene.atmosphere.wind_drift =
            og_render::WindDrift::steady(&wind, tick, scene.frame.tick_rate);
        let stats = r.render(&scene, &RenderTarget::Offscreen).unwrap();
        (r.read_offscreen().unwrap().pixels, stats.shadow_cached)
    };
    let (mut long, mut fresh) = (renderer(), renderer());
    let mut kept = 0;
    let mut last = Vec::new();
    for tick in 30..90 {
        let (pixels, cached) = blow(&mut long, tick);
        (last, kept) = (pixels, cached);
    }
    assert!(kept > 0, "no layer is kept");
    // (Two frames, for the wind of the frame before.)
    blow(&mut fresh, 88);
    let (now, _) = blow(&mut fresh, 89);
    let apart = |a: &[u8], b: &[u8]| {
        let pairs = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        pairs.filter(|(a, b)| a[1].abs_diff(b[1]) > 24).count()
    };
    let (early, _) = blow(&mut fresh, 30);
    assert!(apart(&early, &now) > 100, "the shadow does not move");
    // A kept shadow of the tree as it once stood would double what is dark.
    let dark = |p: &[u8]| p.as_chunks::<4>().0.iter().filter(|p| p[1] < 100).count();
    let (last, now) = (dark(&last), dark(&now));
    assert!(now > 500, "no shadow: {now}");
    assert!(
        last * 4 < now * 5,
        "a second shadow: {last} dark, not {now}"
    );
}

/// A clustered mesh only scatters have holds its copies' vertices and no
/// clusters; the first instance of it draws by them, beside its copies.
#[test]
#[ignore = "requires GPU"]
fn a_scattered_mesh_takes_its_clusters_once_an_instance_draws_it() {
    use og_render::{InstanceSet, ScatterDraw, ScatterInstances, StandardMaterial};
    use og_render_data::instances::Instance;
    let mut triangle = MeshData::default();
    for position in [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.0, 0.5, 0.0]] {
        triangle.vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
    triangle.indices = vec![0, 1, 2];
    let mut scene = RenderScene::new();
    scene.flat();
    scene.frame.camera.position = Vec3::Z * 4.0;
    scene.frame.camera.target = Vec3::ZERO;
    let mesh = scene.add_mesh(triangle);
    assert!(scene.set_mesh_clusters(
        mesh,
        Some(MeshClusters {
            indices: vec![0, 1 | 1 << 24, 2 | 2 << 24],
            levels: vec![ClusterLevel {
                count: 3,
                clusters: 0..1,
                ..Default::default()
            }],
            clusters: vec![Cluster {
                triangles: 1,
                radius: 1.0,
                cone_cutoff: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        })
    ));
    let material = scene.add_standard_material(StandardMaterial::basic(Vec3::ONE));
    let copy = Instance::new(Vec3::NEG_X, glam::Quat::IDENTITY, Vec3::ONE, 0, 0);
    let set = InstanceSet::new([0.0; 3], vec![copy]);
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
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    // Whether the copy and the instance are drawn, and the clusters' bytes.
    let mut shown = |scene: &RenderScene| {
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let image = renderer.read_offscreen().unwrap().pixels;
        let lit = |left: bool| (0..128 * 128).any(|i| (i % 128 < 64) == left && image[i * 4] > 200);
        let parts = renderer.gpu_memory().parts;
        let clusters = parts.iter().find(|p| p.0 == "mesh clusters");
        (lit(true), lit(false), clusters.map_or(0, |p| p.1) > 0)
    };
    assert_eq!(shown(&scene), (true, false, false));
    scene.add_instance(mesh, material, Mat4::from_translation(Vec3::X));
    assert_eq!(shown(&scene), (true, true, true));
}

/// Moss lies on the side of a stem away from the noon sun, whichever way a
/// copy or an instance is turned.
#[test]
#[ignore = "requires GPU"]
fn moss_keeps_to_the_worlds_shaded_side() {
    use og_render::{InstanceSet, ScatterDraw, ScatterInstances, StandardMaterial};
    use og_render_data::instances::Instance;
    let mut bark = MeshData::default();
    for position in [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.0, 0.5, 0.0]] {
        bark.vertices.push(Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
    bark.indices = vec![0, 1, 2];
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    // The red of the copy and of the instance beside it, both facing `z`.
    let mut red = |z: f32, shade: glam::Vec2| {
        let mut scene = RenderScene::new();
        scene.flat();
        scene.atmosphere.shade = shade;
        scene.frame.camera.position = Vec3::Z * 4.0 * z;
        scene.frame.camera.target = Vec3::ZERO;
        let mesh = scene.add_mesh(bark.clone());
        assert!(scene.set_mesh_clusters(
            mesh,
            Some(MeshClusters {
                indices: vec![0, 1 | 1 << 24, 2 | 2 << 24],
                levels: vec![ClusterLevel {
                    count: 3,
                    clusters: 0..1,
                    ..Default::default()
                }],
                clusters: vec![Cluster {
                    triangles: 1,
                    radius: 1.0,
                    cone_cutoff: 1.0,
                    ..Default::default()
                }],
                ..Default::default()
            })
        ));
        assert!(scene.set_mesh_foliage(
            mesh,
            Some(og_render::meshlet::MeshFoliage {
                moss: Vec3::new(0.0, 1.0, 0.0),
                ..og_render::meshlet::MeshFoliage::trunk(3, 1.0)
            })
        ));
        let material = scene.add_standard_material(StandardMaterial::basic(Vec3::ONE));
        let turn = glam::Quat::from_rotation_y(if z < 0.0 { std::f32::consts::PI } else { 0.0 });
        let copy = Instance::new(Vec3::NEG_X * z, turn, Vec3::ONE, 0, 0);
        let set = InstanceSet::new([0.0; 3], vec![copy]);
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
        let place = Mat4::from_translation(Vec3::X * z) * Mat4::from_quat(turn);
        scene.add_instance(mesh, material, place);
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        let image = renderer.read_offscreen().unwrap().pixels;
        [true, false].map(|left| {
            let own = (0..128 * 128).filter(|i| (i % 128 < 64) == left && image[i * 4 + 1] > 200);
            let reds: Vec<u8> = own.map(|i| image[i * 4]).collect();
            assert!(!reds.is_empty(), "nothing is drawn, left: {left}");
            reds[reds.len() / 2]
        })
    };
    for (z, shade, mossy) in [
        (1.0, glam::Vec2::NEG_Y, false),
        (-1.0, glam::Vec2::NEG_Y, true),
        (1.0, glam::Vec2::Y, true),
        (-1.0, glam::Vec2::Y, false),
    ] {
        let red = red(z, shade);
        assert!(
            red.iter().all(|&r| if mossy { r < 60 } else { r > 200 }),
            "facing {z}, shade {shade}: {red:?}"
        );
    }
}

/// A mesh that comes into a warmed display draws whole or not at all: neither
/// it nor its shadow is seen without the other, and once shown it stays, while
/// its pipelines and those of its clusters are made.
#[test]
#[ignore = "requires GPU"]
fn what_comes_into_view_has_its_shadow_and_stays_while_its_pipelines_are_made() {
    // Its sides front, it can draw with what the floor does before the
    // pipelines of its clusters are made.
    use og_render::Side;
    comes_whole(Kind::Clustered, Side::Front);
    comes_whole(Kind::Clustered, Side::Double);
    comes_whole(Kind::Plain, Side::Double);
    comes_whole(Kind::Skinned, Side::Double);
}

/// The parts of a model come into a warmed display in one frame, though one
/// could be drawn long before the other, and another model does not wait for
/// them.
#[test]
#[ignore = "requires GPU"]
fn the_parts_of_a_model_come_into_view_together() {
    for (ready, late) in [
        (Kind::Plain, Kind::Plain),
        (Kind::Skinned, Kind::Skinned),
        (Kind::Plain, Kind::Skinned),
        (Kind::Skinned, Kind::Plain),
    ] {
        comes_together(ready, late);
    }
}

fn comes_together(ready: Kind, late: Kind) {
    use og_render::Side;
    const SIZE: u32 = 128;
    let mut scene = RenderScene::new();
    let cube = og_render::shapes::cuboid(Vec3::ONE);
    let count = cube.vertices.len();
    let skin = og_render::SkinData {
        joints: vec![[0; 4]; count],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
    };
    let skinned = scene.add_skinned_mesh(cube.clone(), skin);
    let plain = scene.add_mesh(cube);
    let color = |scene: &mut RenderScene, color, side: Side| {
        scene.add_standard_material(og_render::StandardMaterial {
            color,
            side: side as u32,
            ..Default::default()
        })
    };
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.bloom = None;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 6.0),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.frame.display = true;
    let put = |scene: &mut RenderScene, kind, material, x, model: (u64, u32)| {
        let at = Mat4::from_translation(Vec3::X * x);
        if kind == Kind::Skinned {
            let palette = scene.objects.joint_palettes.len() as u32;
            scene.objects.joint_palettes.push(vec![at].into());
            let body = og_render::SkinnedInstance::new(skinned, material, Mat4::IDENTITY, palette);
            scene.objects.skinned_instances.push(body);
            scene.objects.skinned_keys.push(model);
        } else {
            scene.add_instance(plain, material, at);
            scene.objects.instance_keys.push(model);
        }
    };
    // What is there from the start, out of view, has the pipelines the ready
    // parts draw with made.
    let blue = color(&mut scene, Vec3::Z, Side::Front);
    put(&mut scene, Kind::Plain, blue, 90.0, (1, 0));
    put(&mut scene, Kind::Skinned, blue, 90.0, (2, 0));
    put(&mut scene, Kind::Plain, blue, 0.0, (1, 1));
    put(&mut scene, Kind::Skinned, blue, 0.0, (2, 1));
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("a GPU adapter");
    // The pixels that are mostly red, green and blue.
    let mut draw = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let mut seen = [0; 3];
        for p in renderer.read_offscreen().unwrap().pixels.as_chunks::<4>().0 {
            for k in 0..3 {
                let rest = p[(k + 1) % 3].max(p[(k + 2) % 3]);
                seen[k] += u32::from(p[k] > rest.saturating_add(30));
            }
        }
        seen
    };
    let made = || {
        let (asked, made) = og_render::pipeline_counts();
        asked == made
    };
    for _ in 0..4 {
        for _ in 0..4 {
            draw(&mut scene);
        }
        while !made() {
            std::thread::yield_now();
        }
    }
    // The other model stands where the first ones did.
    scene.objects.instances.remove(1);
    scene.objects.instance_keys.remove(1);
    scene.objects.skinned_instances.remove(1);
    scene.objects.skinned_keys.remove(1);
    let mut bare = [0; 3];
    for _ in 0..4 {
        // The sky is blue.
        bare = draw(&mut scene);
    }
    let green = color(&mut scene, Vec3::Y, Side::Front);
    let red = color(&mut scene, Vec3::X, Side::Double);
    put(&mut scene, ready, green, -1.2, (3, 0));
    put(&mut scene, late, red, 1.2, (3, 1));
    put(&mut scene, ready, blue, 0.0, (4, 0));
    let mut frames = Vec::new();
    let mut quiet = 0;
    while quiet < 8 {
        let seen = draw(&mut scene);
        frames.push([0, 1, 2].map(|k| seen[k].saturating_sub(bare[k])));
        quiet = if made() { quiet + 1 } else { 0 };
    }
    let last = *frames.last().unwrap();
    assert!(last.iter().all(|&n| n > 100), "{frames:?}");
    assert!(frames[0][2] > 100, "the other model waits: {frames:?}");
    let first = frames.iter().position(|f| f[0] > 0).unwrap();
    assert!(first > 0, "nothing was late: {frames:?}");
    for (i, f) in frames.iter().enumerate() {
        let shown = [f[0] > 100, f[1] > 100];
        assert_eq!(shown, [i >= first; 2], "frame {i} of {frames:?}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    Clustered,
    Skinned,
}

/// A cube of one cluster.
fn clustered_cube() -> (MeshData, MeshClusters) {
    let cube = og_render::shapes::cuboid(Vec3::ONE);
    let mut indices = cube.indices.clone();
    let count = indices.len() as u32;
    let clusters = vec![Cluster {
        triangles: count / 3,
        radius: 1.0,
        cone_cutoff: 1.0,
        ..Default::default()
    }];
    og_render::meshlet::share_corners([(&clusters[..], &mut indices[..])]);
    let clusters = MeshClusters {
        levels: vec![ClusterLevel {
            count,
            clusters: 0..1,
            ..Default::default()
        }],
        indices,
        clusters,
        ..Default::default()
    };
    (cube, clusters)
}

/// What the clusters' pipelines of a warmed display already draw is in the
/// first frame after it came: it does not wait for the ordinary ones, which
/// this material is the first to ask for.
#[test]
#[ignore = "requires GPU"]
fn what_the_made_clusters_can_draw_is_there_at_once() {
    const SIZE: u32 = 128;
    let mut scene = RenderScene::new();
    let (cube, clusters) = clustered_cube();
    let cube = scene.add_mesh(cube);
    assert!(scene.set_mesh_clusters(cube, Some(clusters)));
    let image = scene.add_texture(og_render::TextureData {
        width: 1,
        height: 1,
        rgba: vec![255, 0, 0, 255],
        color_space: og_render::ColorSpace::Srgb,
        mips: og_render::Mips::None,
    });
    let red = scene.add_standard_material(og_render::StandardMaterial {
        map: image.slot(),
        ..Default::default()
    });
    let white = scene.add_material(Material::default());
    scene.add_instance(cube, white, Mat4::from_translation(Vec3::X * -1.0));
    scene.look.post.ao = Some(Default::default());
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.bloom = None;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.0, 5.0),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut reds = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let pixels = renderer.read_offscreen().unwrap().pixels;
        let red = |p: &&[u8; 4]| p[0] > p[1].saturating_add(30);
        pixels.as_chunks::<4>().0.iter().filter(red).count()
    };
    for _ in 0..4 {
        for _ in 0..4 {
            assert_eq!(reds(&mut scene), 0);
        }
        loop {
            let (asked, made) = og_render::pipeline_counts();
            if asked == made {
                break;
            }
            std::thread::yield_now();
        }
    }
    scene.add_instance(cube, red, Mat4::from_translation(Vec3::X));
    let first = reds(&mut scene);
    assert!(first > 200, "{first} pixels of it in its first frame");
}

fn comes_whole(kind: Kind, side: og_render::Side) {
    const SIZE: u32 = 128;
    let mut scene = RenderScene::new();
    let floor = scene.add_mesh(og_render::shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let white = scene.add_material(Material::default());
    scene.add_instance(floor, white, Mat4::from_translation(Vec3::Y * -0.1));
    let (cube, clusters) = clustered_cube();
    scene.lighting.light.direction_to_light = Vec3::new(1.0, 1.0, 0.2).normalize();
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.bloom = None;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 5.0, 5.0),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.frame.display = true;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut draw = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        let stats = renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let pixels = renderer.read_offscreen().unwrap().pixels;
        (pixels, stats.meshlet_draws)
    };
    let made = || {
        let (asked, made) = og_render::pipeline_counts();
        asked == made
    };
    let mut bare = Vec::new();
    for _ in 0..4 {
        for _ in 0..4 {
            bare = draw(&mut scene).0;
        }
        while !made() {
            std::thread::yield_now();
        }
    }
    let red = scene.add_standard_material(og_render::StandardMaterial {
        color: Vec3::X,
        side: side as u32,
        // A skinned body's plain pipelines are made with the first frame's.
        clearcoat: f32::from(u8::from(kind == Kind::Skinned)),
        ..Default::default()
    });
    let at = Mat4::from_translation(Vec3::Y * 0.5);
    if kind == Kind::Skinned {
        let count = cube.vertices.len();
        let skin = og_render::SkinData {
            joints: vec![[0; 4]; count],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; count],
        };
        let cube = scene.add_skinned_mesh(cube, skin);
        scene.objects.joint_palettes.push(vec![at].into());
        let body = og_render::SkinnedInstance::new(cube, red, Mat4::IDENTITY, 0);
        scene.objects.skinned_instances.push(body);
    } else {
        let cube = scene.add_mesh(cube);
        if kind == Kind::Clustered {
            assert!(scene.set_mesh_clusters(cube, Some(clusters)));
        }
        scene.add_instance(cube, red, at);
    }
    // The pixels it covers, and those of the floor it darkens.
    let mut seen = |scene: &mut RenderScene| {
        let (now, clusters) = draw(scene);
        let (mut body, mut shadow) = (0, 0);
        for (now, bare) in now.as_chunks::<4>().0.iter().zip(bare.as_chunks::<4>().0) {
            if now[0] > now[1].saturating_add(30) {
                body += 1;
            } else if bare[1] > now[1].saturating_add(30) {
                shadow += 1;
            }
        }
        ((body, shadow), clusters)
    };
    let mut frames = Vec::new();
    let mut clusters = 0;
    let mut quiet = 0;
    while quiet < 8 {
        let (frame, drawn) = seen(&mut scene);
        frames.push(frame);
        clusters = drawn;
        quiet = if made() { quiet + 1 } else { 0 };
    }
    let &(body, shadow) = frames.last().unwrap();
    assert!(body > 200 && shadow > 100, "{frames:?}");
    assert_eq!(
        clusters > 0,
        kind == Kind::Clustered,
        "drawn by its clusters in the end"
    );
    let first = frames.iter().position(|f| f.0 > 0).unwrap();
    for (i, f) in frames.iter().enumerate() {
        let whole = f.0 * 10 > body * 9 && f.1 * 10 > shadow * 9;
        assert!(
            if i < first { *f == (0, 0) } else { whole },
            "frame {i} of {frames:?}"
        );
    }
}
