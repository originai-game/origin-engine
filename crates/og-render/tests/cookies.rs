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

/// A cookie past the frame's upload budget is drawn from its stand-in, and
/// from its own picture once that is up.
#[test]
#[ignore = "requires GPU"]
fn a_cookie_put_off_by_the_upload_budget_shines_through_its_picture_once_it_is_up() {
    const SIZE: u32 = 64;
    let mut scene = RenderScene::new();
    scene.frame.display = true;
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
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("a GPU adapter");
    let mut middle = |scene: &RenderScene| {
        renderer
            .render(scene, &og_render::RenderTarget::Offscreen)
            .expect("frame");
        let pixels = renderer.read_offscreen().expect("readback").pixels;
        let at = ((SIZE * SIZE / 2 + SIZE / 2) * 4) as usize;
        [pixels[at], pixels[at + 1]]
    };
    let picture = |scene: &mut RenderScene, side: u32, texel: [u8; 4]| {
        scene.add_texture(og_render::TextureData {
            width: side,
            height: side,
            rgba: texel.repeat((side * side) as usize),
            color_space: og_render::ColorSpace::Linear,
            mips: og_render::Mips::None,
        })
    };
    let painted = |texture| og_render::Material {
        base_color_texture: Some(texture),
        ..Default::default()
    };
    let white = picture(&mut scene, 4, [255; 4]);
    let floor = scene.add_mesh(og_render::shapes::cuboid(Vec3::new(8.0, 0.1, 8.0)));
    let material = scene.add_material(painted(white));
    scene.add_instance(floor, material, glam::Mat4::IDENTITY);
    scene.lighting.lights.push(og_render::LightDesc {
        kind: og_render::LightKind::Spot {
            direction: -Vec3::Y,
            angle_degrees: 20.0,
            penumbra: 0.1,
        },
        position: Vec3::new(0.0, 2.0, 0.0),
        intensity: 4.0,
        range: 6.0,
        cast_shadows: false,
        ..Default::default()
    });
    scene.lighting.light_cookies.push(og_render::LightCookie {
        light: 0,
        texture: white,
    });
    // The first frame waits for its pipelines. Another picture for the
    // floor then takes a frame's whole budget, ahead of the light's: what
    // is near the camera is uploaded first.
    middle(&scene);
    let side = 2 * (og_render::DEFAULT_UPLOAD_BUDGET as f64 / 4.0).sqrt() as u32;
    let large = picture(&mut scene, side, [255; 4]);
    scene.set_material(material, painted(large));
    scene.lighting.light_cookies[0].texture = picture(&mut scene, 4, [255, 0, 0, 255]);
    let [red, green] = middle(&scene);
    assert!(
        red > 40 && green > 40,
        "the stand-in shows first: {red} {green}"
    );
    for _ in 0..8 {
        middle(&scene);
    }
    let [red, green] = middle(&scene);
    assert!(
        red > green.saturating_add(40),
        "the cookie's own red: {red} {green}"
    );
}
