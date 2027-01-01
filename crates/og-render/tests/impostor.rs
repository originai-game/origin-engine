use glam::{Mat4, Vec3};
use og_render::{
    Antialias, CardTrim, ColorSpace, Impostor, ImpostorDraw, Mips, Projection, RenderDesc,
    RenderScene, RenderTarget, Renderer, StandardMaterial, TextureData, shapes,
};

#[test]
#[ignore = "requires GPU"]
fn a_short_tree_and_a_tall_tree_in_one_chunk_switch_independently() {
    use og_render::{InstanceSet, ScatterDraw, ScatterInstances, VegetationBudget};
    use og_render_data::instances::Instance;

    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    let mut scene = RenderScene::new();
    scene.flat();
    scene.frame.camera.position = Vec3::new(2., 0., 10.);
    scene.frame.camera.target = Vec3::X * 2.;
    scene.frame.camera.projection = Projection::Perspective { fov_y_degrees: 90. };
    let mesh = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let material = scene.add_standard_material(StandardMaterial::basic(Vec3::ONE));
    scene.world.instance_sets.insert(
        0,
        InstanceSet::new(
            [0.; 3],
            [(1., 0.5), (3., 2.)]
                .into_iter()
                .map(|(x, height)| {
                    Instance::new(
                        Vec3::X * x,
                        glam::Quat::IDENTITY,
                        Vec3::new(0.5, height, 0.5),
                        0,
                        0,
                    )
                })
                .collect(),
        )
        .into(),
    );
    // 64 px focal length: the two switches are at 5 and 20 m, both trees at ~10 m.
    let pixels = VegetationBudget::of(scene.frame.quality.vegetation).lod_pixels;
    scene.world.scatters.push(ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: Default::default(),
        impostor: Some(Impostor {
            material,
            grid: 4,
            center: Vec3::ZERO,
            radius: 1.,
            material_atlas: false,
            front_depth: false,
            below: false,
            trim: CardTrim::FULL,
            error: 10. * pixels / 64.,
        }),
        with: None,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: Some(ScatterInstances {
            set: 0,
            kind: 0,
            transform: Mat4::IDENTITY,
        }),
    });
    let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    renderer.finish_stats(&mut stats);
    let drawn = renderer.scatter_counts().unwrap().scatters[0].1.camera;
    assert_eq!(
        (drawn.copies, drawn.levels, drawn.cards),
        (2, [1, 0, 0, 0, 0], 1)
    );
    assert_eq!(drawn.indices, [36, 0, 0, 0, 0]);
    assert_eq!((drawn.card_vertices, drawn.triangles), (10, 20));

    // Both copies fit inside the first split. Its ~15 mm texels keep
    // the tall tree fine and the short tree on its coarser mesh, even
    // though the camera already draws that tree as a card. The last
    // split (~210 mm) needs just one mesh and one whole-tree card.
    scene.world.scatters[0].lods[0] = Some((mesh, 0.08 * pixels));
    let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    renderer.finish_stats(&mut stats);
    let lists = renderer.scatter_counts().unwrap().scatters[0].1;
    let near = lists.cascades[0].unwrap();
    let far = lists.cascades[2].unwrap();
    assert_eq!((near.levels, near.cards), ([1, 1, 0, 0, 0], 0));
    assert_eq!((far.levels, far.card_vertices), ([0, 1, 0, 0, 0], 10));
    assert_eq!((near.kept, far.kept), (2, 2));

    // With every level a scatter may have, each cascade still draws each
    // copy once, at the coarsest that hides in its texels.
    scene.world.scatters[0].lods =
        [0.001, 0.002, 0.08, 0.3].map(|error| Some((mesh, error * pixels)));
    let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    renderer.finish_stats(&mut stats);
    let lists = renderer.scatter_counts().unwrap().scatters[0].1;
    let near = lists.cascades[0].unwrap();
    let far = lists.cascades[2].unwrap();
    assert_eq!((near.levels, near.cards), ([0, 0, 1, 1, 0], 0));
    assert_eq!((far.levels, far.cards), ([0, 0, 0, 0, 1], 1));
    scene.world.scatters[0].lods = Default::default();

    // Same source, different placement. Its short tree stays beyond the
    // retreat band, even while the first tree holds its mesh at z=5.
    let mut other = scene.world.scatters[0];
    other.id = 2;
    other.instances.as_mut().unwrap().transform = Mat4::from_translation(-2. * Vec3::Z);
    scene.world.scatters.push(other);

    // The short tree is one metre off-axis. At z=5 (distance 5.10)
    // it holds whichever share it arrived with, even a partial fade.
    // The tall tree stays a mesh throughout.
    for (z, meshes, cards) in [
        (4., 2, 0),
        (5., 2, 0),
        (5.4, 2, 1),
        (5., 2, 1),
        (6., 1, 1),
        (5., 1, 1),
        (4.65, 2, 1),
        (4., 2, 0),
    ] {
        scene.frame.camera.position.z = z;
        let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        renderer.finish_stats(&mut stats);
        let drawn = renderer.scatter_counts().unwrap().scatters[0].1.camera;
        let translated = renderer.scatter_counts().unwrap().scatters[1].1.camera;
        assert_eq!(drawn.kept, 2, "crossfade at z={z}");
        assert_eq!((translated.levels, translated.cards), ([1, 0, 0, 0, 0], 1));
        assert_eq!(
            (drawn.levels, drawn.cards),
            ([meshes, 0, 0, 0, 0], cards),
            "z={z}"
        );
    }

    scene.world.scatters.pop();
    let short = scene.world.instance_sets[&0].instances[0];
    let tall = scene.world.instance_sets[&0].instances[1];
    // The tall copy's sphere spans the right edge in both views. At z=4
    // its 0.25 m half-width and depth put the last corner at x=4.5.
    assert!(scene.set_mesh_foliage(
        mesh,
        Some(og_render::meshlet::MeshFoliage {
            vertices: vec![Default::default(); shapes::cuboid(Vec3::ONE).vertices.len()],
            top: 0.5,
            ..Default::default()
        })
    ));
    let set = InstanceSet::new([0.; 3], vec![tall]).into();
    scene.world.instance_sets.insert(0, set);
    for (x, visible) in [(4.4, 1), (4.6, 0), (4.4, 1)] {
        scene.world.scatters[0]
            .instances
            .as_mut()
            .unwrap()
            .transform = Mat4::from_translation(Vec3::X * (x - 1.));
        let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        renderer.finish_stats(&mut stats);
        let drawn = renderer.scatter_counts().unwrap().scatters[0].1.camera;
        assert_eq!(drawn.kept, visible);
        assert_eq!(drawn.levels, [visible, 0, 0, 0, 0]);
    }
    scene.world.scatters[0]
        .instances
        .as_mut()
        .unwrap()
        .transform = Mat4::IDENTITY;
    assert!(scene.set_mesh_foliage(mesh, None));

    // One spatial cell, one more copy than a workgroup can compact.
    let set = InstanceSet::new([0.; 3], vec![short; 1025]).into();
    scene.world.instance_sets.insert(0, set);
    scene.frame.camera.position.z = 10.;
    let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    renderer.finish_stats(&mut stats);
    let drawn = renderer.scatter_counts().unwrap().scatters[0].1.camera;
    assert_eq!(drawn.kept, 1025);
    assert_eq!((drawn.copies, drawn.cards), (1025, 1025));

    // A trunk rotates around its root. Wind cannot push its root-centred
    // sphere across the right plane, even with the chunk's maximum sway.
    scene.world.scatters[0].scatter.sway = 1.;
    scene.atmosphere.wind = Some(og_render::Wind {
        strength: 1.,
        ..Default::default()
    });
    scene.frame.camera.position.z = 2.;
    for (x, visible) in [(-1.6, 1025), (-2., 0)] {
        scene.frame.camera.position.x = x;
        scene.frame.camera.target.x = x;
        let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        renderer.finish_stats(&mut stats);
        let drawn = renderer.scatter_counts().unwrap().scatters[0].1.camera;
        assert_eq!(drawn.levels, [visible, 0, 0, 0, 0], "x={x}");
    }
}

