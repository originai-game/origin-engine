//! What a thing that comes down into water throws up ([`Plunge`]): the
//! **crown**, a sheet of water driven out from under it all round, and the
//! **column** that rises where the hole it made closes. Both are bodies of water
//! with thickness, laid out anew each frame from the tick's own record of how
//! the thing went under, whatever it is and whichever water it fell in, and
//! drawn as a fall's curtain is ([`super::fall::curtain`],
//! `water_curtain.wgsl`): clear where they leave the water, white as they take
//! air, torn into strands as they thin.
//!
//! Each row of the sheet is the water one moment drove out: it left the edge of
//! the footprint at a share of the speed the thing had then, and has flown free
//! since. So the first and fastest is the rim, the sheet goes on for as long as
//! the thing goes down, and one that the water stops at once throws little.
//! Its thickness is the water pushed aside in that moment, drawn out by how far
//! its rows and columns have spread. What tears off goes on as drops
//! ([`WaterRenderer::plunge_drops`]), and where it all comes down again it is
//! foam ([`foam`]).

use super::body::{WaterBody, WaterWakes};
use super::extent::{rest_height, seconds, surface_height};
use super::fall::curtain::{CurtainVertex, WHOLE};
use super::parted::{drops, fades};
use super::prepare::WaterRenderer;
use crate::particles::InternalSystem;
use crate::{Burst, Curve, EmitterShape, ParticleAlign, ParticleEmitter, RenderScene};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;
use og_core::math::smoothstep;
use og_env::ocean::GRAVITY;
use og_env::stir::Plunge;
use std::f32::consts::{PI, TAU};
use std::ops::Range;

const ID_TAG: u64 = 0x91e6 << 48;
/// How far from the eye any is drawn (m).
const FAR: f32 = 140.0;
/// The emission cycle, longer than any drop flies (s).
const CYCLE: f64 = 6.0;
/// The share of the water a thing pushes aside that goes up in the sheet.
const THROWN: f32 = 0.35;
/// How far a sheet goes before the air has taken half its height, in radii of
/// what threw it: a thin one is drops at once, which the air stops.
const REACH: f32 = 9.0;
/// The slope the sheet leaves the water at, out over up.
const LEAN: f32 = 0.48;
/// The rough faces of a torn sheet scatter as one so many times as thick, up to
/// what is white through (m): its faces lump by it (`water_curtain.wgsl`), and
/// more would fold the mesh.
const ROUGH: f32 = 3.5;
const WHITE: f32 = 0.3;
/// A sheet thinner than this has holes that open and tear it (m).
const HOLES: f32 = 0.05;
/// The rows of a crown and of a column.
const ROWS: usize = 24;
const COLUMN_ROWS: usize = 18;
const COLUMN_SIDES: usize = 20;
/// The curtain's turbulence is drawn out along seconds of a long fall: that of
/// water thrown up in an instant is so many times as fine in time.
const QUICK: f32 = 5.0;
/// The half width the curtain's shader frays the sides of: none here.
const ENDLESS: f32 = 1e3;

/// What throws the water, from its record.
struct Thrown<'a> {
    p: &'a Plunge,
    /// The middle of its footprint (frame) and which way round it moved.
    at: Vec3,
    through: Vec2,
    dt: f32,
    /// Its footprint's outline, evenly along it: (place from the middle, out).
    round: f32,
    radius: f32,
    /// How high it throws ([`WaterBody::splash`]) as speeds go.
    lively: f32,
    seed: u64,
}

/// A point of a sheet: where it is, how it moves, how thick it is.
#[derive(Clone, Copy, Default)]
struct Point {
    at: Vec3,
    moves: Vec3,
    thick: f32,
}

/// What drives the sheet out at one moment.
struct Moment {
    /// Seconds after the thing touched the water.
    s: f32,
    /// How fast it goes down then, and the water it pushes aside (m³/s).
    speed: f32,
    flow: f32,
    /// The speed that water leaves at.
    up: f32,
}

