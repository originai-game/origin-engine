//! A road network's surface: each road's section swept along its line as
//! one closed solid, every part at its top over the ground the section
//! graded under it, closed by sides and an underside hanging below the
//! ground as skirts, a bridge's deck included. What is drawn, what is
//! collided with and what a navmesh walks are all made of it.
//!
//! A stretch of a road is that stretch of the whole one, point for point
//! where it ends at the line's stations ([`crate::spline::ribbon`]), so a
//! road cut between tiles has no seam. Where roads meet, the carriageway is
//! one surface and the rest of the section one band round it: a later
//! road's carriageway is cut where an earlier one's covers it, and its
//! other parts where any other road's carriageway or an earlier road's
//! section does, each along that edge.

use crate::corridor::{Section, smoothstep};
use crate::ground::Ground;
use crate::spline::{self, Line, Ribbon, Station};
use crate::vary::{Lies, Shape, Vary};
use std::collections::{BTreeMap, BTreeSet};

/// Metres a road's sides and underside reach below its line: past any
/// clearance its section leaves under it, so the ground buries them and
/// they close the solid a collider and a bridge's deck need.
const UNDERSIDE: f64 = 1.0;

/// What stands under a road's bridges, as far as cutting the road into
/// stretches and sweeping its decks goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Works {
    /// How deep a deck is under its line.
    pub deck: f64,
    /// How far they stand out past a deck's sides, and past its ends into
    /// the banks.
    pub side: f64,
    pub end: f64,
    /// Distances along the road a bridge may be cut at: its piers' middles.
    pub cuts: Vec<f64>,
}

/// A laid road: its line, the distance ranges along it that are bridges,
/// and its section, in the lattice's metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub line: Line,
    pub bridges: Vec<[f64; 2]>,
    pub section: Section,
    /// Its section along it; without, the same from end to end.
    pub shape: Option<Shape>,
    /// What its bridges stand on; without, each is a bare deck.
    pub works: Option<Works>,
}

impl Road {
    /// Its top off bridges `distance` along it and `across` metres right of
    /// its line, over the line.
    pub fn top(&self, distance: f64, across: f64) -> f64 {
        match &self.shape {
            Some(shape) => shape.place(&shape.at(&self.line, distance), across).1,
            None => self.section.top(across.abs()),
        }
    }

    /// Metres it reaches left and right of its line `distance` along it, off
    /// bridges.
    pub fn reach(&self, distance: f64) -> [f64; 2] {
        match &self.shape {
            Some(shape) => {
                let cut = shape.at(&self.line, distance);
                [0, 1].map(|side| shape.edge(&cut, side, usize::MAX))
            }
            None => [self.section.half(); 2],
        }
    }

    /// A road through `stations` (x, its height, z and its distance), the
    /// form a terrain keeps it in, its section varied by `vary` over ground
    /// that lay so (`lies`, one a station); `None` under two of them.
    pub fn new(
        stations: &[[f64; 4]],
        bridges: Vec<[f64; 2]>,
        section: Section,
        vary: &Vary,
        lies: &[Lies],
    ) -> Option<Road> {
        let n = stations.len();
        let forward = |i: usize| {
            let (a, b) = (stations[i.saturating_sub(1)], stations[(i + 1).min(n - 1)]);
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            let len = (dx * dx + dz * dz).sqrt().max(1e-9);
            [dx / len, dz / len]
        };
        if n < 2 {
            return None;
        }
        let line = Line::from_stations(
            (stations.iter().enumerate())
                .map(|(i, &[x, y, z, distance])| Station {
                    at: [x, y, z],
                    forward: forward(i),
                    distance,
                })
                .collect(),
        );
        Some(Road {
            shape: Shape::new(&section, vary, &line, &bridges, lies),
            line,
            bridges,
            section,
            works: None,
        })
    }

    /// Metres from its line to its decks' sides.
    pub fn deck(&self) -> f64 {
        self.section.laid(true).last().map_or(0.0, |(_, b)| b[1])
    }

    /// `[from, to]` from station to station.
    pub(crate) fn steps(&self, [from, to]: [f64; 2]) -> Vec<[f64; 2]> {
        let mut at = vec![from];
        let within = |d: &f64| *d > from && *d < to;
        at.extend(self.line.stations.iter().map(|s| s.distance).filter(within));
        at.push(to);
        at.windows(2).map(|w| [w[0], w[1]]).collect()
    }

