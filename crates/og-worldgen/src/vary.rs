//! How a road's section changes along it: each part's width and tops at
//! each station and side, from noise by the distance along the road and
//! from what the road does there (bends, climbs, low ground, rock).
//!
//! What grades the ground, paints it, sweeps the mesh and keeps plants off
//! all read one [`Shape`], so they agree. It is made again from the road's
//! stations, section and [`Vary`] wherever it is needed; only what the
//! ground was before the road was laid ([`grounds`]) is kept with the road.
//!
//! A shape never passes the section's own half width: whatever stands clear
//! of the section stands clear of the road.

use crate::corridor::{Beside, PARTS, Section, smoothstep};
use crate::ground::Ground;
use crate::spline::{Line, inside, smooth};
use crate::surface::streak;
use og_core::noise::{Fbm, NoiseKind, simplex2};
use og_render_data::terrain::MAX_TERRAIN_LAYERS;

/// How much a road's section changes along it, each a share or metres; 0
/// leaves its rule off. [`Vary::EVEN`] is one section from end to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vary {
    pub seed: u32,
    /// Metres along the road over which it changes.
    pub wavelength: f32,
    /// The share a part's width strays by.
    pub width: f32,
    /// The share a part's height strays by: a crown, a rut's depth.
    pub height: f32,
    /// Metres the wheels' line strays from the road's.
    pub wander: f32,
    /// Metres the painted edge is eaten into in tongues.
    pub ragged: f32,
    /// How much deeper the inside of a tight bend is worn.
    pub bend: f32,
    /// How much deeper water cuts the hollows of a steep climb.
    pub climb: f32,
    /// How much low ground softens the road, and the layer it paints there.
    pub mud: f32,
    pub mud_layer: Option<u32>,
    /// How much rock shows through on steep ground, and its layer.
    pub rock: f32,
    pub rock_layer: Option<u32>,
    /// About how many holes each rut has in 100 m of the lowest ground, half
    /// as many on dry; how many metres long they are, and how deep.
    pub holes: f32,
    pub hole_length: f32,
    pub hole_depth: f32,
}

impl Default for Vary {
    fn default() -> Vary {
        Vary::EVEN
    }
}

impl Vary {
    pub const EVEN: Vary = Vary {
        seed: 0,
        wavelength: 1.0,
        width: 0.0,
        height: 0.0,
        wander: 0.0,
        ragged: 0.0,
        bend: 0.0,
        climb: 0.0,
        mud: 0.0,
        mud_layer: None,
        rock: 0.0,
        rock_layer: None,
        holes: 0.0,
        hole_length: 3.0,
        hole_depth: 0.12,
    };

