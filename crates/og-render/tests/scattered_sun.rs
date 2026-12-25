//! Where the sun's light a cover has scattered reaches: beside what stands
//! alone, and not in under a roof.

use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, Exposure, Material, Projection, RenderDesc, RenderScene, RenderTarget,
    Renderer, Tonemap, shapes,
};

/// A solid box: its size and middle.
type Block = (Vec3, Vec3);

/// The linear light of each pixel of what an eye at `eye` sees round `at`,
/// 20° across, which only a wholly scattered sun towards `sun` lights,
/// `blocks` standing on the ground, with shadows out to `reach` metres and
/// the contact shadows with `contact`.
fn seen(
    renderer: &mut Renderer,
    (eye, at): (Vec3, Vec3),
    sun: Vec3,
    blocks: &[Block],
    (reach, contact): (f32, bool),
) -> Vec<f32> {
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: eye,
        target: at,
        up: if (at - eye).y.abs() > 0.2 {
            Vec3::Z
        } else {
            Vec3::Y
        },
        projection: Projection::Perspective {
            fov_y_degrees: 20.0,
        },
        near: 0.05,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    let light = &mut scene.lighting.light;
    light.direction_to_light = sun.normalize();
    light.color = Vec3::ONE;
    light.intensity = 2.5;
    light.cast_shadows = true;
    light.max_shadow_distance = reach;
    light.diffusion = 1.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    scene.frame.quality.contact_shadows = contact;
    let white = scene.add_material(Material {
        base_color: [0.8, 0.8, 0.8, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    let floor = scene.add_mesh(shapes::cuboid(Vec3::new(60.0, 1.0, 60.0)));
    scene.add_instance(floor, white, Mat4::from_translation(-0.5 * Vec3::Y));
    for &(size, middle) in blocks {
        let block = scene.add_mesh(shapes::cuboid(size));
        scene.add_instance(block, white, Mat4::from_translation(middle));
    }
    for tick in 1..4 {
        scene.frame.tick = tick;
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("capture");
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let pixels = image.pixels.as_chunks::<4>().0;
    pixels.iter().map(|p| linear(p[1])).collect()
}

/// The mean of [`seen`] over a spot of ground a hand across, under a sun
/// near its zenith.
fn ground(renderer: &mut Renderer, caster: Option<Block>, reach: f32) -> f32 {
    // (Under any roof.)
    let view = (0.3 * Vec3::Y, Vec3::ZERO);
    let light = seen(
        renderer,
        view,
        Vec3::new(0.1, 1.0, 0.05),
        caster.as_slice(),
        (reach, true),
    );
    light.iter().sum::<f32>() / light.len() as f32
}

fn renderer() -> Renderer {
    Renderer::new_blocking(&RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer")
}

#[test]
#[ignore = "requires GPU"]
fn scattered_sun_stays_out_from_under_a_roof_however_low() {
    let mut renderer = renderer();
    let open = ground(&mut renderer, None, 40.0);
    assert!((0.2..0.95).contains(&open), "the bare ground: {open}");
    for reach in [12.0, 40.0, 200.0] {
        for height in [0.6, 2.2, 2.7, 4.0, 8.0] {
            let roof = (
                Vec3::new(20.0, 0.2, 20.0),
                Vec3::new(0.0, height + 0.1, 0.0),
            );
            let under = ground(&mut renderer, Some(roof), reach) / open;
            println!("shadows to {reach} m, a roof {height} m up: {under:.3} of the sun");
            assert!(under < 0.02, "{under} under a roof {height} m up");
        }
        // A rail over the ground: what stands alone dims the light, and does
        // not shut it out.
        let rail = (Vec3::new(0.2, 0.2, 6.0), Vec3::new(0.2, 2.0, 0.0));
        let beside = ground(&mut renderer, Some(rail), reach) / open;
        println!("shadows to {reach} m, under a rail: {beside:.3} of the sun");
        assert!(beside > 0.2, "{beside} under a rail");
    }
}

#[test]
#[ignore = "requires GPU"]
fn no_way_to_the_scattered_sun_slips_through_a_ceiling() {
    let mut renderer = renderer();
    // A room 2.7 m high, seen from inside: the walls the sun behind the
    // roof is towards, from their feet to the ceiling.
    let room = [
        (Vec3::new(8.0, 0.2, 8.0), Vec3::new(0.0, 2.8, 0.0)),
        (Vec3::new(8.0, 2.7, 0.2), Vec3::new(0.0, 1.35, -3.9)),
        (Vec3::new(8.0, 2.7, 0.2), Vec3::new(0.0, 1.35, 3.9)),
        (Vec3::new(0.2, 2.7, 8.0), Vec3::new(-3.9, 1.35, 0.0)),
        (Vec3::new(0.2, 2.7, 8.0), Vec3::new(3.9, 1.35, 0.0)),
    ];
    for sun in [
        Vec3::new(0.1, 1.0, 0.3),
        Vec3::new(0.3, 1.0, 0.9),
        Vec3::new(0.2, 1.0, 1.7),
        // (Through the wall at 1 along it.)
        Vec3::new(0.6, 1.0, 0.15),
        // (Square to the view.)
        Vec3::new(0.6, 1.0, 0.0),
    ] {
        // (0: the foot of a wall, and of the one the sun stands behind.)
        for (height, z) in [
            (0.0_f32, -1.0),
            (0.0, 1.0),
            (0.4, -1.0),
            (1.35, -1.0),
            (2.35, -1.0),
        ] {
            let view = (
                Vec3::new(0.0, height.max(0.3), 1.8 * z),
                Vec3::new(0.0, height, 3.8 * z),
            );
            // A row lit is a band along the wall, however thin.
            let row = |r: &[f32]| r.iter().sum::<f32>() / r.len() as f32;
            // (Contact shadows may hide light that leaks: without them too.)
            for contact in [true, false] {
                let light = seen(&mut renderer, view, sun, &room, (40.0, contact));
                let most = light.chunks(128).map(row).fold(0.0, f32::max);
                println!(
                    "sun {sun}, the wall at {z} round {height} m, contact shadows {contact}: {most:.4} in its brightest row"
                );
                assert!(
                    most < 0.01,
                    "{most} on the wall at {z} round {height} m, sun {sun}, contact shadows {contact}"
                );
            }
        }
    }
}
