//! Everything that meets the scene's colliders, thrown at each kind of
//! solid ground on the GPU as the renderer runs it, and counted where it
//! came to be inside or under it.

use super::*;
use crate::particles::{ParticleCollision, ParticleEmitter, Stand};
use crate::systems::destruction::debris::{DebrisLayer, DebrisPiece, Target};
use crate::visual_sim::{Topology, VisualBody, VisualPipelines, grown_bounds};
use glam::Quat;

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
        ("thin hull", hull(thin).placed(&down(0.02))),
        (
            "thin box",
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

fn standing(ground: &SceneCollider, rise: f32) -> SceneCollider {
    ground.placed(&Mat4::from_translation(Vec3::Y * rise))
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

/// The renderer, and the pipelines every throw shares.
struct Device(crate::Renderer, DebrisLayer, VisualPipelines, u64);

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
            scene.world.colliders = vec![standing(ground, risen(tick))];
            let target = Target {
                instances: &instances,
                previous: None,
                records: (0..n).map(|k| (k as u32, k, Mat4::IDENTITY)).collect(),
            };
            let (device, queue) = (self.0.device(), self.0.queue());
            if let Some(b) = self.1.encode(device, queue, &scene, &[target]) {
                self.0.queue().submit([b]);
            }
        }
        let rows = self.read(&instances);
        rows.chunks(4)
            .map(|c| Vec3::new(c[2][1], c[2][2], c[2][3]))
            .collect()
    }

    /// Where a 2 m sheet's points are after falling `drop` onto the ground,
    /// in `substeps` a tick, keeping `radius` off it.
    fn cloth(
        &mut self,
        ground: &SceneCollider,
        drop: f32,
        substeps: u32,
        radius: f32,
    ) -> Vec<Vec3> {
        let (device, queue) = (self.0.device(), self.0.queue());
        let pipelines = &mut self.2;
        let n = 24;
        let rest: Vec<Vec3> = over(n, 2.0 / n as f32, drop).collect();
        let triangles: Vec<[u32; 3]> = (0..(n - 1) * (n - 1))
            .flat_map(|k| {
                let a = k / (n - 1) * n + k % (n - 1);
                [[a, a + 1, a + n], [a + 1, a + n + 1, a + n]]
            })
            .collect();
        let body = VisualBody {
            substeps,
            radius,
            friction: 0.9,
            drag: 0.0,
            lift: 0.0,
            keep: 1.0,
            ..Default::default()
        };
        let kind = Some(crate::SimulationSurface::Cloth {
            columns: n,
            rows: n,
        });
        let topology = Topology::build(kind, &body, &rest, &triangles);
        let bounds = grown_bounds(&rest, topology.margin);
        let mut mesh = pipelines.mesh(device, topology);
        let output = output(device, u64::from(n * n) * 4);
        // The first tick settles a second from rest.
        let began = std::time::Instant::now();
        for tick in 0..60 {
            if tick < 3 {
                self.0.wait_idle().unwrap();
                println!("  tick {tick} at {:.1} s", began.elapsed().as_secs_f32());
            }
            let list =
                pipelines.write_colliders(device, queue, std::slice::from_ref(ground), &[bounds])
                    [0];
            pipelines.prepare(
                device,
                queue,
                &mut mesh,
                &body,
                &rest,
                &[],
                tick,
                1.0 / 60.0,
                list,
                Mat4::IDENTITY,
                Vec3::ZERO,
                &Default::default(),
                &[],
                &output,
            );
            let mut enc =
                crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
            pipelines.encode(&mut enc, &mesh, false);
            if tick < 3 {
                println!("  encoded {tick} at {:.1} s", began.elapsed().as_secs_f32());
            }
            queue.submit([enc.finish()]);
        }
        let rows = self.read(&output);
        rows.chunks(4)
            .map(|c| Vec3::new(c[0][0], c[0][1], c[0][2]))
            .collect()
    }
}

impl Device {
    /// Where the GPU's sparks thrown down at `speed` are after `ticks`.
    fn sparks(&mut self, ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
        self.3 += 1;
        let mut scene = crate::RenderScene::new();
        let emitter = scene.add_emitter(shower(speed));
        for tick in 0..=ticks {
            scene.frame.tick = tick;
            scene.world.colliders = vec![standing(ground, risen(tick))];
            scene.effects.particles = vec![crate::ParticleSystem::new(
                self.3,
                emitter,
                downward(),
                1,
                tick,
            )];
            self.0
                .render(&scene, &crate::RenderTarget::Offscreen)
                .unwrap();
        }
        alive(&self.0.read_particles(self.3).unwrap())
    }
}

