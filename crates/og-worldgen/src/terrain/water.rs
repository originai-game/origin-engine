//! The terrain's water: lakes filled where the ground holds water, rivers
//! traced down the drainage from where enough ground drains to them, their
//! channels carved with banks, and the distance to water every material band
//! can read.
//!
//! **Lakes.** A priority flood without ε from the outlets (the edge and the
//! sea) raises every sample to the lowest level water could stand at over
//! it (Barnes et al. 2014); a 4-connected run of raised samples at one
//! level is a basin, kept as a lake when it is at least `lake_depth` deep
//! and `lake_area` wide, its level its spill height.
//!
//! **Rivers.** A sample whose drainage (the flow stage's gathered samples,
//! times a cell's area) reaches `source` starts a river, and the river
//! runs down the flow's steepest-descent route to the sea, the edge, a
//! lake or a larger river. At each confluence the branch carrying more
//! water goes on; the other ends there. A lake's outlet starts a river at
//! its pour point. The route's sample-to-sample steps are smoothed into a
//! centreline, and along it the river widens and deepens with its
//! discharge by the hydraulic-geometry exponents of Leopold & Maddock
//! (1953, *The Hydraulic Geometry of Stream Channels*): width as `Q^0.5`,
//! depth as `Q^0.4`, here with the catchment's area standing for `Q`. Its
//! water stands `freeboard` below the lower ground across it and never
//! rises downstream; its current is Manning's, `v = R^⅔ S^½ / n` (Chow,
//! *Open-Channel Hydraulics*, 1959, §5-6), with Jarrett's roughness on
//! steep reaches, and where the Froude number
//! `v / √(g·d)` passes 1, or the reach falls as steeply as a step-pool or
//! cascade channel, the water breaks white.
//!
//! **Channels.** The route is eased off the lattice's eight directions and
//! laid as stations of the shared spline mechanism ([`crate::spline`]);
//! its channel is that mechanism's conform with a bowl bed meeting the
//! waterline at the water's edge and banks cut up to the ground no steeper
//! than about 35°, reaching `bank` metres (more where the river cut
//! deeper), never raising the ground.
//!
//! Every number here is the stage's; IEEE `+ - * /`, `sqrt` and
//! comparisons only, in a fixed order, so every host gives the same bits.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use og_core::glam::Vec3;
use og_timeline::{Path, PathDesc, PathKind};

use super::{NEIGHBOURS, NONE, key};
use crate::region::{Field, Lattice, Region};
use crate::spline;

/// The water stage's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Square metres of ground draining to a sample before a river starts there.
    pub source: f32,
    /// A river's width at its source (m); it widens as `√` of its catchment.
    pub width: f32,
    /// The widest a river grows (m).
    pub max_width: f32,
    /// A river's depth at its source (m); it deepens as its catchment `^0.4`.
    pub depth: f32,
    /// The deepest a river grows (m).
    pub max_depth: f32,
    /// The bank's run from the water's edge to the ground at the source
    /// (m), growing with the width.
    pub bank: f32,
    /// How far the water stands below the lower ground across it (m).
    pub freeboard: f32,
    /// Manning's roughness `n` of the channel (s/m^⅓).
    pub roughness: f32,
    /// Headwater streams shorter than this are left out (m).
    pub min_length: f32,
    /// The shallowest basin kept as a lake, at its deepest (m).
    pub lake_depth: f32,
    /// The smallest basin kept as a lake (m²).
    pub lake_area: f32,
}

impl Default for Water {
    fn default() -> Self {
        Water {
            source: 20_000.0,
            width: 2.5,
            max_width: 40.0,
            depth: 0.5,
            max_depth: 4.0,
            bank: 3.0,
            freeboard: 0.35,
            roughness: 0.035,
            min_length: 40.0,
            lake_depth: 1.0,
            lake_area: 600.0,
        }
    }
}

/// One point of a river's centreline, in the lattice's frame (metres from
/// sample `[0, 0]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    /// The water's level (m).
    pub level: f32,
    /// The water's width as drawn (m): past the waterline the surface runs
    /// on under the banks a little, so its edge never shows a gap.
    pub width: f32,
    /// The water's depth over the bed mid-stream (m).
    pub depth: f32,
    /// The current mid-stream (m/s).
    pub speed: f32,
    /// How white the water breaks (0 to 1): its Froude number past 1.
    pub white: f32,
}

/// A basin of still water at its spill level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lake {
    pub level: f32,
    /// Its surface (m²).
    pub area: f32,
    /// Its deepest point below the level (m).
    pub depth: f32,
}

/// The rivers and lakes a water stage made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waters {
    /// Each river's centreline from its source down.
    pub rivers: Vec<Vec<RiverPoint>>,
    pub lakes: Vec<Lake>,
    /// Per sample: the lake it lies in, plus one (0: none).
    pub lake_map: Vec<u32>,
    pub columns: usize,
    pub rows: usize,
    pub cell: [f32; 2],
}