    fn amounts(&self) -> [(&'static str, f32, f32); 9] {
        [
            ("width", self.width, 1.0),
            ("height", self.height, 4.0),
            ("wander", self.wander, 100.0),
            ("ragged", self.ragged, 100.0),
            ("bend", self.bend, 10.0),
            ("climb", self.climb, 10.0),
            ("mud", self.mud, 10.0),
            ("rock", self.rock, 1.0),
            ("holes", self.holes, 20.0),
        ]
    }

    /// The `k`th road's of a stage, a stream of its own.
    pub fn road(&self, k: usize) -> Vary {
        let seed = u64::from(self.seed) << 32 | k as u64;
        Vary {
            seed: og_core::hash::mix64(seed) as u32,
            ..*self
        }
    }

    /// One section from end to end.
    pub fn even(&self) -> bool {
        self.amounts().iter().all(|a| a.1 == 0.0)
    }

    pub fn check(&self) -> Result<(), String> {
        if !(self.wavelength.is_finite() && self.wavelength >= 1.0) {
            return Err(format!(
                "roads.vary.wavelength must be at least 1, got {}",
                self.wavelength
            ));
        }
        for (key, v, most) in self.amounts() {
            if !(v.is_finite() && (0.0..=most).contains(&v)) {
                return Err(format!("roads.vary.{key} must be 0 to {most}, got {v}"));
            }
        }
        for (key, v, least, most) in [
            ("holeLength", self.hole_length, 0.5, 20.0),
            ("holeDepth", self.hole_depth, 0.0, 1.0),
        ] {
            if !(v.is_finite() && (least..=most).contains(&v)) {
                return Err(format!(
                    "roads.vary.{key} must be {least} to {most}, got {v}"
                ));
            }
        }
        for (key, l) in [("mudLayer", self.mud_layer), ("rockLayer", self.rock_layer)] {
            if l.is_some_and(|l| l >= MAX_TERRAIN_LAYERS as u32) {
                return Err(format!(
                    "roads.vary.{key} must be below {MAX_TERRAIN_LAYERS}"
                ));
            }
        }
        Ok(())
    }

    /// Every parameter that changes what it makes.
    pub fn params(&self, h: &mut og_core::hash::StableHasher) {
        h.write_u32(self.seed);
        h.write_u32(self.wavelength.to_bits());
        for (_, v, _) in self.amounts() {
            h.write_u32(v.to_bits());
        }
        h.write_u32(self.mud_layer.unwrap_or(u32::MAX));
        h.write_u32(self.rock_layer.unwrap_or(u32::MAX));
        h.write_u32(self.hole_length.to_bits());
        h.write_u32(self.hole_depth.to_bits());
    }

    /// The holes of a road's ruts, left and right: the metres along it of
    /// each one's middle, and half its length.
    fn pits(&self, line: &Line, lies: &[Lies]) -> [Vec<[f64; 2]>; 2] {
        let long = f64::from(self.hole_length);
        // Room for the longest. Every place holds one on the lowest ground.
        let apart = (100.0 / f64::from(self.holes)).max(1.5 * long);
        [0u64, 1].map(|side| {
            // None without holes: no place is infinitely far apart.
            (0..(line.length() / apart) as u64)
                .filter_map(|k| {
                    let key = og_core::hash::mix64(
                        u64::from(self.seed) << 32 ^ k << 1 ^ side ^ 0x686f_6c65 << 24,
                    );
                    let any = |i: u64| {
                        f64::from(og_core::hash::unit24_of64(og_core::hash::mix64(key ^ i)))
                    };
                    let half = long * (0.35 + 0.3 * any(1));
                    let at = k as f64 * apart + half + (apart - 2.0 * half) * any(2);
                    let s = line.stations.partition_point(|s| s.distance < at);
                    let low = lies.get(s).map_or(0.0, |l| f64::from(l[0]));
                    (any(3) < 0.5 + 0.5 * low).then_some([at, half])
                })
                .collect()
        })
    }

    /// Metres past its place in the section `(x, z)` is painted as, `share`
    /// of the way from where the wheels stop to the section's edge.
    pub(crate) fn tongue(&self, [x, z]: [f64; 2], share: f64) -> f64 {
        if self.ragged == 0.0 || share <= 0.0 {
            return 0.0;
        }
        let n = patches(self.seed ^ 0x7261_6767, 3.5, 3).at_world(x, z);
        f64::from(self.ragged) * (0.5 + f64::from(n)).clamp(0.0, 1.0) * share.min(1.0)
    }

    /// How much a rule `strong` there (0 to 1) covers of the sample `along`
    /// metres along the road and `across` right of its line, samples `cell`
    /// apart: patches that join as it grows, dragged out along the road as
    /// its surfaces are.
    pub(crate) fn patch(
        &self,
        [along, across]: [f64; 2],
        strong: f64,
        salt: u32,
        cell: f64,
    ) -> f64 {
        if strong <= 0.0 {
            return 0.0;
        }
        let long = f64::from(self.wavelength) / 4.0;
        let [u, v] = streak([along, across], long, cell);
        let n = f64::from(patches(self.seed ^ salt, 1.0, 3).at_world(u, v));
        smoothstep((strong + 0.7 * n - 0.35) / 0.3)
    }
}

/// Noise over the ground with features `size` metres across.
fn patches(seed: u32, size: f32, octaves: u32) -> Fbm {
    Fbm {
        seed,
        kind: NoiseKind::Simplex,
        octaves,
        frequency: 1.0 / size,
        ..Fbm::default()
    }
}

/// What the ground was at a station before the road was laid: how low and
/// wet it lies, how much of it is rock, each 0 to 1, and the metres it stood
/// over the road [`BESIDE`] past its section, left and right.
pub type Lies = [f32; 4];

/// Metres past a section the ground beside it is read at.
const BESIDE: f64 = 3.0;

/// [`Lies`] at each station of `line` over the ground it is to be laid on.
pub(crate) fn grounds(ground: Ground, line: &Line, half: f64, fords: &[[f64; 2]]) -> Vec<Lies> {
    let s = &line.stations;
    let at = |x: f64, z: f64| ground.at(x, z).map(|a| f64::from(a.height));
    let around = 2.0 * half + 12.0;
    let beside = half + 6.0;
    let mut low = Vec::with_capacity(s.len());
    let mut rock = Vec::with_capacity(s.len());
    let mut rises = [Vec::with_capacity(s.len()), Vec::with_capacity(s.len())];
    for q in s {
        let [x, z] = [q.at[0], q.at[2]];
        let (r, f) = (q.right(), q.forward);
        let here = at(x, z).unwrap_or(q.at[1]);
        // The ground's mean height round it: over the road, water runs to it.
        let ring: Vec<f64> = [-1.0, 0.0, 1.0]
            .into_iter()
            .flat_map(|a| [-1.0, 0.0, 1.0].map(|b| (a, b)))
            .filter(|&p| p != (0.0, 0.0))
            .filter_map(|(a, b): (f64, f64)| {
                let k = around / (a * a + b * b).sqrt();
                at(x + (r[0] * a + f[0] * b) * k, z + (r[1] * a + f[1] * b) * k)
            })
            .collect();
        let mean = ring.iter().sum::<f64>() / ring.len().max(1) as f64;
        let hollow = if ring.is_empty() {
            0.0
        } else {
            (mean - here) / (0.08 * around)
        };
        // A dip along the road itself.
        let ends = [q.distance - 30.0, q.distance + 30.0].map(|d| line.at(d).at[1]);
        let sag = (ends[0] + ends[1]) * 0.5 - q.at[1];
        let ford = fords
            .iter()
            .map(|&[a, b]| (a.min(b) - q.distance).max(q.distance - a.max(b)))
            .fold(f64::MAX, f64::min);
        low.push(
            (0.5 * hollow.clamp(0.0, 1.0) + 0.7 * sag.clamp(0.0, 1.0))
                .max(1.0 - ford.max(0.0) / 12.0)
                .clamp(0.0, 1.0),
        );
        // The steeper side: 0 at 27 degrees, 1 at 45.
        let steep = [-1.0, 1.0]
            .into_iter()
            .filter_map(|side: f64| {
                Some(
                    (at(x + r[0] * side * beside, z + r[1] * side * beside)? - here).abs() / beside,
                )
            })
            .fold(0.0, f64::max);
        rock.push(((steep - 0.5) / 0.5).clamp(0.0, 1.0));
        for (rise, side) in rises.iter_mut().zip([-1.0, 1.0]) {
            let out = side * (half + BESIDE);
            let g = at(x + r[0] * out, z + r[1] * out);
            rise.push(g.map_or(0.0, |g| g - q.at[1]));
        }
    }
    let spacing = line.length() / (s.len() - 1).max(1) as f64;
    if spacing > 0.0 {
        let [left, right] = &mut rises;
        for v in [&mut low, &mut rock, left, right] {
            smooth(v, (3.0 / spacing) as usize);
        }
    }
    (0..s.len())
        .map(|i| [low[i], rock[i], rises[0][i], rises[1][i]].map(|v| v as f32))
        .collect()
}

/// The section at one place along a road, its parts off bridges outward
/// from the wheels' line, left then right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    /// Metres right of the road's line the wheels' lies.
    shift: f64,
    /// Metres from the wheels' line to each part's outer edge.
    edges: [[f64; PARTS]; 2],
    /// Each part's top at its inner and outer edge. The section's own edge
    /// keeps its height: the banks start from it.
    tops: [[[f64; 2]; PARTS]; 2],
    /// How far each part is laid by the ground beside it, 0 filled in.
    laid: [[f64; PARTS]; 2],
    /// How far low ground, or a hole, softens it on each side.
    soft: [f64; 2],
}

