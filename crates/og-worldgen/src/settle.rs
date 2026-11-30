//! Settlements on relief: sites chosen from terrain analysis, and plots
//! laid along the roads near them.
//!
//! - [`sites`] scores every sample by the product of bands of its slope,
//!   its height and its distance to water (the game's numbers), then picks
//!   the best samples no closer than `spacing` to each other, best first
//!   (ties by sample order), at most `count`, none under `least`.
//! - [`plots`] walks each road on both sides within `radius` of a site and
//!   lays rectangular plots against it: a frontage of a drawn width set back
//!   from the road's centre, a drawn depth away from it. A plot is kept when
//!   every sample inside it is dry, off every road and every earlier plot,
//!   and its ground's slope (a least-squares plane) is within `slope`.
//!   With `level`, each plot's ground is levelled to its mean height, blended
//!   back to the ground over `bank` metres around it (never on a road).
//!   Without it the plot keeps its slope for a foundation to stand on, the
//!   ground above its mean cut down to it (the terrain cut a slope
//!   foundation stands in, banked back over `bank` metres): a building's
//!   ground floor stands at its highest ground, so its plinth shows only
//!   below the mean downhill.
//!
//! A plot is the interface buildings and placement fill: its footprint
//! (four corners, counter-clockwise seen from above, the first edge its
//! frontage toward the road), its ground's mean, lowest and highest height
//! and its slope in degrees. Positions are world metres of the lattice.
//!
//! Integer hashes, f64 sums in a fixed order and og-worldgen's own
//! arctangent: the same plots on every host.

use crate::analyse::atan_degrees;
use crate::place::Band;
use crate::region::{Field, Lattice};
use crate::spline::Line;
use og_core::hash::{GOLDEN64, mix64, splitmix64_next, unit24_of64};

/// How sites are chosen: the product of these bands at each sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sites {
    /// The most sites.
    pub count: u32,
    /// The least distance between two sites in metres.
    pub spacing: f32,
    /// The least score a site may have (0 to 1).
    pub least: f32,
    /// Degrees from level (the slope averaged over `flatness` metres).
    pub slope: Band,
    /// Metres the ground is averaged over before its slope is read.
    pub flatness: f32,
    pub height: Band,
    /// Metres to the nearest water (a river or the sea); with no water,
    /// every sample is 1e9 metres from it.
    pub water: Band,
}

impl Sites {
    pub fn check(&self) -> Result<(), String> {
        if !(self.spacing.is_finite() && self.spacing > 0.0) {
            return Err(format!(
                "sites.spacing must be above 0, got {}",
                self.spacing
            ));
        }
        if !(self.least.is_finite() && (0.0..=1.0).contains(&self.least)) {
            return Err(format!("sites.least must be 0 to 1, got {}", self.least));
        }
        if !(self.flatness.is_finite() && self.flatness >= 0.0) {
            return Err(format!(
                "sites.flatness must be at least 0, got {}",
                self.flatness
            ));
        }
        for (key, b) in [
            ("slope", self.slope),
            ("height", self.height),
            ("water", self.water),
        ] {
            if !(b.min.is_finite()
                && b.max.is_finite()
                && b.min <= b.max
                && b.fade.is_finite()
                && b.fade >= 0.0)
            {
                return Err(format!(
                    "sites.{key} needs a finite ascending range and a fade of at least 0"
                ));
            }
        }
        Ok(())
    }
}

/// A chosen site: world x and z, and its score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub at: [f64; 2],
    pub score: f32,
}

