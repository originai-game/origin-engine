//! A capture's frames: one scene drawn over and over until it converges
//! (`Renderer::render_capture`).

use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Background, Camera, Exposure, Material, RenderDesc, RenderScene, RenderTarget,
    Renderer, Tonemap, shapes,
};

const SIZE: u32 = 128;

/// The view the motion blur moves from is the blur's alone: TAA's history
/// in a capture is of the very scene drawn, so without the blur the
/// picture is the same wherever the camera was a tick before. It was read
/// a tick's way off every frame, and thin things stood beside themselves
/// in rows.
#[test]
#[ignore = "requires GPU"]
fn a_moving_camera_leaves_a_capture_as_sharp_as_a_still_one() {
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 4.0),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.light.cast_shadows = false;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.gi = None;
    scene.look.post.motion_blur = None;
    let bar = scene.add_mesh(shapes::cuboid(Vec3::new(0.03, 4.0, 0.03)));
    let white = scene.add_material(Material::default());
    for k in -12..=12 {
        let at = Mat4::from_translation(0.13 * k as f32 * Vec3::X);
        scene.add_instance(bar, white, at);
    }
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE,
        height: SIZE,
        antialias: Antialias::Taa,
        ..Default::default()
    })
    .expect("renderer");
    let mut captured = |before: Option<Vec3>| {
        scene.frame.motion_camera = before.map(|by| Camera {
            position: scene.frame.camera.position + by,
            target: scene.frame.camera.target + by,
            ..scene.frame.camera
        });
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .expect("render");
        renderer.read_offscreen().expect("capture").pixels
    };
    let still = captured(None);
    let moving = captured(Some(Vec3::new(0.06, 0.0, 0.0)));
    let off = still
        .iter()
        .zip(&moving)
        .map(|(a, b)| f64::from(a.abs_diff(*b)))
        .sum::<f64>()
        / still.len() as f64;
    let lit = still.iter().map(|v| f64::from(*v)).sum::<f64>() / still.len() as f64;
    println!("off {off:.3} of a mean of {lit:.1}");
    assert!(lit > 70.0, "the bars show: a mean of {lit}");
    assert!(off < 0.1, "the camera's motion shows by {off} a channel");
}