impl<'a> Thrown<'a> {
    fn of(p: &'a Plunge, wakes: &WaterWakes, body: &WaterBody) -> Thrown<'a> {
        let half = p.half.max(Vec2::splat(0.01));
        Thrown {
            at: p.foot + wakes.place.extend(0.0).xzy(),
            through: p.through,
            dt: wakes.dt,
            round: outline(half, 64).1,
            radius: (4.0 * half.x * half.y / PI).sqrt(),
            lively: body.splash.sqrt(),
            seed: splitmix64(p.entity ^ p.tick.rotate_left(32)),
            p,
        }
    }

    /// `n` places evenly along the edge of a footprint of half extents `half`,
    /// turned as the thing is.
    fn edge(&self, half: Vec2, n: usize) -> Vec<(Vec2, Vec2)> {
        let turned = |v: Vec2| self.p.axis * v.x + self.p.axis.perp() * v.y;
        let (edges, _) = outline(half, n);
        edges
            .into_iter()
            .map(|(p, o)| (turned(p), turned(o)))
            .collect()
    }

    /// How long the sheet holds before it is all drops (s): the longer the
    /// thicker it is.
    fn holds(&self) -> f32 {
        0.3 + 0.24 * self.radius.sqrt()
    }

    /// How long it drove water out (s), and how long the edge of the hole goes
    /// on throwing after it.
    fn lasts(&self) -> (f32, f32) {
        let down = self.p.strokes.len() as f32 * self.dt;
        (down, 0.7 * (self.radius / GRAVITY).sqrt())
    }

    /// How fast it goes down `s` seconds after it touched, and the water it
    /// pushes aside then (m³/s).
    fn stroke(&self, s: f32) -> (f32, f32) {
        let strokes = &self.p.strokes;
        let (down, after) = self.lasts();
        let last = strokes.len() - 1;
        let i = ((s / self.dt - 0.5).max(0.0)).min(last as f32);
        let (a, b) = (strokes[i as usize], strokes[(i as usize + 1).min(last)]);
        let f = i.fract();
        let ebbs = (1.0 - (s - down).max(0.0) / after).clamp(0.0, 1.0);
        (
            (a.speed + (b.speed - a.speed) * f) * ebbs,
            (a.volume + (b.volume - a.volume) * f) / self.dt * ebbs,
        )
    }

    /// The speed water leaves at that one drove out at `speed`, less what the
    /// air takes of it.
    fn leaves(&self, speed: f32) -> f32 {
        let v = speed * self.lively;
        v / (1.0 + v * v / (2.0 * GRAVITY * REACH * self.radius)).sqrt()
    }

    fn moment(&self, s: f32) -> Moment {
        let (speed, flow) = self.stroke(s);
        let up = self.leaves(speed);
        Moment { s, speed, flow, up }
    }

    /// The sheet's water of moment `m`, `age` seconds after the thing touched
    /// the water, that left the outline's `edge`.
    fn crown(
        &self,
        m: &Moment,
        age: f32,
        (edge, out): (Vec2, Vec2),
        (finger, lean): (f32, f32),
    ) -> Point {
        // What goes in aslant throws most before it.
        let aslant = self.through / self.p.strokes[0].speed.max(1.0);
        let more = (1.0 + 0.45 * aslant.clamp_length_max(1.0).dot(out)).max(0.4);
        let up = m.up * more * finger;
        let v = (out * (LEAN * lean * up) + self.through * (0.25 * up / m.speed.max(1.0)))
            .extend(up)
            .xzy();
        let flown = (age - m.s).max(0.0);
        let at = self.at + edge.extend(0.0).xzy() + v * flown
            - Vec3::Y * (0.5 * GRAVITY * flown * flown);
        Point {
            at,
            moves: v - Vec3::Y * (GRAVITY * flown),
            thick: (THROWN * m.flow / (self.round * up.max(0.5))).min(0.3 * self.radius),
        }
    }

    /// The hole it left closes: when (s after it touched), how deep it was (m)
    /// and the speed the water comes up at.
    /// None closes over what floats.
    fn closes(&self) -> (f32, f32) {
        let (down, _) = self.lasts();
        if !self.p.under {
            return (down, 0.0);
        }
        // The thing itself fills it until it is under; from there on it is drawn
        // down after it until its sides fall in.
        let last = self.p.strokes.last().map_or(0.0, |s| s.speed);
        let deep = last * 1.2 * (self.radius / GRAVITY).sqrt();
        // No hole stands open deeper than some three times its width.
        let deep = deep.min(6.0 * self.p.half.min_element());
        let up = self.leaves((2.0 * GRAVITY * 1.5 * deep).sqrt());
        let closes = down + 0.6 * (2.0 * deep / GRAVITY).sqrt();
        // Nor over what is up again by then.
        let up = if self.back() > closes { up } else { 0.0 };
        (closes, up)
    }

    /// When it came up again (s after it touched), and nothing more rises there.
    fn back(&self) -> f32 {
        let after = |tick: u64| tick.saturating_sub(self.p.tick) as f32 * self.dt;
        self.p.back.map_or(f32::INFINITY, after)
    }

    /// How long the column goes on rising out of the water (s).
    fn rises(up: f32) -> f32 {
        1.1 * up / GRAVITY
    }

    /// When the crown's rim and the column's top are back at the water (s).
    fn ends(&self) -> (f32, f32) {
        let (closes, up) = self.closes();
        let rim = 2.0 * self.leaves(self.p.strokes[0].speed) / GRAVITY;
        (1.3 * rim, closes + 2.0 * up / GRAVITY)
    }
}

/// `n` places evenly along the edge of a footprint of half extents `half`, its
/// corners rounded, each with the way out there; and how long that edge is.
fn outline(half: Vec2, n: usize) -> (Vec<(Vec2, Vec2)>, f32) {
    const FINE: usize = 128;
    const SQUARE: f32 = 3.0;
    let place = |i: usize| {
        let (s, c) = (TAU * i as f32 / FINE as f32).sin_cos();
        let r = (c.abs().powf(SQUARE) + s.abs().powf(SQUARE)).powf(-1.0 / SQUARE);
        half * Vec2::new(c, s) * r
    };
    let mut far = [0.0; FINE + 1];
    for i in 0..FINE {
        far[i + 1] = far[i] + place(i).distance(place(i + 1));
    }
    let long = far[FINE];
    let points = (0..n).map(|k| {
        let d = long * k as f32 / n as f32;
        let i = far.partition_point(|f| *f <= d).clamp(1, FINE) - 1;
        let f = (d - far[i]) / (far[i + 1] - far[i]).max(1e-6);
        let (a, b) = (place(i), place(i + 1));
        (a.lerp(b, f), -(b - a).perp().normalize_or(Vec2::NEG_X))
    });
    (points.collect(), long)
}

/// How far the water that leaves the edge at share `a` of its way round outruns
/// the rest: a long swing with shallow fingers on it, `seed`'s own.
fn finger(a: f32, round: f32, seed: u64) -> f32 {
    let phase = |i: u32| (splitmix64(seed ^ u64::from(i)) & 0xffff) as f32 / 65536.0;
    let wave = |i: u32, times: f32| (TAU * (a * times + phase(i))).sin();
    let fingers = (round / 0.55).clamp(7.0, 26.0).round();
    1.0 + 0.07 * (wave(1, 2.0) + wave(2, 3.0))
        + 0.045 * wave(3, fingers) * (0.6 + 0.4 * wave(4, 5.0))
        + 0.02 * wave(5, (fingers * 1.6).round())
}

/// The swings of the sheet's lean about its mean: how far, how many to a round,
/// and how fast they run round it (rad/s). Slow: rows bunch at the top of their
/// flight, where quick ones cross.
const SWINGS: [(f32, f32, f32); 3] = [(0.16, 3.0, 5.0), (0.12, 7.0, -8.0), (0.06, 13.0, 11.0)];

/// Where each swing stands at share `a` of the way round, as (cos, sin), and how
/// far it has run `s` seconds into the sheet.
fn swings_at(a: f32, seed: u64) -> [Vec2; 3] {
    std::array::from_fn(|i| {
        let phase = (splitmix64(seed ^ (11 + i as u64)) & 0xffff) as f32 / 65536.0;
        Vec2::from_angle(TAU * (a * SWINGS[i].1 + phase))
    })
}
fn swings_run(s: f32) -> [Vec2; 3] {
    SWINGS.map(|(_, _, runs)| Vec2::from_angle(runs * s))
}

/// How far the sheet leans out, over its mean: no wall of water flies straight.
fn waver(at: &[Vec2; 3], run: &[Vec2; 3]) -> f32 {
    let swing = |i: usize| SWINGS[i].0 * at[i].rotate(run[i]).y;
    1.0 + swing(0) + swing(1) + swing(2)
}

/// What a frame draws of them, and with what.
#[derive(Default)]
pub(super) struct Plunges {
    vertices: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    part: Option<wgpu::Buffer>,
    /// Each body's indices.
    draws: Vec<(usize, Range<u32>)>,
}

impl Plunges {
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }

