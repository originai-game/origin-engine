//! Simulation stages over height fields: fluvial erosion by stream power
//! with lakes and deposition, and thermal erosion by talus slumping. Each
//! is a plain function from fields and parameters to fields, and each also
//! returns its analysis maps (flow accumulation, wear, sediment) as fields.
//!
//! **Seams.** A stage's sample depends on the input within its `reach`
//! samples only, so two regions whose halos cover the reach compute the
//! same interior samples bit for bit, and adjacent tiles share their edge
//! exactly. Fluvial erosion is a global process; it is solved on blocks
//! that stand on the world's lattice (`tile` samples apart, `overlap`
//! samples beyond on every side) and the blocks are blended by a partition
//! of unity whose weight falls to zero at each block's edge, so a block's
//! boundary never shows and no drainage is cut along a grid line.
//!
//! **Determinism.** Blocks are solved in parallel (og-lanes) and blended
//! in block order; thermal erosion is Jacobi, each sample gathered from
//! its neighbours in a fixed order. Only `+ - * /`, `sqrt` and comparisons
//! are used, so every host and thread count gives the same bits.

use og_core::hash::StableHasher;

use crate::graph::{Context, Layer, Reach, Stage};
use crate::region::{Field, Lattice, Region};

/// Fluvial erosion by the stream-power law, `∂h/∂t = U - K·√A·S`, solved
/// implicitly along the drainage tree (Braun & Willett 2013), with water
/// routed across depressions through their lowest pass (the basin graph
/// of Cordonnier et al. 2019) and sediment carried downstream and
/// deposited at `G·Qs/A` (Davy & Lague 2009) or into lakes up to their
/// spill level. Heights never fall below the receiver a sample drains to,
/// so the lowest outlet is the floor, and every metre worn is either
/// deposited or carried out through an outlet (the region's edge and,
/// with a sea level, every sample at or below it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fluvial {
    /// Time steps.
    pub steps: u32,
    /// The erodibility `K·Δt` of one step, per √m: a sample with drainage
    /// area `A` (m²) a distance `L` (m) above its receiver closes the
    /// height between them by `F / (1 + F)` with `F = erosion·√A / L`.
    pub erosion: f32,
    /// Deposition coefficient `G`: a sample keeps `G · Qs / A` metres of
    /// the sediment `Qs` (m³) arriving from upstream (0: none).
    pub deposition: f32,
    /// Uplift in metres per step on every sample that is not an outlet.
    pub uplift: f32,
    /// Hillslope diffusion `Kd·Δt` of one step, in m² (FastScape's
    /// linear creep term): smooths breaks of slope a sample or two wide,
    /// such as where the eroded land meets the fixed sea (0: none).
    pub diffusion: f32,
    /// Lattice samples between the blocks the drainage is solved on.
    pub tile: u32,
    /// Samples each block reaches past its tile on every side, over which
    /// it blends with its neighbour (at most half the tile).
    pub overlap: u32,
    /// Every sample at or below this height is an outlet (the sea).
    pub sea: Option<f32>,
}

impl Default for Fluvial {
    fn default() -> Self {
        Fluvial {
            steps: 60,
            erosion: 1.0e-3,
            deposition: 1.0,
            uplift: 0.0,
            diffusion: 0.02,
            tile: 256,
            overlap: 64,
            sea: None,
        }
    }
}

impl Fluvial {
    /// The halo in samples a region needs for its interior to match its
    /// neighbours': the farthest a blended block reaches.
    pub fn reach(&self) -> u32 {
        self.tile + 2 * self.overlap
    }

    pub fn check(&self) -> Result<(), String> {
        let finite = |k: &str, v: f32, hi: f32| {
            if v.is_finite() && (0.0..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "erosion.{k}: expected a finite number in 0..={hi}, got {v}"
                ))
            }
        };
        if self.steps > 10_000 {
            return Err(format!(
                "erosion.steps: expected 0..=10000, got {}",
                self.steps
            ));
        }
        finite("erosion", self.erosion, 1.0)?;
        finite("deposition", self.deposition, 1.0)?;
        finite("uplift", self.uplift, 1e3)?;
        finite("diffusion", self.diffusion, 1e3)?;
        if !(16..=4096).contains(&self.tile) {
            return Err(format!(
                "erosion.tile: expected 16..=4096, got {}",
                self.tile
            ));
        }
        if self.sea.is_some_and(|s| !s.is_finite()) {
            return Err("erosion.sea must be finite".into());
        }
        if self.overlap < 1 || 2 * self.overlap > self.tile {
            return Err(format!(
                "erosion.overlap: expected 1..={}, got {}",
                self.tile / 2,
                self.overlap
            ));
        }
        Ok(())
    }
}