    /// Its bridges, each cut at as few of its piers as leave no piece longer
    /// than `longest`, where its piers allow.
    fn pieces(&self, longest: f64) -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        for [start, to] in self.spans(true, [0.0, self.line.length()]) {
            let cuts = self.works.iter().flat_map(|w| &w.cuts).copied();
            let (mut from, mut last) = (start, None);
            for at in cuts.filter(|&c| c > start && c < to).chain([to]) {
                if let Some(cut) = last.filter(|_| at - from > longest) {
                    out.push([from, cut]);
                    from = cut;
                }
                last = Some(at);
            }
            out.push([from, to]);
        }
        out
    }

    /// The stretches of `[from, to]` on bridges, or off them.
    pub fn spans(&self, bridge: bool, [from, to]: [f64; 2]) -> Vec<[f64; 2]> {
        let mut over = self.bridges.clone();
        over.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut out = Vec::new();
        let mut at = from;
        for [a, b] in over {
            let (a, b) = (a.max(from), b.min(to));
            if bridge && b > a {
                out.push([a, b]);
            } else if !bridge && a > at {
                out.push([at, a.min(to)]);
            }
            at = at.max(b);
        }
        if !bridge && at < to {
            out.push([at, to]);
        }
        out
    }
}

/// Every road's carriageway off its bridges, for a junction: how far a
/// point lies outside another road's carriageway (its section's first
/// part) or its whole section.
#[derive(Clone, Debug, Default)]
pub struct Pavement {
    roads: Vec<Road>,
    /// Segments `(road, first station)` by 16 m cell.
    cells: BTreeMap<(i64, i64), Vec<(usize, usize)>>,
}

pub(crate) const CELL: f64 = 16.0;

/// A segment of a road about a point.
struct Near {
    road: usize,
    /// Metres from the point to the nearest place on it, and, beyond the
    /// road's own end, how far past that end.
    off: f64,
    past: f64,
    /// That place's height, and its x and z.
    level: f64,
    at: [f64; 2],
    /// Metres the road's carriageway and its whole section reach there, on
    /// the point's side, and the carriageway's top along that edge.
    inner: f64,
    whole: f64,
    kerb: f64,
}

impl Near {
    /// Metres the point lies outside a band `radius` either side of the
    /// road, which ends square.
    fn outside(&self, radius: f64) -> f64 {
        (self.off - radius).max(if self.past > 0.0 { self.past } else { f64::MIN })
    }
}

/// The height a road takes beside `legs`, each the metres off it and its
/// height: where two at two heights are about as near, one between them; the
/// nearest's alone along its own edge.
pub(crate) fn between(legs: &[(f64, f64)]) -> Option<f64> {
    let &(best, first) = legs.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    let ease = 0.01 + 0.2 * best.max(0.0);
    let (mut sum, mut weight) = (0.0, 0.0);
    for (off, level) in legs {
        let k = (off - best) / ease;
        let w = 1.0 / (1.0 + k * k * k * k);
        sum += (level - first) * w;
        weight += w;
    }
    Some(first + sum / weight)
}

/// Two roads further apart in height than this pass over one another.
const LEVEL: f64 = 1.5;

/// Which band of a road [`Pavement::outside`] measures from.
#[derive(Clone, Copy, PartialEq)]
pub enum Band {
    /// Its carriageway: its section's first part.
    Carriageway,
    /// Its whole section on the ground.
    Whole,
}

/// A length of a road that is mounted and freed as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    /// Its road, and the distances along it.
    pub road: usize,
    pub range: [f64; 2],
    /// It is a bridge, whole or from pier to pier.
    pub bridge: bool,
    /// The tiles it stands with: the one it lies in, or every one a bridge
    /// touches.
    pub tiles: Vec<[i32; 2]>,
}

/// A world's tiles: metres a side, the address of the -x, -z one, and how
/// many there are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiles {
    pub side: [f64; 2],
    pub first: [i32; 2],
    pub count: [u32; 2],
}

impl Tiles {
    /// The tile `(x, z)` lies in, one on a shared edge in the tile on its
    /// +x or +z side, one past the world in the nearest.
    fn of(&self, at: [f64; 2]) -> [i32; 2] {
        [0, 1].map(|k| {
            let last = self.first[k] + self.count[k] as i32 - 1;
            ((at[k] / self.side[k]).floor() as i32).clamp(self.first[k], last)
        })
    }
}