/// The water stage's outputs.
pub(super) struct Made {
    pub heights: Vec<f32>,
    pub waters: Waters,
    /// Metres from each sample to the nearest water (0 in it): a river,
    /// a lake or the sea.
    pub shore: Vec<f32>,
    /// The rivers' length (m along their centrelines).
    pub length: f32,
}

/// How far below a body it runs into a river's last point lies, so where
/// the two overlap the body's surface is the one seen (m).
const UNDER: f32 = 0.03;
/// Gravity for the Froude number (m/s²).
const G: f32 = 9.81;
/// The bank's steepest run per metre the river cut below the ground:
/// 1.4 m per metre is about 35°, a soil bank's angle of repose.
const BANK_RUN: f32 = 1.4;
/// The slowest and fastest current drawn (m/s): Manning's law has no
/// floor on a dead-flat reach, and above some 6 m/s natural channels
/// armour and widen rather than run faster.
const SPEED: [f32; 2] = [0.05, 6.0];

/// `x^(1/n)` for `x ≥ 0` by Newton's method from a power of two, in IEEE
/// arithmetic only.
fn root(x: f32, n: u32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let e = ((x.to_bits() >> 23) & 0xff) as i32 - 127;
    let mut y = f32::from_bits(((e / n as i32 + 127) as u32) << 23);
    for _ in 0..40 {
        let mut p = 1.0f32;
        for _ in 0..n - 1 {
            p *= y;
        }
        y = ((n - 1) as f32 * y + x / p) / n as f32;
    }
    y
}

/// The heights bilinearly at lattice metres `(x, z)`, clamped to the grid.
fn sample(h: &[f32], cols: usize, rows: usize, cell: [f32; 2], x: f32, z: f32) -> f32 {
    let u = (x / cell[0]).clamp(0.0, (cols - 1) as f32);
    let v = (z / cell[1]).clamp(0.0, (rows - 1) as f32);
    let (c, r) = (
        (u.floor() as usize).min(cols - 2),
        (v.floor() as usize).min(rows - 2),
    );
    let (fu, fv) = (u - c as f32, v - r as f32);
    let at = |c: usize, r: usize| h[r * cols + c];
    let a = at(c, r) + (at(c + 1, r) - at(c, r)) * fu;
    let b = at(c, r + 1) + (at(c + 1, r + 1) - at(c, r + 1)) * fu;
    a + (b - a) * fv
}

/// The steepest reach still read as plane bed (Montgomery & Buffington
/// 1997: step-pool channels from some 3 %); and the reach over which a
/// step-pool's slope is taken, in widths.
const STEP_SLOPE: f32 = 0.03;
const STEP_REACH: f32 = 3.0;

/// White water at a steep stream's steps. Above [`STEP_SLOPE`] a channel
/// drops its head in steps with pools between (Montgomery & Buffington
/// 1997), not as a continuous white chute: the steps lie a wavelength apart
/// that shortens with the slope, from four widths to one (Grant, Swanson &
/// Wolman 1990: 1 to 4 widths; Chin 1999: L ∝ S^-1.2), jittered ±30 %, each
/// as high as `1.5 S L` (Abrahams, Li & Atkinson 1995: H/L between S and
/// 2S at the most resistant arrangement). Below each the plunging water is
/// white over `1.5 H` plus a quarter width of roil, but never past two
/// fifths of the way to the next step: the pool's lower half runs clear
/// (run on for its whole `1.5 H`, a steep reach's tall steps overlapped and
/// left some 8 % of it clear, one even white crust). The white rises over a
/// fifth of a width above the lip (a tenth of the way to the next step at
/// most), where the water quickens over the crest and starts to break, and
/// eases out as a smoothstep: rising at the lip itself and easing out as
/// (1-t)², each step drew a hard line across the river trailing a long thin
/// tail, a row of white teeth up a hillside stream. A tall step's white
/// reaches 0.65 to 0.85, each its own, so the steps differ; a step under
/// some 0.3 m only flecks.
fn steps(points: &mut [RiverPoint], along: &[f32], river: u64) {
    let m = points.len();
    let mut slope = vec![0.0f32; m];
    for (j, s) in slope.iter_mut().enumerate() {
        let half = 0.5 * STEP_REACH * points[j].width;
        let u = along.partition_point(|&a| a < along[j] - half).min(j);
        let w = (along.partition_point(|&a| a <= along[j] + half)).clamp(j + 1, m) - 1;
        let run = along[w] - along[u];
        *s = if run > 1e-3 {
            ((points[u].level - points[w].level) / run).max(0.0)
        } else {
            0.0
        };
    }
    let jitter = |k: u64| {
        let h = og_core::hash::mix64(river.wrapping_mul(og_core::hash::GOLDEN64) ^ k);
        0.7 + 0.6 * og_core::hash::unit24_of64(h)
    };
    let widths: Vec<f32> = points.iter().map(|p| p.width).collect();
    let spacing = |j: usize, k: u64| {
        let s = slope[j].max(STEP_SLOPE);
        widths[j] * (0.12 / s).clamp(1.0, 4.0) * jitter(k)
    };
    let mut k = 0u64;
    let mut next = along[0] + spacing(0, k) * 0.5;
    // Each step: where its lip is, how far above it the white begins, how
    // long it runs below and how white.
    let mut at: Vec<[f32; 4]> = Vec::new();
    for j in 0..m {
        while along[j] >= next {
            let l = spacing(j, k);
            k += 1;
            let gap = spacing(j, k);
            if slope[j] > STEP_SLOPE {
                let h = 1.5 * slope[j] * l;
                at.push([
                    next,
                    (0.2 * widths[j]).min(0.1 * gap),
                    (1.5 * h + 0.25 * widths[j]).min(0.4 * gap),
                    (0.65 + 0.2 * jitter(k ^ 0x5eed) / 1.3) * (h / 0.3).min(1.0),
                ]);
            }
            next += gap;
        }
    }
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let reach = at.iter().map(|s| s[2]).fold(0.0f32, f32::max);
    for (j, p) in points.iter_mut().enumerate() {
        let a = along[j];
        let first = at.partition_point(|s| s[0] + reach < a);
        for s in at[first..].iter().take_while(|s| s[0] - s[1] <= a) {
            let d = a - s[0];
            let w = if d < 0.0 {
                ease(1.0 + d / s[1].max(1e-3))
            } else {
                1.0 - ease(d / s[2].max(1e-3))
            };
            p.white = p.white.max(s[3] * w);
        }
    }
}

