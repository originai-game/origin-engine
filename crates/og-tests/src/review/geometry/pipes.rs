//! `geometry-pipes`: six runs of og.procgen.pipes between two machines and
//! the walls of a plant room, along a lane under its beams. `@moved` moves
//! a machine and lays anew only what that touches.

use crate::registry::{GfxScene, Variant};
use crate::stage::{kit, light};
use glam::{Mat4, Vec2, Vec3};
use og_api::wire::{self, PipeObstacle, PipePort, PipeRun, PipesDesc, PipesResult};
use og_render::{Camera, Projection, RenderScene, StandardMaterial};

pub(super) const VARIANTS: &[Variant] = &[
    Variant::look("moved", |g| build(g, 0.9)),
    Variant::look("near", |g| {
        g.scene.frame.camera.position = Vec3::new(3.4, 2.1, 4.9);
        g.scene.frame.camera.target = Vec3::new(1.3, 2.5, 1.6);
        Ok(())
    }),
];

fn solid(min: [f32; 3], max: [f32; 3], clear: f64, holds: bool) -> PipeObstacle {
    let (min, max) = (Vec3::from(min), Vec3::from(max));
    PipeObstacle {
        position: (min + max) / 2.0,
        size: max - min,
        clear,
        holds,
        ..PipeObstacle::default()
    }
}

/// The room with its second machine `aside` along x.
fn desc(aside: f32) -> PipesDesc {
    let port = |at: [f32; 3], out| PipePort { at: at.into(), out };
    let run = |from, to, radius, bend, spacing| PipeRun {
        from,
        to,
        radius,
        bend,
        clear: 0.04,
        spacing,
        way: Vec::new(),
    };
    let (up, east, south) = (Vec3::Y, Vec3::X, Vec3::Z);
    let x = 5.4 + aside;
    let mut obstacles = vec![
        solid([0.0, -0.2, 0.0], [8.0, 0.0, 6.0], 0.0, true),
        solid([-0.2, 0.0, -0.2], [0.0, 4.0, 6.0], 0.0, true),
        solid([0.0, 0.0, -0.2], [8.0, 4.0, 0.0], 0.0, true),
        solid([0.9, 0.0, 2.0], [2.3, 1.5, 3.6], 0.6, false),
        solid([x - 0.7, 0.0, 2.2], [x + 0.7, 1.1, 3.6], 0.6, false),
    ];
    obstacles.extend(
        [0.7f32, 2.1, 3.5, 4.9, 6.3, 7.7]
            .map(|x| solid([x, 3.55, 0.0], [x + 0.16, 3.8, 6.0], 0.0, true)),
    );
    obstacles
        .extend([2.24f32, 3.04].map(|z| solid([0.0, 3.55, z], [8.0, 3.8, z + 0.16], 0.0, true)));
    PipesDesc {
        min: Vec3::ZERO,
        max: Vec3::new(8.0, 3.5, 6.0),
        reach: 1.4,
        turn: 0.6,
        lanes: vec![wire::PipeLane {
            min: Vec3::new(0.0, 2.6, 0.4),
            max: Vec3::new(8.0, 3.4, 2.4),
            cost: 0.4,
        }],
        obstacles,
        runs: vec![
            run(
                port([1.3, 1.5, 2.5], up),
                port([x - 0.3, 1.1, 2.7], up),
                0.1,
                0.25,
                2.2,
            ),
            run(
                port([1.8, 1.5, 2.5], up),
                port([x + 0.3, 1.1, 2.7], up),
                0.06,
                0.18,
                2.2,
            ),
            run(
                port([1.3, 1.5, 3.1], up),
                port([0.0, 1.2, 0.8], east),
                0.05,
                0.15,
                2.2,
            ),
            run(
                port([1.8, 1.5, 3.1], up),
                port([3.2, 0.9, 0.0], south),
                0.05,
                0.15,
                2.2,
            ),
            run(
                port([x, 1.1, 3.2], up),
                port([4.2, 0.9, 0.0], south),
                0.04,
                0.12,
                2.8,
            ),
            run(
                port([0.0, 2.9, 5.0], east),
                port([7.2, 1.6, 0.0], south),
                0.02,
                0.12,
                1.6,
            ),
        ],
        ..PipesDesc::default()
    }
}