/// Thermal erosion: where a sample stands above a neighbour by more than
/// its critical slope allows, a share of the excess slumps onto it each
/// iteration (Musgrave et al. 1989), moved at most `rate / 9` of the
/// excess per neighbour so no sample overshoots. Mass moves between
/// samples only; nothing leaves the region.
///
/// Loose ground stands at `talus`. Where [`Strata`] lay hard beds through
/// the ground, a sample whose surface lies in one stands at the strata's
/// `cliff` angle instead, so a hard bed keeps its scarp (and a river's
/// fall over it) while the soft rock under it slumps back: the stepped
/// cliffs of layered rock (Beneš & Forsbach 2001's layered thermal
/// erosion). What slumps onto a sample is scree: [`TALUS_COVER`] metres of
/// it bury the rock beneath, which then stands at `talus` too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thermal {
    /// The angle of repose in degrees.
    pub talus: f32,
    pub iterations: u32,
    /// The share of the excess moved per iteration (0 to 1).
    pub rate: f32,
    /// The bedrock (none by default: every sample loose).
    pub strata: Strata,
}

impl Default for Thermal {
    fn default() -> Self {
        Thermal {
            talus: 35.0,
            iterations: 20,
            rate: 0.5,
            strata: Strata::default(),
        }
    }
}

/// Metres of scree on a sample over which the rock under it stops holding
/// a cliff: what slumps onto the foot of a scarp is loose, and the
/// half-metre rubble of a talus apron hides the bedding below it.
pub const TALUS_COVER: f32 = 0.5;

/// Bedrock laid in beds of `thickness` metres, the upper `hard` share of
/// each a hard bed (sandstone, limestone) over soft rock (shale), the beds
/// tilted `dip` degrees down towards `azimuth`. A point's hardness depends
/// on its place and height alone, so every region and tile reads the same
/// rock and a scarp carries on across their edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strata {
    /// Metres from one bed to the next; 0: no bedrock.
    pub thickness: f32,
    /// The share of each bed that is hard (0 to 1).
    pub hard: f32,
    /// Degrees the beds tilt from level (0 to 60).
    pub dip: f32,
    /// Degrees from +x towards +z of the direction the beds dip down.
    pub azimuth: f32,
    /// The angle in degrees a hard bed's face stands at (talus to 89).
    pub cliff: f32,
}

impl Strata {
    /// Whether it lays any rock.
    pub fn any(&self) -> bool {
        self.thickness > 0.0 && self.hard > 0.0
    }

    /// The hardness (0 soft, 1 hard) of the rock at world `(x, z)` and
    /// height `y`: 1 inside a hard bed, its contacts softened over a tenth
    /// of the bed (or half the hard share, when thinner) so a slope across
    /// one changes its angle over a sample or two, not in one step.
    pub fn hardness(&self, x: f64, z: f64, y: f32) -> f32 {
        if !self.any() {
            return 0.0;
        }
        let (sin, cos) = sin_cos_degrees(self.azimuth);
        let tan = tan_degrees(self.dip.clamp(0.0, 60.0));
        // The bed's height where it passes (x, z): lower down the dip.
        let along = x * f64::from(cos) + z * f64::from(sin);
        let level = (f64::from(y) + f64::from(tan) * along) / f64::from(self.thickness);
        let f = (level - level.floor()) as f32;
        let hard = self.hard.clamp(0.0, 1.0);
        let edge = (0.5 * hard).clamp(1e-3, 0.1);
        smoothstep((f - (1.0 - hard)) / edge + 0.5) * smoothstep((1.0 - f) / edge + 0.5)
    }

    fn check(&self, talus: f32) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        if !ok(self.thickness, 0.0, 1e5)
            || !ok(self.hard, 0.0, 1.0)
            || !ok(self.dip, 0.0, 60.0)
            || !self.azimuth.is_finite()
            || (self.any() && !ok(self.cliff, talus, 89.0))
        {
            return Err(format!(
                "strata: expected a thickness of 0 to 100000 m, a hard share of 0 to 1, a dip of 0 to 60°, a finite azimuth and a cliff of talus ({talus}°) to 89°, got {self:?}"
            ));
        }
        Ok(())
    }

    fn params(&self, h: &mut StableHasher) {
        for v in [
            self.thickness,
            self.hard,
            self.dip,
            self.azimuth,
            self.cliff,
        ] {
            h.write_u32(v.to_bits());
        }
    }
}

impl Thermal {
    /// The halo in samples a region needs for its interior to match its
    /// neighbours': one sample per iteration.
    pub fn reach(&self) -> u32 {
        self.iterations
    }

    pub fn check(&self) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        if self.iterations > 10_000 || !ok(self.talus, 0.0, 89.0) || !ok(self.rate, 0.0, 1.0) {
            return Err(format!(
                "thermal: expected 0 to 10000 iterations, a talus of 0 to 89° and a rate of 0 to 1, got {} iterations, talus {}, rate {}",
                self.iterations, self.talus, self.rate
            ));
        }
        self.strata.check(self.talus)
    }

    /// Hashes every parameter, for the stages that run it.
    pub fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.talus.to_bits());
        h.write_u32(self.iterations);
        h.write_u32(self.rate.to_bits());
        self.strata.params(h);
    }
}

