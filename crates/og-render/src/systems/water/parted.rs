//! The water that what goes through it throws ([`WaterCut::through`]): a sheet
//! to either side of a bow, one out from under each wheel, what the wheels that
//! go first push up before them and what a tread flings up behind, what an edge
//! that comes down on it drives out (a hull that slams; what falls in from over
//! it is [`super::plunge`]'s), the drips of what came out
//! ([`WaterWakes::drips`]), and where a sheet comes down again the crown it
//! splashes up and the foam it leaves ([`Landing`]).
//! As a plunge's, most of a sheet is a mist too fine to tell a drop in, white
//! where it is dense, and the drops that can be told apart are few and small.
//! Each is one emitter that goes along with the thing, thrown by the cut
//! alone: how fast it goes, how deep and how wide, whatever it is. A hull's
//! leaves all along what cuts the water, and the more it shoves aside the higher
//! that goes and the broader its wisps are: a ship throws no more of them than a
//! dinghy does.

use super::body::{WaterBody, WaterCut, WaterWakes};
use super::extent::surface_height;
use super::prepare::WaterRenderer;
use crate::particles::InternalSystem;
use crate::{
    ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, ParticleNoise,
    RenderScene, SimulationSpace,
};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use og_core::hash::splitmix64;
use og_env::draft::Draft;
use og_env::ocean::GRAVITY;
use og_env::stir::Drip;
use std::cell::OnceCell;

const ID_TAG: u64 = 0xba27 << 48;
/// The most emitters at once, and how far from the eye there are any (m).
const MOST: usize = 72;
const FAR: f32 = 140.0;
/// The drops a second of a full sheet and of what drips, and the longest
/// either flies (s).
const SHEET: f32 = 420.0;
/// Those of a hull's, driven aside and struck out: many and fine, which break up
/// the edges of its wisps.
const HULLS: f32 = 2500.0;
const SLAM: f32 = 5400.0;
const VEILS: f32 = 600.0;
/// The wisps a second of a hull's whole sheet, one side of it: so many that each
/// is too thin to tell from the next.
const SWATHES: f32 = 2400.0;
const CROWNS: f32 = 300.0;
const DRIPS: f32 = 120.0;
const FLIGHT: f32 = 1.3;
/// The longest what a hull throws flies (s): as many are in the air as if it
/// were [`FLIGHT`].
const SOARS: f32 = 3.2;
const FALL: f32 = 0.45;
/// The water a wheel drives out in a second (m³) that makes one full sheet, and
/// the most sheets' worth of drops it throws.
const DRIVES: f32 = 0.05;
const FULLEST: f32 = 4.0;
/// How far a hull shoves the water aside (m, the root of its half section)
/// where its sheet is full, and how much faster a larger one throws, by how many
/// times as far: thicker water holds together and the air stops less of it.
const SHOVES: f32 = 0.2;
const LOFTS: f32 = 0.35;
/// The head (m) under which a part of a hull is only just in the water.
const WETS: f32 = 0.1;
/// The most of it (m) over what was as good as out of the water, and strikes that
/// as it comes in.
const BARE: f32 = 0.15;
/// Nothing comes down faster than this (m/s).
const CLOSES: f32 = 30.0;

/// What throws it, of one thing: 0 and 1 its sides, 2 its tread, then these.
const DRIP: u64 = 3;
const SLAMS: u64 = 4;
/// Added to one of those for the veil of finer water round its drops.
const VEIL: u64 = 8;
/// What the first wheels push up before them, past all of those with their veils.
const BOW: u64 = 16;
/// Added to one of those for the crown where its sheet comes down.
const CROWN: u64 = 32;
/// How long after it came down one still splashes, unless the next has (s).
const SPLASHES: f32 = 0.06;

#[derive(Default)]
pub(super) struct Parted {
    scene: u64,
    jets: Vec<Jet>,
    landings: Vec<Landing>,
}

/// Where most of a sheet comes down again, and how it does.
struct Landing {
    epoch: u64,
    of: (u64, u8, u64),
    /// The ticks it was thrown and is back at.
    thrown: u64,
    back: u64,
    /// From the water's place (xz), how far to either side along it, and how
    /// far round that.
    at: Vec2,
    along: Vec2,
    round: f32,
    velocity: Vec3,
    share: f32,
    size: f32,
    /// The surface there as it comes down (frame y), once it has.
    level: OnceCell<Option<f32>>,
}

struct Jet {
    /// When it last threw any, and when the last of that is down (s).
    at: f64,
    down: f64,
    system: InternalSystem,
}

/// Water thrown from `from` at `velocity` (frame), the share of a full
/// emitter's and how coarse its drops are.
struct Throw {
    kind: u64,
    from: Vec3,
    velocity: Vec3,
    share: f32,
    radius: f32,
    size: f32,
    /// Half the line a hull's leaves from; a wheel's leaves from a disc.
    along: Vec2,
}

impl Throw {
    fn hull(&self) -> bool {
        self.along != Vec2::ZERO
    }

