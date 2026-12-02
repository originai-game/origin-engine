//! `sim-bodies`: cloth and soft volumes simulated on the GPU from their
//! rest shapes (og-render's `VisualBody`, og-physics' SIMULATION_VISUAL),
//! the host handing in only those and the scene's colliders.

use super::stage::{cloth_material, daylight, next_tick};
use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Camera, Material, MeshData, RenderScene, SceneCollider, SimulationSurface, StandardMaterial,
    Vertex, VisualBody, shapes,
};
use std::sync::Arc;

/// The ticks the courtyard runs before its frame.
const TICKS: u32 = 90;

/// A `columns` x `rows` grid hanging from `origin` along `right` and down
/// `down`, `spacing` apart, with uvs over it: a cloth's rest shape.
fn grid(columns: u32, rows: u32, spacing: f32, origin: Vec3, right: Vec3, down: Vec3) -> MeshData {
    let mut vertices = Vec::new();
    for y in 0..rows {
        for x in 0..columns {
            vertices.push(Vertex {
                position: (origin + right * (x as f32 * spacing) + down * (y as f32 * spacing))
                    .to_array(),
                uv: [
                    x as f32 / (columns - 1) as f32,
                    y as f32 / (rows - 1) as f32,
                ],
                ..Default::default()
            });
        }
    }
    let mut indices = Vec::new();
    for y in 0..rows - 1 {
        for x in 0..columns - 1 {
            let i = y * columns + x;
            indices.extend([i, i + columns, i + 1, i + 1, i + columns, i + columns + 1]);
        }
    }
    MeshData { vertices, indices }
}