/// An erosion stage's result: the heights and where the ground went.
/// Per sample, `height - input = sediment - wear` (plus the fluvial
/// uplift), so the volume worn and not deposited left the region.
#[derive(Clone, Debug, PartialEq)]
pub struct Erosion {
    pub height: Field<f32>,
    /// Metres of ground each sample lost.
    pub wear: Field<f32>,
    /// Metres of material deposited on each sample.
    pub sediment: Field<f32>,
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

/// Samples per parallel task for the per-sample passes.
const GRAIN: usize = 16 * 1024;

fn distances(spacing: [f32; 2]) -> [f32; 8] {
    NEIGHBOURS.map(|(dc, dr)| {
        let (x, z) = (dc as f32 * spacing[0], dr as f32 * spacing[1]);
        (x * x + z * z).sqrt()
    })
}

fn spacing(lattice: &Lattice) -> [f32; 2] {
    [lattice.spacing[0] as f32, lattice.spacing[1] as f32]
}

/// Orders f32 as their values.
fn key(f: f32) -> u32 {
    let b = f.to_bits();
    if b >> 31 == 1 { !b } else { b | 0x8000_0000 }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ── fluvial ──────────────────────────────────────────────────────────────

/// One block of the fluvial solve along one axis: lattice index `k`, its
/// samples `[first, last]` in haloed-grid coordinates (clipped to the
/// region).
#[derive(Clone, Copy)]
struct Span {
    origin: i64,
    first: usize,
    last: usize,
}

/// The blocks along one axis of a region whose haloed grid starts at
/// lattice index `a` and has `len` samples.
fn spans(a: i64, len: usize, p: &Fluvial) -> Vec<Span> {
    let (s, o) = (i64::from(p.tile), i64::from(p.overlap));
    let b = a + len as i64 - 1;
    let mut out = Vec::new();
    for k in (a - o).div_euclid(s) - 1..=(b + o).div_euclid(s) + 1 {
        let (lo, hi) = (k * s - o, (k + 1) * s + o);
        let (first, last) = (lo.max(a), hi.min(b));
        // A block with no sample strictly inside its extent weighs nothing.
        if first.max(lo + 1) <= last.min(hi - 1) && last > first {
            out.push(Span {
                origin: lo,
                first: (first - a) as usize,
                last: (last - a) as usize,
            });
        }
    }
    out
}

/// A block's weight along one axis at lattice index `x`: rising over its
/// first `2·overlap` samples and falling over its last, so the weights of
/// the blocks over a sample sum to one.
fn weight(span: &Span, x: i64, p: &Fluvial) -> f32 {
    let (s, w) = (i64::from(p.tile), 2.0 * p.overlap as f32);
    let up = smoothstep((x - span.origin) as f32 / w);
    let down = smoothstep((x - (span.origin + s)) as f32 / w);
    up * (1.0 - down)
}

/// Fluvial erosion of `height` ([`Fluvial`]). Returns the eroded heights, wear and sediment,
/// and the flow accumulation: each sample's drainage area in m² at the
/// last step.
pub fn fluvial(height: &Field<f32>, lattice: &Lattice, p: &Fluvial) -> (Erosion, Field<f32>) {
    let region = height.region;
    let (cols, rows) = (region.columns(), region.rows());
    let [a, b] = region.index(0, 0);
    let (xs, zs) = (spans(a, cols, p), spans(b, rows, p));
    let blocks: Vec<(Span, Span)> = zs
        .iter()
        .flat_map(|&z| xs.iter().map(move |&x| (x, z)))
        .collect();
    let at = spacing(lattice);
    let sea = p.sea.unwrap_or(f32::NEG_INFINITY);
    let solved = og_lanes::map(og_lanes::Site::Worldgen, &blocks, 1, |(x, z)| {
        let (w, h) = (x.last - x.first + 1, z.last - z.first + 1);
        let mut data = Vec::with_capacity(w * h);
        for r in z.first..=z.last {
            data.extend_from_slice(&height.data[r * cols + x.first..=r * cols + x.last]);
        }
        solve(data, w, h, at, sea, p)
    });
    let zero = || Field {
        region,
        data: vec![0.0f32; region.len()],
    };
    let (mut out, mut flow, mut wear, mut sediment) = (zero(), zero(), zero(), zero());
    for ((x, z), s) in blocks.iter().zip(&solved) {
        let w = x.last - x.first + 1;
        let wx: Vec<f32> = (x.first..=x.last)
            .map(|c| weight(x, a + c as i64, p))
            .collect();
        for r in z.first..=z.last {
            let wz = weight(z, b + r as i64, p);
            if wz == 0.0 {
                continue;
            }
            for (k, c) in (x.first..=x.last).enumerate() {
                let wt = wx[k] * wz;
                if wt == 0.0 {
                    continue;
                }
                let (i, j) = (r * cols + c, (r - z.first) * w + k);
                out.data[i] += wt * s.height[j];
                flow.data[i] += wt * s.area[j];
                wear.data[i] += wt * s.wear[j];
                sediment.data[i] += wt * s.sediment[j];
            }
        }
    }
    (
        Erosion {
            height: out,
            wear,
            sediment,
        },
        flow,
    )
}

struct Solved {
    height: Vec<f32>,
    area: Vec<f32>,
    wear: Vec<f32>,
    sediment: Vec<f32>,
}

/// The drainage forest: each sample's receiver, its donors and the
/// samples from the outlets upstream (every sample after its receiver).
struct Drainage {
    rcv: Vec<u32>,
    len: Vec<f32>,
    start: Vec<u32>,
    donors: Vec<u32>,
    stack: Vec<u32>,
    cursor: Vec<u32>,
}

impl Drainage {
    fn new(n: usize) -> Drainage {
        Drainage {
            rcv: vec![0; n],
            len: vec![0.0; n],
            start: vec![0; n + 1],
            donors: vec![0; n],
            stack: Vec::with_capacity(n),
            cursor: vec![0; n],
        }
    }

    fn donors_of(&self, i: usize) -> &[u32] {
        &self.donors[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Each sample's donors from `rcv`, in index order.
    fn link(&mut self) {
        let n = self.rcv.len();
        self.start.fill(0);
        for (i, &r) in self.rcv.iter().enumerate() {
            if r as usize != i {
                self.start[r as usize + 1] += 1;
            }
        }
        for i in 0..n {
            self.start[i + 1] += self.start[i];
        }
        self.cursor.copy_from_slice(&self.start[..n]);
        for (i, &r) in self.rcv.iter().enumerate() {
            if r as usize != i {
                let c = &mut self.cursor[r as usize];
                self.donors[*c as usize] = i as u32;
                *c += 1;
            }
        }
    }

    /// The stack from the donors: the roots in index order, then each
    /// sample's donors, breadth first.
    fn order(&mut self) {
        let n = self.rcv.len();
        self.stack.clear();
        self.stack
            .extend((0..n as u32).filter(|&i| self.rcv[i as usize] == i));
        let mut j = 0;
        while j < self.stack.len() {
            let i = self.stack[j] as usize;
            let (s, e) = (self.start[i] as usize, self.start[i + 1] as usize);
            self.stack.extend_from_slice(&self.donors[s..e]);
            j += 1;
        }
    }
}

/// The stream-power solve on one block, its edge and the sea fixed.
fn solve(mut h: Vec<f32>, cols: usize, rows: usize, at: [f32; 2], sea: f32, p: &Fluvial) -> Solved {
    let n = cols * rows;
    let dist = distances(at);
    let inv = dist.map(|d| 1.0 / d);
    let cell = at[0] * at[1];
    let outlet: Vec<bool> = (0..n)
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            c == 0 || r == 0 || c == cols - 1 || r == rows - 1 || h[i] <= sea
        })
        .collect();
    let mut d = Drainage::new(n);
    let mut area = vec![cell; n];
    let mut wear = vec![0.0f32; n];
    let mut sediment = vec![0.0f32; n];
    let mut worn = vec![0.0f32; n];
    let mut flux = vec![0.0f32; n];
    let mut water = vec![f32::NEG_INFINITY; n];
    let mut lakes = Lakes::new(n);
    let mut pits = Vec::new();
    let mut prev = vec![0.0f32; if p.diffusion > 0.0 { n } else { 0 }];
    let creep = {
        let [cx, cz] = [p.diffusion / (at[0] * at[0]), p.diffusion / (at[1] * at[1])];
        let scale = (0.5 / (cx + cz)).min(1.0);
        [cx * scale, cz * scale]
    };
    let mut surface = vec![0.0f32; n];
    let mut order = vec![0u64; n];
    let mut share = [0.0f32; 8];
    // Quinn's contour lengths (half a cell across, a quarter of the
    // diagonal) over the distance, the weight per metre of fall.
    let spread: [f32; 8] = std::array::from_fn(|k| {
        let (dc, dr) = NEIGHBOURS[k];
        let across = if dc != 0 && dr != 0 { 0.353_553_4 } else { 0.5 };
        across * inv[k]
    });
    for _ in 0..p.steps {
        // Receivers: the steepest descent; a sample with none is a pit.
        pits.clear();
        for i in 0..n {
            d.rcv[i] = i as u32;
            if outlet[i] {
                continue;
            }
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            let mut best = 0.0f32;
            for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
                let q = (r + dr) as usize * cols + (c + dc) as usize;
                let drop = (h[i] - h[q]) * inv[k];
                if drop > best {
                    best = drop;
                    d.rcv[i] = q as u32;
                    d.len[i] = dist[k];
                }
            }
            if d.rcv[i] as usize == i {
                pits.push(i as u32);
            }
        }
        d.link();
        lakes.route(&h, cols, at, &pits, &mut d, &mut water);
        if !pits.is_empty() {
            d.link();
        }
        d.order();

        // Drainage area by multiple flow directions (Quinn et al. 1991):
        // each sample above the water passes its area to every lower
        // neighbour in proportion to slope times contour length, so flow
        // on an even slope spreads and gathers only where the ground
        // converges; a sample under a lake, or with no lower neighbour,
        // passes it down the drainage tree. Samples go from the highest
        // water-filled surface down, a tie donor first (later in the
        // stack), so every sample is done before any it passes area to.
        for (j, &i) in d.stack.iter().enumerate() {
            let i = i as usize;
            surface[i] = h[i].max(water[i]);
            order[j] = (u64::from(key(surface[i])) << 32) | j as u64;
        }
        order.sort_unstable_by(|a, b| b.cmp(a));
        area.fill(cell);
        for &o in &order {
            let i = d.stack[(o & 0xffff_ffff) as usize] as usize;
            if outlet[i] {
                continue;
            }
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            let mut total = 0.0f32;
            if h[i] >= water[i] {
                for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
                    let q = (r + dr) as usize * cols + (c + dc) as usize;
                    let fall = surface[i] - surface[q];
                    if fall > 0.0 {
                        share[k] = fall * spread[k];
                        total += share[k];
                    } else {
                        share[k] = 0.0;
                    }
                }
            }
            if total > 0.0 {
                let a = area[i] / total;
                for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
                    if share[k] > 0.0 {
                        area[(r + dr) as usize * cols + (c + dc) as usize] += a * share[k];
                    }
                }
            } else {
                let rcv = d.rcv[i] as usize;
                if rcv != i {
                    area[rcv] += area[i];
                }
            }
        }

