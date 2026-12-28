//! A house's front in daylight: the light on the narrow sides of what stands
//! out of its wall, and the edge of its eave's shadow.

use glam::{Mat4, Quat, Vec3};
use og_render::{
    Antialias, Background, Camera, Exposure, GlobalIllumination, Material, Projection, RenderDesc,
    RenderScene, RenderTarget, Renderer, Tonemap, shapes,
};

const SIZE: usize = 256;

/// The green light of each pixel an eye at `eye` sees round `at`, `fov`
/// degrees across, of white `blocks` (a size and where it stands) under a
/// grey sky and, towards `sun`, the sun.
fn seen(
    antialias: Antialias,
    (eye, at, fov): (Vec3, Vec3, f32),
    sun: Option<Vec3>,
    blocks: &[(Vec3, Mat4)],
) -> Vec<f32> {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE as u32,
        height: SIZE as u32,
        antialias,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: eye,
        target: at,
        projection: Projection::Perspective { fov_y_degrees: fov },
        near: 0.1,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::splat(0.5));
    let light = &mut scene.lighting.light;
    light.direction_to_light = sun.unwrap_or(Vec3::Y).normalize();
    light.intensity = if sun.is_some() { 2.5 } else { 0.0 };
    light.cast_shadows = sun.is_some();
    light.max_shadow_distance = 150.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.gi = sun.is_none().then(GlobalIllumination::default);
    let white = scene.add_material(Material {
        base_color: [0.7, 0.7, 0.7, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    for &(size, stands) in blocks {
        let block = scene.add_mesh(shapes::cuboid(size));
        scene.add_instance(block, white, stands);
    }
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("render");
    let image = renderer.read_offscreen().expect("capture");
    let pixels = image.pixels.as_chunks::<4>().0;
    pixels.iter().map(|p| f32::from(p[1])).collect()
}

fn block(size: [f32; 3], at: [f32; 3]) -> (Vec3, Mat4) {
    (Vec3::from(size), Mat4::from_translation(Vec3::from(at)))
}

#[test]
#[ignore = "requires GPU"]
fn the_side_of_a_post_a_pixel_wide_is_lit_as_the_air_before_its_wall() {
    // A closed, dark house, posts on its front, seen nearly along the
    // posts' sides: each is a pixel or so wide.
    let mut house = vec![
        block([40.0, 1.0, 40.0], [0.0, -0.5, 0.0]),
        block([8.0, 4.0, 0.3], [0.0, 2.0, -0.15]),
        block([8.0, 4.0, 0.3], [0.0, 2.0, -7.85]),
        block([0.3, 4.0, 8.0], [-3.85, 2.0, -4.0]),
        block([0.3, 4.0, 8.0], [3.85, 2.0, -4.0]),
        block([8.4, 0.3, 8.4], [0.0, 4.15, -4.0]),
    ];
    for i in 0..7 {
        house.push(block([0.1, 3.0, 0.1], [i as f32 * 0.35 - 1.05, 1.5, 0.05]));
    }
    let view = (Vec3::new(0.9, 1.6, 7.0), Vec3::new(0.0, 1.6, 0.0), 22.0);
    // (Turned off the axes, where a normal is stored exactly.)
    let turn = Mat4::from_rotation_y(0.37);
    for (_, stands) in &mut house {
        *stands = turn * *stands;
    }
    let view = (
        turn.transform_point3(view.0),
        turn.transform_point3(view.1),
        view.2,
    );
    let light = seen(Antialias::Off, view, None, &house);
    // Down each column the light changes slowly.
    let mut worst = (1.0f32, 0, 0);
    for x in 0..SIZE {
        for y in 40..SIZE - 40 {
            let round = [y - 3, y - 2, y + 2, y + 3].map(|y| light[y * SIZE + x]);
            let most = round.into_iter().fold(0.0, f32::max);
            let share = light[y * SIZE + x] / most.max(1.0);
            if share < worst.0 {
                worst = (share, x, y);
            }
        }
    }
    println!("the darkest pixel beside its column's: {worst:?}");
    assert!(worst.0 > 0.8, "{worst:?} of the light above and below it");
}

#[test]
#[ignore = "requires GPU"]
fn the_edge_of_an_eaves_shadow_is_straight_where_the_sun_grazes_the_wall() {
    // A rake over a wall, and the sun 15 degrees off the wall.
    let rake =
        Mat4::from_rotation_translation(Quat::from_rotation_z(1.0), Vec3::new(-1.2, 3.0, 0.5));
    let wall = [
        block([30.0, 12.0, 0.4], [0.0, 3.0, -0.2]),
        (Vec3::new(14.0, 0.2, 1.0), rake),
    ];
    let sun = Vec3::new(-0.9, 0.5, 0.27);
    let view = |away: f32| {
        (
            Vec3::new(7.0, 2.0, away),
            Vec3::new(3.45, 3.0, 0.0),
            340.0 / away,
        )
    };
    for away in [12.0, 23.0] {
        let light = seen(Antialias::Taa, view(away), Some(sun), &wall);
        // Where each row goes from the shadow to the light, and how far that
        // lies from the line through all of them.
        let edge: Vec<(f32, f32)> = (0..SIZE)
            .filter_map(|y| {
                let row = &light[y * SIZE..(y + 1) * SIZE];
                let half = (row[SIZE - 1] + row.iter().copied().fold(255.0, f32::min)) / 2.0;
                let x = (0..SIZE - 1).rev().find(|&x| row[x] < half)?;
                let part = (half - row[x]) / (row[x + 1] - row[x]).max(1e-3);
                Some((y as f32, x as f32 + part))
            })
            .collect();
        assert_eq!(edge.len(), SIZE, "rows the shadow's edge crosses");
        let n = SIZE as f32;
        let (my, mx) = edge
            .iter()
            .fold((0.0, 0.0), |a, e| (a.0 + e.0 / n, a.1 + e.1 / n));
        let slope = edge.iter().map(|e| (e.0 - my) * (e.1 - mx)).sum::<f32>()
            / edge.iter().map(|e| (e.0 - my).powi(2)).sum::<f32>();
        let off = edge
            .iter()
            .map(|e| (e.1 - mx - slope * (e.0 - my)).powi(2))
            .sum::<f32>()
            / n;
        let off = off.sqrt();
        println!("{away} m away: {off:.2} pixels off a straight line");
        assert!(off < 0.8, "{off} pixels off a straight line {away} m away");
    }
    // Where one cascade gives way to the next, the frames of TAA show the
    // edge one still frame does, not a pattern of the two.
    for away in [28.5, 29.0, 29.5] {
        let [one, many] = [Antialias::Off, Antialias::Taa]
            .map(|antialias| seen(antialias, view(away), Some(sun), &wall));
        let apart = one
            .iter()
            .zip(&many)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / one.len() as f32;
        println!("{away} m away: {apart:.3} of 255 between one frame and TAA's");
        assert!(apart < 0.2, "{apart} of 255 apart {away} m away");
    }
}