/// Distance in metres from each sample to the nearest sample where `wet`
/// (Felzenszwalb and Huttenlocher's exact Euclidean transform, by rows then
/// columns); 1e9 with none.
pub fn distance(lattice: &Lattice, wet: &Field<bool>) -> Field<f32> {
    let (cols, rows) = (wet.region.columns(), wet.region.rows());
    const FAR: f64 = 1e18;
    // One dimension: squared distances `f` along samples `spacing` apart.
    let pass = |f: &[f64], spacing: f64| -> Vec<f64> {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
        let mut k = 0usize;
        z[0] = f64::NEG_INFINITY;
        z[1] = f64::INFINITY;
        let p = |q: usize| q as f64 * spacing;
        let mut first = None;
        for q in 0..n {
            if f[q] >= FAR {
                continue;
            }
            if first.is_none() {
                first = Some(q);
                v[0] = q;
                continue;
            }
            loop {
                let r = v[k];
                let s = ((f[q] + p(q) * p(q)) - (f[r] + p(r) * p(r))) / (2.0 * (p(q) - p(r)));
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s <= z[k] {
                    // k == 0 and q dominates everywhere left of it.
                    v[0] = q;
                    z[1] = f64::INFINITY;
                    break;
                }
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
        if first.is_none() {
            return vec![FAR; n];
        }
        let mut out = vec![0f64; n];
        let mut j = 0usize;
        for (q, o) in out.iter_mut().enumerate() {
            while z[j + 1] < p(q) {
                j += 1;
            }
            let d = p(q) - p(v[j]);
            *o = d * d + f[v[j]];
        }
        out
    };
    let mut d2 = vec![FAR; cols * rows];
    for r in 0..rows {
        let row: Vec<f64> = (0..cols)
            .map(|c| if wet.at(c, r) { 0.0 } else { FAR })
            .collect();
        d2[r * cols..(r + 1) * cols].copy_from_slice(&pass(&row, lattice.spacing[0]));
    }
    for c in 0..cols {
        let col: Vec<f64> = (0..rows).map(|r| d2[r * cols + c]).collect();
        for (r, v) in pass(&col, lattice.spacing[1]).into_iter().enumerate() {
            d2[r * cols + c] = v;
        }
    }
    Field {
        region: wet.region,
        data: d2
            .into_iter()
            .map(|v| if v >= FAR { 1e9 } else { v.sqrt() as f32 })
            .collect(),
    }
}

/// The sites `s` picks over `height`, with `wet` where the water is.
pub fn sites(
    lattice: &Lattice,
    height: &Field<f32>,
    wet: Option<&Field<bool>>,
    s: &Sites,
) -> Result<Vec<Site>, String> {
    s.check()?;
    let region = height.region;
    let (cols, rows) = (region.columns(), region.rows());
    // The ground averaged over `flatness` (a box per axis), its slope.
    let radius = |spacing: f64| (f64::from(s.flatness) * 0.5 / spacing) as usize;
    let (rx, rz) = (radius(lattice.spacing[0]), radius(lattice.spacing[1]));
    let mut smooth: Vec<f64> = height.data.iter().map(|&v| f64::from(v)).collect();
    let mut sum = vec![0f64; cols.max(rows) + 1];
    for _ in 0..2 {
        for r in 0..rows {
            for c in 0..cols {
                sum[c + 1] = sum[c] + smooth[r * cols + c];
            }
            for c in 0..cols {
                let (a, b) = (c.saturating_sub(rx), (c + rx).min(cols - 1));
                smooth[r * cols + c] = (sum[b + 1] - sum[a]) / (b + 1 - a) as f64;
            }
        }
        for c in 0..cols {
            for r in 0..rows {
                sum[r + 1] = sum[r] + smooth[r * cols + c];
            }
            for r in 0..rows {
                let (a, b) = (r.saturating_sub(rz), (r + rz).min(rows - 1));
                smooth[r * cols + c] = (sum[b + 1] - sum[a]) / (b + 1 - a) as f64;
            }
        }
    }
    let flat = Field {
        region,
        data: smooth.iter().map(|&v| v as f32).collect(),
    };
    let slope = crate::analyse::slope(lattice, &flat);
    let water = wet.map(|w| distance(lattice, w));
    // Half the flatness window (and a sample) from the edge, where the
    // average and the slope would be one-sided.
    let (ex, ez) = (rx.max(1), rz.max(1));
    let mut scored: Vec<(f32, usize)> = (0..cols * rows)
        .filter(|&i| {
            let (c, r) = (i % cols, i / cols);
            c >= ex && r >= ez && c + ex < cols && r + ez < rows
        })
        .filter_map(|i| {
            let d = water.as_ref().map_or(1e9, |w| w.data[i]);
            let v = s.slope.at(slope.data[i]) * s.height.at(height.data[i]) * s.water.at(d);
            (v > 0.0 && v >= s.least).then_some((v, i))
        })
        .collect();
    // Best first; among equal scores the flatter, then by a hash of the
    // sample (not its order, which would crowd the first rows).
    scored.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(slope.data[a.1].total_cmp(&slope.data[b.1]))
            .then(mix64(a.1 as u64 ^ GOLDEN64).cmp(&mix64(b.1 as u64 ^ GOLDEN64)))
            .then(a.1.cmp(&b.1))
    });
    let spacing = f64::from(s.spacing);
    let mut out: Vec<Site> = Vec::new();
    for (score, i) in scored {
        if out.len() >= s.count as usize {
            break;
        }
        let at = lattice.position(region.index(i % cols, i / cols));
        let near = out.iter().any(|o| {
            let (dx, dz) = (o.at[0] - at[0], o.at[1] - at[1]);
            dx * dx + dz * dz < spacing * spacing
        });
        if !near {
            out.push(Site { at, score });
        }
    }
    Ok(out)
}

