//! What a thing that comes down into water throws up ([`Plunge`]), laid out from
//! the tick's own record of how it went under, whatever it is and whichever
//! water it fell in.
//!
//! The water driven out from under it leaves the edge of its footprint in
//! **strands** ([`super::strand`]), lot after lot for as long as it goes down, all
//! of its water at the speed the thing had in its tick and flying free since. Side
//! by side they are a low ragged hem where they leave the water; from there on they
//! come apart into clots and drops. They are uneven, and stronger where the thing
//! was in first and towards where it was going. Where the hole it made closes, the
//! **column** goes up as strands of the same kind. Where it all comes down again it
//! is foam ([`foam`]).

use super::body::{WaterBody, WaterWakes};
use super::extent::{rest_height, seconds, surface_height};
use super::parted::{drops, fades};
use super::prepare::WaterRenderer;
use super::strand::{PARCELS, Parcel, Strand, thrown};
use crate::particles::InternalSystem;
use crate::{Burst, EmitterShape, ParticleEmitter, RenderScene};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;
use og_env::ocean::GRAVITY;
use og_env::stir::Plunge;
use std::f32::consts::{PI, TAU};
use std::ops::Range;

const ID_TAG: u64 = 0x91e6 << 48;
/// How far from the eye any is drawn (m).
const FAR: f32 = 140.0;
/// The emission cycle, longer than any drop flies (s).
const CYCLE: f64 = 6.0;
/// How far water goes before the air has taken half its height, in radii of
/// what threw it: a thin one is drops at once, which the air stops.
const REACH: f32 = 9.0;
/// The slope a strand leaves the water at, out over up.
const LEAN: f32 = 0.48;
/// How many times the surface under one is read.
const LEVELS: usize = 5;
/// The strands of a column.
const COLUMN: usize = 6;
/// Where along a strand its drops leave it, from its last water to its first.
const SHED: [usize; 3] = [4, 7, 10];
/// What throws the water, from its record.
struct Thrown<'a> {
    p: &'a Plunge,
    /// The half extents of its footprint at its widest.
    half: Vec2,
    /// How it went over the water.
    through: Vec2,
    dt: f32,
    radius: f32,
    /// How high it throws ([`WaterBody::splash`]) as speeds go.
    lively: f32,
    seed: u64,
    /// The surface under it, waves and all but what it did to it itself, at even
    /// times from when it touched to when the last has left it (frame y).
    levels: [f32; LEVELS],
    place: Vec2,
}

