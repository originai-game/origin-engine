//! Procedural terrain heightfield and biome control-map generator:
//! fractal Perlin noise with domain warp, island or ridge mask, fluvial
//! and thermal erosion ([`crate::simulate`]), terraces, a sea level with its shore flattened, rivers carved
//! where flow gathers, and biome rules writing the control map.
//!
//! **Determinism.** Every step uses only IEEE-exact arithmetic (`+`, `-`,
//! `*`, `/`, `sqrt`, `floor`, `min`, `max`, comparisons) and integer
//! hashes — no platform `libm` calls, no hash-map iteration order, and
//! threads only where their order cannot show. The same inputs make the
//! same heightfield bit for bit on every host.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use og_core::noise::perlin2;
use og_render_data::terrain::MAX_TERRAIN_LAYERS;

use crate::region::{Field, Lattice};

mod constraints;
mod recipe;
pub use crate::road::Roads;
pub use constraints::Channel;
pub use recipe::{Outputs, Recipe, Source, Step};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mask {
    #[default]
    None,
    /// The share of the half size over which the land fades to the low.
    Island(f32),
    /// How much of the noise is ridged (0 to 1).
    Ridge(f32),
}

/// The noise source: fbm with its domain warp over the terrain's own
/// extent, the mask, then normalised onto `height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseSource {
    /// Metres the lowest and highest samples stand at.
    pub height: [f32; 2],
    pub octaves: u32,
    /// Features across the longer extent.
    pub frequency: f32,
    pub lacunarity: f32,
    pub gain: f32,
    pub warp: f32,
    pub mask: Mask,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rivers {
    pub threshold: u32,
    pub depth: f32,
    pub width: f32,
}

