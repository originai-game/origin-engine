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
use crate::simulate::{Fluvial, Thermal};

mod constraints;
mod recipe;
pub use constraints::Channel;
pub use recipe::{Outputs, Recipe, Source, Step};

/// A terrain generation specification (shared by `og-cook`'s `generate {}`
/// block and `og-runtime`'s `og.procgen.heightmap` API).
#[derive(Clone, Debug, PartialEq)]
pub struct Generate {
    pub columns: u32,
    pub rows: u32,
    pub seed: u32,
    pub octaves: u32,
    pub frequency: f32,
    pub lacunarity: f32,
    pub gain: f32,
    pub warp: f32,
    pub mask: Mask,
    pub erosion: Option<Fluvial>,
    pub thermal: Option<Thermal>,
    pub terraces: Option<[f32; 2]>,
    pub sea: Option<f32>,
    pub shore: f32,
    pub rivers: Option<Rivers>,
    pub channels: Vec<Channel>,
    pub preserve: Vec<f32>,
    pub preserve_border: u32,
    pub moisture: Moisture,
    pub biomes: Vec<Biome>,
}

impl Default for Generate {
    fn default() -> Self {
        Generate {
            columns: 257,
            rows: 257,
            seed: 1,
            octaves: 6,
            frequency: 3.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.0,
            mask: Mask::None,
            erosion: None,
            thermal: None,
            terraces: None,
            sea: None,
            shore: 2.0,
            rivers: None,
            channels: Vec::new(),
            preserve: Vec::new(),
            preserve_border: 0,
            moisture: Moisture::default(),
            biomes: Vec::new(),
        }
    }
}

impl Generate {
    /// The same parameter domain for authored assets and runtime calls.
    /// Reject invalid requests instead of silently clamping one host's copy.
    pub fn check(&self) -> Result<(), String> {
        fn number(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), String> {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "{name}: expected a finite number in {lo}..={hi}, got {v}"
                ))
            }
        }
        fn whole(name: &str, v: u32, lo: u32, hi: u32) -> Result<(), String> {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "{name}: expected an integer in {lo}..={hi}, got {v}"
                ))
            }
        }
        whole("columns", self.columns, 2, 4097)?;
        whole("rows", self.rows, 2, 4097)?;
        constraints::check(self)?;
        whole("noise.octaves", self.octaves, 1, 12)?;
        for (key, v, lo, hi) in [
            ("noise.frequency", self.frequency, 1e-3, 1e4),
            ("noise.lacunarity", self.lacunarity, 1.0, 8.0),
            ("noise.gain", self.gain, 0.0, 1.0),
            ("noise.warp", self.warp, 0.0, 100.0),
            ("shore", self.shore, 0.0, 1e6),
            ("moisture.flow", self.moisture.flow, 0.0, 1e6),
            ("moisture.scale", self.moisture.scale, 1e-3, 1e9),
            ("moisture.noise", self.moisture.noise, 0.0, 1e6),
            ("moisture.frequency", self.moisture.frequency, 1e-3, 1e4),
        ] {
            number(key, v, lo, hi)?;
        }
        match self.mask {
            Mask::None => {}
            Mask::Island(v) if v > 0.0 => number("mask.island", v, 0.0, 1.0)?,
            Mask::Island(_) => return Err("mask.island must be above zero".into()),
            Mask::Ridge(v) => number("mask.ridge", v, 0.0, 1.0)?,
        }
        if let Some(e) = self.erosion {
            e.check()?;
        }
        if let Some(t) = self.thermal {
            whole("thermal.iterations", t.iterations, 0, 10_000)?;
            number("thermal.talus", t.talus, 0.0, 89.0)?;
            number("thermal.rate", t.rate, 0.0, 1.0)?;
        }
        if let Some([step, blend]) = self.terraces {
            number("terraces.step", step, 1e-3, 1e6)?;
            number("terraces.blend", blend, 0.0, 1.0)?;
        }
        if self.sea.is_some_and(|s| !s.is_finite()) {
            return Err("sea must be finite".into());
        }
        if let Some(r) = self.rivers {
            whole("rivers.threshold", r.threshold, 1, u32::MAX)?;
            number("rivers.depth", r.depth, 0.0, 1e6)?;
            number("rivers.width", r.width, 0.0, 1e6)?;
        }
        for b in &self.biomes {
            whole("biome.layer", b.layer, 0, MAX_TERRAIN_LAYERS as u32 - 1)?;
            for (key, v, hi) in [
                ("weight", b.weight, 1.0),
                ("altitudeFade", b.altitude_fade, 1e6),
                ("slopeFade", b.slope_fade, 90.0),
                ("moistureFade", b.moisture_fade, 1.0),
            ] {
                number(&format!("biome.{key}"), v, 0.0, hi)?;
            }
            for (key, [a, z]) in [
                ("altitude", b.altitude),
                ("slope", b.slope),
                ("moisture", b.moisture),
            ] {
                if !a.is_finite() || !z.is_finite() || a > z {
                    return Err(format!("biome.{key}: expected an ascending finite range"));
                }
            }
        }
        Ok(())
    }
}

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
    /// Optional source line for OGT cook error diagnostics.
    pub line: usize,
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
            line: 0,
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