fn lay(d: &PipesDesc) -> Result<PipesResult, String> {
    og_generation::og_procgen_pipes(Some(&wire::encode_value(d)))
}

pub(super) fn pipes(g: &mut GfxScene) -> Result<(), String> {
    build(g, 0.0)
}

fn build(g: &mut GfxScene, aside: f32) -> Result<(), String> {
    let mut d = desc(0.0);
    let mut laid = lay(&d)?;
    if aside != 0.0 {
        d = desc(aside);
        for (run, r) in d.runs.iter_mut().zip(laid.runs) {
            run.way = r.way;
        }
        laid = lay(&d)?;
        let kept: Vec<bool> = laid.runs.iter().map(|r| r.kept).collect();
        if kept != [false, false, true, true, false, true] {
            return Err(format!(
                "only the machine's own runs are laid anew, not {kept:?}"
            ));
        }
    }
    let mut scene = RenderScene::new();
    let floor = kit::surface_tinted(&mut scene, "stone", [0.7, 0.7, 0.72]);
    let wall = kit::plaster(&mut scene, [0.62, 0.63, 0.6]);
    let mut paint = |color: [f32; 3], metalness, roughness| {
        scene.add_standard_material(StandardMaterial {
            color: Vec3::from(color),
            metalness,
            roughness,
            ..Default::default()
        })
    };
    let machine = paint([0.09, 0.2, 0.17], 0.0, 0.45);
    let beam = paint([0.24, 0.25, 0.27], 1.0, 0.5);
    let rod = paint([0.5, 0.51, 0.53], 1.0, 0.4);
    let looks = [
        paint([0.6, 0.61, 0.63], 1.0, 0.35),
        paint([0.72, 0.42, 0.25], 1.0, 0.35),
        paint([0.05, 0.16, 0.42], 0.0, 0.4),
        paint([0.55, 0.06, 0.04], 0.0, 0.4),
        paint([0.7, 0.48, 0.04], 0.0, 0.4),
        paint([0.02, 0.02, 0.02], 0.0, 0.6),
    ];
    for (i, o) in d.obstacles.iter().enumerate() {
        let look = match i {
            0 => floor,
            1 | 2 => wall,
            3 | 4 => machine,
            _ => beam,
        };
        let h = scene.add_mesh(kit::block(
            o.position - o.size / 2.0,
            o.position + o.size / 2.0,
            2.0,
        ));
        scene.add_instance(h, look, Mat4::IDENTITY);
    }
    for (r, look) in laid.runs.iter().zip(looks) {
        for p in &r.parts {
            let h = scene.add_mesh(super::shapes::from_geom(og_shape::generators::Mesh {
                positions: p.mesh.positions.as_chunks::<3>().0.to_vec(),
                normals: p.mesh.normals.as_chunks::<3>().0.to_vec(),
                uvs: p.mesh.uvs.as_chunks::<2>().0.to_vec(),
                indices: p.mesh.indices.clone(),
                ..Default::default()
            }));
            let look = if p.label == "pipe" { look } else { rod };
            scene.add_instance(h, look, Mat4::IDENTITY);
        }
    }
    let ground = scene.add_mesh(kit::slab(Vec2::splat(-20.0), Vec2::splat(28.0), -0.2, 2.0));
    scene.add_instance(ground, floor, Mat4::IDENTITY);
    light::physical_light_under(&mut scene, Vec3::new(0.45, 0.75, 0.7));
    scene.frame.camera = Camera {
        position: Vec3::new(6.6, 3.3, 9.6),
        target: Vec3::new(3.7, 1.75, 1.6),
        projection: Projection::Perspective {
            fov_y_degrees: 42.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
