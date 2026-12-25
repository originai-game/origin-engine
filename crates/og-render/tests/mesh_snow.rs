//! The snow lying round the eye comes to rest.
use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Material, RenderDesc, RenderScene, RenderTarget, Renderer, SurfaceWeather, shapes,
};

/// Far more stones than there are points to lay snow on.
#[test]
#[ignore = "requires GPU"]
fn snow_that_is_no_longer_waited_for_stays_as_it_is() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 144,
        // (It takes some frames to come to rest itself.)
        antialias: Antialias::Off,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let stone = scene.add_mesh(shapes::sphere(24, 16));
    let dark = scene.add_material(Material {
        base_color: [0.05, 0.05, 0.05, 1.0],
        ..Default::default()
    });
    for k in 0..9 * 14 {
        let (x, z) = ((k % 9) as f32 - 4.0, (k / 9) as f32);
        let at = Vec3::new(3.5 * x, 0.0, -3.0 - 3.5 * z);
        let stone_at = Mat4::from_translation(at) * Mat4::from_scale(Vec3::new(1.6, 0.4, 1.6));
        scene.add_instance(stone, dark, stone_at);
    }
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        snow: 1.0,
        snow_depth: 0.1,
        ..Default::default()
    });
    // The probes go on settling after the snow has.
    scene.look.post.gi = None;
    let mut draw = |scene: &RenderScene, frames: usize, till_settled: bool| {
        for frame in 0..frames {
            let stats = renderer
                .render(scene, &RenderTarget::Offscreen)
                .expect("render");
            if till_settled && !stats.snow_pending {
                break;
            }
            assert!(!till_settled || frame + 1 < frames, "never settled");
        }
        renderer.read_offscreen().expect("readback").pixels
    };
    // On loading, and where the eye has jumped to.
    for z in [0.0, -21.0] {
        scene.frame.camera.position = Vec3::new(0.0, 5.0, z);
        scene.frame.camera.target = Vec3::new(0.0, 0.0, z - 10.0);
        let settled = draw(&scene, 900, true);
        let later = draw(&scene, 600, false);
        let apart = settled.iter().zip(&later).map(|(a, b)| a.abs_diff(*b));
        let changed = apart.filter(|apart| *apart > 16).count();
        assert_eq!(changed, 0, "seen from {z}");
    }
}
