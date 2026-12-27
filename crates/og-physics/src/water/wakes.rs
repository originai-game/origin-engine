//! What the renderer reads of the bodies in a water: their cuts, tick by tick.

use super::Floater;
use crate::schema::WaterSurface;
use og_core::glam::{Vec2, Vec3};
use og_env::draft::Draft;
use og_env::stir::{Drip, Plunge, Stroke};
use serde::{Deserialize, Serialize};

/// A body cutting a surface in one tick, for the renderer: an
/// og.WaterSurface's ripples, an og.Water's wakes and hull wave suppression. Its
/// entity; its footprint in the surface's frame (xz relative to the
/// entity), as a box (`min`, `max`) and as the rectangle it turns with
/// (`centre`, `half` its half extents along its own axes, `axis` its own x
/// in xz, unit); the water it pushes aside under that rectangle and its
/// vertical speed (a hull's, over the water's own). An og.WaterStir is a cut
/// too: no body, so no draft and no speed, but what it does (`stir`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterCut {
    pub entity: u64,
    pub min: Vec2,
    pub max: Vec2,
    pub centre: Vec2,
    pub half: Vec2,
    pub axis: Vec2,
    pub draft: Draft,
    pub speed: f32,
    /// Which of the entity's parts it is: 0 the body, from 1 its wheels.
    pub part: u8,
    /// How it moves through the water, over the water's own (m/s, xz).
    pub through: Vec2,
    /// How fast a wheel's rim runs, forwards (m/s).
    pub rim: f32,
    /// The surface it cuts (world y).
    pub level: f32,
    pub stir: Option<og_env::stir::StirPush>,
}

impl WaterCut {
    /// A cut whose footprint is its box, unturned, `depth` under water all
    /// over.
    pub fn boxed(entity: u64, min: Vec2, max: Vec2, depth: f32, speed: f32) -> WaterCut {
        WaterCut {
            entity,
            min,
            max,
            centre: (min + max) * 0.5,
            half: (max - min) * 0.5,
            axis: Vec2::X,
            draft: Draft::even(max - min, depth),
            speed,
            part: 0,
            through: Vec2::ZERO,
            rim: 0.0,
            level: 0.0,
            stir: None,
        }
    }

    /// Where in its footprint the water it pushes aside lies, from the middle
    /// (xz, 1 at an edge).
    fn first(&self) -> Vec2 {
        let [nx, nz] = self.draft.count().map(usize::from);
        let at = |i: usize, n: usize| (2.0 * i as f32 + 1.0) / n as f32 - 1.0;
        let (sum, all) = self.draft.heads().iter().enumerate().fold(
            (Vec2::ZERO, 0.0),
            |(sum, all), (i, head)| {
                (
                    sum + Vec2::new(at(i % nx, nx), at(i / nx, nz)) * *head,
                    all + head,
                )
            },
        );
        let side = sum / f32::max(all, 1e-6);
        self.axis * side.x + self.axis.perp() * side.y
    }

    /// The part of its footprint that pushes water aside: its middle (xz) and half
    /// extents. A thing that comes in on a corner drives none out from the rest.
    fn wet(&self) -> (Vec2, Vec2) {
        let [nx, nz] = self.draft.count().map(usize::from);
        let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for (i, _) in (self.draft.heads().iter().enumerate()).filter(|(_, h)| **h > 0.0) {
            let at = Vec2::new((i % nx) as f32, (i / nx) as f32);
            (low, high) = (low.min(at), high.max(at + 1.0));
        }
        if low.x > high.x {
            return (self.centre, self.half);
        }
        let share = 2.0 / Vec2::new(nx as f32, nz as f32);
        let off = (0.5 * (low + high) * share - 1.0) * self.half;
        let middle = self.centre + self.axis * off.x + self.axis.perp() * off.y;
        (middle, 0.5 * (high - low) * share * self.half)
    }

