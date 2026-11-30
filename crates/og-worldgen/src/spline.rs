//! Splines laid on the ground: one curve, its height profile, and the three
//! mechanisms roads, rivers, walls and fences share.
//!
//! - [`Line`] samples an og-timeline [`Path`] into stations by arc length,
//!   closer together where it turns, each with its target height: the
//!   spline's own y, or the ground under it smoothed over a window and held
//!   to a greatest grade ([`Profile`]); `spans` bridge stretches whose
//!   ground is ignored (a bridge's deck runs straight between its ends).
//! - [`conform`] stamps a [`Section`] across the line into a heightfield:
//!   a bed (flat or a bowl), a level shoulder, then banks that cut down
//!   into ground above the line and fill up from ground below it at their
//!   own gradients, rounded at their top and toe, no wider than `reach`.
//!   It writes a weight (1 on the bed, fading across the shoulder) for
//!   materials and placement.
//! - [`along`] lays instances along the line at a spacing: posts, lamps,
//!   rocks at lateral offsets, facing along, across or anywhere; with
//!   `stretch` it lays a panel between each two posts, stretched and
//!   pitched along their chord (a fence's rails).
//! - [`ribbon`] sweeps a cross-section along the line into a mesh
//!   (positions, normals, uvs, indices), draped on the ground or at the
//!   line's heights.
//!
//! Positions are metres in the world frame of the [`Lattice`] the ground
//! stands on. A station, a stamp and an instance are each a function of the
//! line and the world position alone, so tiles with halos agree at their
//! edges. Only `+ − × ÷`, `sqrt`, `floor` and integer hashes, as
//! og-timeline's paths: the same bits on every host.

use crate::region::{Field, Lattice};
use og_core::glam::{Quat, Vec3};
use og_core::hash::{GOLDEN64, mix64, splitmix64_next, unit24_of64};
use og_render_data::instances::{Instance, InstanceSet};
use og_timeline::Path;

/// The ground a line lies on: heights over a lattice.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub lattice: &'a Lattice,
    pub height: &'a Field<f32>,
}

impl Ground<'_> {
    /// The ground's height and slope along x and z at world `(x, z)`.
    pub fn at(&self, x: f64, z: f64) -> Option<(f32, f32, f32)> {
        crate::place::drawn(self.lattice, self.height, x, z)
    }
}

/// Where a line's heights come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Height {
    /// The spline's own y.
    #[default]
    Spline,
    /// The ground under it (the spline's y where there is none).
    Ground,
}

/// A line's height profile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profile {
    pub height: Height,
    /// Metres the heights are averaged over (three box passes, about a
    /// Gaussian of this width); 0 keeps them.
    pub smooth: f32,
    /// The greatest rise per metre along the line (0.08 is an 8 % road);
    /// 0 sets none.
    pub grade: f32,
    /// Metres added to every height.
    pub lift: f32,
}

/// A point of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// x and z on the curve, y the profile's height there.
    pub at: [f64; 3],
    /// The unit direction of travel across the ground (x, z).
    pub forward: [f64; 2],
    /// Metres along the curve from its start.
    pub distance: f64,
}

impl Station {
    /// The unit direction to the right of travel (x, z), seen from above
    /// with y up: forward × up.
    pub fn right(&self) -> [f64; 2] {
        [-self.forward[1], self.forward[0]]
    }
}

/// A spline as stations with heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub stations: Vec<Station>,
}

/// The turn between two stations past which one is put between them
/// (cos 3°).
const TURN: f64 = 0.998_63;

fn horizontal(v: Vec3, fallback: [f64; 2]) -> [f64; 2] {
    let (x, z) = (f64::from(v.x), f64::from(v.z));
    let len = (x * x + z * z).sqrt();
    if len > 1e-9 {
        [x / len, z / len]
    } else {
        fallback
    }
}

fn inside(spans: &[[f64; 2]], d: f64) -> Option<[f64; 2]> {
    spans
        .iter()
        .copied()
        .find(|[a, b]| d >= a.min(*b) && d <= a.max(*b))
        .map(|[a, b]| [a.min(b), a.max(b)])
}

/// Three passes of a box `radius` samples either side, ends held.
fn smooth(values: &mut [f64], radius: usize) {
    if radius == 0 || values.len() < 3 {
        return;
    }
    let n = values.len();
    let mut sum = vec![0.0f64; n + 1];
    for _ in 0..3 {
        for i in 0..n {
            sum[i + 1] = sum[i] + values[i];
        }
        for (i, v) in values.iter_mut().enumerate() {
            let r = radius.min(i).min(n - 1 - i);
            *v = (sum[i + r + 1] - sum[i - r]) / (2 * r + 1) as f64;
        }
    }
}