/// Lakes: each sample's flat fill level and the kept basins.
fn lakes(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    p: &Water,
) -> (Vec<u32>, Vec<Lake>) {
    let n = h.len();
    let mut level = h.to_vec();
    let mut seen = vec![false; n];
    let mut queue = BinaryHeap::new();
    for i in 0..n {
        let (c, r) = (i % cols, i / cols);
        let edge = c == 0 || r == 0 || c == cols - 1 || r == rows - 1;
        if edge || sea.is_some_and(|s| h[i] < s) {
            seen[i] = true;
            queue.push(Reverse((key(level[i]), i as u32)));
        }
    }
    while let Some(Reverse((_, i))) = queue.pop() {
        let i = i as usize;
        let (c, r) = ((i % cols) as i32, (i / cols) as i32);
        for &(dc, dr) in &NEIGHBOURS {
            let (qc, qr) = (c + dc, r + dr);
            if qc < 0 || qr < 0 || qc >= cols as i32 || qr >= rows as i32 {
                continue;
            }
            let q = qr as usize * cols + qc as usize;
            if !seen[q] {
                seen[q] = true;
                level[q] = level[q].max(level[i]);
                queue.push(Reverse((key(level[q]), q as u32)));
            }
        }
    }
    let wet = |i: usize| level[i] > h[i];
    let mut map = vec![0u32; n];
    let mut label = vec![NONE; n];
    let mut found = Vec::new();
    let mut stack = Vec::new();
    let area = cell[0] * cell[1];
    for start in 0..n {
        if !wet(start) || label[start] != NONE {
            continue;
        }
        let id = found.len() as u32;
        let l = level[start];
        let (mut count, mut deepest) = (0u32, 0.0f32);
        let mut members = Vec::new();
        label[start] = id;
        stack.push(start);
        while let Some(i) = stack.pop() {
            count += 1;
            deepest = deepest.max(l - h[i]);
            members.push(i);
            let (c, r) = (i % cols, i / cols);
            let mut visit = |q: usize| {
                if wet(q) && label[q] == NONE && level[q].to_bits() == l.to_bits() {
                    label[q] = id;
                    stack.push(q);
                }
            };
            if c > 0 {
                visit(i - 1);
            }
            if c + 1 < cols {
                visit(i + 1);
            }
            if r > 0 {
                visit(i - cols);
            }
            if r + 1 < rows {
                visit(i + cols);
            }
        }
        found.push((l, count as f32 * area, deepest, members));
    }
    let mut kept = Vec::new();
    for (l, a, d, members) in found {
        if a >= p.lake_area && d >= p.lake_depth {
            kept.push(Lake {
                level: l,
                area: a,
                depth: d,
            });
            for i in members {
                map[i] = kept.len() as u32;
            }
        }
    }
    (map, kept)
}

/// How a traced route ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// At the terrain's edge (its last cell its own).
    Edge,
    /// In the sea at its last cell.
    Sea,
    /// In lake `k` at its last cell.
    Lake(usize),
    /// Into the river whose route owns its last cell.
    Join,
}

struct Route {
    cells: Vec<usize>,
    /// The lake it drains, when it starts at a lake's outlet.
    from: Option<usize>,
    end: End,
    /// The river it joins and the vertex there, for `End::Join`.
    target: Option<(usize, usize)>,
}