/// A plant new to a warmed display shows no silhouette: what has no colour to
/// draw yet leaves no depth either. Its parts come together, and a copy that
/// stands far enough for its card is a mesh until the card can be drawn.
#[test]
#[ignore = "requires GPU"]
fn a_new_plant_is_never_a_silhouette() {
    use og_render::{Exposure, InstanceSet, ScatterDraw, ScatterInstances};
    use og_render_data::instances::Instance;

    const SIZE: u32 = 128;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = og_render::Background::Color(Vec3::new(0.5, 0.5, 1.));
    scene.atmosphere.fog = None;
    scene.look.post.gi = None;
    scene.look.post.bloom = None;
    scene.look.post.ao = Some(Default::default());
    scene.frame.display = true;
    scene.frame.camera.position = Vec3::new(0., 0., 10.);
    scene.frame.camera.target = Vec3::ZERO;
    scene.frame.camera.exposure = Exposure::linear(1.);
    scene.frame.camera.projection = Projection::Perspective { fov_y_degrees: 90. };
    let trunk = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let crown = scene.add_mesh(shapes::cuboid(Vec3::new(0.5, 2., 0.5)));
    let glow = |scene: &mut RenderScene, color| {
        scene.add_standard_material(StandardMaterial::basic(color))
    };
    let [red, green, white] = [Vec3::X, Vec3::Y, Vec3::ONE].map(|c| glow(&mut scene, c));
    let mut draw = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        renderer.read_offscreen().unwrap().pixels
    };
    let made = || {
        let (asked, made) = og_render::pipeline_counts();
        asked == made
    };
    let mut bare = Vec::new();
    let mut quiet = 0;
    while quiet < 4 {
        bare = draw(&mut scene);
        quiet = if made() { quiet + 1 } else { 0 };
    }

    // A copy near the camera on the left, one past the card's switch on the
    // right.
    let copies = [(Vec3::new(-3., 0., 5.), 1.), (Vec3::new(6., 0., -5.), 2.)];
    let instance = |(at, size)| Instance::new(at, glam::Quat::IDENTITY, Vec3::splat(size), 0, 0);
    let set = InstanceSet::new([0.; 3], copies.map(instance).to_vec());
    scene.world.instance_sets.insert(0, set.into());
    let pixels = og_render::VegetationBudget::of(scene.frame.quality.vegetation).lod_pixels;
    let part = |mesh, material, with: Option<usize>| ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: Default::default(),
        impostor: with.is_none().then_some(Impostor {
            material: white,
            grid: 4,
            center: Vec3::ZERO,
            radius: 1.,
            material_atlas: false,
            front_depth: false,
            below: false,
            trim: CardTrim::FULL,
            // 64 px focal length: the switch is at 7 m for the near copy and
            // at 14 m for the far one.
            error: 7. * pixels / 64.,
        }),
        with,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: Some(ScatterInstances {
            set: 0,
            kind: 0,
            transform: Mat4::IDENTITY,
        }),
    };
    scene.world.scatters.push(part(trunk, red, None));
    scene.world.scatters.push(part(crown, green, Some(0)));

    let mut frames = Vec::new();
    let mut quiet = 0;
    while quiet < 8 {
        let image = draw(&mut scene);
        let mut seen = [0; 4];
        for (i, p) in image.as_chunks::<4>().0.iter().enumerate() {
            let left = (i as u32 % SIZE) < SIZE / 2;
            seen[0] += u32::from(p[..3].iter().all(|&c| c < 40));
            seen[1] += u32::from(left && p[0] > p[1].saturating_add(60));
            seen[2] += u32::from(left && p[1] > p[0].saturating_add(60));
            seen[3] += u32::from(
                !left
                    && p[..3]
                        .iter()
                        .zip(&bare[i * 4..])
                        .any(|(a, b)| a.abs_diff(*b) > 30),
            );
        }
        frames.push(seen);
        quiet = if made() { quiet + 1 } else { 0 };
    }
    // [dark, red near, green near, any far]
    let first = (frames.iter().position(|f| f[1..].iter().any(|&n| n > 0))).unwrap();
    assert!(first > 0, "nothing was late: {frames:?}");
    assert!(frames.iter().all(|f| f[0] == 0), "a silhouette: {frames:?}");
    assert!(
        frames[first..].iter().all(|f| f[1] > 50 && f[2] > 50),
        "{frames:?}"
    );
    assert!(
        frames[first..].iter().all(|f| f[3] > 30),
        "the far copy waits for its card: {frames:?}"
    );
}