// ── the current entry points ─────────────────────────────────────────────

impl Generate {
    /// This specification as a recipe: the source, then the steps in the
    /// order the generator has always run them, with the flow routed where
    /// rivers and biomes read it and the noise's height range clamped after
    /// the rivers.
    pub fn recipe(&self, size: [f32; 2], height: Option<[f32; 2]>, source: Source) -> Recipe {
        let g = self;
        let mut steps = Vec::new();
        if let Some(e) = g.erosion {
            steps.push(Step::Erosion(e));
        }
        if let Some(t) = g.thermal {
            steps.push(Step::Thermal(t));
        }
        if let Some([step, blend]) = g.terraces
            && step > 0.0
        {
            let base = height.map_or(0.0, |h| h[0].min(h[1]));
            steps.push(Step::Terraces { base, step, blend });
        }
        if g.sea.is_some() && g.shore > 0.0 {
            steps.push(Step::Shore { width: g.shore });
        }
        if g.rivers.is_some() || !g.biomes.is_empty() {
            steps.push(Step::Flow);
        }
        if let Some(r) = g.rivers {
            steps.push(Step::Rivers(r));
        }
        if let Some(h) = height {
            steps.push(Step::Clamp(h));
        }
        if !g.channels.is_empty() {
            steps.push(Step::Channels(g.channels.clone()));
        }
        let preserved = !g.preserve.is_empty() || g.preserve_border > 0;
        if preserved {
            steps.push(Step::Preserve {
                weights: g.preserve.as_slice().into(),
                border: g.preserve_border,
            });
        }
        if !g.biomes.is_empty() {
            // Biomes see drainage on the constrained surface, not on the
            // intermediate the automatic rivers carved.
            if !g.channels.is_empty() || preserved {
                steps.push(Step::Flow);
            }
            steps.push(Step::Biomes {
                moisture: Moisture {
                    lacunarity: g.lacunarity,
                    gain: g.gain,
                    ..g.moisture
                },
                rules: g.biomes.clone(),
            });
        }
        Recipe {
            columns: g.columns,
            rows: g.rows,
            size,
            seed: g.seed,
            sea: g.sea,
            source,
            steps,
        }
    }
}

/// Makes the field of `g` for a terrain of `size` metres whose samples
/// stand for `height` (`[low, high]` metres). `stage` sees the heights
/// after each stage that ran, by its name ([`Recipe::run`]; first `noise`).
pub fn generate(
    g: &Generate,
    size: [f32; 2],
    height: [f32; 2],
    stage: &mut dyn FnMut(&str, &[f32]),
) -> Generated {
    let source = Source::Noise(NoiseSource {
        height,
        octaves: g.octaves,
        frequency: g.frequency,
        lacunarity: g.lacunarity,
        gain: g.gain,
        warp: g.warp,
        mask: g.mask,
    });
    g.recipe(size, Some(height), source)
        .run(&mut NoStore, stage)
        .expect("a checked terrain's graph")
}

/// Applies the terrain stages to a row-major field in metres. The caller
/// validates dimensions and finite samples; this never normalises the input.
/// A noise source supplies a clipping range; an authored field passes None
/// (terraces then anchor at zero) so erosion can leave its original extrema.
pub fn process(
    g: &Generate,
    size: [f32; 2],
    height: Option<[f32; 2]>,
    h: Vec<f32>,
    stage: &mut dyn FnMut(&str, &[f32]),
) -> Generated {
    assert_eq!(
        h.len(),
        g.columns as usize * g.rows as usize,
        "terrain field dimensions"
    );
    g.recipe(size, height, Source::Heights(h.into()))
        .run(&mut NoStore, stage)
        .expect("a checked terrain's graph")
}

/// Keeps nothing: one evaluation computes every step.
struct NoStore;

impl crate::graph::Store for NoStore {
    fn get(&mut self, _: u64) -> Option<Vec<crate::graph::Layer>> {
        None
    }
    fn put(&mut self, _: u64, _: &[crate::graph::Layer]) {}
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