        // The implicit stream-power step, receivers first.
        for &i in &d.stack {
            let i = i as usize;
            worn[i] = 0.0;
            if outlet[i] {
                continue;
            }
            let lifted = h[i] + p.uplift;
            // A river's base is its receiver, or the surface of the lake
            // the receiver lies under.
            let r = d.rcv[i] as usize;
            let below = h[r].max(water[r]);
            let next = if h[i] < water[i] || below >= lifted {
                lifted
            } else {
                let f = p.erosion * area[i].sqrt() / d.len[i];
                (lifted + f * below) / (1.0 + f)
            };
            worn[i] = lifted - next;
            h[i] = next;
        }

        // Sediment carried downstream, deposited on the way and in lakes.
        // Under a lake it runs on to the lake's pit, which fills the lake
        // floor flat (Lakes::fill); filling each submerged sample on the
        // way to the water's surface would build the deposit along the
        // receiver chains alone, a delta of one-sample fingers with fronts
        // as high as the lake is deep.
        flux.fill(0.0);
        for &i in d.stack.iter().rev() {
            let i = i as usize;
            let inflow = flux[i];
            if outlet[i] {
                continue;
            }
            // Metres kept on this sample, and m³ kept on its lake's floor.
            let (mut dep, mut lake) = (0.0f32, 0.0f32);
            if inflow > 0.0 {
                if let Some(b) = lakes.pit_basin(i, &pits) {
                    lake = lakes.fill(b, &mut h, &mut sediment, inflow / cell) * cell;
                } else if h[i] >= water[i] {
                    // Never above a donor, so no new pit opens upstream.
                    let top = d
                        .donors_of(i)
                        .iter()
                        .fold(f32::INFINITY, |m, &j| m.min(h[j as usize]));
                    dep = (p.deposition * inflow / area[i])
                        .min(inflow / cell)
                        .min((top - h[i]).max(0.0));
                }
            }
            h[i] += dep;
            sediment[i] += dep;
            wear[i] += worn[i];
            flux[d.rcv[i] as usize] += (inflow + (worn[i] - dep) * cell - lake).max(0.0);
        }

