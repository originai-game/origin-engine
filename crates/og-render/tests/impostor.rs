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
            foliage: None,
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