/// Uploads past a frame's budget come later. A plant is drawn once every part
/// has its mesh and its texels, never bare of the leaves whose texture is
/// still to come, whether it is there from the first frame or grows later.
#[test]
#[ignore = "requires GPU"]
fn a_plant_waits_for_what_is_uploaded_late() {
    use og_render::{Exposure, InstanceSet, ScatterDraw, ScatterInstances};
    use og_render_data::instances::Instance;

    const SIZE: u32 = 128;
    for (late_meshes, later) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: SIZE,
            height: SIZE,
            antialias: Antialias::Off,
            ..Default::default()
        })
        .unwrap();
        let mut scene = RenderScene::new();
        scene.lighting.environment.background = og_render::Background::Color(Vec3::ZERO);
        scene.atmosphere.fog = None;
        scene.look.post.gi = None;
        scene.look.post.bloom = None;
        scene.frame.display = true;
        scene.frame.camera.position = Vec3::new(0., 0., 3.);
        scene.frame.camera.target = Vec3::ZERO;
        scene.frame.camera.exposure = Exposure::linear(1.);
        let mut draw = |scene: &mut RenderScene| {
            scene.frame.tick += 1;
            renderer.render(scene, &RenderTarget::Offscreen).unwrap();
            let pixels = renderer.read_offscreen().unwrap().pixels;
            // The pixels of the red, the green and the blue part.
            [0, 1, 2].map(|c| {
                let own = |p: &&[u8; 4]| (0..3).all(|o| (p[o] > 100) == (o == c));
                pixels.as_chunks::<4>().0.iter().filter(own).count()
            })
        };
        let copy = Instance::new(Vec3::ZERO, glam::Quat::IDENTITY, Vec3::ONE, 0, 0);
        let set = InstanceSet::new([0.; 3], vec![copy]);
        scene.world.instance_sets.insert(0, set.into());
        let whole = |f: &[usize; 3]| f.iter().all(|&n| n > 30);
        // Puts the plant `id` in place of the last one and draws it until it
        // has stood whole for four frames.
        let mut grow = |id| {
            scene.world.scatters.clear();
            let parts = [
                (Vec3::ONE, [255, 0, 0, 255]),
                (Vec3::new(0.5, 2., 0.5), [0, 255, 0, 255]),
                (Vec3::new(2., 0.5, 0.5), [0, 0, 255, 255]),
            ];
            for (k, (size, color)) in parts.into_iter().enumerate() {
                let mut shape = shapes::cuboid(size);
                if late_meshes {
                    // No triangle uses them: only their bytes count.
                    let spare = shape.vertices[0];
                    shape.vertices.resize(400_000, spare);
                }
                // 16 MiB, a frame's whole budget (`DEFAULT_UPLOAD_BUDGET`).
                let side = if late_meshes { 4 } else { 2048 };
                let map = scene.add_texture(TextureData {
                    width: side,
                    height: side,
                    rgba: color.repeat((side * side) as usize),
                    color_space: ColorSpace::Srgb,
                    mips: Mips::None,
                });
                let mesh = scene.add_mesh(shape);
                let material = scene.add_standard_material(StandardMaterial {
                    map: map.slot(),
                    alphaTest: 0.5,
                    ..StandardMaterial::basic(Vec3::ONE)
                });
                scene.world.scatters.push(ScatterDraw {
                    id,
                    terrain: 0,
                    mesh,
                    material,
                    scatter: Default::default(),
                    impostor: None,
                    with: (k > 0).then_some(0),
                    lods: Default::default(),
                    lod_materials: Default::default(),
                    instances: Some(ScatterInstances {
                        set: 0,
                        kind: 0,
                        transform: Mat4::IDENTITY,
                    }),
                });
            }
            let mut frames = Vec::new();
            while frames.iter().filter(|f| whole(f)).count() < 4 {
                frames.push(draw(&mut scene));
                assert!(frames.len() < 5000, "it never came: {:?}", frames.last());
            }
            frames
        };
        let mut frames = grow(1);
        if later {
            // The first made the pipelines: only the uploads are late now.
            frames = grow(2);
        }
        let case = format!("late meshes: {late_meshes}, later: {later}: {frames:?}");
        assert_eq!(whole(&frames[0]), !later, "{case}");
        let bare = frames.iter().any(|f| *f != [0; 3] && !whole(f));
        assert!(!bare, "a plant in pieces, {case}");
    }
}