    /// Whether a body the tick before knew nothing of is deeper in than it can
    /// have come in `dt`: it was put there, or came up from under.
    pub(super) fn lay_there(&self, dt: f32) -> bool {
        let heads = self.draft.heads();
        let mean = heads.iter().sum::<f32>() / heads.len() as f32;
        mean > 3.0 * self.speed.abs() * dt + 0.03
    }
}

/// A body as it was in the water after a step, to tell it from one that has
/// just come.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Past {
    entity: u64,
    part: u8,
    centre: Vec2,
}

impl Past {
    pub fn of(cuts: &[WaterCut]) -> Vec<Past> {
        let of = |c: &WaterCut| Past {
            entity: c.entity,
            part: c.part,
            centre: c.centre,
        };
        cuts.iter().filter(|c| c.stir.is_none()).map(of).collect()
    }

    /// Where `c` was, no further than it can have gone in `dt`.
    pub fn near(past: &[Past], c: &WaterCut, dt: f32) -> Option<Vec2> {
        let reach = 1.0 + 3.0 * c.through.length() * dt;
        let same = past
            .iter()
            .filter(|p| p.entity == c.entity && p.part == c.part);
        same.map(|p| p.centre)
            .find(|at| (*at - c.centre).length() < reach)
    }
}

/// The wet a thing out of the water left on its way in a stretch: a rectangle
/// as [`WaterCut`]'s about `foot`, how wet it was made and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub foot: Vec3,
    pub half: Vec2,
    pub axis: Vec2,
    pub wet: f32,
    pub tick: u64,
}

/// How long what was in the water drips (s), and how long the wet it leaves
/// takes to dry.
const DRIPS: f32 = 4.0;
/// A stretch of wet track (m), and the most of them kept.
const STRETCH: f32 = 1.2;
const TRACKS: usize = 64;

/// How long a [`Plunge`] is kept (s): past the last of its water to come down.
/// And the most of them.
const PLUNGED: f32 = 5.0;
const PLUNGES: usize = 16;

/// What the renderer reads of the bodies in a water: the bodies that cut
/// it in each of the last [`Wakes::TICKS`] ticks; of an og.WaterSurface
/// (its ripple layer) with the wave settings they travel at, of an og.Water
/// the boxes at its surface and the og.Buoyancy hulls in it (its wakes and
/// hull wave suppression). Not world state: never saved, never read
/// by the tick. A world made or restored starts a new `epoch`, so the
/// ripples drawn from it start again too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wakes {
    pub epoch: u64,
    /// The waves' speed as the height field runs them (held under its grid's
    /// limit), m/s.
    pub wave_speed: f32,
    /// The fraction of a wave kept each tick (og.WaterSurface.damping over
    /// `dt`).
    pub keep: f32,
    pub splash: f32,
    /// The tick's length, s.
    pub dt: f32,
    /// (tick, the bodies that cut the surface after it), oldest first.
    pub ticks: std::collections::VecDeque<(u64, Vec<WaterCut>)>,
    /// What drips after the last tick, and the wet it left, oldest first.
    pub drips: Vec<Drip>,
    pub tracks: std::collections::VecDeque<Track>,
    /// What came down into it lately, oldest first.
    pub plunges: std::collections::VecDeque<Plunge>,
    /// What cut the water lately: how wet it is, and where its last stretch
    /// of track began.
    soaked: std::collections::BTreeMap<(u64, u8), (f32, Option<Vec3>)>,
}

impl Wakes {
    /// How many ticks are kept: the most the ripples catch up in one frame.
    pub const TICKS: usize = 8;
    /// How long a [`Track`] takes to dry (s).
    pub const DRIES: f32 = 25.0;