/// Exact squared Euclidean distance in one dimension (Felzenszwalb &
/// Huttenlocher 2012): `f` the squared distances so far along a line of
/// samples `step` metres apart, written back as the lower envelope.
fn edt_line(f: &mut [f64], step: f64, v: &mut [usize], z: &mut [f64], d: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let at = |q: usize| q as f64 * step;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + at(q) * at(q)) - (f[p] + at(p) * at(p))) / (2.0 * (at(q) - at(p)));
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                // k == 0 and the new parabola covers everything.
                v[0] = q;
                z[0] = f64::NEG_INFINITY;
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
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < at(q) {
            k += 1;
        }
        let p = v[k];
        *out = (at(q) - at(p)) * (at(q) - at(p)) + f[p];
    }
    f.copy_from_slice(&d[..n]);
}

/// Metres from every sample to the nearest wet one (0 on it).
fn distance(wet: &[bool], cols: usize, rows: usize, cell: [f32; 2]) -> Vec<f32> {
    const FAR: f64 = 1.0e18;
    if !wet.iter().any(|&w| w) {
        return vec![1.0e6; wet.len()];
    }
    let mut f: Vec<f64> = wet.iter().map(|&w| if w { 0.0 } else { FAR }).collect();
    let m = cols.max(rows);
    let (mut v, mut z, mut d) = (vec![0; m], vec![0.0; m + 1], vec![0.0; m]);
    let mut line = vec![0.0f64; m];
    for c in 0..cols {
        for r in 0..rows {
            line[r] = f[r * cols + c];
        }
        edt_line(
            &mut line[..rows],
            f64::from(cell[1]),
            &mut v,
            &mut z,
            &mut d,
        );
        for r in 0..rows {
            f[r * cols + c] = line[r];
        }
    }
    for r in 0..rows {
        edt_line(
            &mut f[r * cols..(r + 1) * cols],
            f64::from(cell[0]),
            &mut v,
            &mut z,
            &mut d,
        );
    }
    f.iter()
        .map(|&x| (x.min(1.0e12).sqrt() as f32).min(1.0e6))
        .collect()
}

/// Smooths a polyline with `passes` of the (1, 2, 1) / 4 kernel, its ends fixed.
fn smooth(points: &mut [[f32; 2]], passes: u32) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let mut next = points.to_vec();
    for _ in 0..passes {
        for i in 1..n - 1 {
            for k in 0..2 {
                next[i][k] = (points[i - 1][k] + 2.0 * points[i][k] + points[i + 1][k]) * 0.25;
            }
        }
        points[1..n - 1].copy_from_slice(&next[1..n - 1]);
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    (dx * dx + dz * dz).sqrt()
}

/// One vertex of a river while it is built.
#[derive(Clone, Copy, Default)]
struct Vertex {
    at: [f32; 2],
    /// Metres down the curve from its source.
    along: f32,
    /// Half the water's width at the waterline (m).
    half: f32,
    depth: f32,
    level: f32,
    /// The ground's highest point across the river (m), for the bank.
    top: f32,
    bank: f32,
}

/// Stations a river's conform stamps with one section.
const RUN: usize = 8;

/// A river's vertices: a Catmull-Rom curve through every other point of
/// `at` (and its last), laid as spline stations at most `step` apart, each
/// with the width and depth its catchment (`areas`, per point of `at`)
/// gives by hydraulic geometry.
fn stations(at: &[[f32; 2]], areas: &[f32], step: f32, p: &Water) -> Vec<Vertex> {
    let mut picked: Vec<Vec3> = at
        .iter()
        .step_by(2)
        .map(|a| Vec3::new(a[0], 0.0, a[1]))
        .collect();
    let last = at[at.len() - 1];
    if picked
        .last()
        .is_none_or(|q| q.x != last[0] || q.z != last[1])
    {
        picked.push(Vec3::new(last[0], 0.0, last[1]));
    }
    let line = Path::new(PathDesc {
        points: picked,
        closed: false,
        kind: PathKind::CatmullRom,
        tension: 0.5,
    })
    .and_then(|path| {
        spline::Line::new(
            &path,
            &spline::Profile::default(),
            None,
            f64::from(step),
            &[],
        )
    });
    // The polyline's own length to each point, to read its catchment at a
    // station by how far down the river it is.
    let mut cum = vec![0.0f32; at.len()];
    for j in 1..at.len() {
        cum[j] = cum[j - 1] + dist(at[j - 1], at[j]);
    }
    let total = cum[at.len() - 1].max(1e-6);
    let vertex = |x: f32, z: f32, along: f32, share: f32| {
        let d = share * total;
        let j = cum.partition_point(|&c| c < d).min(at.len() - 1);
        let a = areas[j];
        let ratio = (a / p.source).max(0.25);
        Vertex {
            at: [x, z],
            along,
            half: 0.5 * (p.width * ratio.sqrt()).min(p.max_width),
            // ratio^0.4 = (ratio²)^(1/5).
            depth: (p.depth * root(ratio * ratio, 5)).min(p.max_depth),
            ..Default::default()
        }
    };
    match line {
        Ok(line) if line.stations.len() >= 2 => {
            let length = line.stations[line.stations.len() - 1].distance.max(1e-9);
            line.stations
                .iter()
                .map(|s| {
                    vertex(
                        s.at[0] as f32,
                        s.at[2] as f32,
                        s.distance as f32,
                        (s.distance / length) as f32,
                    )
                })
                .collect()
        }
        // Too short for a curve: the points as they are.
        _ => at
            .iter()
            .zip(&cum)
            .map(|(a, &c)| vertex(a[0], a[1], c, c / total))
            .collect(),
    }
}