        // Hillslope diffusion, explicit over the four axis neighbours, the
        // block's edge fixed. It creeps across the waterline too (the sea
        // floor is not fixed for it), so the break of slope where the
        // lowered land meets the sea smooths on both sides. Its weights are
        // clamped to sum to at most one, so each new height is a convex
        // combination of old ones (stable, never below the lowest sample).
        if p.diffusion > 0.0 {
            prev.copy_from_slice(&h);
            for i in 0..n {
                let (c, r) = (i % cols, i / cols);
                if c == 0 || r == 0 || c == cols - 1 || r == rows - 1 {
                    continue;
                }
                let lap_x = prev[i - 1] + prev[i + 1] - 2.0 * prev[i];
                let lap_z = prev[i - cols] + prev[i + cols] - 2.0 * prev[i];
                let dh = creep[0] * lap_x + creep[1] * lap_z;
                h[i] += dh;
                if dh < 0.0 {
                    wear[i] -= dh;
                } else {
                    sediment[i] += dh;
                }
            }
        }
    }
    if p.steps == 0 {
        area.fill(cell);
    }
    Solved {
        height: h,
        area,
        wear,
        sediment,
    }
}

/// Routes water out of pits: each pit's basin drains through the lowest
/// pass on its edge into the basin that leads, pass by pass, to an outlet
/// (a minimum spanning tree over the basins, Kruskal's in a fixed order,
/// as Cordonnier et al. 2019). Samples of a basin below its spill level
/// are under its lake. Only the pits' basins are visited.
struct Lakes {
    /// Each sample's pit basin, or [`Lakes::DRAINED`].
    basin: Vec<u32>,
    /// The samples of the pits' basins, by basin.
    members: Vec<u32>,
    /// Where each basin's samples start in `members`, and one past the last.
    first: Vec<u32>,
    /// The heights a fill sorts.
    floor: Vec<f32>,
    edges: Vec<(u32, u32, u32)>,
    parent: Vec<u32>,
    tree: Vec<(u32, u32, u32, u32, f32)>,
    adjacency: Vec<u32>,
    start: Vec<u32>,
    level: Vec<f32>,
    queue: Vec<u32>,
}

