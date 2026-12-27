//! What a thing that comes down into water throws up ([`Plunge`]), laid out from
//! the tick's own record of how it went under, whatever it is and whichever
//! water it fell in.
//!
//! The water driven out from under it leaves the edge of its footprint in
//! **jets** ([`Jet`]), lot after lot for as long as it goes down, all of its water
//! at the speed the thing had in its tick and flying free since. All round, a low
//! broad **hem** of them; over it a few that go far, no two alike, more and harder
//! where the thing was in first and towards where it was going. Where the hole it
//! made closes, the **column** goes up as jets of the same kind. All of them are
//! drops alone, fine and close at the foot of a jet and further apart the further
//! they get, and they fly until they are back in the water, which hides them.
//! Where it all comes down again it is foam ([`foam`]).

use super::body::{WaterBody, WaterWakes};
use super::extent::{rest_height, seconds, surface_height};
use super::parted::drops;
use super::prepare::WaterRenderer;
use crate::particles::InternalSystem;
use crate::{Burst, ColorCurve, EmitterShape, ParticleEmitter, ParticleNoise, RenderScene};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;
use og_env::ocean::GRAVITY;
use og_env::stir::Plunge;
use std::f32::consts::{PI, TAU};

const ID_TAG: u64 = 0x91e6 << 48;
/// How far from the eye any is drawn (m).
const FAR: f32 = 140.0;
/// The emission cycle, longer than any drop flies (s).
const CYCLE: f64 = 6.0;
/// How far water goes before the air has taken half its height, in radii of
/// what threw it: a thin one is drops at once, which the air stops.
const REACH: f32 = 9.0;
/// The slope a jet leaves the water at, out over up.
const LEAN: f32 = 0.48;
/// How far apart in time the surface under one is read (s).
const LEVELS: f32 = 0.25;
/// The jets of a column.
const COLUMN: usize = 7;
/// The moments a jet's water leaves at, its first and fastest first, and how often
/// within each.
const MOMENTS: usize = 3;
const PULSES: usize = 4;

/// Water that leaves one place over a moment, each part of it at its own speed.
struct Jet {
    /// When each part leaves (s after the thing touched), from where and how fast.
    parts: [(f32, Vec3, Vec3); MOMENTS],
    /// How long each part goes on leaving (s).
    lasts: f32,
    /// How wide it is where it starts (m), and how far it opens (degrees).
    wide: f32,
    opens: f32,
    /// How many drops there are of it, of a full one's.
    much: f32,
    seed: u64,
}

impl Jet {
    /// How long until the fastest of its `i`th part is in the water again,
    /// wherever a swell has that (s).
    fn flies(&self, i: usize) -> f32 {
        2.4 * self.parts[i].2.y.max(0.0) / GRAVITY + 0.35
    }
}

/// What throws the water, from its record.
struct Thrown<'a> {
    p: &'a Plunge,
    /// The half extents of its footprint, all of it.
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
    levels: Vec<f32>,
    place: Vec2,
}

