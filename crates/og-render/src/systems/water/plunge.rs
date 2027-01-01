//! What a thing that comes down into water throws up ([`Plunge`]), laid out from
//! the tick's own record of how it went under, whatever it is and whichever
//! water it fell in.
//!
//! The water driven out from under it leaves all along the edge of what is in of
//! its footprint, for as long as it goes down: a sheet of it ([`Sheet`]) every
//! moment, at the speed the thing had then and flying free since. How hard and how
//! much changes smoothly along that edge and from one moment to the next, more
//! where the thing was in first and towards where it was going, so that it stands
//! up as one curtain with tongues in it. Where the hole it made closes, the
//! **column** goes up. Most of the water of a sheet is a mist too fine to tell a
//! drop in, dense at its foot and thinner the further it gets; the few drops that
//! can be told apart outrun it to its rim, and all fall until they are back in the
//! water, which hides them. Where it comes down again it is foam ([`foam`]).

use super::body::{WaterBody, WaterWakes};
use super::extent::{rest_height, seconds, surface_height};
use super::parted::drops;
use super::prepare::WaterRenderer;
use crate::particles::InternalSystem;
use crate::{
    Burst, ColorCurve, Curve, EmitterShape, ParticleAlign, ParticleEmitter, ParticleNoise,
    RenderScene,
};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;
use og_env::ocean::GRAVITY;
use og_env::stir::Plunge;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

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
/// The points a sheet leaves from, and how often within its moment.
const POINTS: usize = 512;
const PULSES: usize = 4;
/// The moments a column rises in.
const RISES: usize = 3;

/// The water that leaves over a moment, from everywhere it does.
pub(super) struct Sheet {
    /// When it leaves (s after the thing touched), and how long it goes on (s).
    pub left: f32,
    pub lasts: f32,
    /// The middle of where from (frame).
    pub foot: Vec3,
    /// The places round that, each with its water's velocity (m/s).
    pub from: Vec<(Vec3, Vec3)>,
    /// How much water it is, as metres of a full one's edge.
    pub much: f32,
    pub seed: u64,
}

impl Sheet {
    fn fastest(&self) -> f32 {
        let speeds = self.from.iter().map(|(_, v)| v.length());
        speeds.fold(0.1, f32::max)
    }

    /// How long until its highest drops are in the water again, wherever a swell
    /// has that (s).
    fn flies(&self) -> f32 {
        let up = self.from.iter().fold(0.0f32, |up, (_, v)| up.max(v.y));
        2.4 * up / GRAVITY + 0.35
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
        let back = self.lasts().1 + self.moment() + lands.fold(0.0, f32::max);
        back.max(closes + 3.2 * up / GRAVITY)
    }

