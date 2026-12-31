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
