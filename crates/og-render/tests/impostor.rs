use glam::{Mat4, Vec3};
use og_render::{
    Antialias, CardTrim, ColorSpace, Impostor, ImpostorDraw, Mips, Projection, RenderDesc,
    RenderScene, RenderTarget, Renderer, StandardMaterial, TextureData, shapes,
};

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