    /// Draws body `body`'s, its group bound.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        body: usize,
        pipe: &wgpu::RenderPipeline,
    ) -> u32 {
        let (Some(v), Some(i), Some(part)) = (&self.vertices, &self.indices, &self.part) else {
            return 0;
        };
        let mut calls = 0;
        for (_, range) in self.draws.iter().filter(|d| d.0 == body) {
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_vertex_buffer(1, part.slice(..));
            pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(range.clone(), 0, 0..1);
            calls += 1;
        }
        calls
    }
}

/// Every plunge near `eye` with the body it is drawn with: over a terrain's
/// waters, which share one history, the one it went into.
fn each(
    bodies: &[WaterBody],
    eye: Vec3,
) -> impl Iterator<Item = (usize, &WaterBody, &WaterWakes, &Plunge)> {
    let stirred = |b: &WaterBody| b.disturbance > 0.0 && b.splash > 0.0;
    bodies
        .iter()
        .enumerate()
        .filter(move |(_, b)| stirred(b))
        .flat_map(move |(i, b)| {
            let wakes = b.wakes.as_deref();
            wakes.into_iter().flat_map(move |w| {
                let mine = move |p: &&Plunge| {
                    let at = w.place + p.foot.xz();
                    let off = |b: &WaterBody| rest_height(b, at).map(|l| (l - p.foot.y).abs());
                    let shares =
                        |o: &WaterBody| o.wakes.as_ref().is_some_and(|o| o.epoch == w.epoch);
                    at.distance_squared(eye.xz()) < FAR * FAR
                        && off(b).is_some_and(|d| {
                            let others = bodies.iter().enumerate().filter(|(_, o)| shares(o));
                            let nearer = |(j, o): (usize, &WaterBody)| {
                                off(o).is_some_and(|e| (e, j) < (d, i))
                            };
                            !others.into_iter().any(nearer)
                        })
                };
                w.plunges.iter().filter(mine).map(move |p| (i, b, w, p))
            })
        })
}