impl Default for Rivers {
    fn default() -> Self {
        Rivers {
            threshold: 400,
            depth: 2.0,
            width: 6.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moisture {
    pub flow: f32,
    pub scale: f32,
    pub noise: f32,
    pub frequency: f32,
    /// The moisture noise's frequency and amplitude ratios per octave.
    pub lacunarity: f32,
    pub gain: f32,
}

impl Default for Moisture {
    fn default() -> Self {
        Moisture {
            flow: 1.0,
            scale: 64.0,
            noise: 0.5,
            frequency: 6.0,
            lacunarity: 2.0,
            gain: 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biome {
    pub layer: u32,
    pub weight: f32,
    pub altitude: [f32; 2],
    pub altitude_fade: f32,
    pub slope: [f32; 2],
    pub slope_fade: f32,
    pub moisture: [f32; 2],
    pub moisture_fade: f32,
}

impl Default for Biome {
    fn default() -> Self {
        Biome {
            layer: 0,
            weight: 1.0,
            altitude: [-1.0e6, 1.0e6],
            altitude_fade: 2.0,
            slope: [0.0, 90.0],
            slope_fade: 4.0,
            moisture: [0.0, 1.0],
            moisture_fade: 0.1,
        }
    }
}

/// A generated heightfield and optional biome control map.
#[derive(Clone, Debug)]
pub struct Generated {
    /// Metres above the origin, row-major from -z to +z and -x to +x.
    pub heights: Vec<f32>,
    /// The biomes' control map (`columns` × `rows` RGBA8 per page of four
    /// layers, enough pages for the highest layer a biome writes), with
    /// biomes.
    pub control: Option<Vec<u8>>,
    /// The rivers' length in metres (sample to downstream sample).
    pub river_length: f32,
    /// The roads its roads stages laid.
    pub roads: Vec<Road>,
    /// The sites its roads stages chose: terrain-centred x, z and score.
    pub sites: Vec<[f32; 3]>,
    /// The plots its plots stages laid.
    pub plots: Vec<Plot>,
}

/// A plot a plots stage laid, in terrain-centred metres (x, z): its
/// footprint counter-clockwise seen from above with `footprint[0] →
/// footprint[1]` its frontage on the road; its ground's mean, lowest and
/// highest height; its slope in degrees; its site's and road's index.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plot {
    pub footprint: [[f32; 2]; 4],
    pub height: f32,
    pub low: f32,
    pub high: f32,
    pub slope: f32,
    pub site: u32,
    pub road: u32,
}

const PLOT_COLUMNS: [&str; 14] = [
    "x0", "z0", "x1", "z1", "x2", "z2", "x3", "z3", "height", "low", "high", "slope", "site",
    "road",
];

impl Plot {
    pub(crate) fn table(plots: &[crate::settle::Plot], half: [f64; 2]) -> crate::graph::Table {
        let mut data = Vec::new();
        for p in plots {
            for q in p.footprint {
                data.extend([
                    ((q[0] - half[0]) as f32).to_bits(),
                    ((q[1] - half[1]) as f32).to_bits(),
                ]);
            }
            data.extend([p.height, p.low, p.high, p.slope].map(f32::to_bits));
            data.extend([p.site, p.road]);
        }
        crate::graph::Table {
            columns: PLOT_COLUMNS.iter().map(|c| c.to_string()).collect(),
            data,
        }
    }

    pub(crate) fn from_table(t: &crate::graph::Table) -> Vec<Plot> {
        t.data
            .as_chunks::<{ PLOT_COLUMNS.len() }>()
            .0
            .iter()
            .map(|r| {
                let f = |k: usize| f32::from_bits(r[k]);
                Plot {
                    footprint: [0, 1, 2, 3].map(|i| [f(2 * i), f(2 * i + 1)]),
                    height: f(8),
                    low: f(9),
                    high: f(10),
                    slope: f(11),
                    site: r[12],
                    road: r[13],
                }
            })
            .collect()
    }
}

/// A road a roads stage laid: its stations in terrain-centred metres (x,
/// height, z) with their distance along it, and the distance ranges it
/// bridges and fords. A spline of kind linear through the stations is the
/// road: hand it to og.procgen.splineRibbon and splineAlong.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Road {
    pub stations: Vec<[f32; 4]>,
    pub bridges: Vec<[f32; 2]>,
    pub fords: Vec<[f32; 2]>,
}

/// A roads stage's table's columns.
const ROAD_COLUMNS: [&str; 6] = ["road", "x", "y", "z", "distance", "crossing"];

impl Road {
    /// The laid roads as a table, one row per station (f32 bits; crossing
    /// 0 ground, 1 ford, 2 bridge), about `half` (the terrain's centre).
    pub(crate) fn table(laid: &[crate::road::Laid], half: [f64; 2]) -> crate::graph::Table {
        let mut data = Vec::new();
        for (k, l) in laid.iter().enumerate() {
            let within = |r: &[[f64; 2]], d: f64| r.iter().any(|[a, b]| d >= *a && d <= *b);
            for s in &l.line.stations {
                let crossing = if within(&l.bridges, s.distance) {
                    2
                } else if within(&l.fords, s.distance) {
                    1
                } else {
                    0
                };
                data.extend([
                    k as u32,
                    ((s.at[0] - half[0]) as f32).to_bits(),
                    (s.at[1] as f32).to_bits(),
                    ((s.at[2] - half[1]) as f32).to_bits(),
                    (s.distance as f32).to_bits(),
                    crossing,
                ]);
            }
        }
        crate::graph::Table {
            columns: ROAD_COLUMNS.iter().map(|c| c.to_string()).collect(),
            data,
        }
    }

    /// The lines of a table [`Road::table`] wrote, in lattice metres.
    pub(crate) fn lines(t: &crate::graph::Table, half: [f64; 2]) -> Vec<crate::spline::Line> {
        Road::from_table(t)
            .into_iter()
            .filter(|r| r.stations.len() >= 2)
            .map(|r| {
                let at = |s: &[f32; 4]| {
                    [
                        f64::from(s[0]) + half[0],
                        f64::from(s[1]),
                        f64::from(s[2]) + half[1],
                    ]
                };
                let n = r.stations.len();
                let stations = (0..n)
                    .map(|k| {
                        let (a, b) = (
                            at(&r.stations[k.saturating_sub(1)]),
                            at(&r.stations[(k + 1).min(n - 1)]),
                        );
                        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
                        let l = (dx * dx + dz * dz).sqrt().max(1e-12);
                        crate::spline::Station {
                            at: at(&r.stations[k]),
                            forward: [dx / l, dz / l],
                            distance: f64::from(r.stations[k][3]),
                        }
                    })
                    .collect();
                crate::spline::Line::from_stations(stations)
            })
            .collect()
    }

    /// The roads of a table [`Road::table`] wrote.
    pub(crate) fn from_table(t: &crate::graph::Table) -> Vec<Road> {
        let mut roads: Vec<Road> = Vec::new();
        let mut last: Option<(u32, u32, f32)> = None;
        for row in t.data.as_chunks::<{ ROAD_COLUMNS.len() }>().0 {
            let f = |k: usize| f32::from_bits(row[k]);
            if last.is_none_or(|(r, _, _)| r != row[0]) {
                roads.push(Road::default());
                last = None;
            }
            let road = roads.last_mut().expect("a road");
            let d = f(4);
            road.stations.push([f(1), f(2), f(3), d]);
            let crossing = row[5];
            let list = match crossing {
                2 => Some(&mut road.bridges),
                1 => Some(&mut road.fords),
                _ => None,
            };
            if let Some(list) = list {
                match (last, list.last_mut()) {
                    (Some((_, c, _)), Some(range)) if c == crossing => range[1] = d,
                    _ => list.push([d, d]),
                }
            }
            last = Some((row[0], crossing, d));
        }
        roads
    }
}

pub const NONE: u32 = u32::MAX;

// ── deterministic arithmetic ─────────────────────────────────────────────

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// og-core's Perlin fractal sum (`Fbm::at` at frequency 1, its octaves'
/// seeds and normalisation) in -1..1, and the ridged sum of the same
/// octaves, `(1 - |n|)²`, in 0..1.
fn fbm(seed: u32, x: f32, y: f32, octaves: u32, lacunarity: f32, gain: f32) -> (f32, f32) {
    let (mut sum, mut ridge, mut amp, mut norm, mut f) = (0.0f32, 0.0f32, 1.0f32, 0.0f32, 1.0f32);
    for o in 0..octaves {
        let n = perlin2(seed.wrapping_add(o.wrapping_mul(0x9e37_79b9)), x * f, y * f);
        sum += n * amp;
        let k = 1.0 - n.abs().min(1.0);
        ridge += k * k * amp;
        norm += amp;
        amp *= gain;
        f *= lacunarity;
    }
    if norm > 0.0 {
        (sum / norm, ridge / norm)
    } else {
        (0.0, 0.0)
    }
}

/// Orders f32 as their values (for the flood's queue and sorts).
fn key(f: f32) -> u32 {
    let b = f.to_bits();
    if b >> 31 == 1 { !b } else { b | 0x8000_0000 }
}

/// The eight neighbours, in a fixed order.
const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

const RIVER_EPS: f32 = 1.0e-3;

// ── kernels ──────────────────────────────────────────────────────────────

/// The noise source's field: fbm (with its domain warp) and mask over the
/// terrain's own 0..1 extent, normalised to the field's own extrema and
/// mapped onto `height`. Terrain-relative, so two terrains do not join.
fn noise(n: &NoiseSource, seed: u32, cols: usize, rows: usize, size: [f32; 2]) -> Vec<f32> {
    let sx = size[0].max(1e-3);
    let sz = size[1].max(1e-3);
    let longer = sx.max(sz);
    let [lo, hi] = [n.height[0].min(n.height[1]), n.height[0].max(n.height[1])];
    let mut v = vec![0.0f32; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            let (u, w) = (c as f32 / (cols - 1) as f32, r as f32 / (rows - 1) as f32);
            let mut x = u * sx / longer * n.frequency;
            let mut y = w * sz / longer * n.frequency;
            if n.warp > 0.0 {
                let o = n.octaves.clamp(1, 4);
                let (qx, _) = fbm(
                    seed ^ 0x5bd1_e995,
                    x + 5.2,
                    y + 1.3,
                    o,
                    n.lacunarity,
                    n.gain,
                );
                let (qy, _) = fbm(
                    seed ^ 0x1b87_3593,
                    x + 1.7,
                    y + 9.2,
                    o,
                    n.lacunarity,
                    n.gain,
                );
                x += n.warp * qx;
                y += n.warp * qy;
            }
            let (f, ridged) = fbm(seed, x, y, n.octaves.clamp(1, 12), n.lacunarity, n.gain);
            let mut h = 0.5 + 0.5 * f;
            match n.mask {
                Mask::None => {}
                Mask::Ridge(s) => h = lerp(h, ridged, s.clamp(0.0, 1.0)),
                Mask::Island(falloff) => {
                    let (dx, dz) = (u * 2.0 - 1.0, w * 2.0 - 1.0);
                    let d = (dx * dx + dz * dz).sqrt();
                    h *= smoothstep((1.0 - d) / falloff.max(1e-4));
                }
            }
            v[r * cols + c] = h;
        }
    }
    let (vmin, vmax) = v
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    let span = vmax - vmin;
    v.iter()
        .map(|&x| {
            let t = if span > 0.0 { (x - vmin) / span } else { 0.0 };
            lo + t * (hi - lo)
        })
        .collect()
}

/// Steps of `step` metres counted from `base`, each rising over the last
/// `blend` of its step.
fn terraces(h: &mut [f32], base: f32, step: f32, blend: f32) {
    for x in h {
        let s = (*x - base) / step;
        let k = s.floor();
        let f = s - k;
        let ramp = if blend > 0.0 {
            smoothstep((f - (1.0 - blend)) / blend)
        } else {
            0.0
        };
        *x = base + (k + ramp) * step;
    }
}

/// The band `width` metres either side of the sea level flattened.
fn shore(h: &mut [f32], sea: f32, width: f32) {
    for x in h {
        // d · (k + (1 - k)(2t - t²)), t = |d| / width: a share k of the
        // land's slope at the sea level, the land's own slope again at the
        // band's edge, and its slope k + (1 - k)(4t - 3t²) ≥ k between, so
        // the band never turns flat. Flat at the waterline (k = 0), every
        // coast showed a one-sample crease in the hillshade where the slope
        // fell to zero (stream H, 1025² island at shore 4).
        let d = *x - sea;
        let t = d.abs() / width;
        if t < 1.0 {
            const KEEP: f32 = 0.5;
            let flat = sea + d * (KEEP + (1.0 - KEEP) * (t * (2.0 - t)));
            // The sea stays below its level, however near it rounds.
            *x = if d < 0.0 {
                flat.min(sea.next_down())
            } else {
                flat
            };
        }
    }
}

/// Rivers carved where the flow gathers at least `threshold` samples above
/// the sea; answers their length in metres (sample to downstream sample).
#[allow(clippy::too_many_arguments)]
fn rivers(
    h: &mut [f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
    rv: &Rivers,
    (downstream, order, gathered, filled): (&[u32], &[u32], &[f32], &[f32]),
) -> f32 {
    let n = h.len();
    let sea = sea.unwrap_or(f32::MIN);
    let threshold = rv.threshold.max(1);
    let is_river: Vec<bool> = (0..n)
        .map(|i| {
            // Water filled deeper than the river's bed over the ground is
            // a lake: its straight route to the pour point is not carved.
            gathered[i] >= threshold as f32
                && h[i] >= sea
                && downstream[i] != NONE
                && filled[i] - h[i] <= rv.depth
        })
        .collect();
    let full = |i: usize| (gathered[i] / (threshold as f32 * 8.0)).min(1.0).sqrt();
    // Each river sample's bed, then lowered so it falls downstream.
    let mut bed: Vec<f32> = h.to_vec();
    for &i in order {
        let i = i as usize;
        if is_river[i] {
            bed[i] = bed[i].min(h[i] - rv.depth * full(i));
            let d = downstream[i] as usize;
            bed[d] = bed[d].min((bed[i] - RIVER_EPS).min(bed[i].next_down()));
        }
    }
    // Carved across: a parabola from the bed to the ground at half the width.
    let ground = h.to_vec();
    for &i in order {
        let i = i as usize;
        if !is_river[i] {
            continue;
        }
        let half = (rv.width * 0.5 * full(i)).max(cell[0].min(cell[1]) * 0.5);
        let (rc, rr) = (
            (half / cell[0]).floor() as i32,
            (half / cell[1]).floor() as i32,
        );
        let (c0, r0) = ((i % cols) as i32, (i / cols) as i32);
        for dr in -rr..=rr {
            for dc in -rc..=rc {
                let (c, r) = (c0 + dc, r0 + dr);
                if c < 0 || r < 0 || c >= cols as i32 || r >= rows as i32 {
                    continue;
                }
                let (x, z) = (dc as f32 * cell[0], dr as f32 * cell[1]);
                let t = (x * x + z * z) / (half * half);
                if t > 1.0 {
                    continue;
                }
                let q = r as usize * cols + c as usize;
                let carved = bed[i] + (ground[q] - bed[i]).max(0.0) * t;
                h[q] = h[q].min(carved);
            }
        }
    }
    // Every river sample above the next one down, to the sea.
    for &i in order {
        let i = i as usize;
        if is_river[i] {
            let d = downstream[i] as usize;
            h[d] = h[d].min((h[i] - RIVER_EPS).min(h[i].next_down()));
        }
    }
    let mut length = 0.0f32;
    for i in 0..n {
        if is_river[i] {
            let d = downstream[i] as usize;
            let (dc, dr) = (
                (d % cols) as f32 - (i % cols) as f32,
                (d / cols) as f32 - (i / cols) as f32,
            );
            length += (dc * dc * cell[0] * cell[0] + dr * dr * cell[1] * cell[1]).sqrt();
        }
    }
    length
}

/// The routed flow: each sample's downstream neighbour (steepest descent
/// over the field with its depressions filled, priority flood with ε from
/// the edge and the sea), the samples from the highest filled height down,
/// and the samples gathered through each (itself included), passed to
/// every lower neighbour in proportion to slope times contour length
/// (Quinn et al. 1991), so flow on an even slope spreads and gathers only
/// where the ground converges; and the filled heights.
fn flow(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
) -> (Vec<u32>, Vec<u32>, Vec<f32>, Vec<f32>) {
    let n = h.len();
    let mut z = h.to_vec();
    let mut seen = vec![false; n];
    let mut outlet = vec![false; n];
    let mut queue = BinaryHeap::new();
    for i in 0..n {
        let (c, r) = (i % cols, i / cols);
        let edge = c == 0 || r == 0 || c == cols - 1 || r == rows - 1;
        if edge || sea.is_some_and(|s| h[i] < s) {
            outlet[i] = true;
            seen[i] = true;
            queue.push(Reverse((key(z[i]), i as u32)));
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
            if seen[q] {
                continue;
            }
            seen[q] = true;
            if z[q] <= z[i] {
                z[q] = (z[i] + RIVER_EPS).max(z[i].next_up());
            }
            queue.push(Reverse((key(z[q]), q as u32)));
        }
    }
    let dist: Vec<f32> = NEIGHBOURS
        .iter()
        .map(|&(dc, dr)| {
            let (x, y) = (dc as f32 * cell[0], dr as f32 * cell[1]);
            (x * x + y * y).sqrt()
        })
        .collect();
    let mut downstream = vec![NONE; n];
    for i in 0..n {
        if outlet[i] {
            continue;
        }
        let (c, r) = ((i % cols) as i32, (i / cols) as i32);
        let mut best = 0.0f32;
        for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
            let q = (r + dr) as usize * cols + (c + dc) as usize;
            let drop = (z[i] - z[q]) / dist[k];
            if drop > best {
                best = drop;
                downstream[i] = q as u32;
            }
        }
    }
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|&i| (Reverse(key(z[i as usize])), i));
    // Quinn's contour lengths (half a cell across, a quarter of the
    // diagonal) over the distance, the weight per metre of fall.
    let spread: Vec<f32> = NEIGHBOURS
        .iter()
        .zip(&dist)
        .map(|(&(dc, dr), d)| if dc != 0 && dr != 0 { 0.353_553_4 } else { 0.5 } / d)
        .collect();
    let mut gathered = vec![1.0f32; n];
    let mut share = [0.0f32; 8];
    for &i in &order {
        let i = i as usize;
        if outlet[i] {
            continue;
        }
        let (c, r) = ((i % cols) as i32, (i / cols) as i32);
        let mut total = 0.0f32;
        for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
            let fall = z[i] - z[(r + dr) as usize * cols + (c + dc) as usize];
            share[k] = if fall > 0.0 { fall * spread[k] } else { 0.0 };
            total += share[k];
        }
        // The fill leaves every sample that is not an outlet a lower
        // neighbour.
        let a = gathered[i] / total;
        for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
            if share[k] > 0.0 {
                gathered[(r + dr) as usize * cols + (c + dc) as usize] += a * share[k];
            }
        }
    }
    (downstream, order, gathered, z)
}

