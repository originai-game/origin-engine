//! `geometry-lines`: lines, points, wireframe materials and debug draw.

use super::mesh::{colour, terrain_patch};
use crate::registry::GfxScene;
use crate::stage::mesh::put;
use glam::{Mat4, Quat, Vec3};
use og_render::geometry::primitives;
use og_render::{
    Bloom, Camera, LineLayer, LineMode, Lines, Points, RenderScene, StandardMaterial, debug, shapes,
};
use std::f32::consts::{PI, TAU};

/// Where each group stands on the ground: lines front left, wireframe
/// front right, points back left, debug draw back right.
const LINES: Vec3 = Vec3::new(-4.5, 0.0, 2.0);
const WIRE: Vec3 = Vec3::new(4.5, 0.0, 2.0);
const POINTS: Vec3 = Vec3::new(-4.5, 0.0, -3.5);
const DEBUG: Vec3 = Vec3::new(4.5, 0.0, -3.5);

/// Every line and point primitive in one frame, four groups on a lit
/// checker ground:
/// - front left, lines (`effects.lines`) round a grey box: a zigzag strip
///   coloured red to blue per vertex, a closed loop on the ground, a dashed
///   helix climbing the box (dashes in world units), a fan of segments on
///   the right, two thick world-width lines behind the box, the upper one
///   hidden by it (depth tested), the lower drawn over it (`depth_test`
///   false); and a dashed screen line across the top of the frame (CSS
///   pixels);
/// - back left, points (`effects.points`): a cloud on a sphere coloured by
///   height in world-sized points (`size_attenuation`), and a flat grid of
///   fixed-size pixel points;
/// - front right, wireframe materials (`StandardMaterial::wireframe`): a
///   solid sphere beside the same mesh in wireframe, an emissive wireframe
///   torus and a wireframe height field;
/// - back right, debug draw (`og_render::debug`) over a bloomed glowing
///   sphere: a box and the sphere's outline round it, a box behind a wall
///   that shows through it, an arrow along the sun and a frame's axes, and
///   an overlay point at the sphere's centre, all in the overlay layer:
///   never bloomed, tone mapped or hidden.
pub(super) fn lines(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::ground::ground(&mut scene, 40.0, 0.5, 0.85);
    lines_group(&mut scene);
    points_group(&mut scene);
    wire_group(&mut scene);
    debug_group(&mut scene);
    let sun = Vec3::new(-0.5, 0.75, 0.45);
    scene.lighting.light.direction_to_light = sun;
    scene.lighting.environment.sky.sun_direction = sun;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 6.5, 12.5),
        target: Vec3::new(0.0, 0.6, -0.5),
        ..Default::default()
    };
    // Line widths and pixel points in CSS pixels, one per device pixel of
    // the 720-line frame.
    scene.frame.css_height = 720.0;
    g.scene = scene;
    Ok(())
}