impl WaterRenderer {
    /// Lays out the crowns and columns of the frame.
    pub(super) fn plunge(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        eye: Vec3,
    ) {
        let now = seconds(scene);
        let rate = f64::from(scene.frame.tick_rate.max(1.0));
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        self.plunges.draws.clear();
        for (i, body, wakes, p) in each(&scene.world.water, eye) {
            let age = (now - p.tick as f64 / rate) as f32;
            let t = Thrown::of(p, wakes, body);
            let (crown, column) = t.ends();
            if age <= 0.0 || age >= crown.max(column) {
                continue;
            }
            let from = indices.len() as u32;
            let level = surface_height(body, t.at.xz(), now, scene.frame.origin);
            // The body's own frame, as its uniform has it.
            let into = match body.form {
                super::body::WaterForm::River(_) => Mat4::IDENTITY,
                _ => body.transform.inverse(),
            };
            let mut lay = Lay {
                vertices: &mut vertices,
                indices: &mut indices,
                into,
                level: level.unwrap_or(p.foot.y),
                seed: (t.seed & 0xffff) as f32 / 65536.0,
            };
            let far = t.at.distance(eye);
            if age < crown {
                lay.crown(&t, age, far);
            }
            if age < column {
                lay.column(&t, age);
            }
            if indices.len() as u32 > from {
                self.plunges.draws.push((i, from..indices.len() as u32));
            }
        }
        if self.plunges.draws.is_empty() {
            return;
        }
        let write = |slot: &mut Option<wgpu::Buffer>, bytes: &[u8], usage| {
            let size = bytes.len() as u64;
            let buffer = match slot.take().filter(|b| b.size() >= size) {
                Some(b) => b,
                None => crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("water plunges"),
                        size: size.next_power_of_two(),
                        usage: usage | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
            };
            crate::traffic::write_buffer(queue, &buffer, 0, bytes);
            *slot = Some(buffer);
        };
        let s = &mut self.plunges;
        let vertex = wgpu::BufferUsages::VERTEX;
        write(&mut s.vertices, bytemuck::cast_slice(&vertices), vertex);
        write(
            &mut s.indices,
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        );
        write(&mut s.part, bytemuck::cast_slice(&[WHOLE]), vertex);
    }