/// The water stage: lakes, rivers, their channels carved into `h` and the
/// distance to water.
#[allow(clippy::too_many_arguments)]
pub(super) fn water(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    p: &Water,
    (downstream, order, gathered): (&[u32], &[u32], &[f32]),
) -> Made {
    let n = h.len();
    let area = cell[0] * cell[1];
    let small = cell[0].min(cell[1]);
    let below = |i: usize| sea.is_some_and(|s| h[i] < s);
    let (lake_map, lakes) = lakes(h, cols, rows, cell, sea, p);
    let lake = |i: usize| (lake_map[i] != 0).then(|| lake_map[i] as usize - 1);

    // Each lake's outlet: the last of its samples down the route from its
    // first, before the route leaves it.
    let mut outlets = vec![NONE; lakes.len()];
    for i in 0..n {
        if let Some(k) = lake(i)
            && outlets[k] == NONE
        {
            let mut at = i;
            for _ in 0..n {
                let d = downstream[at];
                if d == NONE || lake_map[d as usize] != lake_map[i] {
                    break;
                }
                at = d as usize;
            }
            outlets[k] = at as u32;
        }
    }
    let outlet_of: Vec<Option<usize>> = (0..n)
        .map(|i| lake(i).filter(|&k| outlets[k] == i as u32 && downstream[i] != NONE))
        .collect();

    // River samples: enough drainage, out of lakes and the sea, and every
    // sample a river runs on to (the multiple-direction drainage along one
    // route need not grow at every step); a lake's outlet with enough
    // drainage starts one.
    let threshold = p.source / area;
    let mut river = vec![false; n];
    for &i in order {
        let i = i as usize;
        let open = |i: usize| lake(i).is_none() && !below(i);
        if gathered[i] >= threshold && (open(i) || outlet_of[i].is_some()) {
            river[i] = true;
        }
        let d = downstream[i];
        if river[i] && d != NONE && open(d as usize) {
            river[d as usize] = true;
        }
    }
    // Each river sample's main upstream: the one carrying the most water.
    let mut main = vec![NONE; n];
    for i in 0..n {
        if !river[i] {
            continue;
        }
        let d = downstream[i];
        if d == NONE || !river[d as usize] || lake(d as usize).is_some() {
            continue;
        }
        let d = d as usize;
        let m = main[d];
        if m == NONE || gathered[i] > gathered[m as usize] {
            main[d] = i as u32;
        }
    }
    let mut routes: Vec<Route> = Vec::new();
    for i in 0..n {
        if !river[i] || main[i] != NONE {
            continue;
        }
        let mut cells = vec![i];
        let mut at = i;
        let end = loop {
            let d = downstream[at];
            if d == NONE {
                break End::Edge;
            }
            let d = d as usize;
            if let Some(k) = lake(d) {
                cells.push(d);
                break End::Lake(k);
            }
            if below(d) {
                cells.push(d);
                break End::Sea;
            }
            cells.push(d);
            if main[d] != at as u32 {
                break End::Join;
            }
            at = d;
        };
        routes.push(Route {
            cells,
            from: outlet_of[i],
            end,
            target: None,
        });
    }
    // Who owns each sample: the route it runs through (not ends at).
    let mut owner = vec![NONE; n];
    let mut index = vec![0u32; n];
    for (k, r) in routes.iter().enumerate() {
        let own = if r.end == End::Edge {
            r.cells.len()
        } else {
            r.cells.len() - 1
        };
        for (j, &c) in r.cells[..own].iter().enumerate() {
            owner[c] = k as u32;
            index[c] = j as u32;
        }
    }
    for r in &mut routes {
        if r.end == End::Join {
            let c = *r.cells.last().expect("a route has cells");
            if owner[c] != NONE {
                r.target = Some((owner[c] as usize, index[c] as usize));
            }
        }
    }
    let length_of = |r: &Route| -> f32 {
        r.cells
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let dc = (b % cols) as f32 - (a % cols) as f32;
                let dr = (b / cols) as f32 - (a / cols) as f32;
                (dc * dc * cell[0] * cell[0] + dr * dr * cell[1] * cell[1]).sqrt()
            })
            .sum()
    };
    // Short headwaters left out, from the tips in: a route nothing joins.
    let mut live = vec![true; routes.len()];
    loop {
        let mut joined = vec![false; routes.len()];
        for (k, r) in routes.iter().enumerate() {
            if live[k]
                && let Some((t, _)) = r.target
            {
                joined[t] = true;
            }
        }
        let mut changed = false;
        for (k, r) in routes.iter().enumerate() {
            if live[k] && !joined[k] && r.from.is_none() && length_of(r) < p.min_length {
                live[k] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut mouth_at = vec![0usize; routes.len()];
    // Centrelines: the route's samples eased off the lattice's eight
    // directions, then a Catmull-Rom curve through every other one, laid
    // as stations of the shared spline mechanism (`crate::spline`) a cell
    // apart at most, closer where it turns.
    let position = |c: usize| [(c % cols) as f32 * cell[0], (c / cols) as f32 * cell[1]];
    let mut lines: Vec<Vec<Vertex>> = Vec::with_capacity(routes.len());
    for (k, r) in routes.iter().enumerate() {
        if !live[k] {
            lines.push(Vec::new());
            continue;
        }
        let mut at: Vec<[f32; 2]> = r.cells.iter().map(|&c| position(c)).collect();
        // The catchment, never shrinking downstream.
        let mut most = 0.0f32;
        let areas: Vec<f32> = r
            .cells
            .iter()
            .enumerate()
            .map(|(j, &c)| {
                if j + 1 < r.cells.len() || r.end == End::Edge {
                    most = most.max(gathered[c] * area);
                }
                most
            })
            .collect();
        smooth(&mut at, 3);
        lines.push(stations(&at, &areas, small, p));
    }
    // A tributary's mouth on its river's centreline, at the station there.
    for (k, r) in routes.iter().enumerate() {
        if let (true, Some((t, j))) = (live[k], r.target)
            && live[t]
            && !lines[k].is_empty()
        {
            let to = position(routes[t].cells[j]);
            let near = lines[t]
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist(a.at, to).total_cmp(&dist(b.at, to)))
                .map_or(0, |(i, _)| i);
            let last = lines[k].len() - 1;
            lines[k][last].at = lines[t][near].at;
            mouth_at[k] = near;
        }
    }
    // Levels: the lower ground across the river less the freeboard, never
    // rising downstream; into the sea or a lake, never below it.
    for line in &mut lines {
        let m = line.len();
        for j in 0..m {
            let a = line[j.saturating_sub(1)].at;
            let b = line[(j + 1).min(m - 1)].at;
            let (mut tx, mut tz) = (b[0] - a[0], b[1] - a[1]);
            let l = (tx * tx + tz * tz).sqrt().max(1e-6);
            tx /= l;
            tz /= l;
            let v = line[j];
            let reach = v.half + 0.25 * p.bank * (v.half * 2.0 / p.width) + small;
            let steps = (reach / small).ceil() as i32 + 1;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for s in -steps..=steps {
                let o = reach * s as f32 / steps as f32;
                let g = sample(h, cols, rows, cell, v.at[0] - tz * o, v.at[1] + tx * o);
                lo = lo.min(g);
                hi = hi.max(g);
            }
            line[j].level = lo - p.freeboard;
            line[j].top = hi;
        }
        for j in 1..m {
            line[j].level = line[j].level.min(line[j - 1].level);
        }
        // That is the highest water under the banks that never rises
        // downstream, but over undulating ground it is a staircase: flats,
        // then sheer drops. Each drop is spread over the flat before it, the
        // water running straight from where one level begins to where the
        // next does: never above the staircase, so still under the banks,
        // and steep only where the ground falls over a short run.
        let mut along = vec![0.0f32; m];
        for j in 1..m {
            along[j] = along[j - 1] + dist(line[j - 1].at, line[j].at);
        }
        let mut starts: Vec<usize> = (0..m)
            .filter(|&j| j == 0 || line[j].level < line[j - 1].level)
            .collect();
        if m > 0 && starts.last() != Some(&(m - 1)) {
            starts.push(m - 1);
        }
        // A drop where the ground under the centre itself falls steeper
        // than 45° is a fall: kept where it stands, the flat above it its
        // lip's pool.
        let ground: Vec<f32> = line
            .iter()
            .map(|v| sample(h, cols, rows, cell, v.at[0], v.at[1]))
            .collect();
        for w in starts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b > a && ground[b - 1] - ground[b] > dist(line[b - 1].at, line[b].at) {
                continue;
            }
            let (la, lb) = (line[a].level, line[b].level);
            let span = (along[b] - along[a]).max(1e-6);
            for j in a + 1..b {
                line[j].level = la + (lb - la) * (along[j] - along[a]) / span;
            }
        }
    }
    for (k, r) in routes.iter().enumerate() {
        if !live[k] {
            continue;
        }
        let floor = match r.end {
            End::Sea => sea,
            End::Lake(l) => Some(lakes[l].level),
            _ => None,
        };
        let line = &mut lines[k];
        if let Some(f) = floor {
            for v in line.iter_mut() {
                v.level = v.level.max(f);
            }
        }
        if let Some(l) = r.from {
            line[0].level = lakes[l].level - UNDER;
            for j in 1..line.len() {
                line[j].level = line[j].level.min(line[j - 1].level);
            }
        }
    }
    let mut mouths = vec![None; routes.len()];
    for (k, r) in routes.iter().enumerate() {
        if let (true, Some((t, _))) = (live[k], r.target)
            && live[t]
            && !lines[k].is_empty()
        {
            mouths[k] = Some(lines[t][mouth_at[k]]);
        }
    }
    for (k, line) in lines.iter_mut().enumerate() {
        if line.is_empty() {
            continue;
        }
        let last = line.len() - 1;
        match (routes[k].end, mouths[k]) {
            (End::Join, Some(to)) => line[last].level = line[last].level.min(to.level) - UNDER,
            (End::Sea | End::Lake(_), _) => line[last].level -= UNDER,
            _ => {}
        }
        if last > 0 {
            line[last].level = line[last].level.min(line[last - 1].level);
        }
        for v in line.iter_mut() {
            let grown = p.bank * (v.half * 2.0 / p.width).max(0.5);
            v.bank = grown.max(BANK_RUN * (v.top - v.level)).min(60.0);
        }
    }

    // The channels: the shared spline conform (`crate::spline::conform`)
    // with a bowl bed under the water and banks cut at the bank's run,
    // never raising the ground. A river's width and depth change down its
    // course, so it is stamped a few stations at a time, each run with its
    // own section; runs overlap by a station and only lower the ground, so
    // where they meet the lower stamp stands.
    let region = Region {
        start: [0, 0],
        size: [cols as u32, rows as u32],
        halo: 0,
    };
    let lattice = Lattice {
        spacing: [f64::from(cell[0]), f64::from(cell[1])],
    };
    let mut carved = Field {
        region,
        data: h.to_vec(),
    };
    let mut bed = Field {
        region,
        data: vec![0.0f32; n],
    };
    for line in &lines {
        let mut start = 0;
        while start + 1 < line.len() {
            let end = (start + RUN).min(line.len() - 1);
            // Each run carries its neighbouring stations, stamping nothing
            // along them: its ends are the river's stations inside a line,
            // whose bed and banks end square instead of rounding back over
            // the next run's (up a waterfall, to the pool's level).
            let (from, to) = (start.saturating_sub(1), (end + 1).min(line.len() - 1));
            let run = &line[from..=to];
            let edge = 1e-4;
            let along = |j: usize| f64::from(line[j].along);
            let mut skip = Vec::new();
            if from < start {
                skip.push([along(from), along(start) - edge]);
            }
            if end < to {
                skip.push([along(end) + edge, along(to)]);
            }
            let stations = spline::Line {
                stations: run
                    .iter()
                    .enumerate()
                    .map(|(j, v)| spline::Station {
                        at: [f64::from(v.at[0]), f64::from(v.level), f64::from(v.at[1])],
                        forward: {
                            let (a, b) = (
                                run[j.saturating_sub(1)].at,
                                run[(j + 1).min(run.len() - 1)].at,
                            );
                            let l = dist(a, b).max(1e-6);
                            [f64::from((b[0] - a[0]) / l), f64::from((b[1] - a[1]) / l)]
                        },
                        distance: f64::from(v.along),
                    })
                    .collect(),
            };
            let own = &line[start..=end];
            let mean = |f: fn(&Vertex) -> f32| own.iter().map(f).sum::<f32>() / own.len() as f32;
            let bank = mean(|v| v.bank);
            let section = spline::Section {
                width: 2.0 * mean(|v| v.half),
                shoulder: 0.0,
                depth: mean(|v| v.depth),
                bowl: true,
                cut: 1.0 / BANK_RUN,
                fill: 1.0,
                reach: bank,
                round: (0.25 * bank).max(small),
                lower: true,
                raise: false,
            };
            spline::conform(
                &lattice,
                &mut carved,
                Some(&mut bed),
                &stations,
                &section,
                &skip,
            )
            .expect("a checked section");
            start = end;
        }
    }
    let carved = carved.data;
    let mut wet: Vec<bool> = (0..n)
        .map(|i| lake(i).is_some() || below(i) || bed.data[i] >= 1.0)
        .collect();

    // Each river's points: drawn a little past its waterline, its current
    // by Manning over the slope of its water around each point.
    let mut rivers = Vec::new();
    let mut length = 0.0f32;
    for (river, line) in lines.iter().enumerate().filter(|(_, l)| l.len() >= 2) {
        let m = line.len();
        let mut along = vec![0.0f32; m];
        for j in 1..m {
            along[j] = along[j - 1] + dist(line[j - 1].at, line[j].at);
        }
        length += along[m - 1];
        let mut points: Vec<RiverPoint> = (0..m)
            .map(|j| {
                let v = line[j];
                let width = 2.0 * v.half;
                let k = ((width / small).ceil() as usize).max(2);
                let (u, w) = (j.saturating_sub(k), (j + k).min(m - 1));
                let run = (along[w] - along[u]).max(1e-3);
                let slope = ((line[u].level - line[w].level) / run).max(1.0e-4);
                let hydraulic = width * v.depth / (width + 2.0 * v.depth).max(1e-6);
                // Steep streams lose their head to steps, boulders and
                // pools: Jarrett's (1984) n = 0.39 S^0.38 R^-0.16 for
                // high-gradient channels (here S^⅜ R^-⅙), the channel's own
                // roughness the least.
                let s38 = {
                    let e = slope.sqrt().sqrt().sqrt();
                    e * e * e
                };
                let n = p
                    .roughness
                    .max(0.39 * s38 / root(hydraulic.sqrt(), 3).max(1e-3));
                let speed =
                    (root(hydraulic * hydraulic, 3) * slope.sqrt() / n).clamp(SPEED[0], SPEED[1]);
                let froude = speed / (G * v.depth.max(1e-3)).sqrt();
                let margin = (0.25 * v.bank).min(0.35 * v.half) + 0.5 * small;
                RiverPoint {
                    x: v.at[0],
                    z: v.at[1],
                    level: v.level,
                    width: width + 2.0 * margin,
                    depth: v.depth,
                    speed,
                    // Supercritical flow breaks white (a hydraulic jump
                    // past Froude 1); steps add theirs below.
                    white: ((froude - 0.9) / 0.4).clamp(0.0, 1.0),
                }
            })
            .collect();
        // A fall's sheet hangs free of its banks, its sides seen: drawn at
        // its waterline from the lip to the foot (drawn past it, the sheet
        // and the pool's edge at the lip stood out over the cliff as a
        // board wider than its notch).
        for j in 1..m {
            if points[j - 1].level - points[j].level > dist(line[j - 1].at, line[j].at) {
                points[j - 1].width = 2.0 * line[j - 1].half;
                points[j].width = 2.0 * line[j].half;
            }
        }
        steps(&mut points, &along, river as u64);
        rivers.push(points);
    }
    // The sea as carved: a channel cut below it is sea too.
    if let Some(s) = sea {
        for (w, &g) in wet.iter_mut().zip(&carved) {
            *w |= g < s;
        }
    }
    let shore = distance(&wet, cols, rows, cell);
    Made {
        heights: carved,
        waters: Waters {
            rivers,
            lakes,
            lake_map,
            columns: cols,
            rows,
            cell,
        },
        shore,
        length,
    }
}