    /// Records `tick`'s cuts: the floaters that straddle the rest level of
    /// a surface of side `size` at `centre`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &mut self,
        w: &WaterSurface,
        size: f32,
        cell: f32,
        dt: f32,
        tick: u64,
        centre: Vec3,
        floaters: &[Floater],
    ) {
        self.wave_speed = w.wave_speed.min(0.5 * cell / dt.max(1e-6));
        self.keep = og_core::math::damping_keep(w.damping, dt);
        self.splash = w.splash;
        self.dt = dt;
        let half = size * 0.5;
        let cuts = floaters
            .iter()
            .filter(|f| {
                f.min.y < centre.y
                    && f.max.y > centre.y
                    && f.max.x >= centre.x - half
                    && f.min.x <= centre.x + half
                    && f.max.z >= centre.z - half
                    && f.min.z <= centre.z + half
            })
            .map(|f| {
                let at = Vec2::new(centre.x, centre.z);
                f.cut(at, centre.y, centre.y, Vec2::ZERO)
            })
            .collect();
        self.push(tick, cuts);
    }

    /// Records `tick`'s bodies in an og.Water (`cuts`: the boxes at its
    /// surface and og.Buoyancy's hulls): its waves are its own function, so
    /// no wave settings travel with them.
    pub(crate) fn record_water(&mut self, dt: f32, tick: u64, cuts: Vec<WaterCut>) {
        self.wave_speed = 0.0;
        self.keep = 0.0;
        self.splash = 0.0;
        self.dt = dt;
        self.push(tick, cuts);
    }

    /// Adds an og.WaterStir's to what `tick` recorded.
    pub(crate) fn stir(&mut self, tick: u64, cut: WaterCut) {
        if let Some((_, cuts)) = self.ticks.back_mut().filter(|(t, _)| *t == tick) {
            cuts.push(cut);
        }
    }

    /// What was in the water and left it drips and wets its way, less and less:
    /// the floaters of `tick` still soaked, by whether each is `under` water,
    /// this one's or another's; `place` is the water's.
    pub(crate) fn drip(
        &mut self,
        tick: u64,
        dt: f32,
        place: Vec2,
        floaters: &[Floater],
        under: impl Fn(&Floater) -> bool,
    ) {
        self.drips.clear();
        let now = self.ticks.back().map_or(&[][..], |(_, cuts)| cuts);
        for c in now.iter().filter(|c| c.stir.is_none()) {
            self.soaked.insert((c.entity, c.part), (1.0, None));
        }
        let dried = |t: &Track| (tick.saturating_sub(t.tick)) as f32 * dt > Self::DRIES;
        while self.tracks.front().is_some_and(dried) {
            self.tracks.pop_front();
        }
        if self.soaked.is_empty() {
            return;
        }
        let mut soaked = std::mem::take(&mut self.soaked);
        soaked.retain(|_, (wet, _)| {
            *wet -= dt / DRIPS;
            *wet > 0.0
        });
        let place = Vec3::new(place.x, 0.0, place.y);
        for f in floaters {
            let Some((wet, from)) = soaked.get_mut(&(f.entity, f.part)) else {
                continue;
            };
            if under(f) {
                (*wet, *from) = (1.0, None);
                continue;
            }
            let flat = |p: Vec3| Vec2::new(p.x, p.z);
            let (half, axis) = f.wheel.map_or((flat(f.max - f.min) * 0.5, Vec2::X), |w| {
                (Vec2::new(super::WHEEL_WIDTH * 0.5, 0.7) * w.radius, w.axle)
            });
            let foot = Vec3::new(f.centre.x, f.min.y, f.centre.z) - place + f.velocity * dt;
            self.drips.push(Drip {
                entity: f.entity,
                part: f.part,
                foot,
                half,
                axis,
                velocity: f.velocity,
                wet: *wet,
            });
            let start = *from.get_or_insert(foot);
            let gone = foot - start;
            let far = flat(gone).length();
            if far < STRETCH {
                continue;
            }
            *from = Some(foot);
            let way = flat(gone) / far;
            // As wide as the thing is across its way.
            let across = Vec2::new(way.y, -way.x);
            let wide = (axis.dot(across) * half.x).abs() + (axis.perp().dot(across) * half.y).abs();
            // (A jump leaves nothing on its way.)
            if far < 4.0 * STRETCH {
                self.tracks.push_back(Track {
                    foot: start + gone * 0.5,
                    half: Vec2::new(wide, far * 0.5),
                    axis: across,
                    wet: *wet,
                    tick,
                });
            }
        }
        while self.tracks.len() > TRACKS {
            self.tracks.pop_front();
        }
        self.soaked = soaked;
    }

    /// Follows what comes down into the water in `tick`, by its `cuts` and the
    /// last tick's.
    fn plunge(&mut self, tick: u64, cuts: &[WaterCut]) {
        let kept = (PLUNGED / self.dt.max(1e-6)) as u64;
        while (self.plunges.front()).is_some_and(|p| tick.saturating_sub(p.tick) > kept) {
            self.plunges.pop_front();
        }
        // With no tick before there is none to have come from.
        let Some((last, before)) = self.ticks.back() else {
            return;
        };
        for p in &mut self.plunges {
            let open = p.tick + p.strokes.len() as u64 == tick;
            let of = |c: &WaterCut| c.entity == p.entity && c.part == 0 && c.stir.is_none();
            let here = cuts.iter().find(|c| of(c));
            // The waves may bare one that is still going down.
            if p.under && here.is_some_and(|c| c.speed > 0.0) {
                p.back.get_or_insert(tick);
            }
            p.under |= open && here.is_none();
        }
        for (i, c) in cuts.iter().enumerate() {
            // A wheel comes with its vehicle, and over two of a terrain's waters
            // a thing is once in the water.
            let same = |p: &WaterCut| p.entity == c.entity && p.part == 0 && p.stir.is_none();
            if c.stir.is_some() || c.part != 0 || cuts[..i].iter().any(same) {
                continue;
            }
            let speed = -c.speed;
            let volume = c.draft.volume(c.half);
            let (foot, half) = c.wet();
            if before.iter().any(same) {
                let open = self.plunges.iter_mut().rev().find(|p| {
                    p.entity == c.entity
                        && p.tick + p.strokes.len() as u64 == tick
                        && p.strokes.len() < Plunge::STROKES
                });
                if let Some(p) = open.filter(|_| speed > Plunge::STOPS && last + 1 == tick) {
                    let so_far: f32 = p.strokes.iter().map(|s| s.volume).sum();
                    p.strokes.push(Stroke {
                        speed,
                        volume: (volume - so_far).max(0.0),
                        foot,
                        half,
                    });
                }
            } else if speed > Plunge::LEAST && c.half.min_element() > 0.0 && !c.lay_there(self.dt) {
                self.plunges.push_back(Plunge {
                    entity: c.entity,
                    tick,
                    foot: Vec3::new(c.centre.x, c.level, c.centre.y),
                    half: c.half,
                    axis: c.axis,
                    through: c.through,
                    first: c.first(),
                    strokes: vec![Stroke {
                        speed,
                        volume,
                        foot,
                        half,
                    }],
                    under: false,
                    back: None,
                });
            }
        }
        while self.plunges.len() > PLUNGES {
            self.plunges.pop_front();
        }
    }

    fn push(&mut self, tick: u64, cuts: Vec<WaterCut>) {
        static EPOCHS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        // A tick that does not follow the last one (the world went back):
        // the ripples start again.
        if self.epoch == 0 || self.ticks.back().is_some_and(|(t, _)| *t >= tick) {
            self.epoch = EPOCHS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.ticks.clear();
            self.tracks.clear();
            self.soaked.clear();
            self.plunges.clear();
        }
        self.plunge(tick, &cuts);
        self.ticks.push_back((tick, cuts));
        while self.ticks.len() > Self::TICKS {
            self.ticks.pop_front();
        }
    }
}