impl Lakes {
    /// The basin of every sample that drains to an outlet.
    const DRAINED: u32 = u32::MAX;

    fn new(n: usize) -> Lakes {
        Lakes {
            basin: vec![Self::DRAINED; n],
            members: Vec::new(),
            first: Vec::new(),
            floor: Vec::new(),
            edges: Vec::new(),
            parent: Vec::new(),
            tree: Vec::new(),
            adjacency: Vec::new(),
            start: Vec::new(),
            level: Vec::new(),
            queue: Vec::new(),
        }
    }

    fn find(parent: &mut [u32], mut x: u32) -> u32 {
        while parent[x as usize] != x {
            let up = parent[parent[x as usize] as usize];
            parent[x as usize] = up;
            x = up;
        }
        x
    }

    /// Reroutes each pit in `pits` (with `d`'s donors linked) and sets
    /// `water` to the spill level under every lake, minus infinity
    /// elsewhere.
    fn route(
        &mut self,
        h: &[f32],
        cols: usize,
        at: [f32; 2],
        pits: &[u32],
        d: &mut Drainage,
        water: &mut [f32],
    ) {
        // The last step's lakes are dry until found again.
        for &i in &self.members {
            self.basin[i as usize] = Self::DRAINED;
            water[i as usize] = f32::NEG_INFINITY;
        }
        self.members.clear();
        if pits.is_empty() {
            return;
        }
        let np = pits.len();
        self.first.clear();
        for (b, &p) in pits.iter().enumerate() {
            let first = self.members.len();
            self.first.push(first as u32);
            self.members.push(p);
            let mut j = first;
            while j < self.members.len() {
                let i = self.members[j] as usize;
                self.basin[i] = b as u32;
                self.members.extend_from_slice(d.donors_of(i));
                j += 1;
            }
        }
        self.first.push(self.members.len() as u32);

        // Every link out of a pit's basin, by its pass height (the higher
        // of its two samples), once: a link between two pits' basins from
        // its lower sample. A pit's basin is inside the block's edge, so
        // all eight neighbours of its samples exist.
        self.edges.clear();
        for &i in &self.members {
            let i = i as usize;
            let a = self.basin[i];
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            for &(dc, dr) in &NEIGHBOURS {
                let q = (r + dr) as usize * cols + (c + dc) as usize;
                let b = self.basin[q];
                if a != b && (b == Self::DRAINED || i < q) {
                    self.edges.push((key(h[i].max(h[q])), i as u32, q as u32));
                }
            }
        }
        self.edges.sort_unstable();

        // Kruskal's, every drained sample in one basin, `np`.
        let root = np as u32;
        let id = |b: u32| if b == Self::DRAINED { root } else { b };
        self.parent.clear();
        self.parent.extend(0..=root);
        self.tree.clear();
        for &(_, i, q) in &self.edges {
            let (a, b) = (self.basin[i as usize], id(self.basin[q as usize]));
            let (ra, rb) = (
                Self::find(&mut self.parent, a),
                Self::find(&mut self.parent, b),
            );
            if ra != rb {
                self.parent[ra.max(rb) as usize] = ra.min(rb);
                self.tree
                    .push((a, b, i, q, h[i as usize].max(h[q as usize])));
            }
        }

        // Orient the tree from the drained basin: a pit drains to the
        // pass's sample in the basin downstream of it.
        self.start.clear();
        self.start.resize(np + 2, 0);
        for &(a, b, ..) in &self.tree {
            self.start[a as usize + 1] += 1;
            self.start[b as usize + 1] += 1;
        }
        for k in 0..=np {
            self.start[k + 1] += self.start[k];
        }
        self.adjacency.resize(2 * self.tree.len(), 0);
        let mut fill: Vec<u32> = self.start[..=np].to_vec();
        for (t, &(a, b, ..)) in self.tree.iter().enumerate() {
            for x in [a, b] {
                self.adjacency[fill[x as usize] as usize] = t as u32;
                fill[x as usize] += 1;
            }
        }
        self.level.clear();
        self.level.resize(np + 1, f32::NAN);
        self.level[np] = f32::NEG_INFINITY;
        self.queue.clear();
        self.queue.push(root);
        let mut j = 0;
        while j < self.queue.len() {
            let up = self.queue[j];
            j += 1;
            let (s, e) = (
                self.start[up as usize] as usize,
                self.start[up as usize + 1] as usize,
            );
            for k in s..e {
                let (a, b, i, q, pass) = self.tree[self.adjacency[k] as usize];
                // The pass's sample in the basin downstream is the one on
                // `up`'s side: i is in a, q in b.
                let (pit, below) = if a == up { (b, i) } else { (a, q) };
                if !self.level[pit as usize].is_nan() {
                    continue;
                }
                self.level[pit as usize] = pass.max(self.level[up as usize]);
                let base = pits[pit as usize] as usize;
                let below = below as usize;
                let (dx, dz) = (
                    ((below % cols) as f32 - (base % cols) as f32) * at[0],
                    ((below / cols) as f32 - (base / cols) as f32) * at[1],
                );
                d.rcv[base] = below as u32;
                d.len[base] = (dx * dx + dz * dz).sqrt();
                self.queue.push(pit);
            }
        }
        for &i in &self.members {
            water[i as usize] = self.level[self.basin[i as usize] as usize];
        }
    }