fn lines_group(scene: &mut RenderScene) {
    let at = |p: Vec3| LINES + p;
    put(
        scene,
        shapes::cuboid(Vec3::new(1.2, 1.2, 1.2)),
        colour(0.7, 0.7, 0.72),
        Mat4::from_translation(at(Vec3::new(0.0, 0.6, 0.0))),
    );
    // A zigzag strip with colours from red to blue.
    let zig: Vec<Vec3> = (0..9)
        .map(|k| {
            at(Vec3::new(
                -3.6 + k as f32 * 0.3,
                0.3 + (k % 2) as f32 * 0.8,
                1.0,
            ))
        })
        .collect();
    let n = zig.len() as f32;
    scene.effects.lines.push(Lines {
        colors: (0..zig.len())
            .map(|k| {
                let t = k as f32 / (n - 1.0);
                [1.0 - t, 0.2, t, 1.0]
            })
            .collect(),
        points: zig,
        width: 3.0,
        ..Default::default()
    });
    // A closed loop on the ground around the box.
    scene.effects.lines.push(Lines {
        points: (0..24)
            .map(|k| {
                let a = k as f32 / 24.0 * TAU;
                at(Vec3::new(a.cos() * 1.6, 0.02, a.sin() * 1.6))
            })
            .collect(),
        mode: LineMode::Loop,
        color: [1.0, 0.85, 0.2, 1.0],
        width: 2.0,
        ..Default::default()
    });
    // A dashed helix climbing around the box (dashes in world units).
    scene.effects.lines.push(Lines {
        points: (0..120)
            .map(|k| {
                let a = k as f32 / 20.0 * TAU / 2.0;
                at(Vec3::new(
                    a.cos() * 1.1,
                    0.1 + k as f32 * 0.02,
                    a.sin() * 1.1,
                ))
            })
            .collect(),
        color: [0.3, 1.0, 0.6, 1.0],
        width: 2.0,
        dashed: Some((0.2, 0.12)),
        ..Default::default()
    });
    // Segments: a fan of rays from a point on the right.
    let hub = at(Vec3::new(2.6, 0.1, 0.5));
    scene.effects.lines.push(Lines {
        points: (0..8)
            .flat_map(|k| {
                let a = k as f32 / 8.0 * PI;
                [hub, hub + Vec3::new(a.cos(), a.sin(), 0.0) * 1.2]
            })
            .collect(),
        mode: LineMode::Segments,
        color: [0.9, 0.4, 1.0, 1.0],
        width: 1.5,
        ..Default::default()
    });
    // Behind the box from the camera: hidden where the box is (depth tested)...
    scene.effects.lines.push(Lines {
        points: vec![
            at(Vec3::new(-3.0, 0.9, -1.5)),
            at(Vec3::new(3.0, 0.9, -1.5)),
        ],
        color: [1.0, 0.3, 0.2, 1.0],
        width: 0.12,
        world_width: true,
        ..Default::default()
    });
    // ...and over it (no depth test).
    scene.effects.lines.push(Lines {
        points: vec![
            at(Vec3::new(-3.0, 0.45, -1.5)),
            at(Vec3::new(3.0, 0.45, -1.5)),
        ],
        color: [0.2, 0.6, 1.0, 1.0],
        width: 0.12,
        world_width: true,
        depth_test: false,
        ..Default::default()
    });
    // A dashed screen line across the top (CSS pixels, y down).
    scene.effects.lines.push(Lines {
        points: vec![Vec3::new(80.0, 40.0, 0.0), Vec3::new(1200.0, 40.0, 0.0)],
        color: [1.0, 1.0, 1.0, 1.0],
        width: 3.0,
        screen: true,
        dashed: Some((24.0, 12.0)),
        ..Default::default()
    });
}

fn points_group(scene: &mut RenderScene) {
    let n = 1500;
    let golden = PI * (3.0 - 5f32.sqrt());
    let mut positions = Vec::with_capacity(n);
    let mut colors = Vec::with_capacity(n);
    for k in 0..n {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * k as f32;
        positions.push(
            POINTS + Vec3::new(r * a.cos(), y, r * a.sin()) * 1.3 + Vec3::new(-1.2, 1.5, 0.0),
        );
        let t = (y + 1.0) * 0.5;
        colors.push([0.2 + 0.8 * t, 0.4, 1.0 - t, 1.0]);
    }
    scene.effects.points.push(Points {
        positions,
        colors,
        size: 0.05,
        size_attenuation: true,
        ..Default::default()
    });
    scene.effects.points.push(Points {
        positions: (0..12)
            .flat_map(|i| {
                (0..12).map(move |j| {
                    POINTS + Vec3::new(1.0 + i as f32 * 0.22, 0.05, -1.2 + j as f32 * 0.22)
                })
            })
            .collect(),
        color: [1.0, 0.85, 0.3, 1.0],
        size: 5.0,
        size_attenuation: false,
        ..Default::default()
    });
}