    /// The drops the crowns and columns break up into, `share` of a full count.
    pub(super) fn plunge_drops(&mut self, scene: &RenderScene, eye: Vec3, share: f32) {
        let now = seconds(scene);
        let rate = f64::from(scene.frame.tick_rate.max(1.0));
        for (_, body, wakes, p) in each(&scene.world.water, eye).filter(|_| share > 0.0) {
            let t = Thrown::of(p, wakes, body);
            let from = p.tick as f64 / rate;
            let age = (now - from) as f32;
            let (crown, column) = t.ends();
            // Once it has stopped or is under, all it threw is known.
            let newest = wakes.ticks.last().map_or(0, |(tick, _)| *tick);
            if p.tick + p.strokes.len() as u64 > newest || age > crown.max(column) + 0.5 {
                continue;
            }
            t.drops(from, share, body.foam.min(1.0), &mut self.falls_frame.spray);
        }
    }
}

impl Thrown<'_> {
    fn drops(&self, from: f64, share: f32, white: f32, out: &mut Vec<InternalSystem>) {
        let (down, _) = self.lasts();
        let size = self.radius.sqrt().clamp(0.35, 1.8);
        let mut throw = |k: u64, at: Vec3, v: Vec3, when: f32, emitter: ParticleEmitter| {
            let seed = splitmix64(self.seed ^ k);
            out.push(InternalSystem {
                id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                seed,
                transform: Mat4::from_rotation_translation(
                    Quat::from_rotation_arc(Vec3::Y, v.normalize_or(Vec3::Y)),
                    at,
                ),
                emitter: ParticleEmitter {
                    duration: CYCLE as f32,
                    bursts: vec![Burst::once(
                        ((from + f64::from(when)).rem_euclid(CYCLE)) as f32,
                        emitter.max_particles,
                    )],
                    ..emitter
                },
            });
        };
        let sites = (self.round / 0.7).clamp(8.0, 20.0) as usize;
        let count = |n: f32| (n * share) as u32;
        for (k, edge) in self.edge(self.p.half, sites).into_iter().enumerate() {
            let more = finger(k as f32 / sites as f32, self.round, self.seed);
            let rim = self.crown(&self.moment(0.0), 0.0, edge, (more, 1.0));
            let speed = rim.moves.length();
            let flies = 2.0 * rim.moves.y / GRAVITY;
            let n = count(
                (3400.0 * self.radius.sqrt().min(2.0) * (speed / 6.0).min(1.5)).max(120.0)
                    / sites as f32,
            );
            let emitter = ParticleEmitter {
                max_particles: n,
                rate: 0.0,
                shape: EmitterShape::Cone {
                    angle_degrees: 13.0,
                    radius: 0.35 * self.round / sites as f32,
                },
                lifetime: [0.55 * flies, 1.05 * flies],
                speed: [0.3 * speed, 1.08 * speed],
                size: [0.01 * size, 0.042 * size],
                size_over_life: Curve::new(&[(0.0, 0.8), (1.0, 1.5)]),
                color: [0.92, 0.96, 1.0, 0.75 * white],
                // Water of the sheet until it tears.
                color_over_life: crate::ColorCurve::new(&[
                    (0.0, [1.0, 1.0, 1.0, 0.0]),
                    (0.08, [1.0, 1.0, 1.0, 0.1]),
                    (0.4, [1.0; 4]),
                    (0.9, [1.0, 1.0, 1.0, 0.9]),
                    (1.0, [1.0, 1.0, 1.0, 0.0]),
                ]),
                gravity: -Vec3::Y * GRAVITY,
                drag: 0.15,
                wind: 0.2,
                ..drops()
            };
            // Finer water hangs about them: few, for each covers much of the frame
            // to an eye close by.
            let fine = ParticleEmitter {
                max_particles: count(5.0),
                speed: [0.35 * speed, 0.8 * speed],
                size: [0.18 * size, 0.42 * size],
                size_over_life: Curve::new(&[(0.0, 0.4), (1.0, 2.6)]),
                color: [0.92, 0.96, 1.0, 0.12 * white],
                color_over_life: fades(),
                gravity: -Vec3::Y * (0.8 * GRAVITY),
                drag: 0.8,
                wind: 0.6,
                align: ParticleAlign::Camera,
                soft_distance: 0.4,
                ..emitter.clone()
            };
            throw(2 * k as u64, rim.at, rim.moves, 0.5 * down, emitter);
            throw(2 * k as u64 + 1, rim.at, rim.moves, 0.5 * down, fine);
        }
        let (closes, up) = self.closes();
        if up < 1.5 {
            return;
        }
        let flies = 2.0 * up / GRAVITY;
        let column = ParticleEmitter {
            max_particles: count(700.0 * self.radius.sqrt().min(2.0) * (up / 5.0).min(1.5)),
            rate: 0.0,
            shape: EmitterShape::Cone {
                angle_degrees: 9.0,
                radius: 0.3 * self.radius,
            },
            lifetime: [0.6 * flies, 1.05 * flies],
            speed: [0.45 * up, 1.1 * up],
            size: [0.014 * size, 0.06 * size],
            color: [0.92, 0.96, 1.0, 0.8 * white],
            color_over_life: fades(),
            gravity: -Vec3::Y * GRAVITY,
            drag: 0.1,
            wind: 0.15,
            ..drops()
        };
        throw(1 << 20, self.at, Vec3::Y, closes, column);
    }
}