impl<'a> Thrown<'a> {
    fn of(p: &'a Plunge, wakes: &WaterWakes, body: &WaterBody) -> Thrown<'a> {
        // As wide as it has been: what slides in is a corner at first.
        let half = |a: Vec2, s: &og_env::stir::Stroke| a.max(s.half);
        let half = p.strokes.iter().fold(Vec2::splat(0.01), half);
        Thrown {
            half,
            through: p.through,
            dt: wakes.dt,
            radius: (4.0 * half.x * half.y / PI).sqrt(),
            lively: body.splash.sqrt(),
            seed: splitmix64(p.entity ^ p.tick.rotate_left(32)),
            levels: [p.foot.y; LEVELS],
            place: wakes.place,
            p,
        }
    }

    /// Over the waves of `body`, which carry up what it throws.
    fn over(mut self, body: &WaterBody, origin: Vec3) -> Self {
        let from = self.p.tick as f64 * f64::from(self.dt);
        let each = self.leaving() / (LEVELS - 1) as f32;
        self.levels = std::array::from_fn(|i| {
            let s = i as f32 * each;
            let at = self.middle(s);
            surface_height(body, at, from + f64::from(s), origin).unwrap_or(self.p.foot.y)
        });
        self
    }

    /// When the last water leaves it (s).
    fn leaving(&self) -> f32 {
        let (down, after) = self.lasts();
        let (closes, up) = self.closes();
        (down + after).max(closes + up / GRAVITY)
    }

    /// The middle of its footprint `s` seconds after it touched (frame xz).
    fn middle(&self, s: f32) -> Vec2 {
        let strokes = &self.p.strokes;
        let i = (s / self.dt).clamp(0.0, (strokes.len() - 1) as f32);
        let next = (i as usize + 1).min(strokes.len() - 1);
        self.place + strokes[i as usize].foot.lerp(strokes[next].foot, i.fract())
    }

    /// That on the surface as it stands then, and how fast that rises (m/s).
    fn foot(&self, s: f32) -> (Vec3, f32) {
        let each = self.leaving() / (LEVELS - 1) as f32;
        let i = (s / each).clamp(0.0, (LEVELS - 1) as f32 - 1e-3);
        let (a, b) = (self.levels[i as usize], self.levels[i as usize + 1]);
        let at = self.middle(s).extend(a + (b - a) * i.fract());
        (at.xzy(), (b - a) / each)
    }

    /// Its footprint's half extents then.
    fn footprint(&self, s: f32) -> Vec2 {
        let strokes = &self.p.strokes;
        let i = ((s / self.dt).max(0.0) as usize).min(strokes.len() - 1);
        strokes[i].half.max(Vec2::splat(0.01))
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

    /// How much harder it throws on the side `out`: where it was in first, and
    /// before it when it goes in aslant.
    fn side(&self, out: Vec2) -> f32 {
        let aslant = self.through / self.p.strokes[0].speed.max(1.0);
        (1.0 + 0.45 * aslant.clamp_length_max(1.0).dot(out) + 0.4 * self.p.first.dot(out)).max(0.4)
    }

    /// How long it drove water out (s), and how long the edge of the hole goes
    /// on throwing after it.
    fn lasts(&self) -> (f32, f32) {
        let down = self.p.strokes.len() as f32 * self.dt;
        (down, 0.7 * (self.radius / GRAVITY).sqrt())
    }

    /// The speed water leaves at that one drove out at `speed`, less what the
    /// air takes of it.
    fn leaves(&self, speed: f32) -> f32 {
        let v = speed * self.lively;
        v / (1.0 + v * v / (2.0 * GRAVITY * REACH * self.radius)).sqrt()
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
        let deep = deep.min(6.0 * self.half.min_element());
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

    /// When the last water it threw is back (s).
    fn ends(&self) -> f32 {
        let (closes, up) = self.closes();
        // What it throws last may be thrown hardest.
        let lands = |(i, s): (usize, &og_env::stir::Stroke)| {
            i as f32 * self.dt + 2.6 * self.leaves(s.speed) / GRAVITY
        };
        let lands = (self.p.strokes.iter().enumerate()).map(lands);
        let back = self.throwing() + lands.fold(0.0, f32::max);
        back.max(closes + 3.2 * up / GRAVITY)
    }

    /// How long one lot of strands goes on leaving (s): it throws them lot after lot
    /// for as long as it goes down.
    fn throwing(&self) -> f32 {
        0.9 * (self.radius / GRAVITY).sqrt()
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

/// What a frame draws of them, and with what.
#[derive(Default)]
pub(super) struct Plunges {
    vertices: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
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
        let (Some(v), Some(i)) = (&self.vertices, &self.indices) else {
            return 0;
        };
        let mut calls = 0;
        for (_, range) in self.draws.iter().filter(|d| d.0 == body) {
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, v.slice(..));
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
    /// Lays out the strands of the frame.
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
            if age <= 0.0 || age >= t.ends() {
                continue;
            }
            let t = t.over(body, scene.frame.origin);
            let from = indices.len() as u32;
            let level =
                surface_height(body, t.middle(age), now, scene.frame.origin).unwrap_or(p.foot.y);
            let newest = wakes.ticks.last().map_or(0, |(tick, _)| *tick);
            let mut flying = t.strands();
            flying.extend(t.column(p.tick + p.strokes.len() as u64 <= newest));
            // The furthest first.
            flying.sort_by_cached_key(|s| {
                std::cmp::Reverse((s.middle(age).distance_squared(eye) * 1e3) as u64)
            });
            for s in &flying {
                s.lay(age, eye, level, &mut vertices, &mut indices);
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
        write(
            &mut s.vertices,
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        );
        write(
            &mut s.indices,
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        );
    }

    /// The strands and columns, `share` of a full count.
    pub(super) fn plunge_drops(&mut self, scene: &RenderScene, eye: Vec3, share: f32) {
        let now = seconds(scene);
        let rate = f64::from(scene.frame.tick_rate.max(1.0));
        for (_, body, wakes, p) in each(&scene.world.water, eye).filter(|_| share > 0.0) {
            let t = Thrown::of(p, wakes, body);
            let from = p.tick as f64 / rate;
            if (now - from) as f32 > t.ends() {
                continue;
            }
            let t = t.over(body, scene.frame.origin);
            let newest = wakes.ticks.last().map_or(0, |(tick, _)| *tick);
            let done = p.tick + p.strokes.len() as u64 <= newest;
            let white = body.foam.min(1.0);
            let known = p.strokes.len() as f32 * t.dt;
            let strands = t.strands().into_iter().enumerate();
            let column = t.column(done).into_iter().enumerate();
            for (k, s) in strands.chain(column.map(|(k, s)| (4096 + k, s))) {
                // Not before the tick that throws them.
                let shed = t.drops(k, &s, from, share, white).into_iter().zip(SHED);
                let settled = |i: usize| done || s.parcels[i].left < known;
                let shed = shed.filter(|(_, i)| settled(*i)).map(|(d, _)| d);
                self.falls_frame.spray.extend(shed);
            }
        }
    }
}

impl Thrown<'_> {
    /// A number in 0..1, the `k`th of this plunge's own.
    fn chance(&self, k: u64) -> f32 {
        (splitmix64(self.seed ^ (k << 20)) & 0xffff) as f32 / 65536.0
    }

    /// The strands driven out round it. What of one has left is settled by the
    /// tick it left in, and nothing later changes it.
    fn strands(&self) -> Vec<Strand> {
        let lots = ((self.lasts().0 / self.throwing()).ceil() as u32).max(1);
        (0..lots).flat_map(|lot| self.lot(lot)).collect()
    }

    /// The strands of its `lot`th throw.
    fn lot(&self, lot: u32) -> Vec<Strand> {
        let begins = lot as f32 * self.throwing();
        let last = self.p.strokes.len() - 1;
        let tick = |s: f32| &self.p.strokes[((s / self.dt) as usize).min(last)];
        let hit = tick(begins);
        let half = self.footprint(begins);
        let (_, round) = outline(half, 64);
        let n = (round / 0.45).clamp(8.0, 28.0) as usize;
        // What little water is moved throws little, however fast.
        let deep = hit.volume / self.dt / (round * hit.speed.max(0.5));
        let much = (deep / (0.3 * half.min_element().max(0.05)))
            .min(1.0)
            .sqrt();
        let edge = self.edge(half + 0.04, n);
        // At each place a jet, few of which go far, and round the foot of all of
        // them a hem: low, broad and longer whole.
        let strands = (0..2 * n).filter_map(|k| {
            let of = |j: usize| self.chance(((lot as usize * 64 + k) * 16 + j) as u64);
            let ((edge, way), hem) = (edge[k / 2], k % 2 == 1);
            let (strong, lean, wide) = if hem {
                (0.24 + 0.14 * of(0), 1.1 + 0.6 * of(1), 0.85)
            } else {
                (0.4 + 0.5 * of(0).powf(1.7), 0.6 + 2.0 * of(1) * of(1), 0.5)
            };
            let veer = Vec2::from_angle(1.3 * (of(2) - 0.5)).rotate(way);
            let throws = self.throwing() * (0.6 + 0.8 * of(3));
            let parcels = std::array::from_fn(|i| {
                // The last to leave are the slowest.
                let late = 1.0 - i as f32 / (PARCELS - 1) as f32;
                let when = begins + throws * late * late;
                let (foot, rises) = self.foot(when);
                let up = self.leaves(tick(when).speed) * self.side(way) * strong;
                let up = up * (1.0 - 0.75 * late);
                let along = self.through * (0.25 * up / hit.speed.max(1.0));
                Parcel {
                    left: when,
                    from: foot + edge.extend(0.0).xzy(),
                    moves: thrown(up, veer, LEAN * lean, along) + Vec3::Y * rises,
                }
            });
            let up = parcels[PARCELS - 1].moves.y;
            let much = much * (up / 2.0).min(1.0) * (0.6 + 0.4 * of(4));
            (up > 0.6 && much > 0.03).then(|| Strand {
                parcels,
                wide: wide * round / n as f32,
                much,
                seed: of(5),
            })
        });
        strands.collect()
    }

    /// The strands of the column, once the thing is `done` going under.
    fn column(&self, done: bool) -> Vec<Strand> {
        let (closes, up) = self.closes();
        if !done || up < 1.5 {
            return Vec::new();
        }
        // A long hole closes along all of it: a wall rises, not a spire.
        let foot = (self.half * 0.45).min(Vec2::splat(self.half.min_element() * 2.0));
        let strand = |k: usize| {
            let of = |j: usize| self.chance((4096 + k * 16 + j) as u64);
            // The middle goes highest.
            let off = k as f32 / COLUMN as f32;
            let to = Vec2::from_angle(TAU * of(0)) * (off * foot);
            let to = self.p.axis * to.x + self.p.axis.perp() * to.y;
            let up = up * (1.0 - 0.6 * off) * (0.85 + 0.3 * of(1));
            let rises = 0.8 * up / GRAVITY;
            Strand {
                parcels: std::array::from_fn(|i| {
                    let late = 1.0 - i as f32 / (PARCELS - 1) as f32;
                    let up = up * (1.0 - 0.85 * late);
                    let way = to.normalize_or_zero();
                    let v = thrown(up, way, 0.25 * of(2), self.through * 0.12);
                    let left = closes + rises * late;
                    let (foot, swell) = self.foot(left);
                    Parcel {
                        left,
                        from: foot + to.extend(0.0).xzy(),
                        moves: v + Vec3::Y * swell,
                    }
                }),
                wide: 0.45 * foot.min_element(),
                much: (up / 3.0).min(1.0),
                seed: of(3),
            }
        };
        (0..COLUMN).map(strand).collect()
    }

    /// The drops a strand sheds, which fly beside it and on where it has gone.
    fn drops(
        &self,
        k: usize,
        strand: &Strand,
        from: f64,
        share: f32,
        white: f32,
    ) -> [InternalSystem; SHED.len()] {
        let size = self.radius.sqrt().clamp(0.4, 1.6);
        SHED.map(|i| {
            let Parcel {
                left: when,
                from: foot,
                moves: velocity,
            } = strand.parcels[i];
            let speed = velocity.length();
            let flies = 2.0 * velocity.y / GRAVITY + 0.1;
            let seed = splitmix64(self.seed ^ (k * PARCELS + i) as u64);
            let many = ((170.0 * strand.much * share).ceil() as u32).max(1);
            let at = (from + f64::from(when)).rem_euclid(CYCLE) as f32;
            InternalSystem {
                id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                seed,
                transform: Mat4::from_rotation_translation(
                    Quat::from_rotation_arc(Vec3::Y, velocity.normalize_or(Vec3::Y)),
                    foot,
                ),
                emitter: ParticleEmitter {
                    duration: CYCLE as f32,
                    max_particles: many,
                    bursts: vec![Burst::once(at, many)],
                    rate: 0.0,
                    shape: EmitterShape::Cone {
                        angle_degrees: 11.0,
                        radius: strand.wide,
                    },
                    lifetime: [0.6 * flies, 1.05 * flies],
                    speed: [0.75 * speed, 1.15 * speed],
                    size: [0.008 * size, 0.032 * size],
                    color: [0.92, 0.96, 1.0, 0.85 * white],
                    color_over_life: fades(),
                    gravity: -Vec3::Y * GRAVITY,
                    drag: 0.2,
                    wind: 0.2,
                    ..drops()
                },
            }
        })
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
    let hardest = p.strokes.iter().fold(0.0f32, |v, s| v.max(s.speed));
    let first = t.leaves(hardest);
    let flies = 2.0 * first / GRAVITY;
    // Full in some tenths of a second, the fainter the less it was thrown.
    let much = (first / 4.0).min(1.0);
    let mut out = Vec::new();
    // Where it went in, the water churns until the hole has closed.
    if age < closes.max(down + after) + 0.3 {
        out.push((Vec2::ZERO, t.half * 1.15 + 0.1, 0.0, 0.5 * much));
    }
    // The strands come down from its foot out to its rim.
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