    /// How long its highest are in the air (s).
    fn flight(&self) -> f32 {
        let longest = if self.hull() { SOARS } else { FLIGHT };
        (2.2 * self.velocity.y / GRAVITY).clamp(0.2, longest)
    }

    /// The share of its emitter's that it throws: fewer a second of what flies
    /// longer. A weak blow drives up a thin sheet of finer wisps, not a few of a
    /// strong one's.
    fn emission(&self) -> f32 {
        let share = if self.slams() {
            self.share.sqrt()
        } else {
            self.share / self.fullest()
        };
        share * (FLIGHT / self.flight()).min(1.0)
    }

    /// How coarse its drops are: a larger sheet has larger wisps, but tears into
    /// drops much as a small one does.
    fn drops(&self) -> f32 {
        self.size.min(self.size.sqrt())
    }

    /// Where it leaves from, +y the way it goes and +x along a hull's line, and by
    /// how much each strays from that way (degrees), if the shape does not say.
    fn shape(&self, angle_degrees: f32) -> (EmitterShape, f32) {
        if self.hull() {
            let half = self.along.length();
            (EmitterShape::Line { half }, angle_degrees)
        } else {
            let radius = self.radius;
            (
                EmitterShape::Cone {
                    angle_degrees,
                    radius,
                },
                0.0,
            )
        }
    }

    fn slams(&self) -> bool {
        (SLAMS..VEIL).contains(&self.kind)
    }

    /// The largest `share` of its kind.
    fn fullest(&self) -> f32 {
        if self.hull() { 1.0 } else { FULLEST }
    }
}

impl WaterRenderer {
    pub(super) fn part(&mut self, scene: &RenderScene, eye: Vec3, share: f32) {
        let now = super::extent::seconds(scene);
        let s = &mut self.parted;
        if s.scene != scene.id() || share <= 0.0 {
            *s = Parted {
                scene: scene.id(),
                ..Default::default()
            };
        }
        if share <= 0.0 {
            return;
        }
        let mut seen = Vec::new();
        for body in scene.world.water.iter().filter(|b| b.disturbance > 0.0) {
            let Some(wakes) = body.wakes.as_deref() else {
                continue;
            };
            let Some((tick, cuts)) = wakes.ticks.last() else {
                continue;
            };
            let before = &wakes.ticks[..wakes.ticks.len() - 1];
            if seen.contains(&wakes.epoch) {
                continue;
            }
            seen.push(wakes.epoch);
            let place = wakes.place;
            let near = |p: Vec2| (place + p).distance_squared(eye.xz()) < FAR * FAR;
            let white = body.foam.min(1.0);
            for c in cuts.iter().filter(|c| c.stir.is_none() && near(c.centre)) {
                let middle = middle(cuts, c);
                // One still on its way in is a plunge, and one that is under and
                // has not come up is only bared by the water it moved.
                let falls_in = wakes.plunges.iter().any(|p| {
                    let open = p.tick + p.strokes.len() as u64 > *tick;
                    p.entity == c.entity && (open || p.under && p.back.is_none())
                });
                let slams = slams(c, before, wakes.dt).filter(|_| !falls_in);
                // How far over its middle the surface is at each end of it.
                let mut levels = None;
                for t in throws(c, middle).chain(slams) {
                    let way = t.velocity.normalize_or(Vec3::Y);
                    let mut from = t.from + place.extend(0.0).xzy();
                    let mut up = Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, way));
                    // A hull is long among waves: its bow is where the water
                    // there is, not at its middle.
                    if t.hull() {
                        // Along it: over so little as across it that lies level.
                        let (on, long) = if c.half.x > c.half.y {
                            (c.axis, c.half.x)
                        } else {
                            (c.axis.perp(), c.half.y)
                        };
                        let ends = levels.get_or_insert_with(|| {
                            [on * long, -on * long].map(|to| {
                                let at = place + c.centre + to;
                                surface_height(body, at, now, scene.frame.origin)
                                    .map_or(0.0, |y| y - c.level)
                            })
                        });
                        let level = |at: Vec2| {
                            let off = (at - place - c.centre).dot(on) / long.max(1e-3);
                            let end = ends[usize::from(off < 0.0)];
                            at.extend(c.level + end * off.abs().min(1.5)).xzy()
                        };
                        let ends = [-t.along, t.along].map(|a| level(from.xz() + a));
                        from = (ends[0] + ends[1]) * 0.5;
                        let line = (ends[1] - ends[0]).normalize_or(Vec3::X);
                        up = Mat4::from_cols(
                            line.extend(0.0),
                            way.extend(0.0),
                            line.cross(way).normalize_or(Vec3::Z).extend(0.0),
                            Vec4::W,
                        );
                    }
                    let emitter = sheet(&t, share, white);
                    let at = Mat4::from_translation(from) * up;
                    let fine = veil(&emitter, &t, share, white);
                    if t.kind < VEIL || t.kind == BOW {
                        s.lands(
                            wakes,
                            (c.entity, c.part, t.kind),
                            &t,
                            from.xz() - place,
                            *tick,
                        );
                    }
                    s.throw(body, (c.entity, c.part, t.kind), emitter, at, (now, *tick));
                    s.throw(
                        body,
                        (c.entity, c.part, t.kind + VEIL),
                        fine,
                        at,
                        (now, *tick),
                    );
                }
            }
            let level = |at| surface_height(body, place + at, now, scene.frame.origin);
            for (of, t) in s.crowns(wakes.epoch, *tick, wakes.dt, level) {
                let at = place + t.from.xz();
                let round = Mat4::from_rotation_y(-t.along.to_angle());
                let at = Mat4::from_translation(at.extend(t.from.y).xzy()) * round;
                s.throw(body, of, crown(&t, share, white), at, (now, *tick));
            }
            for d in wakes.drips.iter().filter(|d| near(d.foot.xz())) {
                let (emitter, at) = drip(d, share);
                let at = Mat4::from_translation(place.extend(0.0).xzy()) * at;
                s.throw(body, (d.entity, d.part, DRIP), emitter, at, (now, *tick));
            }
        }
        s.landings.retain(|l| seen.contains(&l.epoch));
        // One that throws no more stays until its last drops have fallen.
        s.jets.retain_mut(|j| {
            if j.at != now {
                j.system.emitter.emission = 0.0;
            }
            (j.at..j.down).contains(&now)
        });
        self.falls_frame
            .spray
            .extend(s.jets.iter().map(|j| j.system.clone()));
    }
}