/// Moisture in 0..1: the flow gathered through each sample, eased by
/// `scale`, mixed with fbm of `frequency` features across the terrain's
/// longer extent.
#[allow(clippy::too_many_arguments)]
fn moisture(
    m: &Moisture,
    gathered: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    longer: f32,
    seed: u32,
) -> Vec<f32> {
    let mut out = vec![0.0f32; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let a = gathered[i];
            let flow = a / (a + m.scale.max(1e-3));
            let (x, y) = (
                c as f32 * cell[0] / longer * m.frequency,
                r as f32 * cell[1] / longer * m.frequency,
            );
            let noise = 0.5 + 0.5 * fbm(seed ^ 0x6d6f_6973, x, y, 4, m.lacunarity, m.gain).0;
            let weights = m.flow + m.noise;
            out[i] = if weights > 0.0 {
                ((m.flow * flow + m.noise * noise) / weights).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }
    out
}

/// One page of the biomes' control map (layers `4 · page` to `4 · page +
/// 3`): each rule a biome over the height, slope (degrees) and moisture
/// fields ([`crate::classify::biomes`]), so a layer's channel is the share
/// of all the rules that paint it (the shares sum to 1 where any rule
/// reaches; all 0 where none does).
fn biome_page(
    rules: &[Biome],
    page: usize,
    height: &Field<f32>,
    moisture: &Field<f32>,
    cell: [f32; 2],
) -> Vec<[u8; 4]> {
    use crate::classify::{self, Band, Rule};
    let lattice = Lattice {
        spacing: [f64::from(cell[0]), f64::from(cell[1])],
    };
    let slope = crate::analyse::slope(&lattice, height);
    let table: Vec<Rule> = rules
        .iter()
        .map(|b| Rule {
            weight: b.weight,
            bands: vec![
                Band {
                    input: 0,
                    range: b.altitude,
                    fade: b.altitude_fade,
                },
                Band {
                    input: 1,
                    range: b.slope,
                    fade: b.slope_fade,
                },
                Band {
                    input: 2,
                    range: b.moisture,
                    fade: b.moisture_fade,
                },
            ],
        })
        .collect();
    // The recipe's check validated every rule's numbers.
    let shares =
        classify::biomes(&[height, &slope, moisture], &table).expect("checked biome rules");
    let mut weights = vec![[0.0f32; 4]; height.data.len()];
    for (b, share) in rules.iter().zip(&shares) {
        let k = (b.layer as usize).min(MAX_TERRAIN_LAYERS - 1);
        if k / 4 != page {
            continue;
        }
        for (w, s) in weights.iter_mut().zip(&share.data) {
            w[k % 4] += s;
        }
    }
    weights
        .iter()
        .map(|w| w.map(|v| (v * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8))
        .collect()
}