/// Metres a road takes to come to its section's own shape before a bridge.
const EASE: f64 = 8.0;
/// The least share of its width a part keeps.
const LEAST: f64 = 0.25;

/// A road's section at each of its stations.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Metres from the line to each part's outer edge in the section.
    plain: Vec<f64>,
    cuts: Vec<Cut>,
}

impl Shape {
    /// The shape of `section` along `line`, `lies` one a station (none: level
    /// dry ground); none for an even road.
    pub fn new(
        section: &Section,
        vary: &Vary,
        line: &Line,
        bridges: &[[f64; 2]],
        lies: &[Lies],
    ) -> Option<Shape> {
        if (vary.even() && !section.sided()) || line.stations.len() < 2 {
            return None;
        }
        let parts: Vec<(f64, [f64; 2])> = section
            .graded()
            .map(|(p, [a, b])| (b - a, p.top.map(f64::from)))
            .collect();
        let half = section.half();
        let plain: Vec<f64> = section.graded().map(|(_, b)| b[1]).collect();
        let beside: Vec<Beside> = section.graded().map(|(p, _)| p.beside).collect();
        let wave = f64::from(vary.wavelength);
        // -1 to 1 along the road, each stream its own.
        let noise = |d: f64, stream: u32| {
            let at = |wave: f64, k: u32| {
                let seed = vary.seed.wrapping_mul(0x9e37_79b9) ^ (stream * 2 + k);
                f64::from(simplex2(seed, (d / wave) as f32, 0.5))
            };
            (at(wave, 0) + 0.45 * at(wave * 0.31, 1)).clamp(-1.0, 1.0)
        };
        let pits = vary.pits(line, lies);
        // How far into a hole of a side's rut a place is, 0 to 1.
        let pit = |side: usize, d: f64| {
            (pits[side].iter())
                .map(|[at, half]| smoothstep((1.0 - (d - at).abs() / half) / 0.6))
                .fold(0.0, f64::max)
        };
        let [width, height, wander] = [vary.width, vary.height, vary.wander].map(f64::from);
        let cuts = (line.stations.iter().enumerate())
            .map(|(i, s)| {
                let d = s.distance;
                let off = bridges
                    .iter()
                    .map(|&[a, b]| (a.min(b) - d).max(d - a.max(b)))
                    .fold(f64::MAX, f64::min);
                let free = smoothstep(off / EASE);
                let [low, rock, rises @ ..] =
                    lies.get(i).copied().unwrap_or_default().map(f64::from);
                let (mud, rock) = (low * f64::from(vary.mud), rock * f64::from(vary.rock));
                // How it turns to the right, whole at a radius of 20 m; how
                // it climbs, from 1 in 20 to 3 in 20.
                let (a, b) = (line.at(d - 6.0), line.at(d + 6.0));
                let span = (b.distance - a.distance).max(1e-6);
                let turn = (line.turn(d) * 20.0).clamp(-1.0, 1.0);
                let climb = ((b.at[1] - a.at[1]).abs() / span - 0.05) / 0.10;
                let climb = climb.clamp(0.0, 1.0) * f64::from(vary.climb);
                let shift = free * wander * (0.6 * noise(d, 1) + 0.4 * turn);
                let mut cut = Cut {
                    shift,
                    edges: [[0.0; PARTS]; 2],
                    tops: [[[0.0; 2]; PARTS]; 2],
                    laid: [[1.0; PARTS]; 2],
                    soft: [(free * mud).min(1.0); 2],
                };
                for side in 0..2 {
                    let sign = if side == 0 { -1.0 } else { 1.0 };
                    let within = half - sign * shift;
                    let inner = (turn * sign).max(0.0) * f64::from(vary.bend);
                    let hole = free * pit(side, d);
                    cut.soft[side] = cut.soft[side].max(hole);
                    let mut edge = 0.0;
                    for (k, &(wide, top)) in parts.iter().enumerate() {
                        let stream = |v: u32| 8 + (k as u32) * 8 + v;
                        // Most of a change is the whole road's, the rest a side's.
                        let both = |v: u32| {
                            0.65 * noise(d, stream(v))
                                + 0.35 * noise(d, stream(v + 1 + side as u32))
                        };
                        let rim = section.rim(k);
                        // A rut is as wide as the wheels at the least.
                        let stray = 1.6 * width * both(0);
                        let stray = match rim {
                            Some(_) => stray.max(0.0) + 0.4 * mud,
                            None => stray,
                        };
                        let share = 1.0 + free * stray;
                        edge += wide * share.max(LEAST);
                        // Room for the parts outside it, at their least.
                        let rest = half - plain[k];
                        cut.edges[side][k] = edge.min(within - LEAST * rest);
                        let stray = 1.0 + free * 1.6 * height * both(4);
                        cut.tops[side][k] = match rim {
                            Some(rim) => {
                                let worn = free * (inner + climb + 0.8 * mud);
                                let depth = (stray.max(0.0) + worn) * (1.0 - 0.7 * free * rock);
                                let hole = hole * f64::from(vary.hole_depth);
                                top.map(|t| rim - (rim - t) * depth - hole)
                            }
                            None => top.map(|t| t * stray.max(0.0)),
                        };
                    }
                    // A hole takes its width from the part outside it: the
                    // road's edge stays where it is.
                    for k in 0..parts.len() - 1 {
                        if section.rim(k).is_some() {
                            let room = cut.edges[side][k + 1] - cut.edges[side][k];
                            cut.edges[side][k] += (0.8 * hole * parts[k].0).min(0.5 * room);
                        }
                    }
                    let rise = rises[side];
                    for (laid, beside) in cut.laid[side].iter_mut().zip(&beside) {
                        *laid = match beside {
                            Beside::Any => 1.0,
                            Beside::Cut => free * smoothstep(rise / 0.8 - 0.25),
                            Beside::Fill => free * smoothstep(-rise / 0.8 - 0.25),
                        };
                    }
                    fill_in(&mut cut, side, &beside, &plain);
                    let last = parts.len() - 1;
                    cut.tops[side][last][1] = parts[last].1[1];
                }
                cut
            })
            .collect();
        Some(Shape { plain, cuts })
    }