impl Parted {
    /// Keeps where what `t` throws at `tick` from `from` comes down.
    fn lands(&mut self, wakes: &WaterWakes, of: (u64, u8, u64), t: &Throw, from: Vec2, tick: u64) {
        let same = |l: &Landing| l.epoch == wakes.epoch && l.of == of && l.thrown == tick;
        // A hull's splashes until the next: not each tick's of so much.
        let between = t.hull() && !tick.is_multiple_of(splashes(wakes.dt));
        if t.share < 0.02 || between || self.landings.iter().any(same) {
            return;
        }
        // Its middle, a little slowed by the air.
        let velocity = t.velocity * 0.8;
        let flies = (2.0 * velocity.y / GRAVITY).min(t.flight());
        self.landings.push(Landing {
            epoch: wakes.epoch,
            of,
            thrown: tick,
            back: tick + (flies / wakes.dt.max(1e-6)).round() as u64,
            at: from + velocity.xz() * flies,
            along: t.along,
            round: 0.3 + 0.12 * velocity.length() * flies,
            velocity,
            share: t.share,
            size: t.size,
            level: OnceCell::new(),
        });
    }

    /// The last of each thing's sheets to have come down in the water of `epoch`
    /// by `tick`, those it is not over for.
    fn down(&self, epoch: u64, tick: u64, dt: f32) -> impl Iterator<Item = &Landing> {
        let over = splashes(dt);
        let down = move |l: &Landing| l.epoch == epoch && (l.back..l.back + over).contains(&tick);
        self.landings.iter().filter(move |l| {
            let next = |n: &Landing| n.of == l.of && down(n) && n.thrown > l.thrown;
            down(l) && !self.landings.iter().any(next)
        })
    }

    /// What splashes up where those do, from the water's place.
    fn crowns(
        &mut self,
        epoch: u64,
        tick: u64,
        dt: f32,
        level: impl Fn(Vec2) -> Option<f32>,
    ) -> Vec<((u64, u8, u64), Throw)> {
        let last = f64::from(SOARS + 2.0 * SPLASHES) / f64::from(dt.max(1e-6));
        self.landings
            .retain(|l| l.epoch != epoch || (l.thrown..l.thrown + last as u64).contains(&tick));
        self.down(epoch, tick, dt)
            .filter_map(|l| {
                // (What comes down on a bank wets that.)
                let level = l.level.get_or_init(|| level(l.at));
                let (entity, part, kind) = l.of;
                // It goes on the way it came, and up with a part of its fall.
                let velocity = l.velocity * Vec3::new(0.2, 0.55, 0.2);
                let crown = Throw {
                    kind: kind + CROWN,
                    from: l.at.extend((*level)?).xzy(),
                    velocity: velocity.max(Vec3::new(f32::MIN, 1.2, f32::MIN)),
                    share: l.share,
                    radius: l.round,
                    size: l.size,
                    along: l.along,
                };
                Some(((entity, part, kind + CROWN), crown))
            })
            .collect()
    }

    /// Where it lies white for that at `tick`: from the water's place, how far
    /// round and how much.
    pub(super) fn foam(
        &self,
        epoch: u64,
        tick: u64,
        dt: f32,
    ) -> impl Iterator<Item = (Vec2, f32, f32)> {
        self.down(epoch, tick, dt).flat_map(|l| {
            // Along a line of them, each over half of the next.
            let n = (l.along.length() / l.round.max(0.1)).ceil().min(4.0) as i32;
            (-n..=n).map(move |i| {
                let off = l.along * (i as f32 / n.max(1) as f32);
                (l.at + off, l.round, 0.22 * l.share.min(1.0))
            })
        })
    }