/// A welded icosphere of `radius` at `centre`, divided `detail` times,
/// wound outwards: a soft volume's rest shape.
fn icosphere(detail: u32, radius: f32, centre: Vec3) -> MeshData {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..detail {
        let mut cache = std::collections::BTreeMap::new();
        let mut mid = |points: &mut Vec<Vec3>, a: u32, b: u32| -> u32 {
            *cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
                points.push(((points[a as usize] + points[b as usize]) * 0.5).normalize());
                points.len() as u32 - 1
            })
        };
        tris = tris
            .iter()
            .flat_map(|&[a, b, c]| {
                let (ab, bc, ca) = (
                    mid(&mut points, a, b),
                    mid(&mut points, b, c),
                    mid(&mut points, c, a),
                );
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    MeshData {
        vertices: points
            .iter()
            .map(|p| Vertex {
                position: (centre + *p * radius).to_array(),
                uv: [p.x * 0.5 + 0.5, p.y * 0.5 + 0.5],
                ..Default::default()
            })
            .collect(),
        indices: tris.into_iter().flatten().collect(),
    }
}

/// Adds a body: its rest mesh as a simulation surface made visual.
fn body(
    scene: &mut RenderScene,
    mesh: MeshData,
    kind: SimulationSurface,
    body: VisualBody,
    material: og_render::MaterialHandle,
) {
    let handle = scene.add_mesh(MeshData::default());
    assert!(scene.set_simulation_surface(handle, mesh, kind));
    assert!(scene.set_visual_body(handle, Some(Arc::new(body))));
    scene.add_instance(handle, material, Mat4::IDENTITY);
}

/// `sim-bodies`: visual bodies on the GPU meeting the scene's colliders
/// (a plane, boxes, a sphere), after [`TICKS`] ticks one a frame: cloth
/// (`SimulationSurface::Cloth`), pinned and in a gusting wind, and soft
/// volumes (`SimulationSurface::SoftBody`) with pressure and volume
/// stiffness. On the left three banners hung from a beam on two posts
/// stream in the wind (the right one on curtain rings); in front a linen
/// sheet dropped on a brass ball drapes over it onto the flagstones; on
/// the right a green jelly sags on its plinth and a pink water balloon
/// hangs from a hook on a cord. Each body's rest shape is what the tick
/// would carry (a flat banner, a flat sheet in the air, round volumes);
/// everything else is the GPU's.
pub(super) fn sim_bodies(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = daylight();
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 2.1, 6.4),
        target: Vec3::new(0.0, 1.15, 0.0),
        ..Default::default()
    };
    // Flagstones, a beam on two posts, a plinth, a ball and a hook arm.
    let stone = scene.add_material(Material {
        base_color: [0.56, 0.52, 0.47, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    let wood = scene.add_material(Material {
        base_color: [0.33, 0.22, 0.14, 1.0],
        roughness: 0.7,
        ..Default::default()
    });
    let brass = scene.add_material(Material {
        base_color: [0.78, 0.6, 0.3, 1.0],
        metallic: 1.0,
        roughness: 0.35,
        ..Default::default()
    });
    let rope = scene.add_material(Material {
        base_color: [0.32, 0.26, 0.2, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    let ground = scene.add_mesh(shapes::plane(30.0, 10.0));
    scene.add_instance(ground, stone, Mat4::IDENTITY);
    scene.world.colliders.push(SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    });
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let solid_box = |scene: &mut RenderScene, at: Vec3, size: Vec3, material| {
        let transform = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at);
        scene.add_instance(cube, material, transform);
        scene.world.colliders.push(SceneCollider::Box {
            transform,
            half_extents: Vec3::splat(0.5),
        });
    };
    // The beam the banners hang from, on its posts (left of centre).
    let beam_y = 2.9;
    solid_box(
        &mut scene,
        Vec3::new(-1.6, beam_y + 0.06, -0.6),
        Vec3::new(3.4, 0.12, 0.12),
        wood,
    );
    for x in [-3.2, 0.0] {
        solid_box(
            &mut scene,
            Vec3::new(x, beam_y * 0.5, -0.6),
            Vec3::new(0.12, beam_y, 0.12),
            wood,
        );
    }
    // The plinth the jelly sits on, and the ball the sheet falls on.
    solid_box(
        &mut scene,
        Vec3::new(1.55, 0.35, 0.6),
        Vec3::new(0.9, 0.7, 0.9),
        stone,
    );
    let ball = scene.add_mesh(shapes::sphere(32, 20));
    let (ball_at, ball_r) = (Vec3::new(-0.9, 0.42, 1.3), 0.42);
    scene.add_instance(
        ball,
        brass,
        Mat4::from_scale_rotation_translation(Vec3::splat(ball_r * 2.0), Quat::IDENTITY, ball_at),
    );
    scene.world.colliders.push(SceneCollider::Sphere {
        center: ball_at,
        radius: ball_r,
    });
    // The hook's arm over the balloon.
    solid_box(
        &mut scene,
        Vec3::new(2.85, 1.5, -0.4),
        Vec3::new(0.1, 3.0, 0.1),
        wood,
    );
    solid_box(
        &mut scene,
        Vec3::new(2.55, 2.95, -0.4),
        Vec3::new(0.7, 0.08, 0.08),
        wood,
    );

    let cloth = |pinned: Vec<u32>, wind: Vec3| VisualBody {
        pinned: pinned.into(),
        substeps: 16,
        keep: 0.985,
        wind,
        gust: 0.7,
        radius: 0.03,
        friction: 0.4,
        stiffness: 1.0,
        bending: 0.2,
        ..VisualBody::default()
    };
    // Three banners, 27 x 43 points 4 cm apart, from the beam's front.
    let (columns, rows, spacing) = (27u32, 43u32, 0.04);
    for (k, color) in [
        Vec3::new(0.62, 0.06, 0.07),
        Vec3::new(0.08, 0.16, 0.45),
        Vec3::new(0.72, 0.5, 0.12),
    ]
    .into_iter()
    .enumerate()
    {
        let x = -3.0 + k as f32 * 1.12;
        let mesh = grid(
            columns,
            rows,
            spacing,
            Vec3::new(x, beam_y, -0.5),
            Vec3::X,
            -Vec3::Y,
        );
        let mut pinned: Vec<u32> = (0..columns).collect();
        if k == 2 {
            // Curtain rings: every eighth point of the top row.
            pinned.retain(|x| x % 8 == 0 || x + 1 == columns);
        }
        let material = cloth_material(&mut scene, color, 0.5);
        body(
            &mut scene,
            mesh,
            SimulationSurface::Cloth { columns, rows },
            VisualBody {
                bending: 0.04,
                ..cloth(pinned, Vec3::new(6.5, 0.0, 2.0))
            },
            material,
        );
    }
    // A sheet 24 x 24 points 6 cm apart, flat in the air over the ball.
    let n = 24;
    let sheet = grid(
        n,
        n,
        0.06,
        Vec3::new(-0.9 - 0.69, 1.25, 1.3 - 0.69),
        Vec3::X,
        Vec3::Z,
    );
    let linen = cloth_material(&mut scene, Vec3::new(0.86, 0.84, 0.78), 0.3);
    body(
        &mut scene,
        sheet,
        SimulationSurface::Cloth {
            columns: n,
            rows: n,
        },
        VisualBody {
            thickness: 0.05,
            ..cloth(Vec::new(), Vec3::ZERO)
        },
        linen,
    );
    // The jelly on its plinth.
    let jelly = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.25, 0.72, 0.3),
        roughness: 0.18,
        clearcoat: 0.6,
        side: 2,
        ..Default::default()
    });
    let soft = |pinned: Vec<u32>, stiffness: f32| VisualBody {
        pinned: pinned.into(),
        substeps: 32,
        keep: 0.995,
        radius: 0.02,
        friction: 0.3,
        stiffness,
        pressure: 1.0,
        volume_stiffness: 1.0,
        ..VisualBody::default()
    };
    body(
        &mut scene,
        icosphere(3, 0.36, Vec3::new(1.55, 0.7 + 0.36 + 0.03, 0.6)),
        SimulationSurface::SoftBody,
        soft(Vec::new(), 0.25),
        jelly,
    );
    // The balloon on a cord from the hook: its top pinned to the cord.
    let (cord_top, cord_end) = (2.91, 2.36);
    scene.add_instance(
        cube,
        rope,
        Mat4::from_scale_rotation_translation(
            Vec3::new(0.014, cord_top - cord_end + 0.02, 0.014),
            Quat::IDENTITY,
            Vec3::new(2.3, (cord_top + cord_end) * 0.5, -0.4),
        ),
    );
    let balloon = icosphere(3, 0.26, Vec3::new(2.3, cord_end - 0.26, -0.4));
    let top = balloon
        .vertices
        .iter()
        .fold(f32::MIN, |m, v| m.max(v.position[1]));
    let pins: Vec<u32> = (0..balloon.vertices.len() as u32)
        .filter(|&i| balloon.vertices[i as usize].position[1] >= top - 0.03)
        .collect();
    let rubber = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.85, 0.2, 0.42),
        roughness: 0.3,
        clearcoat: 0.8,
        side: 2,
        ..Default::default()
    });
    body(
        &mut scene,
        balloon,
        SimulationSurface::SoftBody,
        soft(pins, 0.6),
        rubber,
    );
    g.scene = scene;
    g.frames = TICKS;
    g.update = Some(next_tick);
    Ok(())
}