impl Pavement {
    pub fn new(roads: Vec<Road>) -> Pavement {
        let mut out = Pavement::default();
        for road in roads {
            out.add(road);
        }
        out
    }

    /// Lays `road` after the others.
    pub fn add(&mut self, road: Road) {
        let i = self.roads.len();
        let outer = road.section.half();
        for (k, w) in road.line.stations.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            let mid = (a.distance + b.distance) * 0.5;
            if road.bridges.iter().any(|r| mid >= r[0] && mid <= r[1]) {
                continue;
            }
            let cell = |v: f64| (v / CELL).floor() as i64;
            // Every cell within a cell of the band: a point there finds each
            // segment it lies within CELL of the band of, so an edge crossing
            // the band's edge (far shorter than a cell) has its distance at
            // both ends.
            let pad = outer + CELL;
            let (x0, x1) = (a.at[0].min(b.at[0]) - pad, a.at[0].max(b.at[0]) + pad);
            let (z0, z1) = (a.at[2].min(b.at[2]) - pad, a.at[2].max(b.at[2]) + pad);
            for cx in cell(x0)..=cell(x1) {
                for cz in cell(z0)..=cell(z1) {
                    self.cells.entry((cx, cz)).or_default().push((i, k));
                }
            }
        }
        self.roads.push(road);
    }

    /// How road `i`, `level` high at the point of its line nearest `(x, z)`,
    /// comes down or up to the earlier road it meets there: the share of the
    /// way (1 along the edge of that road's carriageway, 0 from twice its own
    /// half width off), that road's height, and its carriageway's edge over
    /// it.
    pub(crate) fn meeting(
        &self,
        i: usize,
        [x, z]: [f64; 2],
        level: f64,
        half: f64,
    ) -> Option<[f64; 3]> {
        let over = (2.0 * half).min(CELL);
        let all = || {
            (self.near([x, z]))
                .filter(|n| n.road < i && (n.level - level).abs() < LEVEL)
                .map(|n| (n.outside(n.inner), n))
        };
        let (best, first) = all().min_by(|a, b| a.0.total_cmp(&b.0))?;
        if best >= over {
            return None;
        }
        let legs: Vec<(f64, f64)> = (all().filter(|n| n.0 < over))
            .map(|(_, n)| (n.off, n.level))
            .collect();
        let level = between(&legs)?;
        Some([smoothstep(1.0 - best.max(0.0) / over), level, first.kerb])
    }

    /// The place on the lines nearest `(x, z)` whose carriageway it lies on.
    pub(crate) fn onto(&self, at: [f64; 2]) -> Option<[f64; 2]> {
        (self.near(at))
            .filter(|n| n.outside(n.inner) <= 0.0)
            .min_by(|a, b| a.off.total_cmp(&b.off))
            .map(|n| n.at)
    }

    /// Metres from `(x, z)` to the edge of the nearest road off its bridges,
    /// at any height (0 on one, [`CELL`] at the most).
    pub fn beside(&self, at: [f64; 2]) -> f64 {
        self.near(at)
            .map(|n| n.outside(n.whole))
            .fold(CELL, f64::min)
            .max(0.0)
    }

    /// The roads' segments off their bridges about `(x, z)`.
    fn near(&self, [x, z]: [f64; 2]) -> impl Iterator<Item = Near> {
        let key = ((x / CELL).floor() as i64, (z / CELL).floor() as i64);
        let here = self.cells.get(&key).into_iter().flatten();
        here.map(move |&(road, k)| {
            let s = &self.roads[road].line.stations;
            let (a, b) = (s[k].at, s[k + 1].at);
            let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
            let len2 = dx * dx + dz * dz;
            let along = if len2 > 0.0 {
                ((x - a[0]) * dx + (z - a[2]) * dz) / len2
            } else {
                0.0
            };
            let t = along.clamp(0.0, 1.0);
            let at = [a[0] + dx * t, a[2] + dz * t];
            let (px, pz) = (at[0] - x, at[1] - z);
            let Road { section, shape, .. } = &self.roads[road];
            let (inner, whole, kerb) = match shape {
                Some(shape) => {
                    let cut = shape.between(k, t);
                    let side = usize::from(dx * (z - a[2]) - dz * (x - a[0]) > 0.0);
                    (
                        shape.edge(&cut, side, 0),
                        shape.edge(&cut, side, usize::MAX),
                        shape.kerb(&cut, side),
                    )
                }
                None => {
                    let top = section.graded().next();
                    (
                        section.inner(),
                        section.half(),
                        top.map_or(0.0, |(p, _)| f64::from(p.top[1])),
                    )
                }
            };
            let end = (along < 0.0 && k == 0) || (along > 1.0 && k + 2 == s.len());
            Near {
                road,
                off: (px * px + pz * pz).sqrt(),
                past: if end {
                    (along - t).abs() * len2.sqrt()
                } else {
                    0.0
                },
                level: a[1] + (b[1] - a[1]) * t,
                at,
                inner,
                whole,
                kerb,
            }
        })
    }

    pub fn roads(&self) -> &[Road] {
        &self.roads
    }

    /// Every road in stretches: off its bridges cut at the stations where it
    /// passes from tile to tile, none longer than a tile's side; a bridge cut
    /// at as few of its piers as leave it no longer than that.
    pub fn stretches(&self, tiles: &Tiles) -> Vec<Stretch> {
        let longest = tiles.side[0].min(tiles.side[1]);
        let mut out: Vec<Stretch> = Vec::new();
        for (i, road) in self.roads.iter().enumerate() {
            let whole = [0.0, road.line.length()];
            let first = out.len();
            for [from, to] in road.spans(false, whole) {
                let mut run: Option<Stretch> = None;
                for [a, b] in road.steps([from, to]) {
                    let mid = road.line.at((a + b) * 0.5).at;
                    let tile = tiles.of([mid[0], mid[2]]);
                    match &mut run {
                        Some(s) if s.tiles[0] == tile && b - s.range[0] <= longest => {
                            s.range[1] = b;
                        }
                        _ => out.extend(run.replace(Stretch {
                            road: i,
                            range: [a, b],
                            bridge: false,
                            tiles: vec![tile],
                        })),
                    }
                }
                out.extend(run);
            }
            let half = road.deck() + road.works.as_ref().map_or(0.0, |w| w.side.max(w.end));
            for range in road.pieces(longest) {
                let mut touched = BTreeSet::new();
                for [a, b] in road.steps(range) {
                    let (a, b) = (road.line.at(a).at, road.line.at(b).at);
                    let end = |f: fn(f64, f64) -> f64, by: f64| {
                        tiles.of([f(a[0], b[0]) + by, f(a[2], b[2]) + by])
                    };
                    let ([x0, z0], [x1, z1]) = (end(f64::min, -half), end(f64::max, half));
                    touched.extend((z0..=z1).flat_map(|z| (x0..=x1).map(move |x| [x, z])));
                }
                out.push(Stretch {
                    road: i,
                    range,
                    bridge: true,
                    tiles: touched.into_iter().collect(),
                });
            }
            out[first..].sort_by(|a, b| a.range[0].total_cmp(&b.range[0]));
        }
        out
    }

    /// The least and greatest x and z of the ground [`Self::sweep`] reads
    /// under `s`, or a bridge's works stand on: its section's width about its
    /// stations and the one either side.
    pub fn footing(&self, s: &Stretch) -> [[f64; 2]; 2] {
        let road = &self.roads[s.road];
        let Road { line, section, .. } = road;
        let works = (road.works.as_ref()).map_or(0.0, |w| road.deck() + w.side + w.end);
        let half = if s.bridge { works } else { section.half() };
        let first = line.stations.partition_point(|q| q.distance < s.range[0]);
        let end = line.stations.partition_point(|q| q.distance <= s.range[1]);
        let rows = first.saturating_sub(1)..(end + 1).min(line.stations.len());
        let mut out = [[f64::MAX; 2], [f64::MIN; 2]];
        for q in &line.stations[rows] {
            for (k, v) in [q.at[0], q.at[2]].into_iter().enumerate() {
                out[0][k] = out[0][k].min(v - half);
                out[1][k] = out[1][k].max(v + half);
            }
        }
        out
    }

    /// Metres `(x, y, z)` lies outside the `band` either side of the
    /// roads `which` admits (negative inside it; CELL, outside, when
    /// none is within a cell of it); a road more than 1.5 m above or below
    /// it is another level (a bridge over it). Inside a segment's span the
    /// distance is affine, so a triangle cut where it crosses 0 is cut
    /// along the band's edge.
    pub fn outside(&self, [x, y, z]: [f64; 3], band: Band, which: impl Fn(usize) -> bool) -> f64 {
        let mut best = CELL;
        for n in self.near([x, z]) {
            if which(n.road) && (y - n.level).abs() < LEVEL {
                best = best.min(n.outside(match band {
                    Band::Carriageway => n.inner,
                    Band::Whole => n.whole,
                }));
            }
        }
        best
    }

    /// How far road `i`'s mesh is raised at `(x, z)`, `across` metres right of
    /// its line `distance` along it and that `level` high, to meet the earlier roads: its carriageway's top
    /// (`deck`) to the edge of theirs, any other part as its line comes to
    /// theirs.
    fn raise(
        &self,
        i: usize,
        deck: bool,
        at: [f64; 2],
        level: f64,
        [across, distance]: [f64; 2],
    ) -> f64 {
        let road = &self.roads[i];
        let Some([share, theirs, edge]) = self.meeting(i, at, level, road.section.half()) else {
            return 0.0;
        };
        let mine = road.top(distance, across);
        share * (theirs - level + if deck { edge - mine } else { 0.0 })
    }

    /// Road `i` swept over the stretch `[from, to]` of its line: for each of
    /// its section's parts `tile` admits by name, the part's name and mesh,
    /// its texture's metres across and along as `tile` gives them.
    pub fn sweep(
        &self,
        i: usize,
        [from, to]: [f64; 2],
        ground: Ground<'_>,
        tile: &dyn Fn(&str) -> Option<[f32; 2]>,
    ) -> Result<Vec<(String, spline::Mesh)>, String> {
        let Road {
            line,
            bridges,
            section,
            shape,
            works,
        } = &self.roads[i];
        let mut out = Vec::new();
        for bridge in [false, true] {
            // Off bridges the parts laid on the ground, on them the parts
            // laid on bridges: each band from where the part inside it ends.
            let ranges = self.roads[i].spans(bridge, [from, to]);
            let deck = works
                .as_ref()
                .filter(|_| bridge)
                .map_or(UNDERSIDE, |w| w.deck);
            let under = -deck as f32;
            let bands: Vec<_> = section.laid(bridge).collect();
            // The outermost part swept.
            let edge = bands
                .iter()
                .filter(|(p, _)| tile(&p.name).is_some())
                .map(|(_, b)| b[1])
                .fold(0.0, f64::max) as f32;
            let shape = shape.as_ref().filter(|_| !bridge);
            for (k, (part, [a, b])) in bands.iter().enumerate() {
                let Some([across, along]) = tile(&part.name) else {
                    continue;
                };
                let (a, b) = (*a as f32, *b as f32);
                let [ta, tb] = part.top;
                // The part's top, either side, closed down its outer side,
                // back under it and up its inner side to a metre under the
                // line, each corner a hard edge, so the road is a solid
                // its collider and a bridge's deck share and its sides
                // hang below the ground the section graded under it. The
                // first part runs across the line as one face.
                let first = a == 0.0;
                let tops: Vec<Vec<[f32; 2]>> = if first {
                    vec![vec![[-b, tb], [0.0, ta], [b, tb]]]
                } else {
                    vec![vec![[-b, tb], [-a, ta]], vec![[a, ta], [b, tb]]]
                };
                for top in tops {
                    let (l, r) = (top[0], top[top.len() - 1]);
                    let mut profile = top;
                    profile.extend([
                        r,
                        [r[0], under],
                        [r[0], under],
                        [l[0], under],
                        [l[0], under],
                        l,
                    ]);
                    // The section's outermost edge on the ground meets the
                    // ground: its points lie on the ground's triangles, so
                    // a verge runs into the ground instead of standing
                    // over it as a step at a grazing view.
                    let grounded: Vec<bool> = profile
                        .iter()
                        .map(|q| !bridge && (q[0].abs() - edge).abs() < 1e-4 && q[1] > under)
                        .collect();
                    for &[from, to] in ranges.iter().filter(|[a, b]| b - a >= 0.01) {
                        let swept = spline::raised(
                            line,
                            &Ribbon {
                                profile: profile.clone(),
                                u: Vec::new(),
                                u_scale: across,
                                v_scale: along,
                                from,
                                to,
                                // At the road's own heights, over the
                                // ground the section graded under it:
                                // never draped on a ground drawn at 2 m.
                                drape: false,
                                grounded: grounded.clone(),
                                lift: 0.0,
                                // A bridge's deck keeps the line's heights.
                                follow: bridges.clone(),
                                widths: Vec::new(),
                                // From the road's start, whatever stretch.
                                v: vec![
                                    [0.0, 0.0],
                                    [line.length(), line.length() / f64::from(along)],
                                ],
                            },
                            Some(ground),
                            &|distance, [x, y]| {
                                let Some(shape) = shape else {
                                    return [x, y];
                                };
                                let cut = shape.at(line, distance);
                                let t = (x.abs() - f64::from(a)) / f64::from(b - a);
                                let up = if y > f64::from(under) {
                                    shape.lift(section, &cut, x, k, t)
                                } else {
                                    0.0
                                };
                                [shape.across(&cut, x), y + up]
                            },
                            &|at, level, across, distance| {
                                self.raise(i, first, at, level, [across, distance])
                            },
                        )
                        .map_err(|e| format!("road {i}, part `{}`: {e}", part.name))?;
                        let mesh = if bridge {
                            swept
                        } else {
                            let keep: Vec<f64> =
                                swept
                                    .positions
                                    .as_chunks::<3>()
                                    .0
                                    .iter()
                                    .map(|p| {
                                        let at = p.map(f64::from);
                                        if first {
                                            self.outside(at, Band::Carriageway, |j| j < i)
                                        } else {
                                            self.outside(at, Band::Whole, |j| j < i)
                                                .min(self.outside(at, Band::Carriageway, |j| j > i))
                                        }
                                    })
                                    .collect();
                            clip(&swept, &keep)
                        };
                        out.push((part.name.clone(), mesh));
                    }
                }
            }
        }
        Ok(out)
    }
}