    fn throw(
        &mut self,
        body: &WaterBody,
        (entity, part, kind): (u64, u8, u64),
        emitter: ParticleEmitter,
        transform: Mat4,
        (at, tick): (f64, u64),
    ) {
        if emitter.emission < 0.01 {
            return;
        }
        let seed = splitmix64(entity ^ (u64::from(part) << 40 | kind << 56));
        let id = ID_TAG | (seed & 0x0000_ffff_ffff_ffff);
        let known = self.jets.iter_mut().find(|j| j.system.id == id);
        let system = body.throws(InternalSystem {
            id,
            seed,
            transform,
            emitter,
            // It has thrown nothing before the tick it first throws in.
            start: known.as_ref().map_or(tick, |j| j.system.start),
            points: None,
        });
        let down = at + f64::from(system.emitter.lifetime[1].max(FLIGHT)) + 0.5;
        let down = known.as_ref().map_or(down, |j| j.down.max(down));
        let jet = Jet { at, down, system };
        if let Some(j) = known {
            *j = jet;
        } else if self.jets.len() < MOST {
            self.jets.push(jet);
        }
    }
}

/// The ticks that what came down splashes for.
fn splashes(dt: f32) -> u64 {
    (SPLASHES / dt.max(1e-6)).ceil() as u64
}

/// What the edges of `c` drive out as they come down into the water, each by how
/// fast it goes under: from the last of the ticks `before` to this. One that tick
/// knew nothing of has come from over the water, unless it is deeper in than a
/// tick takes it: a wave bared it, and it strikes nothing. Nor does what lay in
/// the water all of those ticks: that only climbs its sides.
fn slams(
    c: &WaterCut,
    before: &[(u64, Vec<WaterCut>)],
    dt: f32,
) -> impl Iterator<Item = Throw> + use<> {
    let of = |tick: Option<&(u64, Vec<WaterCut>)>| {
        let far = |p: &&WaterCut| (p.centre - c.centre).length_squared();
        tick.and_then(|(_, cuts)| {
            cuts.iter()
                .filter(|p| p.entity == c.entity && p.part == c.part && p.stir.is_none())
                .min_by(|p, q| far(p).total_cmp(&far(q)))
        })
        .map(|p| p.draft)
        .filter(|d| d.count() == c.draft.count())
    };
    let (was, first) = (of(before.last()), of(before.first()));
    let c = *c;
    // With no tick before there is none to have come from.
    let known = !before.is_empty() && c.part == 0;
    let deepens = move |now: f32, was: Option<f32>| match was {
        // Deeper by more than anything falls: the water closed over it.
        Some(was) if now - was > CLOSES * dt => None,
        Some(was) => Some((now - was) / dt.max(1e-6)),
        None if now > 1.5 * -c.speed * dt + 0.03 => None,
        None => Some((now / dt.max(1e-6)).min(-c.speed)),
    };
    // What all of it goes deeper by faster than it comes down is water that
    // closes round it.
    let (sum, wet) = (c.draft.heads().iter().enumerate())
        .filter(|(_, head)| **head > 0.0)
        .filter_map(|(i, head)| deepens(*head, was.as_ref().map(|d| d.heads()[i])))
        .fold((0.0, 0.0f32), |(s, n), v| (s + v, n + 1.0));
    let closes = (sum / wet.max(1.0) - (-c.speed).max(0.0)).max(0.0);
    let edges = [
        (c.axis, 0),
        (-c.axis, 1),
        (c.axis.perp(), 2),
        (-c.axis.perp(), 3),
    ];
    edges
        .into_iter()
        .filter(move |_| known)
        .filter_map(move |(out, k)| {
            let (reach, wide, on) = if k < 2 {
                (c.half.x, c.half.y, c.axis.perp())
            } else {
                (c.half.y, c.half.x, c.axis)
            };
            let thick = reach.min(wide);
            // Row by row along it: where the water meets the hull, which may lean
            // out far over that, and how hard it strikes there.
            let (rows, deep) = rows(&c.draft, k);
            let cell = 2.0 * reach / deep as f32;
            let within = (thick / cell) as usize;
            let (falls, at): (Vec<f32>, Vec<f32>) = (0..rows)
                .map(|i| {
                    let head = |j| c.draft.heads()[row(&c.draft, k, i, j)];
                    let Some(j) = (0..deep).find(|j| head(*j) > 0.0) else {
                        return (0.0, 0.0);
                    };
                    let cells = (j..=j + within).take_while(|j| *j < deep);
                    let bare = |j: &usize| {
                        let first = first.as_ref().map(|d| d.heads()[row(d, k, i, *j)]);
                        first.is_none_or(|head| head < BARE)
                    };
                    let hits = cells.filter(bare).map(|j| {
                        let was = was.as_ref().map(|d| d.heads()[row(d, k, i, j)]);
                        deepens(head(j), was).map_or(0.0, |v| v - closes)
                    });
                    let at = reach - (j as f32 + 1.0 - (head(j) / WETS).min(1.0)) * cell;
                    (hits.fold(0.0, f32::max), at)
                })
                .unzip();
            // The part of it that strikes, and how hard that does.
            let n = falls.len() as f32;
            let place = |i: usize| (2.0 * i as f32 + 1.0) / n - 1.0;
            let sum: f32 = falls.iter().sum();
            let each = |of: &dyn Fn(usize) -> f32| {
                let all = falls.iter().enumerate().map(|(i, f)| f * of(i));
                all.sum::<f32>() / sum.max(1e-6)
            };
            let (falls, middle, reach) = (each(&|i| falls[i]), each(&place), each(&|i| at[i]));
            let spread = (3.0 * each(&|i| (place(i) - middle).powi(2)) + 1.0 / (n * n)).sqrt();
            let share = ((falls - 1.0) / 4.0).clamp(0.0, 1.0) * (wide / 0.6).sqrt().min(1.0);
            let lofts = (thick / 0.5).max(1.0).powf(0.6 * LOFTS);
            let velocity = (out * 0.6).extend(0.85).xzy() * ((1.5 * falls).min(12.0) * lofts);
            let along = on * (spread.min(1.0) * wide).max(0.01);
            (share > 0.0).then(|| Throw {
                kind: SLAMS + k as u64,
                from: (c.centre + out * reach + on * (middle * wide))
                    .extend(c.level)
                    .xzy(),
                velocity,
                share,
                radius: 0.0,
                size: broad(along, velocity.y) * share.powf(0.25),
                along,
            })
        })
}