/// Lays a sheet's faces into the frame's buffers.
struct Lay<'a> {
    vertices: &'a mut Vec<CurtainVertex>,
    indices: &'a mut Vec<u32>,
    into: Mat4,
    /// The surface the water comes back to (frame y).
    level: f32,
    seed: f32,
}

/// The rest of a vertex, besides where its sheet's water is.
struct Look {
    across: f32,
    along: f32,
    /// Where in the turbulence it lies: seconds back from now ([`QUICK`]).
    drawn: f32,
    fallen: f32,
    air: f32,
    torn: f32,
}

impl Lay<'_> {
    fn vertex(&self, at: Vec3, normal: Vec3, p: &Point, look: &Look) -> CurtainVertex {
        let turn = |v: Vec3| self.into.transform_vector3(v).normalize_or(Vec3::Y);
        let level = self
            .into
            .transform_point3(Vec3::new(at.x, self.level, at.z))
            .y;
        CurtainVertex {
            position: self.into.transform_point3(at).to_array(),
            normal: turn(normal).to_array(),
            flow: turn(p.moves).extend(p.moves.length()).to_array(),
            sheet: [look.across, look.along, look.drawn, look.fallen],
            jet: [(ROUGH * p.thick).min(WHITE), ENDLESS, look.air, look.torn],
            fall: [self.seed, level],
        }
    }

    /// The quads between `rows` rings of `n`, wound anticlockwise seen from
    /// out, or from `inside`.
    fn quads(&mut self, base: u32, rows: usize, n: usize, inside: bool) {
        for r in 0..rows as u32 - 1 {
            for k in 0..n as u32 {
                let next = (k + 1) % n as u32;
                let (a, b) = (base + r * n as u32 + k, base + r * n as u32 + next);
                let (c, d) = (a + n as u32, b + n as u32);
                let quad = if inside {
                    [a, c, b, b, c, d]
                } else {
                    [a, b, c, b, d, c]
                };
                self.indices.extend_from_slice(&quad);
            }
        }
    }

    fn crown(&mut self, t: &Thrown<'_>, age: f32, far: f32) {
        let step = 0.05f32.max(0.004 * far);
        let n = (t.round / step).clamp(48.0, 160.0) as usize;
        let edges = t.edge(t.p.half, n);
        let share = |k: usize| k as f32 / n as f32;
        let round: Vec<(f32, [Vec2; 3])> = (0..n)
            .map(|k| {
                (
                    finger(share(k), t.round, t.seed),
                    swings_at(share(k), t.seed),
                )
            })
            .collect();
        let (down, after) = t.lasts();
        let born = age.min(down + after);
        // Closest at the rim, which goes furthest.
        let when = |r: usize| born * (r as f32 / (ROWS - 1) as f32).powf(1.4);
        let grid: Vec<Vec<Point>> = (0..ROWS)
            .map(|r| {
                let (m, run) = (t.moment(when(r)), swings_run(when(r)));
                let point = |(e, (finger, at)): (&(Vec2, Vec2), &(f32, [Vec2; 3]))| {
                    t.crown(&m, age, *e, (*finger, waver(at, &run)))
                };
                edges.iter().zip(&round).map(point).collect()
            })
            .collect();
        let holds = t.holds();
        let base = self.vertices.len() as u32;
        let mut inner = Vec::with_capacity(ROWS * n);
        for (r, row) in grid.iter().enumerate() {
            let (up, low) = (r.saturating_sub(1), (r + 1).min(ROWS - 1));
            let (left, off) = (when(r), (when(low) - when(up)).max(1e-5));
            let since = age - left;
            let life = since / holds;
            let rim = 1.0 - r as f32 / (ROWS - 1) as f32;
            // It thins to nothing as its water goes over to drops, and it comes
            // to nothing at its rim, which the turbulence frays.
            let whole = (1.0 - smoothstep(0.75, 1.5, life)) * (r as f32 / 5.0).min(1.0);
            for k in 0..n {
                let mut p = row[k];
                let (next, last) = (row[(k + 1) % n].at, row[(k + n - 1) % n].at);
                let (along, around) = (grid[low][k].at - grid[up][k].at, next - last);
                // Drawn out along its flight and round it, it thins.
                let left_at = (p.moves + Vec3::Y * (GRAVITY * since)).length();
                let long = (left_at * off / along.length().max(1e-4)).min(1.5);
                let wide = 2.0 * t.round / n as f32 / around.length().max(1e-4);
                p.thick *= long * wide.min(1.0) * whole;
                let normal = around.cross(along).normalize_or(Vec3::Y);
                let look = Look {
                    across: (share(k) * 2.0 - 1.0).abs() * 0.5 * t.round,
                    along: since * left_at,
                    drawn: age - left * QUICK,
                    fallen: (-p.moves.y / GRAVITY).max(0.0).powi(2) * 0.5 * GRAVITY,
                    air: (0.22 + 0.65 * life).min(1.0),
                    torn: (0.8 * (life - 0.2)
                        + 0.5 * rim * rim * (3.0 * life).min(1.0)
                        + 0.6 * (1.0 - smoothstep(0.2 * HOLES, HOLES, p.thick)))
                    .clamp(0.0, 1.0),
                };
                // Its two faces, one edge at the rim.
                let outer = self.vertex(p.at, normal, &p, &look);
                let deep = 0.5 * p.thick * (r as f32 / 3.0).min(1.0);
                let deep = self.into.transform_vector3(normal * deep);
                let face = |side: f32| CurtainVertex {
                    position: (Vec3::from(outer.position) + deep * side).to_array(),
                    normal: (Vec3::from(outer.normal) * side).to_array(),
                    ..outer
                };
                self.vertices.push(face(1.0));
                inner.push(face(-1.0));
            }
        }
        self.vertices.append(&mut inner);
        self.quads(base, ROWS, n, false);
        self.quads(base + (ROWS * n) as u32, ROWS, n, true);
    }

    fn column(&mut self, t: &Thrown<'_>, age: f32) {
        let (closes, up) = t.closes();
        let since = age - closes;
        if since <= 0.0 || up < 1.5 {
            return;
        }
        let n = COLUMN_SIDES;
        let foot = t.p.half * 0.3;
        // A long hole closes along all of it: a wall rises, not a spire.
        let foot = foot.min(Vec2::splat(foot.min_element() * 4.0));
        let (_, round) = outline(foot, n);
        let edges = t.edge(foot, n);
        let rises = Thrown::rises(up);
        let born = since.min(rises).min(t.back() - closes);
        let when = |r: usize| born * (r as f32 / (COLUMN_ROWS - 1) as f32).powf(1.3);
        let sway = t.through * 0.12;
        let leaves = |s: f32| up * (1.0 - s / rises).max(0.0).powf(0.8);
        let spine = |s: f32| {
            let (v, flown) = (leaves(s), since - s);
            let v = sway.extend(v).xzy();
            let at = t.at + v * flown - Vec3::Y * (0.5 * GRAVITY * flown * flown);
            (at, v - Vec3::Y * (GRAVITY * flown))
        };
        let base = self.vertices.len() as u32;
        let breaks = 0.8 * up / GRAVITY + 0.15;
        for r in 0..COLUMN_ROWS {
            let (above, below) = (r.saturating_sub(1), (r + 1).min(COLUMN_ROWS - 1));
            let s = when(r);
            let (at, moves) = spine(s);
            let ds = (when(below) - when(above)).max(1e-5);
            let long = spine(when(above))
                .0
                .distance(spine(when(below)).0)
                .max(1e-4);
            // As much water passes each height as left with it.
            let wide = (leaves(s).max(0.8) * ds / long).sqrt().clamp(0.15, 1.35);
            // Its tip is a thread, its foot as wide as the hole's.
            let top = (r as f32 / (COLUMN_ROWS - 1) as f32).powf(0.7);
            let whole = 1.0 - smoothstep(0.9, 1.7, (since - s) / breaks);
            for (k, (p, o)) in edges.iter().enumerate() {
                let a = TAU * k as f32 / n as f32;
                let phase = t.seed as u8 as f32;
                let lumps = 1.0
                    + 0.26 * (a * 3.0 + phase + 9.0 * s).sin()
                    + 0.2 * (a * 5.0 - phase - 14.0 * s).sin()
                    + 0.2 * (phase + 19.0 * s).sin();
                let place = *p * (wide * top * lumps);
                let point = Point {
                    at: at + place.extend(0.0).xzy(),
                    moves,
                    thick: foot.min_element() * wide * top * whole,
                };
                let flown = since - s;
                let look = Look {
                    across: (k as f32 / n as f32 * 2.0 - 1.0).abs() * 0.5 * round,
                    along: flown * leaves(s),
                    drawn: since - s * QUICK,
                    fallen: (-moves.y / GRAVITY).max(0.0).powi(2) * 0.5 * GRAVITY,
                    air: (0.4 + 0.6 * flown / breaks).min(1.0),
                    torn: (0.3 + 0.4 * (1.0 - top) + 0.6 * (flown / breaks - 0.3)).clamp(0.0, 1.0),
                };
                let out = (*o).extend(if r < 3 { 0.6 } else { 0.0 }).xzy();
                let v = self.vertex(point.at, out.normalize_or(Vec3::Y), &point, &look);
                self.vertices.push(v);
            }
        }
        self.quads(base, COLUMN_ROWS, n, false);
    }
}

