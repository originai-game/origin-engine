//! Debris and sparks thrown at each kind of solid ground on the GPU as the
//! renderer runs them, and counted where they came to be under it.

use super::{DebrisLayer, DebrisPiece, Target};
use crate::particles::{ColliderMotion, ParticleCollision, ParticleEmitter, SceneCollider, Stand};
use glam::{Mat4, Quat, Vec3};
use std::sync::Arc;

/// The slab every ground is: 16 m square, its top `tilt` radians from level.
const HALF: f32 = 8.0;
const TILT: f32 = 0.2;

fn slab_at() -> Mat4 {
    Mat4::from_rotation_z(TILT)
}

/// A box of `half` as a closed mesh, each side `n` cells square.
fn block(n: u32, half: Vec3) -> SceneCollider {
    let mut faces: Vec<[Vec3; 3]> = Vec::new();
    for side in 0..6 {
        let (k, out) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
        let at = |i: u32, j: u32| {
            let mut p = Vec3::ZERO;
            p[k] = out;
            p[(k + 1) % 3] = (2.0 * i as f32 / n as f32 - 1.0) * out;
            p[(k + 2) % 3] = 2.0 * j as f32 / n as f32 - 1.0;
            p * half
        };
        for (i, j) in (0..n * n).map(|c| (c % n, c / n)) {
            let (a, b) = (at(i, j), at(i + 1, j));
            let (c, d) = (at(i + 1, j + 1), at(i, j + 1));
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    let (nodes, order) = og_core::bvh::build(&faces);
    SceneCollider::TriMesh {
        transform: Mat4::IDENTITY,
        positions: faces.iter().flatten().copied().collect(),
        indices: (0..faces.len() as u32)
            .map(|f| [f * 3, f * 3 + 1, f * 3 + 2])
            .collect(),
        nodes: nodes.into(),
        order: order.into(),
    }
}

/// The grounds: a cliff's mesh, rocks standing at instances, a terrain,
/// and a plank of each shape thinner than what falls on it.
fn grounds() -> Vec<(&'static str, SceneCollider)> {
    let down = |by: f32| slab_at() * Mat4::from_translation(Vec3::Y * -by);
    let hull = |half: Vec3| SceneCollider::Convex {
        transform: Mat4::IDENTITY,
        planes: Vec3::AXES
            .into_iter()
            .flat_map(|n| [n.extend(n.dot(half)), (-n).extend(n.dot(half))])
            .collect(),
    };
    let rock = Vec3::new(0.5, 0.5, 0.5);
    let at: Vec<Mat4> = (0..256)
        .map(|k| {
            Mat4::from_translation(Vec3::new((k % 16) as f32 - 7.5, 0.0, (k / 16) as f32 - 7.5))
        })
        .collect();
    let thick = Vec3::new(HALF, 0.5, HALF);
    let thin = Vec3::new(HALF, 0.02, HALF);
    vec![
        ("cliff", block(48, thick).placed(&down(0.5))),
        ("thin cliff", block(48, thin).placed(&down(0.02))),
        (
            "rocks",
            SceneCollider::Stand {
                transform: down(0.5),
                stand: Arc::new(Stand::new(hull(rock), (-rock, rock), at).unwrap()),
            },
        ),
        ("hull plank", hull(thin).placed(&down(0.02))),
        (
            "box plank",
            SceneCollider::Box {
                transform: down(0.02),
                half_extents: thin,
            },
        ),
        (
            "terrain",
            SceneCollider::HeightField {
                data: crate::TerrainData::flat(glam::Vec2::splat(2.0 * HALF), 25, 25),
                transform: slab_at(),
            },
        ),
    ]
}

/// How far the ground stands over its place at `tick`: it arrives there a
/// tick after what is thrown at it, and from the second second lifts.
fn risen(tick: u64) -> f32 {
    match tick {
        0 => -0.5,
        t => (t.saturating_sub(60) as f32 * 0.01).min(0.3),
    }
}

fn stand(scene: &mut crate::RenderScene, ground: &SceneCollider, tick: u64) {
    let rise = risen(tick);
    scene.world.colliders = vec![ground.placed(&Mat4::from_translation(Vec3::Y * rise))];
    let up = tick.checked_sub(1).map_or(0.0, |was| rise - risen(was));
    scene.world.collider_motion = vec![ColliderMotion {
        collider: 0,
        about: Vec3::Y * rise,
        linear: Vec3::Y * up * scene.frame.tick_rate,
        angular: Vec3::ZERO,
    }];
}

/// Of `points`, how many are more than `slack` under the ground's top, and
/// the deepest.
fn under(points: &[Vec3], rise: f32, slack: f32) -> (usize, f32) {
    let inv = slab_at().inverse();
    let deep = points
        .iter()
        .map(|p| inv.transform_point3(*p - Vec3::Y * rise))
        .filter(|p| p.x.abs() < HALF - 1.0 && p.z.abs() < HALF - 1.0)
        .map(|p| -p.y);
    (
        deep.clone().filter(|d| *d > slack).count(),
        deep.fold(f32::MIN, f32::max),
    )
}

/// Points over the middle of the ground, `n` a side `gap` apart, `high` up.
fn over(n: u32, gap: f32, high: f32) -> impl Iterator<Item = Vec3> {
    (0..n * n).map(move |k| {
        let at = |i: u32| (i as f32 - 0.5 * (n - 1) as f32) * gap;
        slab_at().transform_point3(Vec3::new(at(k % n), high, at(k / n)))
    })
}

/// The renderer, the debris' pipelines, and the systems thrown so far.
struct Device(crate::Renderer, DebrisLayer, u64);

fn output(device: &wgpu::Device, vec4s: u64) -> wgpu::Buffer {
    use wgpu::BufferUsages as U;
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("hits output"),
            size: vec4s * 16,
            usage: U::STORAGE | U::COPY_SRC,
            mapped_at_creation: false,
        },
    )
}

