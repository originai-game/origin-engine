//! Snow that lies on things: what lies round the eye comes to rest, and a
//! material keeps its own.
use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Material, RenderDesc, RenderScene, RenderTarget, Renderer, StandardMaterial,
    SurfaceWeather, shapes,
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

/// A dark ball out of the weather's reach, without a snowfall: its material's
/// own snow lies on its top and not under it.
#[test]
#[ignore = "requires GPU"]
fn a_materials_own_snow_lies_on_top_of_it_in_any_weather() {
    // The light it shows an eye `above` it.
    let ball = |snow: f32, above: f32| {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            antialias: Antialias::Off,
            ..Default::default()
        })
        .expect("renderer");
        let mut scene = RenderScene::new();
        let mesh = scene.add_mesh(shapes::sphere(24, 16));
        let stone = scene.add_standard_material(StandardMaterial {
            color: Vec3::splat(0.05),
            roughness: 0.9,
            weathering: 0.0,
            snow,
            ..Default::default()
        });
        scene.add_instance(mesh, stone, Mat4::from_scale(Vec3::splat(2.0)));
        scene.frame.camera.position = Vec3::new(0.0, above, 0.6);
        scene.frame.camera.target = Vec3::ZERO;
        for _ in 0..3 {
            renderer
                .render(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("readback");
        let (pixels, _) = image.pixels.as_chunks::<4>();
        (28..36)
            .flat_map(|y| &pixels[y * 64 + 28..y * 64 + 36])
            .map(|p| p[..3].iter().map(|c| u32::from(*c)).sum::<u32>())
            .sum::<u32>()
    };
    let (bare, snowed) = (ball(0.0, 3.0), ball(0.7, 3.0));
    assert!(snowed > bare * 3 / 2, "on top: {bare} {snowed}");
    let (bare, snowed) = (ball(0.0, -3.0), ball(0.7, -3.0));
    assert!(
        snowed.abs_diff(bare) <= bare / 20,
        "beneath: {bare} {snowed}"
    );
}
