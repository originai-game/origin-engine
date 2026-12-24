//! `geometry-shapes`: og-shape's generators and the renderer's
//! procedural primitives.

use super::mesh::{colour, terrain_patch};
use crate::registry::GfxScene;
use crate::stage::mesh::put;
use glam::{Mat4, Vec3};
use og_render::geometry::primitives;
use og_render::{Camera, MeshData, RenderScene, StandardMaterial, shapes};
use std::f32::consts::{PI, TAU};

/// An og-shape mesh as the renderer holds one (as og-runtime converts it).
pub(super) fn from_geom(m: og_shape::generators::Mesh) -> MeshData {
    let vertices = (0..m.positions.len())
        .map(|i| og_render::Vertex {
            position: m.positions[i],
            normal: m.normals[i],
            uv: m.uvs[i],
            color: m.colors.get(i).copied().unwrap_or([1.0; 4]),
            tangent: [0.0; 4],
        })
        .collect();
    MeshData {
        vertices,
        indices: m.indices,
    }
}

fn to_geom(m: &MeshData) -> og_shape::generators::Mesh {
    og_shape::generators::Mesh {
        positions: m.vertices.iter().map(|v| v.position).collect(),
        normals: m.vertices.iter().map(|v| v.normal).collect(),
        uvs: m.vertices.iter().map(|v| v.uv).collect(),
        colors: Vec::new(),
        tangents: m.vertices.iter().map(|v| v.tangent).collect(),
        indices: m.indices.clone(),
    }
}

/// A gear of `teeth` trapezoid teeth with a round hole, as an og.Shape
/// flattens one.
fn gear_shape(teeth: usize) -> og_shape::generators::ShapePoints {
    use glam::DVec2;
    use og_core::math::double::{TAU, sin_cos};
    let mut points = Vec::new();
    for i in 0..teeth {
        for (f, r) in [(0.0, 0.62), (0.18, 0.8), (0.42, 0.8), (0.6, 0.62)] {
            let (s, c) = sin_cos((i as f64 + f) / teeth as f64 * TAU);
            points.push(DVec2::new(r * c, r * s));
        }
    }
    let hole = |cx: f64, cy: f64, r: f64, n: usize| -> Vec<DVec2> {
        (0..n)
            .map(|k| {
                let (s, c) = sin_cos(-(k as f64) / n as f64 * TAU);
                DVec2::new(cx + r * c, cy + r * s)
            })
            .collect()
    };
    og_shape::generators::ShapePoints {
        points,
        holes: vec![
            hole(0.0, 0.0, 0.16, 24),
            hole(0.36, 0.0, 0.07, 12),
            hole(-0.36, 0.0, 0.07, 12),
        ],
    }
}

/// A sphere as a lathe of a half circle (closed exactly, for CSG).
fn ball(r: f64, segments: u32, rows: u32) -> og_shape::generators::Mesh {
    use og_core::math::double::{PI, sin_cos};
    let points = (0..=rows)
        .map(|j| {
            let (s, c) = sin_cos(j as f64 / rows as f64 * PI);
            let x = if j == 0 || j == rows { 0.0 } else { r * s };
            glam::DVec2::new(x, -r * c)
        })
        .collect();
    og_shape::generators::lathe(&og_shape::generators::Lathe {
        points,
        segments,
        ..Default::default()
    })
}