    /// The basin whose pit `i` is, if it is one.
    fn pit_basin(&self, i: usize, pits: &[u32]) -> Option<usize> {
        let b = self.basin[i];
        (b != Self::DRAINED && pits[b as usize] as usize == i).then_some(b as usize)
    }

    /// Lays up to `amount` metres-of-a-sample of sediment on basin `b`'s
    /// lake floor, the lowest samples first, so the floor rises flat to at
    /// most the lake's surface. Returns what it laid; the rest spills on.
    fn fill(&mut self, b: usize, h: &mut [f32], sediment: &mut [f32], amount: f32) -> f32 {
        let level = self.level[b];
        if !level.is_finite() {
            return 0.0;
        }
        let members = &self.members[self.first[b] as usize..self.first[b + 1] as usize];
        self.floor.clear();
        self.floor.extend(
            members
                .iter()
                .map(|&i| h[i as usize])
                .filter(|&y| y < level),
        );
        self.floor.sort_unstable_by(f32::total_cmp);
        // The flat top: raise the k lowest samples together until the
        // amount is spent or the next sample (or the surface) is reached.
        let (mut top, mut below) = (level, 0.0f32);
        for (k, &y) in self.floor.iter().enumerate() {
            let next = self.floor.get(k + 1).copied().unwrap_or(level);
            below += y;
            let n = (k + 1) as f32;
            let t = (amount + below) / n;
            if t <= next {
                top = t;
                break;
            }
        }
        let mut laid = 0.0f32;
        for &i in members {
            let i = i as usize;
            if h[i] < top {
                laid += top - h[i];
                sediment[i] += top - h[i];
                h[i] = top;
            }
        }
        laid
    }
}

/// `layer` (over `region` grown by `halo`) over `region`.
fn crop(f: Field<f32>, region: Region, halo: u32) -> Layer {
    let h = halo as usize;
    Layer::F32(Field::from_fn(region, |c, r| f.at(c + h, r + h)))
}

impl Stage for Fluvial {
    fn kind(&self) -> &'static str {
        "erode.fluvial"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["height", "wear", "sediment", "flow"]
    }
    /// Local, not global: the blocks stand on the lattice, so a tile with
    /// this halo computes its samples as any larger region does.
    fn reach(&self) -> Reach {
        Reach::Local(Fluvial::reach(self))
    }
    fn params(&self, h: &mut StableHasher) {
        for v in [self.steps, self.tile, self.overlap] {
            h.write_u32(v);
        }
        for v in [self.erosion, self.deposition, self.uplift, self.diffusion] {
            h.write_u32(v.to_bits());
        }
        h.write_u64(self.sea.map_or(1 << 32, |s| u64::from(s.to_bits())));
    }
    fn run(&self, cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String> {
        self.check()?;
        let (e, flow) = fluvial(inputs[0].f32()?, cx.lattice, self);
        let r = Fluvial::reach(self);
        Ok([e.height, e.wear, e.sediment, flow]
            .map(|f| crop(f, cx.region, r))
            .into())
    }
}

// ── thermal ──────────────────────────────────────────────────────────────

/// Metres of scree a thermal erosion left on each sample: what slumped onto
/// it and stayed (its sediment less its wear, 0 where it lost ground).
pub fn scree(e: &Erosion) -> Field<f32> {
    Field {
        region: e.height.region,
        data: e
            .sediment
            .data
            .iter()
            .zip(&e.wear.data)
            .map(|(s, w)| (s - w).max(0.0))
            .collect(),
    }
}