/// Where water let fall `drop` onto the ground is after `ticks`.
fn water(ground: &SceneCollider, drop: f32, ticks: u64) -> Vec<Vec3> {
    let fluid = crate::VisualFluid {
        key: 1,
        count: 20_000,
        centre: Vec3::Y * (drop + 0.15),
        size: Vec3::new(0.9, 0.3, 0.9),
        bounds: Vec3::new(1.0, 2.0 * drop + 2.0, 1.0),
        cell: 0.05,
        max_count: 20_000,
        ..Default::default()
    };
    crate::systems::fluids::visual_fluid::parcels_after(
        fluid,
        ticks,
        |_| Vec3::ZERO,
        |tick| (vec![standing(ground, risen(tick))], Vec::new()),
    )
    .iter()
    .map(|p| Vec3::new(p[0], p[1], p[2]))
    .collect()
}

fn alive(slots: &[crate::ParticleState]) -> Vec<Vec3> {
    slots
        .iter()
        .filter(|p| p.vel_life[3] > 0.0)
        .map(|p| Vec3::from_slice(&p.pos_age))
        .collect()
}

fn downward() -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_x(std::f32::consts::PI), Vec3::Y)
}

fn shower(speed: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 400,
        rate: 400.0,
        lifetime: [5.0, 5.0],
        speed: [speed, speed],
        gravity: Vec3::Y * -9.81,
        collision: Some(ParticleCollision {
            bounce: 0.1,
            friction: 0.9,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Where the CPU's sparks thrown down at `speed` are after a second.
fn cpu_sparks(ground: &SceneCollider, speed: f32, ticks: u64) -> Vec<Vec3> {
    let mut cpu = crate::particles::CpuParticles::default();
    for t in 0..=ticks {
        let s = crate::ParticleSystem::new(15, crate::EmitterHandle(0), downward(), 1, t);
        cpu.advance(
            &shower(speed),
            &s,
            60.0,
            &[],
            &[standing(ground, risen(t))],
            &[],
            None,
            None,
            &Default::default(),
        );
    }
    alive(&cpu.slots)
}

#[test]
#[ignore = "requires GPU"]
fn nothing_goes_through_solid_ground() {
    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let visual = VisualPipelines::new(renderer.device());
    let mut gpu = Device(renderer, DebrisLayer::default(), visual, 0);
    let say = |what: &str, name: &str, how: f32, rise: f32, at: &[Vec3]| {
        let (n, deep) = under(at, rise, 0.02);
        println!(
            "{what:10} {name:11} {how:4}: {n:5} of {} under, deepest {deep:.3}",
            at.len()
        );
    };
    let only = std::env::var("WHAT").unwrap_or_default();
    let on = |what: &str| only.split(',').any(|w| w == what);
    let began = std::time::Instant::now();
    let ground_on = std::env::var("GROUND").unwrap_or_default();
    for (name, ground) in grounds() {
        if !ground_on.is_empty() && ground_on != name {
            continue;
        }
        println!("{:.1} s", began.elapsed().as_secs_f32());
        for ticks in [60, 100] {
            println!("-- {name} after {ticks} ticks");
            let rise = risen(ticks);
            for speed in [0.0f32, 6.0, 15.0, 30.0, 55.0]
                .into_iter()
                .filter(|_| on("debris"))
            {
                say(
                    "debris",
                    name,
                    speed,
                    rise,
                    &gpu.debris(&ground, speed, ticks),
                );
            }
            for speed in [6.0, 30.0, 60.0].into_iter().filter(|_| on("sparks")) {
                say(
                    "cpu sparks",
                    name,
                    speed,
                    rise,
                    &cpu_sparks(&ground, speed, ticks),
                );
                say(
                    "gpu sparks",
                    name,
                    speed,
                    rise,
                    &gpu.sparks(&ground, speed, ticks),
                );
            }
            for drop in [0.5, 4.0].into_iter().filter(|_| on("water")) {
                say("water", name, drop, rise, &water(&ground, drop, ticks));
            }
        }
        for (drop, sub, radius) in [
            (1.0, 1, 0.02),
            (1.0, 4, 0.02),
            (1.0, 16, 0.02),
            (3.0, 16, 0.02),
            (4.0, 4, 0.01),
        ]
        .into_iter()
        .filter(|_| on("cloth"))
        {
            println!("  drop {drop} x{sub}");
            say(
                "cloth",
                name,
                drop,
                0.0,
                &gpu.cloth(&ground, drop, sub, radius),
            );
        }
    }
}