fn wire_group(scene: &mut RenderScene) {
    let at = |x: f32, y: f32, z: f32| Mat4::from_translation(WIRE + Vec3::new(x, y, z));
    let sphere = scene.add_mesh(shapes::sphere(24, 16));
    let solid = scene.add_standard_material(colour(0.8, 0.3, 0.2));
    let wire = scene.add_standard_material(StandardMaterial {
        wireframe: 1,
        ..colour(0.2, 0.9, 1.0)
    });
    scene.add_instance(
        sphere,
        solid,
        at(-2.6, 0.8, 0.0) * Mat4::from_scale(Vec3::splat(1.5)),
    );
    scene.add_instance(
        sphere,
        wire,
        at(-0.9, 0.8, 0.0) * Mat4::from_scale(Vec3::splat(1.5)),
    );
    put(
        scene,
        primitives::torus(0.6, 0.22, 12, 36, TAU),
        StandardMaterial {
            wireframe: 1,
            emissive: Vec3::new(0.6, 0.2, 0.0),
            ..colour(1.0, 0.6, 0.1)
        },
        at(0.9, 0.9, 0.0) * Mat4::from_rotation_x(-0.8),
    );
    put(
        scene,
        terrain_patch(16, 2.2),
        StandardMaterial {
            wireframe: 1,
            ..colour(0.5, 1.0, 0.4)
        },
        at(2.9, 0.5, 0.3),
    );
}

fn debug_group(scene: &mut RenderScene) {
    let at = |p: Vec3| DEBUG + p;
    let ball = at(Vec3::new(-1.5, 0.6, 0.0));
    put(
        scene,
        shapes::sphere(32, 24),
        StandardMaterial {
            emissive: Vec3::new(1.0, 0.5, 0.15),
            emissiveIntensity: 4.0,
            ..colour(0.1, 0.1, 0.1)
        },
        Mat4::from_translation(ball) * Mat4::from_scale(Vec3::splat(1.2)),
    );
    put(
        scene,
        shapes::cuboid(Vec3::new(2.0, 1.6, 0.2)),
        colour(0.6, 0.6, 0.65),
        Mat4::from_translation(at(Vec3::new(1.6, 0.8, 0.8))),
    );
    // A strong bloom round the glowing sphere: the debug lines over it must
    // stay crisp, which a weak bloom would not show.
    scene.look.post.bloom = Some(Bloom {
        intensity: 0.8,
        ..Default::default()
    });
    let green = [0.3, 1.0, 0.4, 1.0];
    scene.effects.lines.push(debug::segments(
        debug::box_edges(Mat4::from_translation(ball), Vec3::splat(0.65)),
        green,
        2.0,
    ));
    scene.effects.lines.push(debug::segments(
        debug::sphere(ball, 0.62, Quat::IDENTITY),
        [1.0, 1.0, 0.3, 1.0],
        1.0,
    ));
    // Behind the wall: debug draw shows through.
    scene.effects.lines.push(debug::segments(
        debug::box_edges(
            Mat4::from_translation(at(Vec3::new(1.6, 0.5, -0.4))),
            Vec3::splat(0.4),
        ),
        [1.0, 0.3, 0.9, 1.0],
        2.0,
    ));
    let foot = at(Vec3::new(0.0, 0.05, 1.5));
    scene.effects.lines.push(debug::segments(
        debug::arrow(foot, foot + Vec3::new(-0.5, 0.75, 0.45) * 1.8, 0.3),
        [1.0, 0.6, 0.1, 1.0],
        2.0,
    ));
    for l in debug::axes(
        Mat4::from_translation(at(Vec3::new(-3.0, 0.02, 1.0))),
        1.0,
        3.0,
    ) {
        scene.effects.lines.push(l);
    }
    scene.effects.points.push(Points {
        positions: vec![ball],
        color: [1.0, 1.0, 1.0, 1.0],
        size: 8.0,
        size_attenuation: false,
        depth_test: false,
        layer: LineLayer::Overlay,
        ..Default::default()
    });
}