/// A die: a unit cube with its 21 pips subtracted, one sphere at a time;
/// the spheres are black, so the pits they leave are.
fn dice() -> og_shape::generators::Mesh {
    use glam::DVec3;
    let mut body = to_geom(&shapes::cuboid(Vec3::ONE));
    let mut pip = ball(0.11, 20, 10);
    pip.colors = vec![[0.05, 0.05, 0.06, 1.0]; pip.positions.len()];
    let s = 0.25;
    // Pips on a face: (u, v) in the face's plane, by count.
    let layout = |n: usize| -> Vec<(f64, f64)> {
        match n {
            1 => vec![(0.0, 0.0)],
            2 => vec![(-s, -s), (s, s)],
            3 => vec![(-s, -s), (0.0, 0.0), (s, s)],
            4 => vec![(-s, -s), (s, -s), (-s, s), (s, s)],
            5 => vec![(-s, -s), (s, -s), (0.0, 0.0), (-s, s), (s, s)],
            _ => vec![(-s, -s), (-s, 0.0), (-s, s), (s, -s), (s, 0.0), (s, s)],
        }
    };
    // Each face: its outward normal, its u and v axes, its count (opposite faces sum to 7).
    let faces = [
        (DVec3::Z, DVec3::X, DVec3::Y, 1),
        (DVec3::NEG_Z, DVec3::X, DVec3::Y, 6),
        (DVec3::X, DVec3::Z, DVec3::Y, 3),
        (DVec3::NEG_X, DVec3::Z, DVec3::Y, 4),
        (DVec3::Y, DVec3::X, DVec3::Z, 2),
        (DVec3::NEG_Y, DVec3::X, DVec3::Z, 5),
    ];
    for (n, u, v, count) in faces {
        for (a, b) in layout(count) {
            let at = og_shape::generators::Placement {
                position: n * 0.54 + u * a + v * b,
                ..Default::default()
            };
            body = og_shape::boolean::csg(
                &body,
                og_shape::generators::Placement::default(),
                &pip,
                at,
                og_shape::boolean::CsgOp::Subtract,
            )
            .expect("a pip");
        }
    }
    body
}

/// A ribbed horn: a ten-lobed section swept along a curve, tapering from 1
/// to 0.08 and twisting a turn and a half.
fn horn() -> og_shape::generators::Mesh {
    use glam::{DVec2, DVec3};
    use og_core::math::double::{TAU, sin_cos};
    let section: Vec<DVec2> = (0..40)
        .map(|k| {
            let (s, c) = sin_cos(k as f64 / 40.0 * TAU);
            let r = 0.22 * (1.0 + 0.12 * sin_cos(k as f64 / 40.0 * TAU * 10.0).1);
            DVec2::new(r * c, r * s)
        })
        .collect();
    // A quadratic Bézier rising and curling to the right.
    let (p0, p1, p2) = (
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(-0.1, 1.5, 0.0),
        DVec3::new(0.9, 1.9, 0.3),
    );
    let sample = move |t: f64| {
        let k = 1.0 - t;
        let p = p0 * (k * k) + p1 * (2.0 * k * t) + p2 * (t * t);
        let d = (p1 - p0) * (2.0 * k) + (p2 - p1) * (2.0 * t);
        (p, d.normalize())
    };
    og_shape::generators::sweep(
        &og_shape::generators::Sweep {
            section,
            steps: 64,
            scale: vec![
                og_shape::generators::Key { t: 0.0, value: 1.0 },
                og_shape::generators::Key {
                    t: 1.0,
                    value: 0.08,
                },
            ],
            twist: vec![
                og_shape::generators::Key { t: 0.0, value: 0.0 },
                og_shape::generators::Key { t: 1.0, value: 3.0 },
            ],
            caps: true,
        },
        &og_shape::generators::extrude::ExtrudePath {
            sample: &sample,
            closed: false,
        },
    )
    .expect("a horn")
}

/// A vase: a profile from the axis at its foot out to a lip, turned.
fn vase() -> og_shape::generators::Mesh {
    use glam::DVec2;
    let profile = [
        (0.0, 0.0),
        (0.3, 0.0),
        (0.34, 0.05),
        (0.42, 0.3),
        (0.46, 0.55),
        (0.4, 0.8),
        (0.26, 1.05),
        (0.2, 1.25),
        (0.24, 1.4),
        (0.3, 1.48),
    ];
    og_shape::generators::lathe(&og_shape::generators::Lathe {
        points: profile.iter().map(|&(x, y)| DVec2::new(x, y)).collect(),
        segments: 48,
        ..Default::default()
    })
}

/// The points of the tube's spline: a rising loop.
fn tube_points() -> Vec<Vec3> {
    (0..7)
        .map(|k| {
            let a = k as f32 / 6.0 * PI * 1.5;
            Vec3::new(a.cos() * 1.2, 0.4 + k as f32 * 0.22, a.sin() * 1.2)
        })
        .collect()
}