/// How plots are laid along roads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plots {
    pub seed: u32,
    /// Metres from a site within which its roads take plots.
    pub radius: f32,
    /// A plot's frontage along the road and its depth away from it, metres.
    pub width: [f32; 2],
    pub depth: [f32; 2],
    /// Metres from the road's centre line to the frontage.
    pub setback: f32,
    /// Metres between two plots along a road.
    pub gap: f32,
    /// The steepest a plot's ground may be, degrees.
    pub slope: f32,
    /// Level each plot to its mean height; otherwise only cut the ground
    /// above its mean down to it.
    pub level: bool,
    /// Metres the levelled or cut pad blends back to the ground over.
    pub bank: f32,
}

impl Plots {
    pub fn check(&self) -> Result<(), String> {
        let pos = |v: f32| v.is_finite() && v > 0.0;
        let nonneg = |v: f32| v.is_finite() && v >= 0.0;
        if !(pos(self.width[0]) && self.width[0] <= self.width[1] && self.width[1].is_finite()) {
            return Err("plots.width needs an ascending range above 0".into());
        }
        if !(pos(self.depth[0]) && self.depth[0] <= self.depth[1] && self.depth[1].is_finite()) {
            return Err("plots.depth needs an ascending range above 0".into());
        }
        for (key, v) in [
            ("radius", self.radius),
            ("setback", self.setback),
            ("gap", self.gap),
            ("bank", self.bank),
        ] {
            if !nonneg(v) {
                return Err(format!("plots.{key} must be at least 0, got {v}"));
            }
        }
        if !(nonneg(self.slope) && self.slope <= 90.0) {
            return Err(format!(
                "plots.slope must be 0 to 90 degrees, got {}",
                self.slope
            ));
        }
        Ok(())
    }
}

/// A plot: the interface buildings and placement fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// World x and z, counter-clockwise seen from above (positive area in
    /// x, z); `footprint[0] → footprint[1]` is the frontage on the road.
    pub footprint: [[f64; 2]; 4],
    /// The ground inside it: mean, lowest and highest height, metres.
    pub height: f32,
    pub low: f32,
    pub high: f32,
    /// The ground's slope inside it, degrees (a least-squares plane).
    pub slope: f32,
    /// The site and the road it belongs to (indices).
    pub site: u32,
    pub road: u32,
}

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Whether `p` is inside the counter-clockwise convex polygon `q`.
fn inside(q: &[[f64; 2]], p: [f64; 2]) -> bool {
    let n = q.len();
    (0..n).all(|i| cross(q[i], q[(i + 1) % n], p) >= 0.0)
}