    /// The section `t` of the way from station `k` to the next.
    pub(crate) fn between(&self, k: usize, t: f64) -> Cut {
        let (a, b) = (&self.cuts[k], &self.cuts[(k + 1).min(self.cuts.len() - 1)]);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        let mut out = *a;
        out.shift = mix(a.shift, b.shift);
        for side in 0..2 {
            out.soft[side] = mix(a.soft[side], b.soft[side]);
            for p in 0..self.plain.len() {
                out.edges[side][p] = mix(a.edges[side][p], b.edges[side][p]);
                out.laid[side][p] = mix(a.laid[side][p], b.laid[side][p]);
                for e in 0..2 {
                    out.tops[side][p][e] = mix(a.tops[side][p][e], b.tops[side][p][e]);
                }
            }
        }
        out
    }

    /// The lowest top `t` of the way from station `k` to the next.
    pub(crate) fn floor(&self, k: usize, t: f64) -> f64 {
        let low = |cut: &Cut| {
            let tops = cut.tops.iter().flat_map(|s| &s[..self.plain.len()]);
            tops.flatten().copied().fold(f64::MAX, f64::min)
        };
        let (a, b) = (
            low(&self.cuts[k]),
            low(&self.cuts[(k + 1).min(self.cuts.len() - 1)]),
        );
        a + (b - a) * t
    }