/// sin and cos of `degrees` by their series, the angle first brought
/// into -180..180 (only `+ - * /`, so every host gives the same bits).
fn sin_cos_degrees(degrees: f32) -> (f32, f32) {
    let d = degrees - 360.0 * (degrees / 360.0 + 0.5).floor();
    let x = d * (std::f32::consts::PI / 180.0);
    let x2 = x * x;
    let (mut sin, mut cos, mut ts, mut tc) = (0.0f32, 0.0f32, x, 1.0f32);
    for k in 0..12u32 {
        let (a, b) = ((2 * k + 2) as f32, (2 * k + 3) as f32);
        let (c, d) = ((2 * k + 1) as f32, (2 * k + 2) as f32);
        sin += ts;
        cos += tc;
        ts = -ts * x2 / (a * b);
        tc = -tc * x2 / (c * d);
    }
    (sin, cos)
}

/// tan of `degrees` (0 to 89).
fn tan_degrees(degrees: f32) -> f32 {
    let (sin, cos) = sin_cos_degrees(degrees);
    sin / cos
}

impl Stage for Thermal {
    fn kind(&self) -> &'static str {
        "erode.thermal"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["height", "wear", "sediment", "scree"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(Thermal::reach(self))
    }
    fn params(&self, h: &mut StableHasher) {
        Thermal::params(self, h);
    }
    fn run(&self, cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String> {
        self.check()?;
        let e = thermal(inputs[0].f32()?, cx.lattice, self);
        let r = Thermal::reach(self);
        let s = scree(&e);
        Ok([e.height, e.wear, e.sediment, s]
            .map(|f| crop(f, cx.region, r))
            .into())
    }
}

/// Thermal erosion of `height` ([`Thermal`]). Where its `sediment` exceeds
/// its `wear` ([`scree`]) lies the scree it laid: the talus aprons at the
/// feet of slopes and cliffs.
pub fn thermal(height: &Field<f32>, lattice: &Lattice, p: &Thermal) -> Erosion {
    let region: Region = height.region;
    let (cols, rows) = (region.columns(), region.rows());
    let n = region.len();
    let mut h = height.data.clone();
    let mut wear = vec![0.0f32; n];
    let mut sediment = vec![0.0f32; n];
    let rate = p.rate.clamp(0.0, 1.0);
    if p.iterations > 0 && rate > 0.0 {
        let tan = tan_degrees(p.talus.clamp(0.0, 89.0));
        let cliff = if p.strata.any() {
            tan_degrees(p.strata.cliff.clamp(p.talus.clamp(0.0, 89.0), 89.0))
        } else {
            tan
        };
        let dist = distances(spacing(lattice));
        let share = rate * (1.0 / 9.0);
        let mut moved = vec![(0.0f32, 0.0f32); n];
        let mut critical = vec![tan; n];
        for _ in 0..p.iterations {
            if p.strata.any() {
                // Each sample's critical slope from the rock at its surface,
                // buried by the scree laid on it so far.
                let (cur, laid, worn) = (&h, &sediment, &wear);
                og_lanes::for_each_indexed(
                    og_lanes::Site::Worldgen,
                    &mut critical,
                    GRAIN,
                    |i, t| {
                        let [x, z] = lattice.position(region.index(i % cols, i / cols));
                        let bare = 1.0 - smoothstep((laid[i] - worn[i]) / TALUS_COVER);
                        let hard = p.strata.hardness(x, z, cur[i]) * bare;
                        *t = tan + (cliff - tan) * hard;
                    },
                );
            }
            let (cur, crit) = (&h, &critical);
            // Each sample gathers what it gives and receives, the flux of a
            // link computed by the same expression on both of its sides:
            // the giving sample's critical slope.
            og_lanes::for_each_indexed(og_lanes::Site::Worldgen, &mut moved, GRAIN, |i, m| {
                let (c, r) = ((i % cols) as i32, (i / cols) as i32);
                let (mut out, mut inflow) = (0.0f32, 0.0f32);
                for (k, &(dc, dr)) in NEIGHBOURS.iter().enumerate() {
                    let (qc, qr) = (c + dc, r + dr);
                    if qc < 0 || qr < 0 || qc >= cols as i32 || qr >= rows as i32 {
                        continue;
                    }
                    let q = qr as usize * cols + qc as usize;
                    let give = cur[i] - cur[q] - crit[i] * dist[k];
                    if give > 0.0 {
                        out += give * share;
                    }
                    let take = cur[q] - cur[i] - crit[q] * dist[k];
                    if take > 0.0 {
                        inflow += take * share;
                    }
                }
                *m = (out, inflow);
            });
            for (i, &(out, inflow)) in moved.iter().enumerate() {
                h[i] = h[i] - out + inflow;
                wear[i] += out;
                sediment[i] += inflow;
            }
        }
    }
    let field = |data| Field { region, data };
    Erosion {
        height: field(h),
        wear: field(wear),
        sediment: field(sediment),
    }
}