/// Procedural geometry on the showroom's stone floor, in the fair light it
/// is reviewed under:
/// - back row, og-shape's generators: an extruded, bevelled gear with three
///   holes standing on edge (left); a lathed vase, double-sided so its
///   mouth shows its inside; a swept horn tapering and twisting along a
///   curve; a die made by CSG, a cube less 21 black spheres (right);
/// - front row, the renderer's primitives (`geometry::primitives`), the
///   three.js set: a tube along a rising spline (left), a cylinder, a cone,
///   a capsule, a torus, a ring and a three-quarter circle (both
///   double-sided), and a height field made from attribute arrays with
///   vertex colours and computed normals (`buffer_geometry`, right).
pub(super) fn shapes(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::showroom::showroom(&mut scene);
    let gear = og_shape::generators::extrude(
        &[gear_shape(14)],
        &og_shape::generators::Extrude {
            depth: 0.22,
            bevel_thickness: 0.05,
            bevel_size: 0.04,
            bevel_segments: 3,
            ..Default::default()
        },
        None,
    );
    let back = |x: f32| Mat4::from_translation(Vec3::new(x, 0.0, -1.2));
    put(
        &mut scene,
        from_geom(gear),
        StandardMaterial {
            metalness: 0.7,
            roughness: 0.35,
            ..colour(0.95, 0.55, 0.15)
        },
        back(-3.0) * Mat4::from_translation(Vec3::Y * 0.88) * Mat4::from_rotation_y(0.35),
    );
    put(
        &mut scene,
        from_geom(vase()),
        StandardMaterial {
            side: 2,
            roughness: 0.25,
            ..colour(0.2, 0.45, 0.85)
        },
        back(-1.0),
    );
    put(
        &mut scene,
        from_geom(horn()),
        colour(0.92, 0.86, 0.72),
        back(0.7),
    );
    put(
        &mut scene,
        from_geom(dice()),
        StandardMaterial {
            roughness: 0.4,
            ..colour(0.95, 0.95, 0.93)
        },
        back(3.1) * Mat4::from_translation(Vec3::Y * 0.5) * Mat4::from_rotation_y(0.6),
    );
    // The primitives, at 0.7 of their size so the back row shows over them.
    let front = |x: f32, lift: f32| {
        Mat4::from_translation(Vec3::new(x, lift * 0.7, 1.6)) * Mat4::from_scale(Vec3::splat(0.7))
    };
    put(
        &mut scene,
        primitives::tube(&tube_points(), 96, 0.14, 12, false),
        StandardMaterial {
            metalness: 0.6,
            roughness: 0.3,
            ..colour(0.95, 0.75, 0.35)
        },
        front(-4.1, 0.0),
    );
    put(
        &mut scene,
        primitives::cylinder(&primitives::Cylinder {
            radius_top: 0.35,
            radius_bottom: 0.5,
            height: 1.2,
            ..Default::default()
        }),
        colour(0.85, 0.3, 0.2),
        front(-2.5, 0.6),
    );
    put(
        &mut scene,
        primitives::cone(0.5, 1.2, 32, 1, false),
        colour(0.95, 0.65, 0.15),
        front(-1.6, 0.6),
    );
    put(
        &mut scene,
        primitives::capsule(0.35, 0.5, 8, 24, 1),
        colour(0.3, 0.75, 0.35),
        front(-0.7, 0.6),
    );
    put(
        &mut scene,
        primitives::torus(0.42, 0.16, 16, 48, TAU),
        colour(0.2, 0.55, 0.9),
        front(0.3, 0.7) * Mat4::from_rotation_x(-0.6),
    );
    let flat = |r: f32, g: f32, b: f32| StandardMaterial {
        side: 2,
        ..colour(r, g, b)
    };
    put(
        &mut scene,
        primitives::ring(0.25, 0.55, 32, 2, 0.0, TAU),
        flat(0.6, 0.3, 0.85),
        front(1.3, 0.6) * Mat4::from_rotation_y(-0.3),
    );
    put(
        &mut scene,
        primitives::circle(0.55, 32, 0.0, PI * 1.5),
        flat(0.9, 0.85, 0.8),
        front(2.3, 0.6) * Mat4::from_rotation_y(-0.3),
    );
    put(
        &mut scene,
        terrain_patch(48, 2.6),
        colour(1.0, 1.0, 1.0),
        front(3.75, 0.8),
    );
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.5, 0.75, 0.45));
    scene.lighting.light.cast_shadows = true;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 3.6, 7.4),
        target: Vec3::new(0.0, 0.6, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