/// Where the water a plunge threw lies white `age` seconds after it touched:
/// (from the middle of its footprint, half extents, a ring's band or 0, how much).
pub(super) fn foam(
    p: &Plunge,
    wakes: &WaterWakes,
    body: &WaterBody,
    age: f32,
) -> Vec<(Vec2, Vec2, f32, f32)> {
    let t = Thrown::of(p, wakes, body);
    let (down, after) = t.lasts();
    let (closes, up) = t.closes();
    let first = t.leaves(p.strokes[0].speed);
    let flies = 2.0 * first / GRAVITY;
    // Full in some tenths of a second, the fainter the less it was thrown.
    let much = (first / 4.0).min(1.0);
    let mut out = Vec::new();
    // Where it went in, the water churns until the hole has closed.
    if age < closes.max(down + after) + 0.3 {
        out.push((Vec2::ZERO, p.half * 1.15 + 0.1, 0.0, 0.5 * much));
    }
    // The sheet comes down from its foot out to its rim.
    let lands = (age - 0.35 * flies) / (0.75 * flies).max(1e-3);
    if (0.0..1.0).contains(&lands) {
        let reach = t.radius + LEAN * first * flies * (0.15 + 0.3 * lands);
        let band = 0.25 * LEAN * first * flies + 0.3;
        out.push((
            t.through * (0.2 * age),
            Vec2::splat(reach),
            band,
            0.1 * much,
        ));
    }
    let back = closes + 1.5 * up / GRAVITY;
    if up > 1.5 && (back..back + 0.6 * up / GRAVITY).contains(&age) {
        out.push((
            Vec2::ZERO,
            Vec2::splat(0.7 * t.radius + 0.4),
            0.0,
            0.5 * much,
        ));
    }
    out
}