/// Distance from `p` to the convex polygon `q` (0 inside).
pub(crate) fn outside(q: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if inside(q, p) {
        return 0.0;
    }
    let n = q.len();
    (0..n)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % n]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dz * dz;
            let t = if l2 > 0.0 {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (ex, ez) = (a[0] + dx * t - p[0], a[1] + dz * t - p[1]);
            (ex * ex + ez * ez).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

/// The lattice samples (haloed column, row) inside `q`, in row order.
fn samples(lattice: &Lattice, f: &Field<f32>, q: &[[f64; 2]], grow: f64) -> Vec<(usize, usize)> {
    let region = f.region;
    let first = region.index(0, 0);
    let (lo, hi) = q
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
    let axis = |a: f64, b: f64, s: f64, first: i64, n: usize| {
        let i = ((a - grow) / s).ceil() as i64 - first;
        let j = ((b + grow) / s).floor() as i64 - first;
        (i.max(0), j.min(n as i64 - 1))
    };
    let (c0, c1) = axis(lo[0], hi[0], lattice.spacing[0], first[0], region.columns());
    let (r0, r1) = axis(lo[1], hi[1], lattice.spacing[1], first[1], region.rows());
    let mut out = vec![];
    for r in r0..=r1 {
        for c in c0..=c1 {
            let p = lattice.position(region.index(c as usize, r as usize));
            if (grow == 0.0 && inside(q, p)) || (grow > 0.0 && outside(q, p) <= grow) {
                out.push((c as usize, r as usize));
            }
        }
    }
    out
}

/// The ground inside footprint `q` (lattice metres) on `h`: mean, lowest,
/// highest and slope (degrees); none when no sample falls inside it.
pub(crate) fn measure(
    lattice: &Lattice,
    h: &Field<f32>,
    q: &[[f64; 2]; 4],
) -> Option<(f32, f32, f32, f32)> {
    let at = samples(lattice, h, q, 0.0);
    (!at.is_empty()).then(|| ground(lattice, h, &at))
}

/// The ground inside a plot: mean, lowest, highest and slope (degrees).
fn ground(lattice: &Lattice, h: &Field<f32>, at: &[(usize, usize)]) -> (f32, f32, f32, f32) {
    let n = at.len() as f64;
    let (mut sx, mut sz, mut sh) = (0f64, 0f64, 0f64);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    let pts: Vec<([f64; 2], f64)> = at
        .iter()
        .map(|&(c, r)| {
            let v = h.at(c, r);
            (low, high) = (low.min(v), high.max(v));
            (lattice.position(h.region.index(c, r)), f64::from(v))
        })
        .collect();
    for (p, v) in &pts {
        (sx, sz, sh) = (sx + p[0], sz + p[1], sh + v);
    }
    let (mx, mz, mh) = (sx / n, sz / n, sh / n);
    // Least squares h = mh + a (x - mx) + b (z - mz).
    let (mut xx, mut xz, mut zz, mut xh, mut zh) = (0f64, 0f64, 0f64, 0f64, 0f64);
    for (p, v) in &pts {
        let (x, z, y) = (p[0] - mx, p[1] - mz, v - mh);
        (xx, xz, zz, xh, zh) = (xx + x * x, xz + x * z, zz + z * z, xh + x * y, zh + z * y);
    }
    let det = xx * zz - xz * xz;
    let (a, b) = if det.abs() > 1e-12 {
        ((xh * zz - zh * xz) / det, (zh * xx - xh * xz) / det)
    } else {
        (0.0, 0.0)
    };
    let slope = atan_degrees((a * a + b * b).sqrt() as f32);
    (mh as f32, low, high, slope)
}

fn unit(h: &mut u64) -> f32 {
    unit24_of64(splitmix64_next(h))
}

/// Lays plots along `roads` near `sites` over `height` (levelled in place
/// with `p.level`). `blocked` marks where no plot may stand: roads and
/// water. Answers the plots and a mask (1 inside a plot).
pub fn plots(
    lattice: &Lattice,
    height: &mut Field<f32>,
    blocked: &Field<bool>,
    roads: &[Line],
    sites: &[Site],
    p: &Plots,
) -> Result<(Vec<Plot>, Field<f32>), String> {
    p.check()?;
    if blocked.region != height.region {
        return Err("plots: the blocked field must be over the heights' region".into());
    }
    let region = height.region;
    let cols = region.columns();
    let mut taken = vec![false; region.len()];
    let mut out: Vec<Plot> = Vec::new();
    let mut samples_of: Vec<Vec<(usize, usize)>> = Vec::new();
    let r2 = f64::from(p.radius) * f64::from(p.radius);
    let near = |at: [f64; 2]| -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (k, s) in sites.iter().enumerate() {
            let (dx, dz) = (s.at[0] - at[0], s.at[1] - at[1]);
            let d = dx * dx + dz * dz;
            if d <= r2 && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, k));
            }
        }
        best.map(|b| b.1)
    };
    let seed = mix64(u64::from(p.seed) ^ GOLDEN64);
    let advance = f64::from(p.width[0]) * 0.5;
    for (ri, line) in roads.iter().enumerate() {
        let length = line.length();
        for side in [1.0f64, -1.0] {
            let mut d = 0.0f64;
            let mut k = 0u64;
            while d < length {
                k += 1;
                let mut h =
                    mix64(seed ^ mix64((ri as u64) << 33 ^ u64::from(side > 0.0) << 32 ^ k));
                let w = f64::from(p.width[0] + (p.width[1] - p.width[0]) * unit(&mut h));
                let depth = f64::from(p.depth[0] + (p.depth[1] - p.depth[0]) * unit(&mut h));
                if d + w > length {
                    break;
                }
                let (s0, s1) = (line.at(d), line.at(d + w));
                let mid = line.at(d + w * 0.5);
                let Some(site) = near([mid.at[0], mid.at[2]]) else {
                    d += advance;
                    continue;
                };
                let off = |s: &crate::spline::Station| {
                    let r = s.right();
                    let o = f64::from(p.setback) * side;
                    [s.at[0] + r[0] * o, s.at[2] + r[1] * o]
                };
                let (a, b) = (off(&s0), off(&s1));
                let (fx, fz) = (b[0] - a[0], b[1] - a[1]);
                let fl = (fx * fx + fz * fz).sqrt();
                if fl < 1e-6 {
                    d += advance;
                    continue;
                }
                // Away from the road: the frontage's right on the right side.
                let n = [-fz / fl * side, fx / fl * side];
                let back = |q: [f64; 2]| [q[0] + n[0] * depth, q[1] + n[1] * depth];
                let mut quad = [a, b, back(b), back(a)];
                if cross(quad[0], quad[1], quad[2]) < 0.0 {
                    quad = [b, a, back(a), back(b)];
                }
                let at = samples(lattice, height, &quad, 0.0);
                let ok = !at.is_empty()
                    && at.iter().all(|&(c, r)| {
                        let i = r * cols + c;
                        !taken[i] && !blocked.data[i]
                    })
                    && quad.iter().all(|q| {
                        let first = lattice.position(region.index(0, 0));
                        let last =
                            lattice.position(region.index(region.columns() - 1, region.rows() - 1));
                        q[0] >= first[0] && q[1] >= first[1] && q[0] <= last[0] && q[1] <= last[1]
                    });
                if !ok {
                    d += advance;
                    continue;
                }
                let (mean, low, high, slope) = ground(lattice, height, &at);
                if slope > p.slope {
                    d += advance;
                    continue;
                }
                for &(c, r) in &at {
                    taken[r * cols + c] = true;
                }
                out.push(Plot {
                    footprint: quad,
                    height: mean,
                    low,
                    high,
                    slope,
                    site: site as u32,
                    road: ri as u32,
                });
                samples_of.push(at);
                d += w + f64::from(p.gap);
            }
        }
    }
    {
        let pads: Vec<Pad> = out
            .iter()
            .zip(&samples_of)
            .map(|(plot, at)| (&plot.footprint[..], &at[..]))
            .collect();
        level_pads(lattice, height, blocked, &pads, p.bank, !p.level);
        for (plot, at) in out.iter_mut().zip(&samples_of) {
            let (mean, low, high, slope) = ground(lattice, height, at);
            (plot.height, plot.low, plot.high, plot.slope) = (mean, low, high, slope);
        }
    }
    let mut mask = Field {
        region,
        data: vec![0f32; region.len()],
    };
    for (i, t) in taken.iter().enumerate() {
        if *t {
            mask.data[i] = 1.0;
        }
    }
    Ok((out, mask))
}

