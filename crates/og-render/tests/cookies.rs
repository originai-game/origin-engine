//! Light cookies: a light shines through its own texture.

use glam::Vec3;
use og_render::RenderScene;

/// Each spot's cookie takes a layer of one array, odd and even.
#[test]
#[ignore = "requires GPU"]
fn every_spot_shines_through_its_own_cookie() {
    const SIZE: u32 = 96;
    let mut scene = RenderScene::new();
    scene.frame.camera = og_render::Camera {
        position: Vec3::new(0.0, 6.0, 0.01),
        target: Vec3::ZERO,
        exposure: og_render::Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = og_render::Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    let floor = scene.add_mesh(og_render::shapes::cuboid(Vec3::new(8.0, 0.1, 8.0)));
    let white = scene.add_material(og_render::Material::default());
    scene.add_instance(floor, white, glam::Mat4::IDENTITY);
    for k in 0..3 {
        let mut texel = [0, 0, 0, 255];
        texel[k] = 255;
        let texture = scene.add_texture(og_render::TextureData {
            width: 4,
            height: 4,
            rgba: texel.repeat(16),
            color_space: og_render::ColorSpace::Linear,
            mips: og_render::Mips::None,
        });
        scene.lighting.lights.push(og_render::LightDesc {
            kind: og_render::LightKind::Spot {
                direction: -Vec3::Y,
                angle_degrees: 20.0,
                penumbra: 0.1,
            },
            position: Vec3::new(1.6 * (k as f32 - 1.0), 2.0, 0.0),
            intensity: 4.0,
            range: 6.0,
            cast_shadows: false,
            ..Default::default()
        });
        scene
            .lighting
            .light_cookies
            .push(og_render::LightCookie { light: k, texture });
    }
    let desc = og_render::RenderDesc {
        width: SIZE,
        height: SIZE,
        ..Default::default()
    };
    let pixels = og_render::render_to_rgba(&desc, &scene)
        .expect("frame")
        .pixels;
    // Which channel leads in the most lit pixels of each third of the row.
    let row = &pixels[(SIZE * SIZE / 2 * 4) as usize..][..(SIZE * 4) as usize];
    let lit: Vec<usize> = row
        .as_chunks::<4>()
        .0
        .iter()
        .filter_map(|p| (0..3).find(|&k| (0..3).all(|o| o == k || p[k] > p[o].saturating_add(40))))
        .collect();
    for k in 0..3 {
        let n = lit.iter().filter(|&&c| c == k).count();
        assert!(n >= 4, "cookie {k} lights {n} pixels");
    }
    assert!(lit.is_sorted(), "a cookie out of its place: {lit:?}");
}