/// How broad the wisps of a hull's sheet are that leaves all `along` (half of
/// it) at `up` (m/s): so that as many of them make a whole one, however long and
/// high it is.
fn broad(along: Vec2, up: f32) -> f32 {
    let high = up * up / (2.0 * GRAVITY);
    (0.6 * (2.0 * along.length() * high).sqrt()).max(0.4)
}

/// The rows of a draft's cells in from edge `k` (those of its first axis, on and
/// back, then of its second), and the cells of each.
fn rows(d: &Draft, k: usize) -> (usize, usize) {
    let [nx, nz] = d.count().map(usize::from);
    if k < 2 { (nz, nx) } else { (nx, nz) }
}

/// The `j`th cell in from there of the `i`th row.
fn row(d: &Draft, k: usize, i: usize, j: usize) -> usize {
    let [nx, nz] = d.count().map(usize::from);
    match k {
        0 => i * nx + nx - 1 - j,
        1 => i * nx + j,
        2 => (nz - 1 - j) * nx + i,
        _ => j * nx + i,
    }
}

/// How far from its middle `c` cuts the water, going along `way`: a bow leans out
/// over that.
fn cuts(c: &WaterCut, way: Vec2) -> f32 {
    let [nx, nz] = c.draft.count().map(usize::from);
    let cell = 2.0 * c.half / Vec2::new(nx as f32, nz as f32);
    let (x, z) = (c.axis.dot(way), c.axis.perp().dot(way));
    let half = 0.5 * ((x * cell.x).abs() + (z * cell.y).abs());
    let heads = c
        .draft
        .heads()
        .iter()
        .enumerate()
        .filter(|(_, h)| **h > 0.0);
    heads
        .map(|(n, head)| {
            let at = Vec2::new((n % nx) as f32 + 0.5, (n / nx) as f32 + 0.5) * cell - c.half;
            at.dot(Vec2::new(x, z)) - half + 2.0 * half * (head / WETS).min(1.0)
        })
        .fold(f32::NEG_INFINITY, f32::max)
}

/// The middle of a wheel's vehicle, by its wheels in the water.
fn middle(cuts: &[WaterCut], wheel: &WaterCut) -> Vec2 {
    let of = |c: &&WaterCut| c.entity == wheel.entity && c.part > 0 && c.stir.is_none();
    let (sum, n) = cuts
        .iter()
        .filter(of)
        .fold((Vec2::ZERO, 0.0), |(s, n), c| (s + c.centre, n + 1.0));
    sum / f32::max(n, 1.0)
}