    /// The section `distance` along `line`.
    pub(crate) fn at(&self, line: &Line, distance: f64) -> Cut {
        let s = &line.stations;
        let k = s
            .partition_point(|s| s.distance <= distance)
            .clamp(1, s.len() - 1)
            - 1;
        let span = s[k + 1].distance - s[k].distance;
        let t = if span > 0.0 {
            ((distance - s[k].distance) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.between(k, t)
    }

    /// Where in the section, metres from its line, a point `x` metres right
    /// of the road's (left below 0) lies, and its top's height there.
    pub(crate) fn place(&self, cut: &Cut, x: f64) -> (f64, f64) {
        let side = usize::from(x >= cut.shift);
        let m = (x - cut.shift).abs();
        let (mut from, mut plain) = (0.0, 0.0);
        for (k, &to) in self.plain.iter().enumerate() {
            let edge = cut.edges[side][k];
            if m <= edge {
                let t = (m - from) / (edge - from).max(1e-9);
                let [a, b] = cut.tops[side][k];
                return (plain + (to - plain) * t, a + (b - a) * t);
            }
            (from, plain) = (edge, to);
        }
        let last = self.plain.len() - 1;
        (plain + m - from, cut.tops[side][last][1])
    }

    /// Where a point `x` metres right of the road's line lies across its
    /// section, below 0 left of the wheels' line; how deep part `part`, a
    /// rut, is worn on that side, 1 the section's own depth or more; and how
    /// soft the ground is.
    pub(crate) fn wheels(
        &self,
        section: &Section,
        cut: &Cut,
        x: f64,
        part: usize,
    ) -> (f64, f64, f64) {
        let side = usize::from(x >= cut.shift);
        let place = self.place(cut, x).0;
        let own = section
            .graded()
            .nth(part)
            .map(|(p, _)| p.top.map(f64::from));
        let worn = match (section.rim(part), own) {
            (Some(rim), Some(own)) => {
                let depth = |top: [f64; 2]| rim - 0.5 * (top[0] + top[1]);
                (depth(cut.tops[side][part]) / depth(own).max(1e-9)).clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        (if side == 0 { -place } else { place }, worn, cut.soft[side])
    }

    /// Where a sample at `place` in the section is painted as, `t` of the way
    /// from station `k`: past the parts mostly filled in there.
    pub(crate) fn painted(&self, k: usize, t: f64, right: bool, place: f64) -> f64 {
        let (a, b) = (&self.cuts[k], &self.cuts[(k + 1).min(self.cuts.len() - 1)]);
        let side = usize::from(right);
        let laid = |p: usize| a.laid[side][p] + (b.laid[side][p] - a.laid[side][p]) * t;
        let part = self.plain.partition_point(|&to| to < place);
        let past = (part..self.plain.len()).find(|&p| laid(p) >= 0.5);
        match past {
            Some(p) if p == part => place,
            Some(p) => self.plain[p - 1] + 1e-3,
            None => place.max(self.plain[self.plain.len() - 1] + 1e-3),
        }
    }

    /// Metres right of the road's line that the point `x` right of the
    /// section's lies, the inverse of [`Shape::place`] (`x` 0: the right of
    /// the wheels' line).
    pub(crate) fn across(&self, cut: &Cut, x: f64) -> f64 {
        let side = usize::from(x >= 0.0);
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let u = x.abs();
        let (mut from, mut plain) = (0.0, 0.0);
        for (k, &to) in self.plain.iter().enumerate() {
            let edge = cut.edges[side][k];
            if u <= to {
                return cut.shift + sign * (from + (edge - from) * (u - plain) / (to - plain));
            }
            (from, plain) = (edge, to);
        }
        cut.shift + sign * (from + u - plain)
    }

    /// How far the top of part `k` on the side of `x` stands over the
    /// section's own, `t` of the way across it.
    pub(crate) fn lift(&self, section: &Section, cut: &Cut, x: f64, k: usize, t: f64) -> f64 {
        let Some((part, _)) = section.graded().nth(k) else {
            return 0.0;
        };
        let [a, b] = cut.tops[usize::from(x >= 0.0)][k];
        let [p, q] = part.top.map(f64::from);
        (a - p) + ((b - q) - (a - p)) * t
    }

    /// Metres from the road's line to part `k`'s outer edge on `side` (0
    /// left).
    pub(crate) fn edge(&self, cut: &Cut, side: usize, k: usize) -> f64 {
        let k = k.min(self.plain.len() - 1);
        cut.edges[side][k] + if side == 0 { -cut.shift } else { cut.shift }
    }

    /// The outer top of the carriageway on `side`.
    pub(crate) fn kerb(&self, cut: &Cut, side: usize) -> f64 {
        cut.tops[side][0][1]
    }
}

/// Runs the tops of the parts of `cut` that lie only beside some ground, as
/// far as they are filled in there, straight between the parts either side.
fn fill_in(cut: &mut Cut, side: usize, beside: &[Beside], plain: &[f64]) {
    let mut from = 0;
    while from < beside.len() {
        let run = beside[from..].iter().take_while(|b| **b == beside[from]);
        let to = from + run.count();
        if beside[from] != Beside::Any {
            let tops = &cut.tops[side];
            let far = if to < beside.len() {
                tops[to][0]
            } else {
                tops[to - 1][1]
            };
            let near = if from > 0 { tops[from - 1][1] } else { far };
            let start = if from > 0 { plain[from - 1] } else { 0.0 };
            let line = |x: f64| near + (far - near) * (x - start) / (plain[to - 1] - start);
            for k in from..to {
                let ends = [if k > 0 { plain[k - 1] } else { 0.0 }, plain[k]];
                let laid = cut.laid[side][k];
                for (top, x) in cut.tops[side][k].iter_mut().zip(ends) {
                    *top = line(x) + (*top - line(x)) * laid;
                }
            }
        }
        from = to;
    }
}

/// How low and how rocky the road lies `t` of the way from station `k` to
/// the next, off its bridges.
pub(crate) fn lie(lies: &[Lies], line: &Line, bridges: &[[f64; 2]], k: usize, t: f64) -> [f64; 2] {
    let (Some(a), Some(b)) = (lies.get(k), lies.get(k + 1)) else {
        return [0.0; 2];
    };
    let (p, q) = (&line.stations[k], &line.stations[k + 1]);
    if inside(bridges, p.distance + (q.distance - p.distance) * t).is_some() {
        return [0.0; 2];
    }
    [0, 1].map(|i| f64::from(a[i]) + f64::from(b[i] - a[i]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corridor::Part;
    use crate::spline::Station;

    fn section() -> Section {
        let part = |width, top| Part {
            name: "deck".into(),
            width,
            top,
            layer: None,
            on: Default::default(),
            beside: Default::default(),
        };
        Section {
            parts: vec![
                part(0.6, [0.05, 0.02]),
                part(0.7, [-0.04, -0.04]),
                part(1.8, [0.03, 0.0]),
                part(1.4, [0.0, -0.1]),
            ],
            ..Section::default()
        }
    }

    fn natural() -> Vary {
        Vary {
            seed: 3,
            wavelength: 30.0,
            width: 0.4,
            height: 0.5,
            wander: 0.6,
            bend: 1.0,
            climb: 1.0,
            mud: 1.0,
            rock: 1.0,
            ..Vary::EVEN
        }
    }

    /// 300 m that turn right round a circle of 30 m.
    fn bend() -> Line {
        let (mut at, mut heading) = ([0.0f64, 0.0], 0.0f64);
        let stations = (0..=300)
            .map(|i| {
                let forward = [
                    og_core::math::double::cos(heading),
                    og_core::math::double::sin(heading),
                ];
                let s = Station {
                    at: [at[0], 0.0, at[1]],
                    forward,
                    distance: f64::from(i),
                };
                at = [at[0] + forward[0], at[1] + forward[1]];
                heading += 1.0 / 30.0;
                s
            })
            .collect();
        Line::from_stations(stations)
    }

    /// The mesh's way across and the ground's are one map, inside the
    /// section however much it varies.
    #[test]
    fn a_shape_stays_in_its_section_and_its_two_ways_agree() {
        let (section, line) = (section(), bend());
        let lies = vec![[1.0, 0.0, 2.0, -2.0]; line.stations.len()];
        let shape = Shape::new(&section, &natural(), &line, &[], &lies).unwrap();
        let half = section.half();
        for i in 0..600 {
            let cut = shape.at(&line, f64::from(i) * 0.5);
            let mut last = f64::MIN;
            for u in (-45..=45).map(|k| f64::from(k) * 0.1 * half / 4.5) {
                let x = shape.across(&cut, u);
                assert!(x > last && x.abs() <= half + 1e-9, "{u} m lies at {x} m");
                last = x;
                let (back, _) = shape.place(&cut, x);
                assert!((back - u.abs()).abs() < 1e-9, "{u} m came back as {back}");
            }
        }
    }

    #[test]
    fn the_inside_of_a_bend_is_worn_deeper() {
        let (section, line) = (section(), bend());
        let vary = Vary {
            wavelength: 30.0,
            bend: 1.0,
            ..Vary::EVEN
        };
        let shape = Shape::new(&section, &vary, &line, &[], &[]).unwrap();
        let cut = shape.at(&line, 150.0);
        let (left, right) = (shape.place(&cut, -0.95).1, shape.place(&cut, 0.95).1);
        assert!(
            (left + 0.04).abs() < 1e-6 && right < -0.06,
            "{left} {right}"
        );
    }

    /// Holes lie in the ruts alone, each side its own, as many as asked for
    /// on low ground, and none by a bridge.
    #[test]
    fn a_hole_is_a_deeper_stretch_of_one_rut() {
        let (section, line) = (section(), bend());
        let vary = Vary {
            seed: 5,
            holes: 8.0,
            hole_length: 4.0,
            hole_depth: 0.2,
            ..Vary::EVEN
        };
        let lies = vec![[1.0, 0.0, 0.0, 0.0]; line.stations.len()];
        let bridge = [[140.0, 160.0]];
        let shape = Shape::new(&section, &vary, &line, &bridge, &lies).unwrap();
        // How far under the plain section each side's rut lies, a metre a step.
        let rut = [-0.95, 0.95].map(|x| {
            let sunk = |d: i32| -0.04 - shape.place(&shape.at(&line, f64::from(d)), x).1;
            (0..=300).map(sunk).collect::<Vec<_>>()
        });
        for side in &rut {
            let holes = side
                .windows(2)
                .filter(|w| w[0] <= 0.1 && w[1] > 0.1)
                .count();
            assert!((18..=24).contains(&holes), "{holes} holes in 300 m");
            let deepest = side.iter().copied().fold(0.0, f64::max);
            assert!((0.19..0.201).contains(&deepest), "{deepest} m deep");
            assert!(side[140..=160].iter().all(|v| v.abs() < 1e-9));
        }
        assert!(rut[0] != rut[1]);
        // The part outside the rut gives way; the shoulder past it does not.
        for d in 0..300 {
            let (place, top) = shape.place(&shape.at(&line, f64::from(d)), 3.2);
            assert!(
                (place - 3.2).abs() < 1e-9 && top >= -0.1,
                "3.2 m out lies at {place} m, {top} m high, {d} m along"
            );
        }
    }

    /// A ditch beside the hill alone: on the side that falls away its band is
    /// the verge's slope, and nothing of it is painted.
    #[test]
    fn a_ditch_lies_only_under_a_hill() {
        let mut section = section();
        section.parts[2].width = 0.9;
        let ditch = Part {
            width: 0.9,
            top: [-0.35, -0.35],
            beside: Beside::Cut,
            ..section.parts[2].clone()
        };
        section.parts.insert(3, ditch);
        let line = bend();
        let lies = vec![[0.0, 0.0, 2.0, -2.0]; line.stations.len()];
        let shape = Shape::new(&section, &Vary::EVEN, &line, &[], &lies).unwrap();
        let cut = shape.at(&line, 150.0);
        let (hill, fall) = (shape.place(&cut, -2.65), shape.place(&cut, 2.65));
        assert!(
            (hill.1 + 0.35).abs() < 1e-6 && fall.1.abs() < 1e-6,
            "{hill:?} {fall:?}"
        );
        assert_eq!(shape.painted(150, 0.0, false, 2.65), 2.65);
        assert!(shape.painted(150, 0.0, true, 2.65) > 3.1);
    }
}