/// `m` without what lies where `keep` (one value a vertex, linear across
/// each triangle) is below 0: each triangle cut along where it crosses 0,
/// its new points' normals and uvs between their edge's ends.
fn clip(m: &spline::Mesh, keep: &[f64]) -> spline::Mesh {
    let mut out = spline::Mesh {
        positions: m.positions.clone(),
        normals: m.normals.clone(),
        uvs: m.uvs.clone(),
        indices: Vec::new(),
    };
    let mut cut: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for t in m.indices.as_chunks::<3>().0 {
        let s = t.map(|i| keep[i as usize]);
        if s.iter().all(|&v| v >= 0.0) {
            out.indices.extend(t);
            continue;
        }
        if s.iter().all(|&v| v < 0.0) {
            continue;
        }
        let mut poly: Vec<u32> = Vec::with_capacity(4);
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            let (sa, sb) = (s[e], s[(e + 1) % 3]);
            if sa >= 0.0 {
                poly.push(a);
            }
            if (sa >= 0.0) != (sb >= 0.0) {
                let key = (a.min(b), a.max(b));
                let at = *cut.entry(key).or_insert_with(|| {
                    let (lo, hi, sl, sh) = if a < b {
                        (a, b, sa, sb)
                    } else {
                        (b, a, sb, sa)
                    };
                    let f = (sl / (sl - sh)) as f32;
                    let (lo, hi) = (lo as usize, hi as usize);
                    let mix = |v: &mut Vec<f32>, n: usize| {
                        for c in 0..n {
                            let (p, q) = (v[lo * n + c], v[hi * n + c]);
                            v.push(p + (q - p) * f);
                        }
                    };
                    mix(&mut out.positions, 3);
                    mix(&mut out.normals, 3);
                    mix(&mut out.uvs, 2);
                    (out.positions.len() / 3 - 1) as u32
                });
                poly.push(at);
            }
        }
        for k in 1..poly.len().saturating_sub(1) {
            out.indices.extend([poly[0], poly[k], poly[k + 1]]);
        }
    }
    used(&out)
}

/// `m` without the vertices no triangle names.
fn used(m: &spline::Mesh) -> spline::Mesh {
    let mut to = vec![u32::MAX; m.positions.len() / 3];
    let mut out = spline::Mesh::default();
    for &i in &m.indices {
        let i = i as usize;
        if to[i] == u32::MAX {
            to[i] = (out.positions.len() / 3) as u32;
            out.positions.extend(&m.positions[i * 3..i * 3 + 3]);
            out.normals.extend(&m.normals[i * 3..i * 3 + 3]);
            out.uvs.extend(&m.uvs[i * 2..i * 2 + 2]);
        }
        out.indices.push(to[i]);
    }
    out
}