fn throws(c: &WaterCut, middle: Vec2) -> impl Iterator<Item = Throw> + use<> {
    let speed = c.through.length();
    let way = c.through.normalize_or_zero();
    let across = way.perp();
    let reach =
        |d: Vec2| (c.axis.dot(d) * c.half.x).abs() + (c.axis.perp().dot(d) * c.half.y).abs();
    let (wide, long) = (reach(across), reach(way));
    let area = 4.0 * c.half.x * c.half.y;
    let deep = c.draft.volume(c.half) / area.max(1e-4);
    // Slower than waves go in water so deep, it is let by; faster, it is
    // thrown.
    let froude = speed / (GRAVITY * deep.max(0.02)).sqrt();
    // A hull parts all a sheet holds soon; a wheel, narrow as it is, by how
    // much water it runs through.
    let shoves = (deep * wide).sqrt() / SHOVES;
    let full = if c.part > 0 {
        (2.0 * wide * deep * speed / DRIVES).min(FULLEST)
    } else {
        shoves.min(1.0)
    };
    let share = ((froude - 0.8) / 1.6).clamp(0.0, 1.0) * full;
    let wheel = c.part > 0;
    let runs = speed.min(18.0);
    let bow = if wheel { long } else { cuts(c, way).max(-long) };
    let (level, front) = (c.level, c.centre + way * bow);
    // What a narrow wheel drives out at speed tears finer than off a hull.
    let size = 0.6 * (deep / 0.25).sqrt().clamp(0.4, 1.6);
    let sheet = move |kind: u64, side: f32| {
        let (out, up) = if wheel {
            (0.6 * runs, 0.65)
        } else {
            // It goes no faster than the bow drives it, and off a large one
            // more of it upwards.
            let lofts = shoves.max(1.0).powf(LOFTS).min(2.2);
            (0.5 * lofts * runs, 0.65 + 0.35 * (lofts - 1.0).min(1.0))
        };
        let aside = if wheel { 0.75 } else { 0.95 };
        let velocity = (way * 0.4 + across * (side * aside)).extend(up).xzy() * out;
        if wheel {
            return Throw {
                kind,
                from: (front + across * (side * wide)).extend(level).xzy(),
                velocity,
                share,
                radius: (0.35 * wide).clamp(0.05, 0.6),
                size,
                along: Vec2::ZERO,
            };
        }
        // From the stem back along the shoulder that opens the water.
        let stem = front + across * (side * 0.25 * wide);
        let shoulder = front - way * (1.6 * wide).min(long) + across * (side * wide);
        let along = (stem - shoulder) * 0.5;
        Throw {
            kind,
            from: ((stem + shoulder) * 0.5).extend(level).xzy(),
            velocity,
            share,
            radius: 0.0,
            size: broad(along, velocity.y),
            along,
        }
    };
    let c = *c;
    let sheets = if wheel {
        // Out from under the car: what goes the other way meets it.
        let side = across.dot(c.centre - middle);
        [Some(sheet(0, if side < 0.0 { -1.0 } else { 1.0 })), None]
    } else {
        [Some(sheet(0, -1.0)), Some(sheet(1, 1.0))]
    };
    // The wheels that go first shove a roll of it along before them; those
    // behind run where they have parted it.
    let leads = wheel && way.dot(c.centre - middle) > -0.1;
    let bow = leads.then(|| Throw {
        kind: BOW,
        from: front.extend(level).xzy(),
        velocity: (way * 1.35).extend(0.28).xzy() * speed.min(18.0),
        share,
        radius: 1.6 * wide,
        size,
        along: Vec2::ZERO,
    });
    // What the tread carries higher the arch over it catches: the rest leaves low
    // behind it.
    let tail = (wheel && c.rim.abs() > 2.0).then(|| {
        let forward = c.axis.perp() * c.rim.signum();
        let rim = c.rim.abs().min(16.0) * 0.8;
        Throw {
            kind: 2,
            from: (c.centre - forward * c.half.y).extend(level).xzy(),
            velocity: (c.through.clamp_length_max(16.0) * 0.8 - forward * (0.94 * rim))
                .extend(0.28 * rim)
                .xzy(),
            share: ((c.rim.abs() - 2.0) / 10.0).min(1.0) * full.min(0.4),
            radius: c.half.x.max(0.05),
            size: 0.8 * size,
            along: Vec2::ZERO,
        }
    });
    sheets.into_iter().flatten().chain(bow).chain(tail)
}

fn sheet(t: &Throw, share: f32, white: f32) -> ParticleEmitter {
    let speed = t.velocity.length().max(0.1);
    let drops_a_second = match (t.hull(), t.slams()) {
        (false, _) => SHEET,
        (true, false) => HULLS,
        (true, true) => SLAM,
    };
    let rate = share * drops_a_second * t.fullest();
    let flight = t.flight();
    // What parts at a wheel's edge leaves it all one way and as fast, so it hangs
    // together as a sheet; what is flung or driven out scatters. All along a
    // hull that would stand as a row of stakes: some of its water hardly rises.
    let (angle_degrees, slowest) = if t.hull() {
        (14.0, 0.3)
    } else if t.kind < 2 {
        (7.0, 0.7)
    } else if t.kind == BOW {
        (12.0, 0.6)
    } else {
        (20.0, 0.35)
    };
    let (shape, spread_degrees) = t.shape(angle_degrees);
    let drops_size = t.drops();
    ParticleEmitter {
        max_particles: (rate * FLIGHT).ceil() as u32,
        rate,
        emission: t.emission(),
        shape,
        spread_degrees,
        lifetime: [0.4 * flight, flight],
        speed: [slowest * speed, 1.2 * speed],
        look: spray(0.0),
        size: if t.hull() {
            // As grains of rice they stood apart from the sheet: a spray.
            [0.004 * drops_size, 0.016 * drops_size]
        } else {
            [0.012 * drops_size, 0.036 * drops_size]
        },
        color: [1.0, 1.0, 1.0, 1.1 * white],
        // The water takes them, not their age.
        color_over_life: ColorCurve::constant([1.0; 4]),
        gravity: -Vec3::Y * GRAVITY,
        drag: 0.2 / t.size.max(1.0),
        wind: 0.3,
        noise: ParticleNoise {
            strength: 0.35 * speed,
            frequency: 1.6 / t.size,
            scroll: 0.2,
        },
        ..drops()
    }
}