impl Device {
    fn read(&self, from: &wgpu::Buffer) -> Vec<[f32; 4]> {
        use wgpu::BufferUsages as U;
        let (device, queue) = (self.0.device(), self.0.queue());
        let to = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("hits"),
                size: from.size(),
                usage: U::MAP_READ | U::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(from, 0, &to, 0, from.size());
        queue.submit([enc.finish()]);
        let slice = to.slice(..);
        crate::traffic::map_async(&slice, wgpu::MapMode::Read, |r| r.unwrap());
        self.0.wait_idle().unwrap();
        let view = slice.get_mapped_range().unwrap();
        bytemuck::cast_slice(&view).to_vec()
    }

    /// Where 5 cm chips thrown straight down at `speed` are after `ticks`.
    fn debris(&mut self, ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
        let mut scene = crate::RenderScene::new();
        let r = 0.025;
        let points: Vec<Vec3> = (0..8)
            .map(|k| Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32) * 2.0 - 1.0)
            .map(|p| p * r)
            .collect();
        scene.objects.debris = over(16, 0.2, 1.0)
            .enumerate()
            .map(|(k, position)| DebrisPiece {
                id: k as u64,
                tick: 0,
                position,
                rotation: Quat::from_rotation_x(k as f32),
                scale: Vec3::ONE,
                velocity: Vec3::Y * -speed,
                angular_velocity: Vec3::new(1.0, 2.0, 3.0),
                points: points.clone(),
                friction: 0.9,
                restitution: 0.1,
                reach: 20.0,
                instances: Vec::new(),
            })
            .collect();
        let n = scene.objects.debris.len();
        let instances = output(self.0.device(), n as u64 * 4);
        for tick in 0..=ticks {
            scene.frame.tick = tick;
            stand(&mut scene, ground, tick);
            let target = Target {
                instances: &instances,
                previous: None,
                records: (0..n).map(|k| (k as u32, k, Mat4::IDENTITY)).collect(),
            };
            let (device, queue) = (self.0.device(), self.0.queue());
            if let Some(b) = self.1.encode(device, queue, &scene, &[target]) {
                self.0.queue().submit([b]);
            }
            let rows = self.read(&instances);
            TRACE.with(|t| t.borrow_mut().push(rows.chunks(4).map(|c| Vec3::new(c[2][1], c[2][2], c[2][3])).collect()));
        }
        let rows = self.read(&instances);
        rows.chunks(4)
            .map(|c| Vec3::new(c[2][1], c[2][2], c[2][3]))
            .collect()
    }

    /// Where sparks thrown straight down at `speed` are after `ticks`.
    fn sparks(&mut self, ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
        self.2 += 1;
        let mut scene = crate::RenderScene::new();
        let emitter = scene.add_emitter(ParticleEmitter {
            max_particles: 400,
            rate: 400.0,
            lifetime: [5.0; 2],
            speed: [speed; 2],
            gravity: Vec3::Y * -9.81,
            collision: Some(ParticleCollision {
                bounce: 0.1,
                friction: 0.9,
                ..Default::default()
            }),
            ..Default::default()
        });
        let from =
            Mat4::from_rotation_translation(Quat::from_rotation_x(std::f32::consts::PI), Vec3::Y);
        for tick in 0..=ticks {
            scene.frame.tick = tick;
            stand(&mut scene, ground, tick);
            scene.effects.particles =
                vec![crate::ParticleSystem::new(self.2, emitter, from, 1, tick)];
            (self.0)
                .render(&scene, &crate::RenderTarget::Offscreen)
                .unwrap();
        }
        let slots = self.0.read_particles(self.2).unwrap();
        (slots.iter().filter(|p| p.alive()))
            .map(|p| Vec3::from_slice(&p.pos_age))
            .collect()
    }
}