/// A pad: its footprint and the samples inside it.
type Pad<'a> = (&'a [[f64; 2]], &'a [(usize, usize)]);

/// Levels each of `pads` (a convex counter-clockwise footprint and the
/// samples inside it, none shared) to its samples' mean height, or with
/// `cut` only lowers the ground above it, blending back to the ground over
/// `bank` metres. Roads and water (`blocked`) and
/// the other pads keep their ground; where two banks meet, the one nearer
/// its pad wins.
fn level_pads(
    lattice: &Lattice,
    height: &mut Field<f32>,
    blocked: &Field<bool>,
    pads: &[Pad],
    bank: f32,
    cut: bool,
) {
    let region = height.region;
    let cols = region.columns();
    let mut owner = vec![u32::MAX; region.len()];
    for (k, (_, at)) in pads.iter().enumerate() {
        for &(c, r) in *at {
            owner[r * cols + c] = k as u32;
        }
    }
    let grow = f64::from(bank);
    let ground0 = height.data.clone();
    for (k, (footprint, at)) in pads.iter().enumerate() {
        let pad = at
            .iter()
            .map(|&(c, r)| f64::from(ground0[r * cols + c]))
            .sum::<f64>()
            / at.len().max(1) as f64;
        for (c, r) in samples(lattice, height, footprint, grow) {
            let i = r * cols + c;
            let taken = owner[i] != u32::MAX;
            if (blocked.data[i] && !taken) || (taken && owner[i] != k as u32) {
                continue;
            }
            let q = lattice.position(region.index(c, r));
            let dist = outside(footprint, q);
            let t = if grow > 0.0 {
                (1.0 - dist / grow).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let w = t * t * (3.0 - 2.0 * t);
            let g = f64::from(ground0[i]);
            let to = if cut { pad.min(g) } else { pad };
            let v = g + (to - g) * w;
            if w >= 1.0 || (f64::from(height.data[i]) - g).abs() < (v - g).abs() {
                height.data[i] = v as f32;
            }
        }
    }
}

/// Levels each of `lots` (world x and z, convex and counter-clockwise) as
/// [`plots`] levels its plots: to the mean of the samples inside it that
/// neither `blocked` (roads, water) nor an earlier lot takes, blending
/// back to the ground over `bank` metres. A lot no free sample falls in
/// is left.
pub fn level(
    lattice: &Lattice,
    height: &mut Field<f32>,
    blocked: &Field<bool>,
    lots: &[Vec<[f64; 2]>],
    bank: f32,
) {
    let cols = height.region.columns();
    let mut taken = vec![false; height.region.len()];
    let mut inside = Vec::with_capacity(lots.len());
    for lot in lots {
        let mut at = samples(lattice, height, lot, 0.0);
        at.retain(|&(c, r)| {
            let i = r * cols + c;
            let free = !blocked.data[i] && !taken[i];
            taken[i] |= free;
            free
        });
        if !at.is_empty() {
            inside.push((&lot[..], at));
        }
    }
    let pads: Vec<Pad> = inside.iter().map(|(q, at)| (*q, &at[..])).collect();
    level_pads(lattice, height, blocked, &pads, bank, false);
}
