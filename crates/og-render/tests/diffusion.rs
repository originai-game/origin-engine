//! The light under skin spread over the screen (`shading/diffusion.rs`).

use glam::{Mat4, Quat, Vec3};
use og_render::{
    Antialias, Background, Camera, Exposure, RenderDesc, RenderScene, StandardMaterial, Tonemap,
    render_to_rgba, shapes,
};

/// A cube of side 1 seen by its lit and its unlit side, over black. `prepass`:
/// the frame has the depth the spread takes.
fn cube(subsurface: f32, prepass: bool) -> RenderScene {
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let skin = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.6),
        roughness: 1.0,
        specularIntensity: 0.0,
        subsurface,
        subsurfaceRadius: Vec3::new(0.06, 0.02, 0.006),
        ..Default::default()
    });
    scene.add_instance(mesh, skin, Mat4::from_quat(Quat::from_rotation_y(0.785)));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 3.0),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.light.direction_to_light = Vec3::new(1.0, 0.0, 0.2);
    scene.lighting.light.cast_shadows = false;
    // Under what the image holds: a face clipped to it would not show what it lost.
    scene.lighting.light.intensity = 1.0;
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    // The one thing here that takes a prepass.
    scene.look.post.ao = prepass.then(Default::default);
    scene.look.post.ssr = None;
    scene.look.post.gi = None;
    scene
}

fn linear(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// The mean light of the image's pixels in columns `x`, per channel.
fn mean(image: &og_render::RgbaImage, x: std::ops::Range<u32>) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for y in 0..image.height {
        for x in x.clone() {
            let at = ((y * image.width + x) * 4) as usize;
            for (s, &b) in sum.iter_mut().zip(&image.pixels[at..at + 3]) {
                *s += linear(b);
            }
        }
    }
    sum.map(|s| s / f64::from(image.height * x.len() as u32))
}

#[test]
#[ignore = "requires GPU"]
fn light_under_skin_crosses_an_edge_by_its_scatter_distance_and_none_is_lost() {
    let desc = RenderDesc {
        width: 320,
        height: 240,
        // (TAA takes a prepass too.)
        antialias: Antialias::Off,
        ..Default::default()
    };
    let render = |scene| {
        render_to_rgba(&desc, &scene).expect(
            "a GPU adapter: a GPU test, run where there is one (OG_RENDERER=none takes it away)",
        )
    };
    let plain = render(cube(0.0, true));
    let spread = render(cube(1.0, true));
    // As much light in all, in each colour.
    let (before, after) = (mean(&plain, 0..320), mean(&spread, 0..320));
    for c in 0..3 {
        let ratio = after[c] / before[c];
        assert!(
            (0.97..1.03).contains(&ratio),
            "channel {c}: {before:?} {after:?}"
        );
    }
    // Beside the edge the unlit side takes some, red the most, which no
    // blur by the curvature of its flat faces gives it.
    let gained = |scene| {
        let lit = mean(&render(scene), 150..158);
        let dark = mean(&plain, 150..158);
        [0, 1, 2].map(|c| lit[c] - dark[c])
    };
    let [red, green, blue] = gained(cube(1.0, true));
    assert!(
        red > 1.5 * green && green > 1.5 * blue && blue > 0.0,
        "{red} {green} {blue}"
    );
    let [by_curvature, ..] = gained(cube(1.0, false));
    assert!(by_curvature < 0.1 * red, "{by_curvature} {red}");
}