impl Line {
    /// The path's stations at most `step` metres apart (closer where it
    /// turns), with heights from `profile` over `ground`; within `spans`
    /// (distance ranges) a ground profile runs straight between the span's
    /// ends.
    pub fn new(
        path: &Path,
        profile: &Profile,
        ground: Option<Ground>,
        step: f64,
        spans: &[[f64; 2]],
    ) -> Result<Line, String> {
        if !(step.is_finite() && step > 0.0) {
            return Err(format!("a spline's step must be above 0, got {step}"));
        }
        for (key, v) in [
            ("smooth", profile.smooth),
            ("grade", profile.grade),
            ("lift", profile.lift),
        ] {
            if !v.is_finite() || (key != "lift" && v < 0.0) {
                return Err(format!("a spline profile's {key} must be finite, got {v}"));
            }
        }
        let length = f64::from(path.length());
        let count = ((length / step).ceil() as usize).clamp(1, 1 << 22);
        let at = |d: f64| path.sample_distance(d as f32);
        let mut distances: Vec<f64> = (0..=count)
            .map(|k| length * k as f64 / count as f64)
            .collect();
        // Closer where it turns: halve a gap whose ends turn past TURN,
        // down to a sixteenth of the step.
        let mut i = 0;
        let forward_at = |d: f64| horizontal(at(d).tangent, [1.0, 0.0]);
        while i + 1 < distances.len() {
            let (a, b) = (distances[i], distances[i + 1]);
            let (fa, fb) = (forward_at(a), forward_at(b));
            if fa[0] * fb[0] + fa[1] * fb[1] < TURN && b - a > step / 16.0 {
                distances.insert(i + 1, (a + b) * 0.5);
            } else {
                i += 1;
            }
        }
        let mut last = [1.0, 0.0];
        let mut stations: Vec<Station> = distances
            .iter()
            .map(|&d| {
                let s = at(d);
                last = horizontal(s.tangent, last);
                Station {
                    at: [
                        f64::from(s.position.x),
                        f64::from(s.position.y),
                        f64::from(s.position.z),
                    ],
                    forward: last,
                    distance: d,
                }
            })
            .collect();
        if profile.height == Height::Ground
            && let Some(g) = ground
        {
            // On an even resampling, so the window and the grade are in
            // metres whatever the stations' spacing.
            let n = ((length / step).ceil() as usize).max(1);
            let ds = length / n as f64;
            let even = |k: usize| (ds * k as f64).min(length);
            let mut ys: Vec<f64> = (0..=n)
                .map(|k| {
                    let s = at(even(k));
                    let (x, z) = (f64::from(s.position.x), f64::from(s.position.z));
                    g.at(x, z)
                        .map_or(f64::from(s.position.y), |(h, _, _)| f64::from(h))
                })
                .collect();
            // A span's deck runs straight between its ends: before the
            // window, so the valley under it never pulls its approaches
            // down, and again after it and the grade, so the window never
            // bends the deck (a bridge is rigid, its approaches graded).
            let deck = |ys: &mut [f64]| {
                for k in 0..=n {
                    if let Some([a, b]) = inside(spans, even(k)) {
                        let (ka, kb) = (
                            ((a / ds).floor() as usize).min(n),
                            ((b / ds).ceil() as usize).min(n),
                        );
                        if kb > ka {
                            let t = (k - ka.min(k)) as f64 / (kb - ka) as f64;
                            ys[k] = ys[ka] + (ys[kb] - ys[ka]) * t.clamp(0.0, 1.0);
                        }
                    }
                }
            };
            deck(&mut ys);
            if ds > 0.0 {
                smooth(&mut ys, (f64::from(profile.smooth) * 0.5 / ds) as usize);
            }
            if profile.grade > 0.0 {
                let rise = f64::from(profile.grade) * ds;
                for _ in 0..2 {
                    for k in 1..=n {
                        ys[k] = ys[k].clamp(ys[k - 1] - rise, ys[k - 1] + rise);
                    }
                    for k in (0..n).rev() {
                        ys[k] = ys[k].clamp(ys[k + 1] - rise, ys[k + 1] + rise);
                    }
                }
            }
            deck(&mut ys);
            for s in &mut stations {
                let g = s.distance / ds.max(1e-12);
                let k = (g.floor() as usize).min(n.saturating_sub(1));
                let t = (g - k as f64).clamp(0.0, 1.0);
                s.at[1] = ys[k] + (ys[(k + 1).min(n)] - ys[k]) * t;
            }
        } else if profile.smooth > 0.0 || profile.grade > 0.0 {
            // The spline's own heights, smoothed and graded the same way.
            let mut ys: Vec<f64> = stations.iter().map(|s| s.at[1]).collect();
            let ds = length / (stations.len() - 1).max(1) as f64;
            if ds > 0.0 {
                smooth(&mut ys, (f64::from(profile.smooth) * 0.5 / ds) as usize);
            }
            if profile.grade > 0.0 {
                for _ in 0..2 {
                    for k in 1..ys.len() {
                        let rise = f64::from(profile.grade)
                            * (stations[k].distance - stations[k - 1].distance);
                        ys[k] = ys[k].clamp(ys[k - 1] - rise, ys[k - 1] + rise);
                    }
                    for k in (0..ys.len() - 1).rev() {
                        let rise = f64::from(profile.grade)
                            * (stations[k + 1].distance - stations[k].distance);
                        ys[k] = ys[k].clamp(ys[k + 1] - rise, ys[k + 1] + rise);
                    }
                }
            }
            for (s, y) in stations.iter_mut().zip(ys) {
                s.at[1] = y;
            }
        }
        for s in &mut stations {
            s.at[1] += f64::from(profile.lift);
        }
        Ok(Line { stations })
    }

    /// A line through stations already made (a router's centre line).
    pub fn from_stations(stations: Vec<Station>) -> Line {
        Line { stations }
    }

    /// Its length in metres.
    pub fn length(&self) -> f64 {
        self.stations.last().map_or(0.0, |s| s.distance)
    }