/// The water too fine to see its drops, thrown with those of `drops`: white
/// where it leaves, wisps drawn out along their flight that lie over each other
/// and make one sheet, which opens outwards, thins and tears at its rim. The
/// drops outrun it there.
fn veil(drops: &ParticleEmitter, t: &Throw, share: f32, white: f32) -> ParticleEmitter {
    let rate = share
        * match (t.hull(), t.slams()) {
            (false, _) => VEILS * t.fullest(),
            (true, false) => SWATHES,
            // It is over at once.
            (true, true) => 1.5 * SWATHES,
        };
    let size = t.size.max(0.8);
    // Broad ones go before they are too thin to see: they cost the most then.
    let (lasts, spreads, dense) = if t.hull() {
        (0.85, 2.4, 0.6)
    } else {
        (0.85, 2.2, 0.5)
    };
    let (narrow, curls, stretch) = if t.hull() {
        (0.1, 0.16, 0.1)
    } else {
        (0.14, 0.25, 0.09)
    };
    ParticleEmitter {
        max_particles: (rate * FLIGHT).ceil() as u32,
        rate,
        look: spray(if t.hull() { 0.5 } else { 0.25 }),
        lifetime: [0.35 * drops.lifetime[1], lasts * drops.lifetime[1]],
        speed: [0.7 * drops.speed[0], 0.78 * drops.speed[1]],
        size: [narrow * size, 0.36 * size],
        size_over_life: Curve::new(&[(0.0, 0.5), (0.4, 1.3), (1.0, spreads)]),
        color: [1.0, 1.0, 1.0, dense * white],
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0; 4]),
            (0.3, [1.0, 1.0, 1.0, 0.7]),
            (0.6, [1.0, 1.0, 1.0, 0.25]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        drag: 0.9 / t.size.max(1.0),
        wind: 0.6,
        noise: ParticleNoise {
            strength: curls * t.velocity.length(),
            frequency: 0.7 / size,
            scroll: 0.3,
        },
        align: ParticleAlign::Velocity {
            stretch: stretch * t.size.max(1.0).sqrt(),
        },
        soft_distance: 0.2,
        ..drops.clone()
    }
}

/// The small drops that jump where a sheet comes down.
fn crown(t: &Throw, share: f32, white: f32) -> ParticleEmitter {
    let up = t.velocity.y.min(3.0);
    let rate = CROWNS * share * FULLEST;
    let flies = 2.0 * up / GRAVITY;
    let (shape, spread_degrees) = t.shape(32.0);
    ParticleEmitter {
        max_particles: (rate * FLIGHT).ceil() as u32,
        rate,
        emission: t.share / FULLEST,
        shape,
        spread_degrees,
        lifetime: [0.5 * flies, 1.1 * flies],
        speed: [0.3 * up, 1.2 * up],
        look: spray(0.0),
        size: [0.008 * t.drops(), 0.03 * t.drops()],
        color: [1.0, 1.0, 1.0, 0.9 * white],
        color_over_life: ColorCurve::constant([1.0; 4]),
        gravity: -Vec3::Y * GRAVITY,
        drag: 0.3,
        wind: 0.3,
        ..drops()
    }
}

/// What falls off a thing still wet, and where from.
fn drip(d: &Drip, share: f32) -> (ParticleEmitter, Mat4) {
    // A wheel stands on its foot: it drips from its hub.
    let lift = if d.part > 0 { d.half.y } else { 0.0 };
    let side = d.axis.perp();
    let at = Mat4::from_cols(
        d.axis.extend(0.0).xzy().extend(0.0),
        Vec3::Y.extend(0.0),
        -side.extend(0.0).xzy().extend(0.0),
        (d.foot + Vec3::Y * lift).extend(1.0),
    );
    let emitter = ParticleEmitter {
        max_particles: (DRIPS * share * FLIGHT).ceil() as u32,
        rate: DRIPS * share,
        emission: d.wet * d.wet,
        shape: EmitterShape::Box {
            half_extents: Vec3::new(d.half.x, 0.02, d.half.y),
        },
        lifetime: [0.6 * FALL, FALL],
        speed: [-0.5, 0.0],
        spread_degrees: 20.0,
        size: [0.01, 0.026],
        color: [1.0, 1.0, 1.0, 0.6],
        color_over_life: fades(),
        gravity: -Vec3::Y * GRAVITY,
        inherit_velocity: 1.0,
        ..drops()
    };
    (emitter, at)
}