    /// How long one sheet goes on leaving (s): it throws one after another for as
    /// long as it goes down.
    fn moment(&self) -> f32 {
        (0.23 * (self.radius / GRAVITY).sqrt()).max(0.08)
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
    /// Until when after that its sheets are laid out (s), and whether what comes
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
                let mut sheets = Vec::new();
                if until > k.known {
                    sheets = t.sheets(k.known, until);
                }
                if closes {
                    sheets.extend(t.column());
                }
                let white = body.foam.min(1.0);
                for sheet in &sheets {
                    let back = sheet.left + sheet.lasts + sheet.flies();
                    if back > age {
                        let thrown = sheet.water(from, share, white, t.size());
                        k.systems.extend(thrown.map(|d| (back, body.throws(d))));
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

    /// How strong it is `u` of the way round (0..1) and `s` seconds in, in 0..1:
    /// tongues about as wide as `wide` of them make a round, that come and go.
    fn tongues(&self, u: f32, s: f32, wide: f32) -> f32 {
        let octave = |n: u64, key: u64| {
            let (x, t) = (u * n as f32, s / 0.3);
            let (i, r) = (x as u64, t as u64);
            let at = |i: u64, r: u64| self.chance(key + (r * 256 + i % n) * 4);
            let ease = |f: f32| f * f * (3.0 - 2.0 * f);
            let (f, g) = (ease(x.fract()), ease(t.fract()));
            let row = |r: u64| at(i, r) + (at(i + 1, r) - at(i, r)) * f;
            row(r) + (row(r + 1) - row(r)) * g
        };
        let n = wide.clamp(4.0, 40.0) as u64;
        0.6 * octave(n, 1) + 0.4 * octave(3 * n, 2)
    }

    /// The sheets driven out round it from `known` until `until` (s after it
    /// touched): what leaves at a moment is settled by the ticks until then.
    fn sheets(&self, known: f32, until: f32) -> Vec<Sheet> {
        let (down, after) = self.lasts();
        let last = if until.is_finite() {
            until
        } else {
            down + after
        };
        let moment = self.moment();
        let first = (known / moment).ceil() as u64;
        (first..)
            .take_while(|k| (*k as f32) * moment < last)
            .filter_map(|k| self.sheet(k, down, after))
            .collect()
    }

    /// Its `k`th sheet.
    fn sheet(&self, k: u64, down: f32, after: f32) -> Option<Sheet> {
        const PLACES: usize = 128;
        let (left, last) = (k as f32 * self.moment(), self.p.strokes.len() - 1);
        let hit = &self.p.strokes[((left / self.dt) as usize).min(last)];
        // It has stopped, and the edge of the hole goes on for a while.
        let spent = 1.0 - ((left - down) / after).clamp(0.0, 1.0);
        let up = self.leaves(hit.speed) * spent;
        if up < 0.6 {
            return None;
        }
        let half = self.footprint(left);
        let (edge, long) = outline(half + 0.04, PLACES);
        let size = self.size();
        // What little water is moved throws little, however fast.
        let deep = hit.volume / self.dt / (long * hit.speed.max(0.5));
        let full = (deep / (0.3 * half.min_element().max(0.05)))
            .min(1.0)
            .sqrt();
        let turned = |v: Vec2| self.p.axis * v.x + self.p.axis.perp() * v.y;
        // How hard each place throws, and how much of it is before the next.
        let mut sum = 0.0;
        let places: Vec<_> = (edge.iter().enumerate())
            .map(|(i, (at, out))| {
                let out = turned(*out);
                let tongue = self.tongues(i as f32 / PLACES as f32, left, long / (1.2 * size));
                let hard = self.side(out) * (0.35 + 0.8 * tongue.powf(1.7));
                sum += hard * hard.min(1.0);
                (turned(*at), out, hard, sum)
            })
            .collect();
        let (foot, rises) = self.foot(left);
        let along = self.through * (0.25 * up / hit.speed.max(1.0));
        let from = (0..POINTS).map(|j| {
            let of = |n: u64| self.chance((1 << 24) + ((k << 12) + j as u64) * 8 + n);
            let want = sum * (j as f32 + of(0)) / POINTS as f32;
            let i = places.partition_point(|p| p.3 <= want).min(PLACES - 1);
            let (a, b) = (&places[i], &places[(i + 1) % PLACES]);
            let f = of(1);
            let at = a.0.lerp(b.0, f) + a.1 * (0.06 * size * of(2));
            let up = up * (a.2 + (b.2 - a.2) * f) * (0.8 + 0.4 * of(3));
            let veer = Vec2::from_angle(0.9 * (of(4) - 0.5));
            let way = veer.rotate(a.1.lerp(b.1, f).normalize_or(a.1));
            let lean = LEAN * (0.35 + 1.5 * of(5) * of(5));
            let moves = thrown(up, way, lean, along) + Vec3::Y * rises;
            (at.extend(0.0).xzy(), moves)
        });
        Some(Sheet {
            left,
            lasts: self.moment(),
            foot,
            from: from.collect(),
            much: full * long * (sum / PLACES as f32).min(1.5) * (up / 3.0).min(1.0),
            seed: splitmix64(self.seed ^ (k << 8)),
        })
    }

    /// The column, as the hole closes.
    fn column(&self) -> Vec<Sheet> {
        let (closes, up) = self.closes();
        if up < 1.5 {
            return Vec::new();
        }
        // A long hole closes along all of it: a wall rises, not a spire.
        let half = (self.half * 0.45).min(Vec2::splat(self.half.min_element() * 2.0));
        let lasts = 0.6 * up / GRAVITY / RISES as f32;
        let rise = |k: usize| {
            let left = closes + lasts * k as f32;
            let (foot, rises) = self.foot(left);
            let up = up * (1.0 - 0.8 * k as f32 / RISES as f32);
            let from = (0..POINTS).map(|j| {
                let of = |n: u64| self.chance((1 << 32) + ((k << 12) + j) as u64 * 8 + n);
                // The middle goes highest, and no two parts of it alike.
                let off = of(0).sqrt();
                let round = of(1);
                let to = Vec2::from_angle(TAU * round) * (off * half);
                let to = self.p.axis * to.x + self.p.axis.perp() * to.y;
                let tongue = self.tongues(round, left, 5.0);
                let up = up * (1.0 - 0.6 * off) * (0.5 + 0.8 * tongue);
                let way = to.normalize_or_zero();
                let moves = thrown(up, way, 0.3 * off * of(2), self.through * 0.12);
                (to.extend(0.0).xzy(), moves + Vec3::Y * rises)
            });
            Sheet {
                left,
                lasts,
                foot,
                from: from.collect(),
                much: 4.0 * half.element_sum() * (up / 3.0).min(1.0),
                seed: splitmix64(self.seed ^ (1 << 40 | k as u64)),
            }
        };
        (0..RISES).map(rise).collect()
    }

    /// How large its drops and its tongues are, of what a boat throws up.
    fn size(&self) -> f32 {
        self.radius.sqrt().clamp(0.4, 1.4)
    }
}

impl Sheet {
    /// The water of a sheet: the mist most of it is, and few drops.
    pub fn water(
        &self,
        from: f64,
        share: f32,
        white: f32,
        size: f32,
    ) -> impl Iterator<Item = InternalSystem> {
        let (fastest, flies) = (self.fastest(), self.flies());
        let radius = self.from.iter().map(|(p, _)| p.length());
        let radius = radius.fold(0.0, f32::max);
        let points: Arc<[_]> = (self.from.iter())
            .flat_map(|(p, v)| [p.extend(1.0), (*v / fastest).extend(0.0)])
            .map(|v| v.to_array())
            .collect();
        let system = |kind: u64, many: f32, emitter: ParticleEmitter| {
            let each = ((many * self.much * share / PULSES as f32).ceil() as u32).max(1);
            let seed = splitmix64(self.seed ^ kind);
            let burst = |k: usize| {
                let at = self.left + self.lasts * k as f32 / PULSES as f32;
                let at = (from + f64::from(at)).rem_euclid(CYCLE) as f32;
                Burst::once(at, each)
            };
            InternalSystem {
                start: 0,
                points: Some(points.clone()),
                id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                seed,
                transform: Mat4::from_translation(self.foot),
                emitter: ParticleEmitter {
                    duration: CYCLE as f32,
                    max_particles: each * PULSES as u32,
                    bursts: (0..PULSES).map(burst).collect(),
                    rate: 0.0,
                    shape: EmitterShape::Points { radius },
                    gravity: -Vec3::Y * GRAVITY,
                    ..emitter
                },
            }
        };
        let mist = ParticleEmitter {
            lifetime: [0.4 * flies, 0.85 * flies],
            speed: [0.03 * fastest, 0.9 * fastest],
            size: [0.025 * size, 0.09 * size],
            // It thins as it spreads.
            size_over_life: Curve::new(&[(0.0, 0.6), (0.4, 1.3), (1.0, 2.0)]),
            color: [1.0, 1.0, 1.0, 0.45 * white],
            color_over_life: ColorCurve::new(&[
                (0.0, [1.0; 4]),
                (0.25, [1.0, 1.0, 1.0, 0.7]),
                (0.55, [1.0, 1.0, 1.0, 0.2]),
                (1.0, [1.0, 1.0, 1.0, 0.0]),
            ]),
            drag: 0.8,
            wind: 0.6,
            // Eddies draw it into threads and clots.
            noise: ParticleNoise {
                strength: 2.0 * fastest,
                frequency: 1.2 / size,
                scroll: 0.3,
            },
            align: ParticleAlign::Velocity { stretch: 0.025 },
            ..drops()
        };
        let drops = ParticleEmitter {
            lifetime: [flies, flies],
            speed: [0.35 * fastest, 1.15 * fastest],
            size: [0.006 * size, 0.014 * size],
            color: [1.0, 1.0, 1.0, 1.1 * white],
            // The water takes them, not their age.
            color_over_life: ColorCurve::constant([1.0; 4]),
            drag: 0.12,
            wind: 0.3,
            noise: ParticleNoise {
                strength: 0.8 * fastest,
                frequency: 1.6 / size,
                scroll: 0.2,
            },
            ..drops()
        };
        [
            system(0, 3200.0 / size, mist),
            system(1, 1800.0 / size, drops),
        ]
        .into_iter()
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
