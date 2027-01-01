//! Which textures a display frame would draw from stand-ins
//! (`Renderer::textures_awaited`), as uploads past the frame's budget land
//! one a frame. A slot used again must not pass for its last texture, nor
//! a texture whose finer levels are still to come for one without any. And
//! what loads a texture back once it is there.

use og_render::{
    ColorSpace, Mips, RenderDesc, RenderScene, RenderTarget, Renderer, TextureData, TextureHandle,
};

/// A texture of `size` texels a side. At 2048 it is 16 MiB, so two of them
/// are past a frame's budget (`DEFAULT_UPLOAD_BUDGET`).
fn texture(size: u32) -> TextureData {
    TextureData {
        width: size,
        height: size,
        rgba: vec![200; (size * size * 4) as usize],
        color_space: ColorSpace::Srgb,
        mips: Mips::None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn a_missed_sunset_still_lights_new_geometry_on_the_next_draw() {
    use glam::{Mat4, Vec3};
    let night = |covered: bool| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 480,
            height: 270,
            ..Default::default()
        })
        .unwrap();
        renderer.set_pass_clock(Some(|| 0.0), false);
        let mut scene = RenderScene::new();
        scene.lighting.environment.sky.sun_direction = og_render::sun_at_hour(10.0, 0.3, 0.0);
        let ground = scene.add_mesh(og_render::shapes::cuboid(Vec3::new(12., 0.1, 12.)));
        let stone = scene.add_material(Default::default());
        scene.add_instance(ground, stone, Mat4::from_translation(-Vec3::Y));
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();

        scene.lighting.environment.sky.sun_direction = og_render::sun_at_hour(22.0, 0.3, 0.0);
        scene.lighting.light.intensity = 0.0;
        let mut pixels = texture(4);
        for (i, texel) in pixels.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if (i + i / 4) % 2 == 0 {
                *texel = [255, 20, 10, 255];
            }
        }
        let map = scene.add_texture(pixels);
        let mesh = scene.add_mesh(og_render::shapes::cuboid(Vec3::splat(2.0)));
        let material = scene.add_material(og_render::Material {
            emissive: [0.00002; 3],
            emissive_texture: Some(map),
            ..Default::default()
        });
        scene.add_instance(mesh, material, Mat4::IDENTITY);
        // The first successful draw must still capture the changed sky,
        // even when several earlier frames saw the same night settings.
        if covered {
            for tick in 1..=24 {
                scene.frame.tick = tick;
                assert!(matches!(
                    renderer.render(&scene, &RenderTarget::Surface),
                    Err(og_render::RenderError::Unsupported(_))
                ));
            }
        }
        scene.frame.tick = 25;
        let stats = renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        assert!(renderer.texture_uploaded(&scene, map));
        let sky = renderer.pass_timings().iter().any(|p| p.name == "live-sky");
        (sky, stats.instances)
    };
    let visible = night(false);
    assert_eq!(visible, (true, 2));
    assert_eq!(night(true), visible);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn an_unavailable_surface_never_queues_texture_revisions() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 32,
        height: 32,
        ..Default::default()
    })
    .unwrap();
    let mut scene = RenderScene::new();
    scene.frame.display = true;
    let map = scene.add_texture(texture(4));
    for _ in 0..2 {
        let frame = renderer.history().0;
        for value in 0..64 {
            scene.frame.tick += 1;
            let mut pixels = texture(4);
            pixels.rgba[0] = value;
            scene.set_texture(map, pixels);
            // A headless renderer always fails at surface acquisition.
            assert!(matches!(
                renderer.render(&scene, &RenderTarget::Surface),
                Err(og_render::RenderError::Unsupported(_))
            ));
            assert!(!renderer.texture_uploaded(&scene, map));
            assert_eq!(renderer.history().0, frame);
        }
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
        assert!(renderer.texture_uploaded(&scene, map));
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_texture_is_awaited_until_texels_of_its_own_are_on_the_gpu() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 32,
        height: 32,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut scene = RenderScene::new();
    scene.frame.display = true;
    let mut draw = |scene: &mut RenderScene| -> Vec<TextureHandle> {
        scene.frame.tick += 1;
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        let mut awaited: Vec<_> = renderer.textures_awaited(scene).into_iter().collect();
        awaited.sort_by_key(|t| t.index());
        awaited
    };
    // A renderer's first frame is planned, then drawn: it uploads twice.
    assert_eq!(draw(&mut scene), []);
    let first = scene.add_texture(texture(2048));
    let second = scene.add_texture(texture(2048));
    assert_eq!(draw(&mut scene).len(), 1, "one fits a frame");
    assert_eq!(draw(&mut scene), []);

    // Both replaced: one is late, and draws what it was.
    scene.set_texture(first, texture(2048));
    scene.set_texture(second, texture(2048));
    assert_eq!(draw(&mut scene), []);
    draw(&mut scene);

    // Both slots hold other textures now, with no frame in between.
    scene.remove_texture(first);
    scene.remove_texture(second);
    let third = scene.add_texture(texture(2048));
    let fourth = scene.add_texture(texture(2048));
    let late = draw(&mut scene);
    assert!(late == [third] || late == [fourth], "{late:?}");
    assert_eq!(draw(&mut scene), []);

    // The 1x1 a texture shows while it is decoded is none of its texels.
    let decoded = [scene.add_texture(texture(1)), scene.add_texture(texture(1))];
    assert_eq!(draw(&mut scene), []);
    for t in decoded {
        scene.set_texture(t, texture(2048));
    }
    assert_eq!(draw(&mut scene).len(), 1);
    assert_eq!(draw(&mut scene), []);
}

/// A material written again, by itself or with every other by a new style,
/// loads back no texture whose texels the GPU has: natively that transcodes
/// it in the frame.
#[test]
#[ignore = "requires GPU"]
fn a_material_written_again_loads_no_texture_back() {
    let mut scene = RenderScene::new();
    let map = scene.add_texture(texture(4));
    let mut look = og_render::StandardMaterial {
        map: map.slot(),
        ..Default::default()
    };
    let material = scene.add_standard_material(look);
    let mesh = scene.add_mesh(og_render::shapes::cuboid(glam::Vec3::ONE));
    scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 32,
        height: 32,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut draw = |scene: &RenderScene| {
        renderer.render(scene, &RenderTarget::Offscreen).unwrap();
        scene.texture_released(map)
    };
    draw(&scene);
    scene.release_texture_source(map, || Ok(og_render::TextureSource::Rgba(texture(4))));
    assert!(draw(&scene));

    look.roughness = 0.25;
    assert!(scene.set_standard_material(material, look));
    assert!(draw(&scene), "one material");

    scene.look.stylise.material.outline_color = [1.0, 0.0, 0.0];
    assert!(draw(&scene), "all of them");
}