/// Each drop and wisp is a piece of a dense white spray, lit as one by all the
/// light the others send on, not as if it hung there alone; `torn` as a puff.
fn spray(torn: f32) -> Option<FxLook> {
    Some(FxLook::Medium {
        phase: 0.55,
        thick: 0.8,
        torn,
    })
}

fn fades() -> ColorCurve {
    ColorCurve::new(&[
        (0.0, [1.0, 1.0, 1.0, 0.0]),
        (0.06, [1.0; 4]),
        (0.6, [1.0, 1.0, 1.0, 0.7]),
        (1.0, [1.0, 1.0, 1.0, 0.0]),
    ])
}

/// Drops drawn as the streaks a film camera's exposure makes of them (1/48 s).
pub(super) fn drops() -> ParticleEmitter {
    ParticleEmitter {
        look: Some(FxLook::MEDIUM),
        space: SimulationSpace::World,
        align: ParticleAlign::Velocity {
            stretch: 1.0 / 48.0,
        },
        soft_distance: 0.1,
        ..ParticleEmitter::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 0.6 m thick mast at 9 m/s, `head` deep all over, `was` in each of the
    /// ticks before, if that knew of it.
    fn throws_up(was: &[Option<f32>], head: f32) -> usize {
        let half = Vec2::new(1.85, 0.3);
        let deep = |head: f32| {
            let mut draft = Draft::dry(2.0 * half);
            draft.push(half, Vec2::ZERO, half, head * 4.0 * half.x * half.y);
            draft
        };
        let cut = |head: f32| WaterCut {
            entity: 1,
            min: -half,
            max: half,
            centre: Vec2::ZERO,
            half,
            axis: Vec2::X,
            draft: deep(head),
            speed: -9.0,
            part: 0,
            through: Vec2::ZERO,
            rim: 0.0,
            level: 0.0,
            stir: None,
        };
        let before = was.iter().map(|w| (0, w.map(cut).into_iter().collect()));
        let before: Vec<_> = before.collect();
        slams(&cut(head), &before, 1.0 / 60.0).count()
    }

    #[test]
    fn water_is_struck_by_what_comes_into_it_not_by_what_a_wave_bares() {
        assert_eq!(throws_up(&[None], 0.1), 4);
        assert_eq!(throws_up(&[None], 0.46), 0);
        // It goes on striking as it goes in, not when the hole closes over it.
        assert_eq!(throws_up(&[Some(0.1)], 0.25), 4);
        assert_eq!(throws_up(&[None, Some(0.1), Some(0.25)], 0.4), 4);
        assert_eq!(throws_up(&[Some(1.1)], 2.3), 0);
        // Water that climbs the side of what lies in it is struck by nothing.
        assert_eq!(throws_up(&[Some(1.3), Some(1.3)], 1.45), 0);
    }

    /// A hull of half extents `half` at 9 m/s along its length, `deep` in the
    /// water from its stern to `bow` (m ahead of its middle).
    fn sheets(half: Vec2, deep: f32, bow: f32) -> Vec<Throw> {
        let mut draft = Draft::dry(2.0 * half);
        let (at, reach) = ((bow - half.x) * 0.5, (bow + half.x) * 0.5);
        let reach = Vec2::new(reach, half.y);
        draft.push(half, Vec2::X * at, reach, deep * 4.0 * reach.x * half.y);
        let cut = WaterCut {
            entity: 1,
            min: -half,
            max: half,
            centre: Vec2::ZERO,
            half,
            axis: Vec2::X,
            draft,
            speed: 0.0,
            part: 0,
            through: Vec2::X * 9.0,
            rim: 0.0,
            level: 0.0,
            stir: None,
        };
        throws(&cut, Vec2::ZERO).collect()
    }

    #[test]
    fn a_wide_hull_throws_higher_and_broader_with_as_many_drops() {
        let high = |t: &[Throw]| t.iter().map(|t| t.velocity.y).fold(0.0, f32::max);
        let many = |t: &[Throw]| -> f32 {
            let each = t.iter().map(|t| sheet(t, 1.0, 1.0));
            each.map(|e| e.rate * e.emission).sum()
        };
        let dinghy = sheets(Vec2::new(2.0, 0.6), 0.2, 2.0);
        let boat = sheets(Vec2::new(7.0, 2.2), 0.6, 7.0);
        assert_eq!((dinghy.len(), boat.len()), (2, 2));
        assert!(high(&boat) > 1.3 * high(&dinghy));
        assert!(boat[0].size > 1.5 * dinghy[0].size);
        assert!(boat[0].along.length() > 2.0 * dinghy[0].along.length());
        assert!(many(&boat) <= many(&dinghy) * 1.01);
    }

    #[test]
    fn a_bow_that_leans_out_over_the_water_throws_where_it_cuts_it() {
        let half = Vec2::new(7.0, 2.2);
        let thrown = sheets(half, 0.4, 4.0);
        assert!(thrown.iter().all(|t| t.share > 0.5));
        assert!(thrown.iter().all(|t| t.from.x + t.along.x.abs() < 5.0));
    }
}