#[test]
#[ignore = "requires GPU"]
fn debris_does_not_go_through_solid_ground() {
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let mut gpu = Device(renderer, DebrisLayer::default(), 0);
    let mut through = Vec::new();
    for (name, ground) in grounds() {
        for speed in [0.0, 6.0, 15.0, 30.0, 55.0] {
            for ticks in [60, 100] {
                let at = gpu.debris(&ground, speed, ticks);
                // Their middles: one stuck in a plank has its corners on
                // both sides. As its ground rises one in a hundred may be
                // caught where two rocks meet.
                let (n, deep) = under(&at, risen(ticks), 0.0);
                assert!(at.iter().all(|p| p.is_finite()) && deep > -HALF, "{name}");
                if n > if ticks > 60 { at.len() / 100 } else { 0 } {
                    through.push(format!(
                        "{name}, {speed} m/s, {ticks} ticks: {n} of {}, {deep} m",
                        at.len()
                    ));
                }
            }
        }
    }
    assert!(through.is_empty(), "{through:#?}");
}

#[test]
#[ignore = "requires GPU"]
fn sparks_do_not_go_through_solid_ground() {
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let mut gpu = Device(renderer, DebrisLayer::default(), 0);
    let mut through = Vec::new();
    for (name, ground) in grounds() {
        for speed in [6.0, 30.0, 60.0] {
            for ticks in [60, 100] {
                let at = gpu.sparks(&ground, speed, ticks);
                let (n, deep) = under(&at, risen(ticks), 0.02);
                assert!(at.iter().all(|p| p.is_finite()), "{name}");
                if n > 0 {
                    through.push(format!(
                        "{name}, {speed} m/s, {ticks} ticks: {n} of {}, {deep} m",
                        at.len()
                    ));
                }
            }
        }
    }
    assert!(through.is_empty(), "{through:#?}");
}

#[test]
fn debris_trace() {
    let renderer = crate::Renderer::new_blocking(&crate::RenderDesc { allow_software: true, ..Default::default() }).unwrap();
    let mut gpu = Device(renderer, DebrisLayer::default(), 0);
    let inv = slab_at().inverse();
    for (name, ground) in grounds() {
        if !["hull plank", "thin cliff"].contains(&name) { continue; }
        let last = if name == "thin cliff" { 60 } else { 100 };
        for speed in [15.0f32, 30.0, 40.0, 55.0] {
            let mut paths: Vec<Vec<Vec3>> = vec![];
            for ticks in [last] {
                TRACE.with(|t| t.borrow_mut().clear());
                gpu.debris(&ground, speed, ticks);
                paths = TRACE.with(|t| t.borrow().clone());
            }
            let depth = |t: usize, k: usize| -inv.transform_point3(paths[t][k] - Vec3::Y * risen(t as u64)).y;
            let end = paths.len() - 1;
            let bad: Vec<usize> = (0..256).filter(|&k| { let p = inv.transform_point3(paths[end][k] - Vec3::Y * risen(end as u64)); p.x.abs() < HALF - 1.0 && p.z.abs() < HALF - 1.0 && -p.y > 0.026 }).collect();
            eprintln!("TRACE {name} {speed}: {} bad", bad.len());
            for &k in bad.iter().take(3) {
                let first = (0..=end).find(|&t| t > 1 && depth(t, k) > 0.1).unwrap_or(end);
                eprintln!(" chip {k} through at {first}");
                for t in first.saturating_sub(6)..=(first + 2).min(end) { eprintln!("   {t}: over {:.4} at {:.3?}", -depth(t, k), paths[t][k]); }
            }
        }
    }
}
thread_local! { static TRACE: std::cell::RefCell<Vec<Vec<Vec3>>> = const { std::cell::RefCell::new(Vec::new()) }; }