/// A few copies strewn wide are one list. The camera draws the levels those
/// it sees take, not those of the ones beside it and behind.
#[test]
#[ignore = "requires GPU"]
fn a_list_strewn_wide_draws_the_levels_of_the_copies_in_view() {
    use og_render::{InstanceSet, ScatterDraw, ScatterInstances, VegetationBudget};
    use og_render_data::instances::Instance;

    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        antialias: Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    let mut scene = RenderScene::new();
    scene.flat();
    scene.lighting.light.cast_shadows = false;
    scene.frame.camera.position = Vec3::ZERO;
    scene.frame.camera.target = Vec3::NEG_Z;
    scene.frame.camera.projection = Projection::Perspective { fov_y_degrees: 90. };
    let mesh = scene.add_mesh(shapes::cuboid(Vec3::splat(4.)));
    let coarse = scene.add_mesh(shapes::cuboid(Vec3::splat(4.)));
    let material = scene.add_standard_material(StandardMaterial::basic(Vec3::ONE));
    // 64 px focal length: the coarse mesh from 20 m on.
    let pixels = VegetationBudget::of(scene.frame.quality.vegetation).lod_pixels;
    let mut lods: og_render::ScatterLevels = Default::default();
    lods[0] = Some((coarse, 20. * pixels / 64.));
    scene.world.scatters.push(ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: Default::default(),
        impostor: None,
        with: None,
        lods,
        lod_materials: Default::default(),
        instances: Some(ScatterInstances {
            set: 0,
            kind: 0,
            transform: Mat4::IDENTITY,
        }),
    });
    let mut draw = |at: &[Vec3]| {
        let copy = |&at: &Vec3| Instance::new(at, glam::Quat::IDENTITY, Vec3::ONE, 0, 0);
        let set = InstanceSet::new([0.; 3], at.iter().map(copy).collect());
        scene.world.instance_sets.insert(0, set.into());
        let mut stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        renderer.finish_stats(&mut stats);
        let lists = renderer.scatter_counts().unwrap().scatters[0].1;
        (stats.draw_calls, lists.camera.levels)
    };
    let (near, far, behind) = (Vec3::Z * -8., Vec3::Z * -60., Vec3::Z * 8.);
    let (one, levels) = draw(&[far]);
    assert_eq!(levels, [0, 1, 0, 0, 0]);
    assert_eq!(draw(&[far, behind]), (one, levels));
    let (both, levels) = draw(&[far, near, behind]);
    assert_eq!(levels, [1, 1, 0, 0, 0]);
    assert!(both > one);
}