    /// The station at `distance` along it, between its stations.
    pub fn at(&self, distance: f64) -> Station {
        let s = &self.stations;
        let d = distance.clamp(0.0, self.length());
        let (mut lo, mut hi) = (0usize, s.len() - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if s[mid].distance <= d {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (&s[lo], &s[hi]);
        let span = b.distance - a.distance;
        let t = if span > 0.0 {
            ((d - a.distance) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lerp = |x: f64, y: f64| x + (y - x) * t;
        let f = [
            lerp(a.forward[0], b.forward[0]),
            lerp(a.forward[1], b.forward[1]),
        ];
        let len = (f[0] * f[0] + f[1] * f[1]).sqrt();
        Station {
            at: [
                lerp(a.at[0], b.at[0]),
                lerp(a.at[1], b.at[1]),
                lerp(a.at[2], b.at[2]),
            ],
            forward: if len > 1e-9 {
                [f[0] / len, f[1] / len]
            } else {
                a.forward
            },
            distance: d,
        }
    }
}

// ── conform ──────────────────────────────────────────────────────────────

/// A cross-section stamped along a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// The bed's full width in metres.
    pub width: f32,
    /// Metres either side of the bed kept level with the line.
    pub shoulder: f32,
    /// Metres the bed lies below the line (a river's bed, a road's box).
    pub depth: f32,
    /// The bed is a bowl: `depth` at the centre, 0 at its edges.
    pub bowl: bool,
    /// The cut bank's rise per metre where the ground stands above the line
    /// (1 is 45°, 0.5 is 2:1).
    pub cut: f32,
    /// The fill bank's fall per metre where the ground lies below it.
    pub fill: f32,
    /// The widest a bank reaches past the shoulder in metres; past it the
    /// ground is left, a bank that has not met it fading over `round`.
    pub reach: f32,
    /// Metres the bank's top and toe are rounded over.
    pub round: f32,
    /// It may lower the ground (cut, the bed below ground).
    pub lower: bool,
    /// It may raise the ground (fill, embankments).
    pub raise: bool,
}

impl Section {
    pub fn check(&self) -> Result<(), String> {
        for (key, v, lo) in [
            ("width", self.width, 1e-3),
            ("shoulder", self.shoulder, 0.0),
            ("depth", self.depth, 0.0),
            ("cutSlope", self.cut, 1e-3),
            ("fillSlope", self.fill, 1e-3),
            ("reach", self.reach, 0.0),
            ("round", self.round, 0.0),
        ] {
            if !(v.is_finite() && v >= lo && v <= 1e5) {
                return Err(format!(
                    "a spline section's {key} must be {lo} to 100000, got {v}"
                ));
            }
        }
        Ok(())
    }

    /// Metres either side of the line the level zone reaches: the bed and
    /// its shoulders.
    pub fn level(&self) -> f64 {
        f64::from(self.width) * 0.5 + f64::from(self.shoulder)
    }

    /// The level zone's height `d` metres from a line at `target`. A road's
    /// bed and shoulders are one smooth base `depth` under the line (the
    /// clearance its surface mesh stands over), so the ground never steps
    /// between them; a bowl is `depth` deep at the centre, rising to the
    /// line's height at its edge, where its shoulders lie level with it.
    pub fn bed(&self, target: f64, d: f64) -> f64 {
        let (half, depth) = (f64::from(self.width) * 0.5, f64::from(self.depth));
        if !self.bowl {
            target - depth
        } else if d <= half {
            let u = d / half.max(1e-9);
            target - depth * (1.0 - u * u)
        } else {
            target
        }
    }

    /// The height the banks start from at the level zone's edge.
    pub fn base(&self, target: f64) -> f64 {
        self.bed(target, self.level())
    }

    /// A bank's rise `out` metres past the level zone at gradient `g`, its
    /// toe rounded over `round` metres (a parabola meeting the level zone
    /// and the bank's straight face with their own slopes: C1).
    pub fn cone(&self, out: f64, g: f64) -> f64 {
        let r = f64::from(self.round);
        let out = out.max(0.0);
        if out < r {
            g * out * out / (2.0 * r)
        } else {
            g * (out - r * 0.5)
        }
    }

    /// The ground `g` past the level zone, cut down to the cut banks' `hi`
    /// and filled up to the fill banks' `lo` as the section may, rounded
    /// over `round` where the bank meets the ground (C1 at its crest), and
    /// never past `base`, the level zone's edge it banks from.
    pub fn meet(&self, g: f64, hi: f64, lo: f64, base: f64) -> f64 {
        let round = f64::from(self.round);
        let mut v = g;
        if self.lower && hi < v {
            v = smin(v, hi, round).max(base.min(hi));
        }
        if self.raise && lo > v {
            v = smax(v, lo, round).min(base.max(lo));
        }
        v
    }

    /// Metres a bank that has not met the ground by `reach` gives way to
    /// it over, on a lattice `cell` metres apart: over a sample's width or
    /// `round` it stood as a wall.
    pub fn fade(&self, cell: f64) -> f64 {
        f64::from(self.round)
            .max(2.0 * cell)
            .max(f64::from(self.reach) * 0.35)
    }
}

fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}

fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Segment `k`'s parameter nearest `(x, z)` and the distance to it, across
/// the ground.
fn project(line: &Line, k: usize, x: f64, z: f64) -> (f64, f64) {
    let (a, b) = (&line.stations[k], &line.stations[k + 1]);
    let (dx, dz) = (b.at[0] - a.at[0], b.at[2] - a.at[2]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        (((x - a.at[0]) * dx + (z - a.at[2]) * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (px, pz) = (a.at[0] + dx * t - x, a.at[2] + dz * t - z);
    (t, (px * px + pz * pz).sqrt())
}

/// Stamps `section` along `line` into `heights` (on `lattice`), leaving the
/// ground where the nearest point of the line lies within a `skip` range of
/// distances (a bridge's span), and raises `weight` to 1 on the bed,
/// fading to 0 across the shoulder, and lowers `distance` to each level
/// zone sample's metres from the line (bridges' spans aside). A sample within the level zone lies on
/// its nearest point's bed; past it, below every cut bank and above every
/// fill bank of the line. A later line's banks give way to an earlier
/// line's bed and shoulder (`weight`), and two beds meet halfway.
pub fn conform(
    lattice: &Lattice,
    heights: &mut Field<f32>,
    mut weight: Option<&mut Field<f32>>,
    mut distance: Option<&mut Field<f32>>,
    line: &Line,
    section: &Section,
    skip: &[[f64; 2]],
) -> Result<(), String> {
    section.check()?;
    if line.stations.len() < 2 {
        return Ok(());
    }
    if weight.as_ref().is_some_and(|w| w.region != heights.region)
        || distance
            .as_ref()
            .is_some_and(|w| w.region != heights.region)
    {
        return Err("a conform's weight and distance must be over the heights' region".into());
    }
    let region = heights.region;
    let (columns, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let s = &line.stations;
    let cell = lattice.spacing[0].max(lattice.spacing[1]);
    // The level zone is the bed and its shoulders, exactly: a surface mesh
    // laid over it covers it, and the banks rise from its edge with a
    // rounded toe, so no sample's triangle steps up inside it.
    let half = f64::from(section.width) * 0.5;
    let flat = section.level();
    let (reach, round) = (f64::from(section.reach), f64::from(section.round));
    let band = flat + reach + round;
    let (cut, fill) = (f64::from(section.cut), f64::from(section.fill));
    let fade = section.fade(cell);
    // Each station's bank gradients, left and right: the section's, or
    // steeper where the ground falls (or rises) away faster, so the bank
    // meets the ground within `reach`.
    let span = flat + reach;
    let mut banks: Vec<[[f64; 2]; 2]> = s
        .iter()
        .map(|st| {
            let right = st.right();
            [-1.0f64, 1.0].map(|side| {
                let (x, z) = (
                    st.at[0] + right[0] * side * span,
                    st.at[2] + right[1] * side * span,
                );
                // The cone's run to `reach`, its rounded toe included.
                let run = section.cone(reach, 1.0);
                match crate::place::drawn(lattice, heights, x, z) {
                    Some((g, _, _)) if run > 0.0 => {
                        let rise = (f64::from(g) - section.base(st.at[1])) / run;
                        [cut.max(rise), fill.max(-rise)]
                    }
                    _ => [cut, fill],
                }
            })
        })
        .collect();
    // Turned smoothly along the line instead of stepping at each station:
    // the steepest within three windows, then averaged (three box passes
    // reach no further), so no station's bank falls below what it needs.
    let spacing = line.length() / (s.len() - 1).max(1) as f64;
    if spacing > 0.0 {
        let radius = (reach * 0.5 / spacing) as usize;
        for side in 0..2 {
            for i in 0..2 {
                let mut v: Vec<f64> = (0..banks.len())
                    .map(|k| {
                        let (a, b) = (
                            k.saturating_sub(3 * radius),
                            (k + 3 * radius).min(banks.len() - 1),
                        );
                        (a..=b).map(|j| banks[j][side][i]).fold(f64::MIN, f64::max)
                    })
                    .collect();
                smooth(&mut v, radius);
                for (b, v) in banks.iter_mut().zip(v) {
                    b[side][i] = v;
                }
            }
        }
    }
    // One sweep over each segment's box. A sample keeps its nearest
    // segment (whose bed it lies on, within the level zone), and the
    // envelope of every segment's banks: below each cut cone and above
    // each fill cone, so between a switchback's legs, or inside a hairpin,
    // the banks of both legs hold instead of the nearer one's ending in a
    // cliff. Segments over a `skip` range (a bridge's span) bound nothing.
    // Where another leg of the line (a switchback's, a hairpin's) lies
    // within its level zone too, the two shoulders ramp from one bed to the
    // other instead of meeting in a step.
    struct Near {
        d: f64,
        k: u32,
        t: f64,
        hi: f64,
        lo: f64,
        /// The nearest other leg's distance and height there.
        other: (f64, f64),
    }
    let mut near: Vec<Near> = (0..columns * rows)
        .map(|_| Near {
            d: f64::INFINITY,
            k: u32::MAX,
            t: 0.0,
            hi: f64::INFINITY,
            lo: f64::NEG_INFINITY,
            other: (f64::INFINITY, 0.0),
        })
        .collect();
    let axis = |lo: f64, hi: f64, spacing: f64, first: i64, n: usize| {
        let a = ((lo - band) / spacing).ceil() as i64 - first;
        let b = ((hi + band) / spacing).floor() as i64 - first;
        (a.max(0), b.min(n as i64 - 1))
    };
    let (mut c_lo, mut c_hi, mut r_lo, mut r_hi) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    let mut boxes = Vec::with_capacity(s.len());
    for k in 0..s.len() - 1 {
        let (a, b) = (&s[k], &s[k + 1]);
        let (c0, c1) = axis(
            a.at[0].min(b.at[0]),
            a.at[0].max(b.at[0]),
            lattice.spacing[0],
            first[0],
            columns,
        );
        let (r0, r1) = axis(
            a.at[2].min(b.at[2]),
            a.at[2].max(b.at[2]),
            lattice.spacing[1],
            first[1],
            rows,
        );
        if c1 < c0 || r1 < r0 {
            continue;
        }
        (c_lo, c_hi, r_lo, r_hi) = (c_lo.min(c0), c_hi.max(c1), r_lo.min(r0), r_hi.max(r1));
        boxes.push((k, c0 as usize, c1 as usize, r0 as usize, r1 as usize));
    }
    // Each sample's nearest segment first, then what the others bound.
    let along_of = |k: usize, t: f64| s[k].distance + (s[k + 1].distance - s[k].distance) * t;
    for &(k, c0, c1, r0, r1) in &boxes {
        for r in r0..=r1 {
            for c in c0..=c1 {
                let [x, z] = lattice.position(region.index(c, r));
                let (t, d) = project(line, k, x, z);
                let slot = &mut near[r * columns + c];
                if d <= band && d < slot.d {
                    (slot.d, slot.k, slot.t) = (d, k as u32, t);
                }
            }
        }
    }
    // Another leg is this far along the line from the nearest point at
    // least: the turn of a hairpin itself is one leg.
    let apart = 4.0 * flat;
    for &(k, c0, c1, r0, r1) in &boxes {
        let (a, b) = (&s[k], &s[k + 1]);
        for r in r0..=r1 {
            for c in c0..=c1 {
                let [x, z] = lattice.position(region.index(c, r));
                let (t, d) = project(line, k, x, z);
                if d > band {
                    continue;
                }
                let at = r * columns + c;
                let slot = &mut near[at];
                let along = along_of(k, t);
                let target = a.at[1] + (b.at[1] - a.at[1]) * t;
                if d <= flat
                    && d < slot.other.0
                    && (along - along_of(slot.k as usize, slot.t)).abs() > apart
                {
                    slot.other = (d, target);
                }
                let out = d - flat;
                if out <= 0.0 || inside(skip, along).is_some() {
                    continue;
                }
                // A segment's banks end square at a station inside the
                // line, except in the wedge outside a bend, which no
                // segment's side covers: round there, they would reach
                // back past the neighbouring segment, across a drop in
                // the line (a waterfall's lip, a step) steeper than they
                // stand, and cut the ground beside it to the far level.
                let wedge = |j: usize, end: f64| {
                    let (u, _) = project(line, j, x, z);
                    u == end
                };
                if (t == 0.0 && k > 0 && !wedge(k - 1, 1.0))
                    || (t == 1.0 && k + 2 < s.len() && !wedge(k + 1, 0.0))
                {
                    continue;
                }
                let side = usize::from(
                    (b.at[0] - a.at[0]) * (z - a.at[2]) - (b.at[2] - a.at[2]) * (x - a.at[0]) > 0.0,
                );
                let lerp = |i: usize| {
                    let (p, q) = (banks[k][side][i], banks[k + 1][side][i]);
                    p + (q - p) * t
                };
                let g = f64::from(heights.data[at]);
                let keep = smoothstep((reach - out) / fade);
                let base = section.base(target);
                if section.lower {
                    let up = base + section.cone(out, lerp(0));
                    slot.hi = slot.hi.min(up + (g - up).max(0.0) * (1.0 - keep));
                }
                if section.raise {
                    let down = base - section.cone(out, lerp(1));
                    slot.lo = slot.lo.max(down - (down - g).max(0.0) * (1.0 - keep));
                }
            }
        }
    }
    if c_hi < c_lo {
        return Ok(());
    }
    for r in r_lo as usize..=r_hi as usize {
        for c in c_lo as usize..=c_hi as usize {
            let at = r * columns + c;
            let Near {
                d,
                k,
                t,
                hi,
                lo,
                other,
            } = near[at];
            if k == u32::MAX {
                continue;
            }
            let (a, b) = (&s[k as usize], &s[k as usize + 1]);
            if inside(skip, a.distance + (b.distance - a.distance) * t).is_some() {
                continue;
            }
            let target = a.at[1] + (b.at[1] - a.at[1]) * t;
            let g = f64::from(heights.data[at]);
            // An earlier line's bed and shoulder (a road this one joins)
            // keep their ground: its banks give way to them, and where the
            // beds overlap at a junction they meet halfway.
            let earlier = weight.as_deref().map_or(0.0, |w| f64::from(w.data[at]));
            let surface = if d <= flat {
                let bed = if d <= half {
                    section.bed(target, d)
                } else {
                    // The shoulder ramps toward another leg's bed where
                    // their level zones overlap: each bed's pull fades
                    // across its zone, the other's from nothing at this
                    // bed's edge to an even share midway.
                    let zone = flat - half;
                    let (e, eo) = (d - half, other.0 - half);
                    let pull = |e: f64| (1.0 - e / zone).max(0.0);
                    let w = if eo > 0.0 {
                        pull(eo) * (e / eo).min(1.0)
                    } else {
                        0.0
                    };
                    let own = pull(e);
                    let (mine, theirs) = (section.base(target), section.base(other.1));
                    if own + w > 0.0 {
                        (mine * own + theirs * w) / (own + w)
                    } else {
                        mine
                    }
                };
                let bed = match (section.lower, section.raise) {
                    (true, true) => bed,
                    (true, false) => g.min(bed),
                    (false, true) => g.max(bed),
                    (false, false) => g,
                };
                bed + (g - bed) * earlier * 0.5
            } else {
                let v = section.meet(g, hi, lo, section.base(target));
                v + (g - v) * earlier
            };
            heights.data[at] = surface as f32;
            if let Some(w) = weight.as_deref_mut() {
                let v = if d <= half {
                    1.0
                } else if d < flat {
                    1.0 - (d - half) / (flat - half)
                } else {
                    0.0
                };
                w.data[at] = w.data[at].max(v as f32);
            }
            if let Some(m) = distance.as_deref_mut()
                && d <= flat
            {
                m.data[at] = m.data[at].min(d as f32);
            }
        }
    }
    Ok(())
}

// ── along ────────────────────────────────────────────────────────────────

/// Which way an instance laid along a line faces (its +Z).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Facing {
    /// Along the direction of travel.
    #[default]
    Along,
    /// Away from the line: right for an offset at or past 0, left below.
    Outward,
    /// Toward the line.
    Inward,
    /// Any turn about y.
    Random,
}

/// Instances laid along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Along {
    pub kind: u16,
    pub tags: u32,
    pub seed: u32,
    /// Metres between two instances along the line.
    pub spacing: f32,
    /// The distances along the line laid between (`to` 0: its end).
    pub from: f32,
    pub to: f32,
    /// Lateral offsets in metres, right positive: each station lays one
    /// instance at each (none: one on the line).
    pub offsets: Vec<f32>,
    /// Metres each instance moves along and across the line at random, at
    /// most half of this either way.
    pub jitter: f32,
    pub lateral: f32,
    /// The chance each is kept (1: all).
    pub chance: f32,
    pub facing: Facing,
    /// How far they lean with the ground: 0 upright, 1 along its normal.
    pub lean: f32,
    pub scale: [f32; 2],
    /// A panel's length along its own +Z: each is laid between two
    /// stations, stretched and pitched along their chord (0: none).
    pub stretch: f32,
    /// Stand on the ground (else at the line's heights).
    pub on_ground: bool,
    /// Distance ranges laid nothing in.
    pub skip: Vec<[f64; 2]>,
}

/// An instance laid along a line, before it is packed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub at: [f64; 3],
    pub rotation: Quat,
    pub scale: Vec3,
    pub kind: u16,
    pub tags: u32,
}

/// The rotation whose +Z is `forward` and whose +Y is as near `up` as is
/// perpendicular to it (Shepperd's method: `sqrt` only).
fn basis(forward: Vec3, up: Vec3) -> Quat {
    let z = forward.normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    let y = z.cross(x);
    let (m00, m11, m22) = (x.x, y.y, z.z);
    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        Quat::from_xyzw((y.z - z.y) / s, (z.x - x.z) / s, (x.y - y.x) / s, 0.25 * s)
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        Quat::from_xyzw(0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s)
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        Quat::from_xyzw((y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s)
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        Quat::from_xyzw((z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s)
    };
    q.normalize()
}

fn unit(h: &mut u64) -> f64 {
    f64::from(unit24_of64(splitmix64_next(h)))
}

impl Along {
    pub fn check(&self) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && v >= lo && v <= hi;
        if !ok(self.spacing, 1e-3, 1e6) {
            return Err(format!(
                "spacing must be 0.001 to 1000000 metres, got {}",
                self.spacing
            ));
        }
        for (key, v, lo, hi) in [
            ("from", self.from, 0.0, 1e9),
            ("to", self.to, 0.0, 1e9),
            ("jitter", self.jitter, 0.0, 1e6),
            ("lateralJitter", self.lateral, 0.0, 1e6),
            ("chance", self.chance, 0.0, 1.0),
            ("lean", self.lean, 0.0, 1.0),
            ("stretch", self.stretch, 0.0, 1e6),
            ("minScale", self.scale[0], 0.0, 1e6),
            ("maxScale", self.scale[1], 0.0, 1e6),
        ] {
            if !ok(v, lo, hi) {
                return Err(format!("{key} must be {lo} to {hi}, got {v}"));
            }
        }
        if self.offsets.iter().any(|o| !o.is_finite()) {
            return Err("offsets must be finite".into());
        }
        Ok(())
    }
}

/// Lays `a` along `line`, on `ground` when it stands on it.
pub fn along(line: &Line, a: &Along, ground: Option<Ground>) -> Result<Vec<Laid>, String> {
    a.check()?;
    let length = line.length();
    let to = if a.to > 0.0 {
        f64::from(a.to).min(length)
    } else {
        length
    };
    let from = f64::from(a.from);
    let spacing = f64::from(a.spacing);
    if from > to || line.stations.len() < 2 {
        return Ok(Vec::new());
    }
    let count = ((to - from) / spacing).floor() as usize;
    if count > 1 << 22 {
        return Err("a line lays at most 4194304 stations; widen the spacing".into());
    }
    let offsets: &[f32] = if a.offsets.is_empty() {
        &[0.0]
    } else {
        &a.offsets
    };
    let seed = mix64(u64::from(a.seed) ^ GOLDEN64);
    // Where a station's offset stands: x, ground (or line) y, z, and the
    // ground's normal leant by `lean`.
    let stand = |s: &Station, o: f64| {
        let r = s.right();
        let (x, z) = (s.at[0] + r[0] * o, s.at[2] + r[1] * o);
        let g = ground.filter(|_| a.on_ground).and_then(|g| g.at(x, z));
        let (y, dx, dz) = g.map_or((s.at[1], 0.0, 0.0), |(h, dx, dz)| (f64::from(h), dx, dz));
        let n = Vec3::new(-dx, 1.0, -dz).normalize();
        let up = Vec3::Y.lerp(n, a.lean).normalize_or(Vec3::Y);
        ([x, y, z], up)
    };
    let mut out = Vec::new();
    let last = if a.stretch > 0.0 { count } else { count + 1 };
    for k in 0..last {
        for (j, &o) in offsets.iter().enumerate() {
            let mut h = mix64(seed ^ mix64((k as u64) << 16 | j as u64));
            if unit(&mut h) >= f64::from(a.chance) && a.chance < 1.0 {
                continue;
            }
            let d = from + spacing * k as f64;
            let jit = (unit(&mut h) - 0.5) * f64::from(a.jitter);
            let lat = (unit(&mut h) - 0.5) * f64::from(a.lateral);
            let o = f64::from(o) + lat;
            let (t, s) = (a.scale[0], a.scale[1]);
            let scale = f64::from(t) + f64::from(s - t) * unit(&mut h);
            let d = (d + jit).clamp(from, to);
            if inside(&a.skip, d).is_some() {
                continue;
            }
            let st = line.at(d);
            let (at, up) = stand(&st, o);
            let (at, rotation, scale) = if a.stretch > 0.0 {
                let next = line.at((d + spacing).min(to));
                if inside(&a.skip, next.distance).is_some() {
                    continue;
                }
                let (end, _) = stand(&next, o);
                let chord = Vec3::new(
                    (end[0] - at[0]) as f32,
                    (end[1] - at[1]) as f32,
                    (end[2] - at[2]) as f32,
                );
                let mid = [0, 1, 2].map(|i| (at[i] + end[i]) * 0.5);
                (
                    mid,
                    basis(chord, up),
                    Vec3::new(scale as f32, scale as f32, chord.length() / a.stretch),
                )
            } else {
                let f = Vec3::new(st.forward[0] as f32, 0.0, st.forward[1] as f32);
                let r = Vec3::new(-f.z, 0.0, f.x);
                let side = if o >= 0.0 { r } else { -r };
                let face = match a.facing {
                    Facing::Along => f,
                    Facing::Outward => side,
                    Facing::Inward => -side,
                    Facing::Random => loop {
                        let (u, v) = (unit(&mut h) * 2.0 - 1.0, unit(&mut h) * 2.0 - 1.0);
                        let l = u * u + v * v;
                        if l > 1e-4 && l <= 1.0 {
                            break Vec3::new(u as f32, 0.0, v as f32);
                        }
                    },
                };
                // Upright facing `face`, then leant to `up`.
                let turn = basis(face, Vec3::Y);
                let lean = Quat::from_rotation_arc(Vec3::Y, up);
                (at, lean * turn, Vec3::splat(scale as f32))
            };
            out.push(Laid {
                at,
                rotation,
                scale,
                kind: a.kind,
                tags: a.tags,
            });
        }
    }
    Ok(out)
}

/// `laid` stored about `origin` (metres), 32 bytes each.
pub fn pack(laid: &[Laid], origin: [f64; 3]) -> InstanceSet {
    InstanceSet {
        origin,
        instances: laid
            .iter()
            .map(|p| {
                let local = [0, 1, 2].map(|k| (p.at[k] - origin[k]) as f32);
                Instance::new(local.into(), p.rotation, p.scale, p.kind, p.tags)
            })
            .collect(),
    }
}

// ── ribbon ───────────────────────────────────────────────────────────────

/// A cross-section swept along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    /// The section's points, left to right seen along the line: metres to
    /// the right and up. A point given twice is a hard edge (a kerb).
    pub profile: Vec<[f32; 2]>,
    /// Each point's u (empty: metres across from the first, over `u_scale`).
    pub u: Vec<f32>,
    pub u_scale: f32,
    /// Metres along the line per unit of v.
    pub v_scale: f32,
    /// The distances along the line swept between (`to` 0: its end).
    pub from: f32,
    pub to: f32,
    /// Lay each point on the ground (plus its height and `lift`), else at
    /// the line's height.
    pub drape: bool,
    /// The points that meet the ground though the ribbon is not draped
    /// (empty: none): such a point lies on the ground's own triangles plus
    /// its height and `lift`, and the faces either side of it are split at
    /// half the ground's spacing, easing from the line's heights to the
    /// ground's, so the ribbon's edge runs into the ground instead of
    /// standing over it as an edge of its own at a grazing view.
    pub grounded: Vec<bool>,
    pub lift: f32,
    /// Distance ranges that keep the line's heights though draped (a
    /// bridge's deck).
    pub follow: Vec<[f64; 2]>,
    /// The profile's scale across along the line: [distance, scale] keys
    /// in order, linear between them and held past the ends (empty: 1). A
    /// river widening down its course.
    pub widths: Vec<[f64; 2]>,
    /// Each station's v as [distance, v] keys in order, linear between
    /// them (empty: distance over `v_scale`). A flow map's rows laid where
    /// the course needs them.
    pub v: Vec<[f64; 2]>,
}

/// The value `keys` ([distance, value], in order) give at `d`: linear
/// between them, held past the ends.
fn keyed(keys: &[[f64; 2]], d: f64) -> f64 {
    let k = keys.partition_point(|k| k[0] <= d);
    match (k.checked_sub(1).map(|j| keys[j]), keys.get(k)) {
        (Some(a), Some(b)) if b[0] > a[0] => a[1] + (b[1] - a[1]) * (d - a[0]) / (b[0] - a[0]),
        (Some(a), _) => a[1],
        (None, Some(b)) => b[1],
        (None, None) => 1.0,
    }
}

/// A swept mesh, as og.render.bufferGeometry takes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Sweeps `r` along `line` over `ground`.
pub fn ribbon(line: &Line, r: &Ribbon, ground: Option<Ground>) -> Result<Mesh, String> {
    let m = r.profile.len();
    if m < 2 {
        return Err("a ribbon's profile needs at least two points".into());
    }
    if r.profile.iter().flatten().any(|v| !v.is_finite()) {
        return Err("a ribbon's profile must be finite".into());
    }
    if !r.u.is_empty() && r.u.len() != m {
        return Err(format!(
            "a ribbon's u gives {} values for {m} profile points",
            r.u.len()
        ));
    }
    for (key, v) in [("uScale", r.u_scale), ("vScale", r.v_scale)] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("a ribbon's {key} must be above 0, got {v}"));
        }
    }
    if !(r.lift.is_finite() && r.from.is_finite() && r.to.is_finite()) {
        return Err("a ribbon's lift, from and to must be finite".into());
    }
    for (key, keys) in [("widths", &r.widths), ("v", &r.v)] {
        if keys.iter().flatten().any(|v| !v.is_finite())
            || keys.windows(2).any(|w| w[1][0] < w[0][0])
        {
            return Err(format!(
                "a ribbon's {key} must be finite keys in order of distance"
            ));
        }
    }
    let length = line.length();
    let to = if r.to > 0.0 {
        f64::from(r.to).min(length)
    } else {
        length
    };
    let from = f64::from(r.from).max(0.0);
    if line.stations.len() < 2 || to <= from {
        return Ok(Mesh::default());
    }
    // A draped ribbon lies on the ground between its points too: its
    // points and stations are no further apart than half the ground's
    // spacing, so the ground's own slopes and bumps never cross it.
    if !r.grounded.is_empty() && r.grounded.len() != m {
        return Err(format!(
            "a ribbon's grounded gives {} flags for {m} profile points",
            r.grounded.len()
        ));
    }
    let meets = r.grounded.iter().any(|&g| g);
    let step = ground
        .filter(|_| r.drape || meets)
        .map(|g| g.lattice.spacing[0].min(g.lattice.spacing[1]) / 2.0);
    let mut stations = vec![line.at(from)];
    for s in line
        .stations
        .iter()
        .filter(|s| s.distance > from && s.distance < to)
        .chain([&line.at(to)])
    {
        if let Some(step) = step {
            let last = stations.last().expect("the first station").distance;
            let parts = ((s.distance - last) / step).ceil().max(1.0) as usize;
            stations.extend(
                (1..parts).map(|k| line.at(last + (s.distance - last) * k as f64 / parts as f64)),
            );
        }
        stations.push(*s);
    }
    let n = stations.len();
    let given: Vec<f32> = if r.u.is_empty() {
        let mut acc = 0.0f32;
        (0..m)
            .map(|j| {
                if j > 0 {
                    let (a, b) = (r.profile[j - 1], r.profile[j]);
                    acc += ((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])).sqrt();
                }
                acc / r.u_scale
            })
            .collect()
    } else {
        r.u.clone()
    };
    // The profile, its faces split across at the same step.
    // Widths scale the section across, so split it at the widest.
    let widest = r.widths.iter().map(|w| w[1]).fold(1.0f64, f64::max);
    // Each point's share of the ground's height (1 where it meets it).
    let met = |j: usize| f32::from(u8::from(r.grounded.get(j).copied().unwrap_or(false)));
    let mut profile = vec![r.profile[0]];
    let mut u = vec![given[0]];
    let mut on = vec![met(0)];
    for j in 1..m {
        let (a, b) = (r.profile[j - 1], r.profile[j]);
        // Only the faces that drape or ease onto the ground are split.
        let split = r.drape || met(j - 1) != met(j) || met(j) > 0.0;
        let parts = step.filter(|_| split).map_or(1, |step| {
            (f64::from((b[0] - a[0]).abs()) * widest / step)
                .ceil()
                .max(1.0) as usize
        });
        for k in 1..=parts {
            let t = k as f32 / parts as f32;
            profile.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            u.push(given[j - 1] + (given[j] - given[j - 1]) * t);
            on.push(met(j - 1) + (met(j) - met(j - 1)) * t);
        }
    }
    let m = profile.len();
    let mut p = Vec::with_capacity(n * m);
    let mut mesh = Mesh::default();
    // Each station's turn per metre, signed (right positive): the cross
    // product of its neighbours' directions over the distance between
    // them, averaged over two stations either side. On the inside of a
    // bend a point no further out than the bend's radius moves forward;
    // one past it would step back along the line and fold the ribbon over
    // itself, so the inner offsets are held within 0.9 of the radius and
    // the inner edge pinches smoothly toward the bend's centre.
    let turn: Vec<f64> = {
        let raw: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b) = (
                    &stations[i.saturating_sub(1)],
                    &stations[(i + 1).min(n - 1)],
                );
                let ds = b.distance - a.distance;
                let cross = a.forward[0] * b.forward[1] - a.forward[1] * b.forward[0];
                if ds > 1e-9 { cross / ds } else { 0.0 }
            })
            .collect();
        (0..n)
            .map(|i| {
                let (lo, hi) = (i.saturating_sub(2), (i + 2).min(n - 1));
                raw[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64
            })
            .collect()
    };
    for (i, s) in stations.iter().enumerate() {
        let right = s.right();
        let follow = inside(&r.follow, s.distance).is_some();
        let v = if r.v.is_empty() {
            ((s.distance - from) / f64::from(r.v_scale)) as f32
        } else {
            keyed(&r.v, s.distance) as f32
        };
        let scale = if r.widths.is_empty() {
            1.0
        } else {
            keyed(&r.widths, s.distance)
        };
        for (j, q) in profile.iter().enumerate() {
            let mut across = f64::from(q[0]) * scale;
            if across * turn[i] > 0.0 {
                across = across.signum() * across.abs().min(0.9 / turn[i].abs());
            }
            let (x, z) = (s.at[0] + right[0] * across, s.at[2] + right[1] * across);
            let share = if r.drape { 1.0 } else { f64::from(on[j]) };
            let y = match ground
                .filter(|_| share > 0.0 && !follow)
                .and_then(|g| g.at(x, z))
            {
                Some((h, _, _)) => {
                    let line = s.at[1] + f64::from(q[1]);
                    let laid = f64::from(h) + f64::from(q[1] + r.lift);
                    line + (laid - line) * share
                }
                None => s.at[1] + f64::from(q[1]),
            };
            p.push(Vec3::new(x as f32, y as f32, z as f32));
            mesh.uvs.extend([u[j], v]);
        }
    }
    let same = |a: usize, b: usize| profile[a] == profile[b];
    for i in 0..n {
        let (i0, i1) = (i.saturating_sub(1), (i + 1).min(n - 1));
        for j in 0..m {
            let j0 = if j > 0 && !same(j - 1, j) { j - 1 } else { j };
            let j1 = if j + 1 < m && !same(j + 1, j) {
                j + 1
            } else {
                j
            };
            let along = p[i1 * m + j] - p[i0 * m + j];
            let across = p[i * m + j1] - p[i * m + j0];
            let normal = across.cross(along).normalize_or(Vec3::Y);
            mesh.normals.extend(normal.to_array());
        }
    }
    mesh.positions = p.iter().flat_map(|v| v.to_array()).collect();
    if (n * m) as u64 > u64::from(u32::MAX) {
        return Err("a ribbon holds at most 4294967295 vertices".into());
    }
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            if same(j, j + 1) {
                continue;
            }
            let a = (i * m + j) as u32;
            let (b, c, d) = (a + 1, a + m as u32, a + m as u32 + 1);
            mesh.indices.extend([a, b, c, b, d, c]);
        }
    }
    Ok(mesh)
}