impl<'a> Thrown<'a> {
    fn of(p: &'a Plunge, wakes: &WaterWakes, body: &WaterBody) -> Thrown<'a> {
        let half = p.half.max(Vec2::splat(0.01));
        Thrown {
            half,
            through: p.through,
            dt: wakes.dt,
            radius: (4.0 * half.x * half.y / PI).sqrt(),
            lively: body.splash.sqrt(),
            seed: splitmix64(p.entity ^ p.tick.rotate_left(32)),
            levels: vec![p.foot.y; 2],
            place: wakes.place,
            p,
        }
    }

    /// Over the waves of `body`, which carry up what it throws.
    fn over(mut self, body: &WaterBody, origin: Vec3) -> Self {
        let from = self.p.tick as f64 * f64::from(self.dt);
        let level = |i: usize| {
            let s = i as f32 * LEVELS;
            let at = self.place + self.p.foot.xz() + self.p.through * s;
            surface_height(body, at, from + f64::from(s), origin).unwrap_or(self.p.foot.y)
        };
        self.levels = (0..(self.leaving() / LEVELS) as usize + 2)
            .map(level)
            .collect();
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
        let last = (self.levels.len() - 1) as f32;
        let i = (s / LEVELS).clamp(0.0, last - 1e-3);
        let (a, b) = (self.levels[i as usize], self.levels[i as usize + 1]);
        let at = self.middle(s).extend(a + (b - a) * i.fract());
        (at.xzy(), (b - a) / LEVELS)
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

    /// How long one lot of jets goes on leaving (s): it throws them lot after lot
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

/// The drops in the air. What a tick threw is laid out once and kept until it
/// is back in the water.
#[derive(Default)]
pub(super) struct Plunges {
    kept: Vec<Kept>,
}

struct Kept {
    /// The scene, the history, the thing and the tick it touched at.
    of: (u64, u64, u64, u64),
    /// Until when after that its jets are laid out (s), and whether what comes
    /// up behind it is.
    known: f32,
    closed: bool,
    /// The frame's origin it is laid out from.
    origin: Vec3,
    /// Each with when it is back (s after it touched).
    systems: Vec<(f32, InternalSystem)>,
}

impl WaterRenderer {
    /// Throws the drops, `share` of a full count.
    pub(super) fn plunge(&mut self, scene: &RenderScene, eye: Vec3, share: f32) {
        let now = seconds(scene);
        let rate = f64::from(scene.frame.tick_rate.max(1.0));
        let origin = scene.frame.origin;
        let mut kept = std::mem::take(&mut self.plunges.kept);
        for (_, body, wakes, p) in each(&scene.world.water, eye).filter(|_| share > 0.0) {
            let t = Thrown::of(p, wakes, body);
            let from = p.tick as f64 / rate;
            let age = (now - from) as f32;
            if age > t.ends() {
                continue;
            }
            let of = (scene.id(), wakes.epoch, p.entity, p.tick);
            let known = kept.iter().position(|k| k.of == of);
            let mut k = known.map_or_else(
                || Kept {
                    of,
                    known: 0.0,
                    closed: false,
                    origin,
                    systems: Vec::new(),
                },
                |i| kept.swap_remove(i),
            );
            let newest = wakes.ticks.last().map_or(0, |(tick, _)| *tick);
            let until = if p.tick + p.strokes.len() as u64 <= newest {
                f32::INFINITY
            } else {
                p.strokes.len() as f32 * t.dt
            };
            let closes = !k.closed && until.is_infinite() && age >= t.closes().0;
            if until > k.known || closes {
                let t = t.over(body, origin);
                let mut jets = Vec::new();
                if until > k.known {
                    jets = t.jets();
                }
                let driven = jets.len();
                if closes {
                    jets.extend(t.column());
                }
                let white = body.foam.min(1.0);
                for (j, jet) in jets.iter().enumerate() {
                    for (i, part) in jet.parts.iter().enumerate() {
                        // Each from the tick that throws it.
                        let back = part.0 + jet.lasts + jet.flies(i);
                        if back > age && (j >= driven || (k.known..until).contains(&part.0)) {
                            let drops = t.drops(jet, i, from, share, white);
                            k.systems.extend(drops.map(|d| (back, d)));
                        }
                    }
                }
                k.known = until;
                k.closed |= closes;
            }
            k.systems.retain(|(back, _)| *back > age);
            let moved = (k.origin - origin).extend(0.0);
            let spray = &mut self.falls_frame.spray;
            spray.extend(k.systems.iter().map(|(_, s)| {
                let mut s = s.clone();
                s.transform.w_axis += moved;
                s
            }));
            self.plunges.kept.push(k);
        }
    }
}

impl Thrown<'_> {
    /// A number in 0..1, the `k`th of this plunge's own.
    fn chance(&self, k: u64) -> f32 {
        (splitmix64(self.seed ^ (k << 20)) & 0xffff) as f32 / 65536.0
    }

    /// The jets driven out round it. What of one has left is settled by the
    /// tick it left in.
    fn jets(&self) -> Vec<Jet> {
        let lots = ((self.lasts().0 / self.throwing()).ceil() as u64).max(1);
        (0..lots).flat_map(|lot| self.lot(lot)).collect()
    }

    /// The jets of its `lot`th throw.
    fn lot(&self, lot: u64) -> Vec<Jet> {
        const PLACES: usize = 64;
        const STAGES: usize = 4;
        let last = self.p.strokes.len() - 1;
        let tick = |s: f32| &self.p.strokes[((s / self.dt) as usize).min(last)];
        // What of it is in grows while it throws: when, the edge of that and how
        // long it is, and how much leaves it.
        let stages: [_; STAGES] = std::array::from_fn(|i| {
            let begins = (lot as f32 + i as f32 / STAGES as f32) * self.throwing();
            let (hit, half) = (tick(begins), self.footprint(begins));
            let (_, round) = outline(half, 1);
            // What little water is moved throws little, however fast.
            let deep = hit.volume / self.dt / (round * hit.speed.max(0.5));
            let full = (deep / (0.3 * half.min_element().max(0.05)))
                .min(1.0)
                .sqrt();
            (begins, self.edge(half + 0.04, PLACES), round, full)
        });
        let (_, round) = outline(self.half, 1);
        let hems = (round / 0.6).clamp(8.0, 28.0) as usize;
        let far = (round / 0.55).clamp(6.0, 30.0) as usize;
        let jet = |k: usize| {
            let key = (lot * 64 + k as u64) * 16;
            let of = |j: u64| self.chance(key + j);
            let hem = k < hems;
            // The hem's follow on one another; the rest leave from anywhere.
            let along = if hem {
                (k as f32 + 0.8 * of(0)) / hems as f32
            } else {
                of(0)
            };
            // The hem leaves as each part comes in, the rest whenever.
            let stage = if hem {
                k % STAGES
            } else {
                (of(7) * STAGES as f32) as usize
            };
            let (begins, edge, long, full) = &stages[stage];
            let (edge, way) = edge[(along * PLACES as f32) as usize % PLACES];
            let side = self.side(way);
            // Few go far, and few hold much: most of both is in some of them.
            let (strong, lean, much, wide, opens) = if hem {
                let much = 0.35 + 0.7 * of(4);
                (0.2 + 0.3 * of(1), 0.8 + 1.0 * of(2), much, 0.8, 24.0)
            } else {
                let much = 0.25 + 1.6 * of(4).powi(3);
                let strong = 0.26 + 0.74 * of(1).powf(2.2);
                (
                    strong,
                    0.3 + 2.4 * of(2) * of(2),
                    much,
                    0.12,
                    6.0 + 12.0 * of(5),
                )
            };
            let veer = Vec2::from_angle(1.3 * (of(3) - 0.5)).rotate(way);
            let throws = self.throwing() * (0.4 + 0.8 * of(6));
            let parts = std::array::from_fn(|i| {
                // The last to leave are the slowest.
                let late = i as f32 / MOMENTS as f32;
                let when = begins + throws * late * late;
                let (foot, rises) = self.foot(when);
                let up = self.leaves(tick(when).speed) * side * strong * (1.0 - 0.7 * late);
                let along = self.through * (0.25 * up / tick(when).speed.max(1.0));
                let moves = thrown(up, veer, LEAN * lean, along) + Vec3::Y * rises;
                (when, foot + edge.extend(0.0).xzy(), moves)
            });
            let up = parts[0].2.y;
            let much = full * much * (long / round).min(1.0) * side * side * (up / 2.0).min(1.0);
            (up > 0.6 && much > 0.03).then(|| Jet {
                parts,
                lasts: throws / MOMENTS as f32,
                wide: wide * round / hems as f32,
                opens,
                much,
                seed: splitmix64(self.seed ^ key),
            })
        };
        (0..hems + far).filter_map(jet).collect()
    }

    /// The jets of the column, as the hole closes.
    fn column(&self) -> Vec<Jet> {
        let (closes, up) = self.closes();
        if up < 1.5 {
            return Vec::new();
        }
        // A long hole closes along all of it: a wall rises, not a spire.
        let foot = (self.half * 0.45).min(Vec2::splat(self.half.min_element() * 2.0));
        let jet = |k: usize| {
            let key = 1 << 20 | (k as u64 * 16);
            let of = |j: u64| self.chance(key + j);
            // The middle goes highest.
            let off = k as f32 / COLUMN as f32;
            let to = Vec2::from_angle(TAU * of(0)) * (off * foot);
            let to = self.p.axis * to.x + self.p.axis.perp() * to.y;
            let up = up * (1.0 - 0.7 * off) * (0.7 + 0.5 * of(1));
            let rises = 0.6 * up / GRAVITY;
            Jet {
                parts: std::array::from_fn(|i| {
                    let late = i as f32 / MOMENTS as f32;
                    let way = to.normalize_or_zero();
                    let v = thrown(
                        up * (1.0 - 0.8 * late),
                        way,
                        0.3 * of(2),
                        self.through * 0.12,
                    );
                    let left = closes + rises * late;
                    let (foot, swell) = self.foot(left);
                    (left, foot + to.extend(0.0).xzy(), v + Vec3::Y * swell)
                }),
                lasts: rises / MOMENTS as f32,
                wide: 0.4 * foot.min_element(),
                opens: 8.0,
                much: 1.5 * (up / 3.0).min(1.0),
                seed: splitmix64(self.seed ^ key),
            }
        };
        (0..COLUMN).map(jet).collect()
    }

    /// The drops of a jet's `i`th part: the fine ones that make it white, and few
    /// that can be told apart.
    fn drops(
        &self,
        jet: &Jet,
        i: usize,
        from: f64,
        share: f32,
        white: f32,
    ) -> impl Iterator<Item = InternalSystem> {
        let size = self.radius.sqrt().clamp(0.4, 1.4);
        let (left, foot, moves) = jet.parts[i];
        let speed = moves.length();
        let flies = jet.flies(i);
        let turn = Quat::from_rotation_arc(Vec3::Y, moves.normalize_or(Vec3::Y));
        let of = |coarse: bool| {
            // As dense a small one's as a great one's, over the less it fills.
            let fills = (0.5 * self.radius).clamp(0.1, 1.5);
            let (many, sizes, opens, slowest, drag, alpha) = if coarse {
                (260.0, [0.014, 0.045], 1.4, 0.4, 0.1, 2.0)
            } else {
                (1300.0, [0.006, 0.02], 1.0, 0.2, 0.45, 1.5)
            };
            let each = ((many * fills * jet.much * share / PULSES as f32).ceil() as u32).max(1);
            let seed = splitmix64(jet.seed ^ (2 * i + usize::from(coarse)) as u64);
            let burst = |k: usize| {
                let at = left + jet.lasts * k as f32 / PULSES as f32;
                let at = (from + f64::from(at)).rem_euclid(CYCLE) as f32;
                Burst::once(at, each)
            };
            InternalSystem {
                start: 0,
                id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                seed,
                transform: Mat4::from_rotation_translation(turn, foot),
                emitter: ParticleEmitter {
                    duration: CYCLE as f32,
                    max_particles: each * PULSES as u32,
                    bursts: (0..PULSES).map(burst).collect(),
                    rate: 0.0,
                    shape: EmitterShape::Cone {
                        angle_degrees: opens * jet.opens,
                        radius: jet.wide,
                    },
                    lifetime: [flies, flies],
                    speed: [slowest * speed, 1.12 * speed],
                    size: sizes.map(|s| s * size),
                    color: [0.92, 0.96, 1.0, alpha * white],
                    // The water takes them, not their age.
                    color_over_life: ColorCurve::constant([1.0; 4]),
                    gravity: -Vec3::Y * GRAVITY,
                    drag,
                    wind: 0.3,
                    // Eddies draw them into threads and clots.
                    noise: ParticleNoise {
                        strength: 1.6 * speed,
                        frequency: 1.6 / size,
                        scroll: 0.2,
                    },
                    ..drops()
                },
            }
        };
        [Some(of(false)), (i == 0).then(|| of(true))]
            .into_iter()
            .flatten()
    }
}

/// Which way over a footprint's edge, `lean` over `up` and `along` with it.
fn thrown(up: f32, way: Vec2, lean: f32, along: Vec2) -> Vec3 {
    let over = way * (lean * up) + along;
    Vec3::new(over.x, up, over.y)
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
        let off = t.middle(age) - t.place - p.foot.xz();
        out.push((off, t.footprint(age) * 1.15 + 0.1, 0.0, 0.5 * much));
    }
    // It all comes down from its foot out to its rim.
    let lands = (age - 0.35 * flies) / (0.75 * flies).max(1e-3);
    if (0.0..1.0).contains(&lands) {
        let reach = t.radius + LEAN * first * flies * (0.15 + 0.3 * lands);
        let band = 0.25 * LEAN * first * flies + 0.3;
        out.push((
            t.through * (0.2 * age),
            Vec2::splat(reach),
            band,
            0.13 * much,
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