impl Waters {
    /// Lake `k`'s surface: a quad over every cell with a corner in it (the
    /// cells' outer corners stand on the shore, at or above the level, so
    /// the surface's edge lies under the ground), merged into rectangles,
    /// in the lattice's frame, counter-clockwise from above.
    pub fn lake_mesh(&self, k: usize) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (cols, rows) = (self.columns, self.rows);
        let Some(lake) = self.lakes.get(k) else {
            return (Vec::new(), Vec::new());
        };
        let id = k as u32 + 1;
        let (cc, cr) = (cols - 1, rows - 1);
        let mut inside = vec![false; cc * cr];
        for r in 0..cr {
            for c in 0..cc {
                let at = |c: usize, r: usize| self.lake_map[r * cols + c] == id;
                inside[r * cc + c] = at(c, r) || at(c + 1, r) || at(c, r + 1) || at(c + 1, r + 1);
            }
        }
        let mut done = vec![false; cc * cr];
        let (mut positions, mut indices) = (Vec::new(), Vec::new());
        for r in 0..cr {
            for c in 0..cc {
                if !inside[r * cc + c] || done[r * cc + c] {
                    continue;
                }
                let mut w = 1;
                while c + w < cc && inside[r * cc + c + w] && !done[r * cc + c + w] {
                    w += 1;
                }
                let mut hgt = 1;
                'grow: while r + hgt < cr {
                    for x in c..c + w {
                        let i = (r + hgt) * cc + x;
                        if !inside[i] || done[i] {
                            break 'grow;
                        }
                    }
                    hgt += 1;
                }
                for y in r..r + hgt {
                    for x in c..c + w {
                        done[y * cc + x] = true;
                    }
                }
                let base = positions.len() as u32;
                let (x0, x1) = (c as f32 * self.cell[0], (c + w) as f32 * self.cell[0]);
                let (z0, z1) = (r as f32 * self.cell[1], (r + hgt) as f32 * self.cell[1]);
                positions.extend_from_slice(&[
                    [x0, lake.level, z0],
                    [x1, lake.level, z0],
                    [x0, lake.level, z1],
                    [x1, lake.level, z1],
                ]);
                indices.extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
            }
        }
        (positions, indices)
    }
}