#[test]
#[ignore = "requires GPU"]
fn parallel_rays_select_the_same_frame_but_depth_follows_the_copy_scale() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 64,
        antialias: Antialias::Off,
        ..Default::default()
    })
    .unwrap();
    let mut scene = RenderScene::new();
    scene.flat();
    scene.frame.camera.position = Vec3::Z * 1.5;
    scene.frame.camera.target = Vec3::ZERO;
    scene.frame.camera.projection = Projection::Orthographic { height: 2.0 };
    // Only the +Z frame (top right) is red. Its surface is half a radius
    // in front of the card. Both copies must show red above the green bar.
    let atlas = |rgba| TextureData {
        width: 32,
        height: 32,
        rgba,
        color_space: ColorSpace::Linear,
        mips: Mips::None,
    };
    let mut pixels = vec![0; 32 * 32 * 4];
    for y in 0..8 {
        for x in 24..32 {
            let i = (y * 32 + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    let color = scene.add_texture(atlas(pixels));
    let depth = scene.add_texture(atlas([128, 128, 255, 191].repeat(32 * 32)));
    let material = scene.add_standard_material(StandardMaterial {
        map: color.slot(),
        normalMap: depth.slot(),
        side: 2,
        alphaTest: 0.5,
        ..StandardMaterial::basic(Vec3::ONE)
    });
    for (x, z) in [(-1.0, 1.0), (1.0, 0.25)] {
        scene.objects.impostors.push(ImpostorDraw {
            impostor: Impostor {
                material,
                grid: 4,
                center: Vec3::ZERO,
                radius: 1.0,
                material_atlas: false,
                front_depth: false,
                below: false,
                trim: CardTrim::FULL,
                error: 0.5,
            },
            transform: Mat4::from_translation(Vec3::X * x)
                * Mat4::from_scale(Vec3::new(1.0, 1.0, z)),
            cast_shadows: false,
            sway: 0.0,
            top: 0.0,
            reveal: 1.0,
            fade_out: false,
            foliage: [None; 2],
        });
    }
    // The bar at z=0.3 hides only the flattened copy (z=0.125).
    let bar = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 0.25, 0.01)));
    let green = scene.add_standard_material(StandardMaterial::basic(Vec3::Y));
    scene.add_instance(bar, green, Mat4::from_translation(Vec3::Z * 0.3));
    renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    let image = renderer.read_offscreen().unwrap();
    for (x, y, channel) in [(32, 16, 0), (96, 16, 0), (32, 32, 0), (96, 32, 1)] {
        let i = (y * 128 + x) * 4;
        let rgb = &image.pixels[i..i + 3];
        assert!(
            rgb[channel] > 180 && rgb[1 - channel] < 40,
            "{x},{y}: {rgb:?}"
        );
    }
}
