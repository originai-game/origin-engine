//! `geometry-machine`: a two-stage reduction from og.procgen.machine, its
//! shafts in bearings between two bolted plates, sliding a rack to and fro.

use crate::registry::GfxScene;
use crate::stage::{kit, light};
use glam::{Mat4, Vec2, Vec3};
use og_api::wire;
use og_render::{Camera, MeshHandle, Projection, RenderScene, StandardMaterial};
use std::sync::OnceLock;

/// How large the machine stands.
const SCALE: f32 = 6.0;

/// What moves: each rotor's or slider's place, the turn or slide shaft 0
/// gives it and its instances.
static MOVERS: OnceLock<Vec<(Vec3, Move, std::ops::Range<usize>)>> = OnceLock::new();
/// How far shaft 0 turns either way.
static REACH: OnceLock<f32> = OnceLock::new();

enum Move {
    Turn(f32),
    Slide(Vec3),
}

/// The machine, `k` times as large.
pub(super) fn desc(k: f64) -> wire::MachineDesc {
    let gear = |shaft, at, teeth| wire::MachineGear {
        shaft,
        at: at * k,
        width: 0.02 * k,
        teeth,
        module: 0.004 * k,
        pressure: 20.0,
    };
    let plate = |at| wire::MachinePlate {
        at: at * k,
        thickness: 0.008 * k,
        outline: [(-0.06, -0.12), (0.27, -0.12), (0.27, 0.12), (-0.06, 0.12)]
            .map(|(x, y)| Vec2::new(x, y) * k as f32)
            .to_vec(),
    };
    let bolts = [
        (-0.045, -0.105),
        (0.255, -0.105),
        (0.255, 0.105),
        (-0.045, 0.105),
    ];
    wire::MachineDesc {
        shafts: (0..3)
            .map(|i| wire::MachineShaft {
                radius: 0.008 * k,
                from: if i == 0 { -0.05 } else { -0.008 } * k,
                to: if i == 2 { 0.13 } else { 0.088 } * k,
                at: None,
            })
            .collect(),
        gears: vec![
            gear(0, 0.025, 20),
            gear(1, 0.025, 44),
            gear(1, 0.055, 18),
            gear(2, 0.055, 36),
        ],
        meshes: vec![
            wire::MachineMesh {
                a: 0,
                b: 1,
                angle: 12.0,
            },
            wire::MachineMesh {
                a: 2,
                b: 3,
                angle: -15.0,
            },
        ],
        racks: vec![wire::MachineRack {
            gear: 3,
            angle: -90.0,
            min: -0.05 * k,
            max: 0.05 * k,
            back: 0.006 * k,
            guide: Some(wire::MachineGuide {
                plate: 0,
                wall: 0.004 * k,
                length: 0.07 * k,
            }),
        }],
        bearings: (0..3)
            .flat_map(|shaft| {
                [0.0, 0.08].map(|at| wire::MachineBearing {
                    shaft,
                    at: at * k,
                    width: 0.01 * k,
                    outer: 0.018 * k,
                })
            })
            .collect(),
        plates: vec![plate(0.0), plate(0.08)],
        bolts: bolts
            .map(|(x, y)| wire::MachineBolt {
                at: Vec2::new(x, y) * k as f32,
                radius: 0.004 * k,
                plates: vec![0, 1],
            })
            .to_vec(),
        fit: 0.0002 * k,
        backlash: 0.0001 * k,
    }
}

fn place() -> Mat4 {
    Mat4::from_translation(Vec3::new(-0.6, 0.75, 0.0)) * Mat4::from_scale(Vec3::splat(SCALE))
}

pub(super) fn machine(g: &mut GfxScene) -> Result<(), String> {
    let m = og_generation::og_procgen_machine(Some(&wire::encode_value(&desc(1.0))))?;
    let mut scene = RenderScene::new();
    let mut metal = |color: [f32; 3], roughness, opacity| {
        scene.add_standard_material(StandardMaterial {
            color: Vec3::from(color),
            metalness: 1.0,
            roughness,
            opacity,
            ..Default::default()
        })
    };
    let steel = metal([0.62, 0.63, 0.65], 0.28, 1.0);
    let brass = metal([0.86, 0.62, 0.27], 0.32, 1.0);
    let dark = metal([0.2, 0.22, 0.25], 0.45, 1.0);
    let mesh = |scene: &mut RenderScene, p: &wire::MachinePart| -> MeshHandle {
        scene.add_mesh(super::shapes::from_geom(og_shape::generators::Mesh {
            positions: p.mesh.positions.as_chunks::<3>().0.to_vec(),
            normals: p.mesh.normals.as_chunks::<3>().0.to_vec(),
            uvs: p.mesh.uvs.as_chunks::<2>().0.to_vec(),
            indices: p.mesh.indices.clone(),
            ..Default::default()
        }))
    };
    let mut movers = Vec::new();
    let rotors = (m.rotors.iter()).map(|r| (r.position, Move::Turn(r.speed as f32), &r.parts));
    let sliders =
        (m.sliders.iter()).map(|s| (s.position, Move::Slide(s.axis * s.speed as f32), &s.parts));
    for (at, way, parts) in rotors.chain(sliders) {
        let first = scene.objects.instances.len();
        for p in parts {
            let look = if p.label == "gear" { brass } else { steel };
            let h = mesh(&mut scene, p);
            scene.add_instance(h, look, place() * Mat4::from_translation(at));
        }
        movers.push((at, way, first..scene.objects.instances.len()));
    }
    let _ = REACH.set((m.sliders[0].max / m.sliders[0].speed).abs() as f32);
    for p in &m.frame {
        let look = if p.label == "plate" { dark } else { steel };
        // The front plate stays off, to show the gears and its bearings.
        let mut p = p.clone();
        if p.label == "plate" {
            let at = &p.mesh.positions;
            p.mesh.indices = (p.mesh.indices.as_chunks::<3>().0.iter())
                .filter(|t| at[t[0] as usize * 3 + 2] < 0.04)
                .flatten()
                .copied()
                .collect();
        }
        let h = mesh(&mut scene, &p);
        scene.add_instance(h, look, place());
    }
    let _ = MOVERS.set(movers);
    let floor = kit::surface_tinted(&mut scene, "stone", [0.8, 0.8, 0.8]);
    let slab = scene.add_mesh(kit::slab(Vec2::splat(-6.0), Vec2::splat(6.0), 0.0, 1.0));
    scene.add_instance(slab, floor, Mat4::IDENTITY);
    light::physical_light_under(&mut scene, Vec3::new(0.45, 0.7, 0.75));
    scene.frame.camera = Camera {
        position: Vec3::new(-0.7, 1.5, 3.1),
        target: Vec3::new(0.02, 0.78, 0.2),
        projection: Projection::Perspective {
            fov_y_degrees: 38.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    g.update = Some(|scene, tick| {
        let reach = *REACH.get().unwrap_or(&1.0);
        let angle = reach * (tick as f32 * 0.02 / reach).sin();
        for (at, way, range) in MOVERS.get().into_iter().flatten() {
            let moved = match way {
                Move::Turn(speed) => Mat4::from_rotation_z(angle * speed),
                Move::Slide(way) => Mat4::from_translation(*way * angle),
            };
            for i in range.clone() {
                scene.objects.instances[i].transform =
                    place() * Mat4::from_translation(*at) * moved;
            }
        }
    });
    Ok(())
}
