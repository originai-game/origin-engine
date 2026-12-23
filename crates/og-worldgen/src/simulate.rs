//! Simulation stages over height fields: fluvial erosion by stream power
//! with lakes and deposition, and thermal erosion by talus slumping. Each
//! is a plain function from fields and parameters to fields, and each also
//! returns its analysis maps (flow accumulation, wear, sediment) as fields.
//!
//! **Drainage.** Fluvial erosion routes its water on the drainage the
//! terrain's flow and water stages solve ([`crate::hydrology`]): one
//! priority flood, D∞ directions and lakes over the whole region it is
//! given, its edge and the sea the outlets, so the channels it cuts are the
//! ones the rivers run in. A tiled terrain's detail level cannot see the
//! whole world: there [`FluvialBlocks`] solves blocks that stand on the
//! world's lattice (`BLOCK` samples apart, `BLEND` samples beyond on every
//! side), blended by a partition of unity whose weight falls to zero at
//! each block's edge, and takes each sample's drainage area from the macro
//! drainage rather than gathering it within the block: a block's edge is
//! no outlet water gathers toward, so no channel is cut along a grid line.
//!
//! **Seams.** A local stage's sample depends on the input within its
//! `reach` samples only, so two regions whose halos cover the reach compute
//! the same interior samples bit for bit, and adjacent tiles share their
//! edge exactly.
//!
//! **Determinism.** Blocks are solved in parallel (og-lanes) and blended
//! in block order; thermal erosion is Jacobi, each sample gathered from
//! its neighbours in a fixed order. Only `+ - * /`, `sqrt` and comparisons
//! are used, so every host and thread count gives the same bits.

use og_core::hash::StableHasher;

use crate::graph::{Context, Layer, Reach, Stage};
use crate::hydrology::{Drainage, NEIGHBOURS, NONE};
use crate::region::{Field, Lattice, Region};

/// Fluvial erosion by the stream-power law, `∂h/∂t = U - K·√A·S`, solved
/// implicitly down the drainage (Braun & Willett 2013, each sample's head
/// shared between its D∞ receivers), water routed across depressions by
/// the priority flood and its lakes ([`crate::hydrology`]), and sediment
/// carried downstream and deposited at `G·Qs/A` (Davy & Lague 2009) or
/// into lakes up to their spill level. Heights never fall below the
/// receivers a sample drains to, so the lowest outlet is the floor, and
/// every metre worn is either deposited or carried out through an outlet
/// (the region's edge and, with a sea level, every sample at or below it).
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
            sea: None,
        }
    }
}

impl Fluvial {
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
        if self.sea.is_some_and(|s| !s.is_finite()) {
            return Err("erosion.sea must be finite".into());
        }
        Ok(())
    }

    pub(crate) fn hash(&self, h: &mut StableHasher) {
        // Every field, so a new one cannot be left out of the key.
        let Fluvial {
            steps,
            erosion,
            deposition,
            uplift,
            diffusion,
            sea,
        } = *self;
        h.write_u32(steps);
        for v in [erosion, deposition, uplift, diffusion] {
            h.write_u32(v.to_bits());
        }
        h.write_u64(sea.map_or(1 << 32, |s| u64::from(s.to_bits())));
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

use og_core::math::smoothstep01 as smoothstep;

// ── fluvial ──────────────────────────────────────────────────────────────

/// Fluvial erosion of `height` ([`Fluvial`]) over the whole region, its
/// edge and the sea the outlets. Returns the eroded heights, wear and
/// sediment, and each sample's drainage area in m² at the last step.
pub fn fluvial(height: &Field<f32>, lattice: &Lattice, p: &Fluvial) -> (Erosion, Field<f32>) {
    let region = height.region;
    let s = solve(
        height.data.clone(),
        region.columns(),
        region.rows(),
        spacing(lattice),
        p,
        None,
    );
    let field = |data| Field { region, data };
    (
        Erosion {
            height: field(s.height),
            wear: field(s.wear),
            sediment: field(s.sediment),
        },
        field(s.area),
    )
}

/// The detail level's blocks: `BLOCK` samples apart on the lattice, each
/// reaching `BLEND` past its own on every side, over which it blends with
/// its neighbour. The drainage area comes from the macro level, so a block
/// only routes its own samples' fall to their receivers and needs no room
/// to gather a catchment: the halo every tile computes is the block and
/// its blend twice over, so the blocks are as small as a blend that hides
/// a block's fixed edge (a quarter block) allows.
const BLOCK: i64 = 128;
const BLEND: i64 = 32;

/// One block along one axis: its lattice origin and its samples
/// `[first, last]` in haloed-grid coordinates (clipped to the region).
#[derive(Clone, Copy)]
struct Span {
    origin: i64,
    first: usize,
    last: usize,
}

/// The blocks along one axis of a region whose haloed grid starts at
/// lattice index `a` and has `len` samples, those that weigh on a sample
/// past its outer `margin`.
fn spans(a: i64, len: usize, margin: i64) -> Vec<Span> {
    let (s, o) = (BLOCK, BLEND);
    let b = a + len as i64 - 1;
    let mut out = Vec::new();
    for k in (a - o).div_euclid(s) - 1..=(b + o).div_euclid(s) + 1 {
        let (lo, hi) = (k * s - o, (k + 1) * s + o);
        let (first, last) = (lo.max(a), hi.min(b));
        // A block weighs only on the samples strictly inside its extent.
        if (a + margin).max(lo + 1) <= (b - margin).min(hi - 1) && last > first {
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
/// first `2·BLEND` samples and falling over its last, so the weights of
/// the blocks over a sample sum to one.
fn weight(span: &Span, x: i64) -> f32 {
    let w = 2.0 * BLEND as f32;
    let up = smoothstep((x - span.origin) as f32 / w);
    let down = smoothstep((x - (span.origin + BLOCK)) as f32 / w);
    up * (1.0 - down)
}

/// Fluvial erosion of `height` over `within`, whose own region reaches
/// [`FluvialBlocks::reach`] past it, on the lattice's blocks, each sample's
/// drainage area `area` (m²) given ([`FluvialBlocks`]), the part of it
/// `cutting` its own ground, and how firmly `hold` keeps it as it is (0 not
/// at all, 1 fixed).
pub fn fluvial_blocks(
    height: &Field<f32>,
    area: &Field<f32>,
    cutting: &Field<f32>,
    hold: &Field<f32>,
    within: Region,
    lattice: &Lattice,
    p: &Fluvial,
) -> (Erosion, Field<f32>) {
    let (cols, rows) = (height.region.columns(), height.region.rows());
    let [a, b] = height.region.index(0, 0);
    let margin = FluvialBlocks::reach() as usize;
    let (xs, zs) = (spans(a, cols, margin as i64), spans(b, rows, margin as i64));
    let blocks: Vec<(Span, Span)> = zs
        .iter()
        .flat_map(|&z| xs.iter().map(move |&x| (x, z)))
        .collect();
    let at = spacing(lattice);
    let solved = og_lanes::map(og_lanes::Site::Worldgen, &blocks, 1, |(x, z)| {
        let (w, h) = (x.last - x.first + 1, z.last - z.first + 1);
        let block = |f: &Field<f32>| {
            let mut out = Vec::with_capacity(w * h);
            for r in z.first..=z.last {
                out.extend_from_slice(&f.data[r * cols + x.first..=r * cols + x.last]);
            }
            out
        };
        let given = Given {
            area: block(area),
            cutting: block(cutting),
            hold: block(hold),
        };
        solve(block(height), w, h, at, p, Some(&given))
    });
    let zero = || Field {
        region: within,
        data: vec![0.0f32; within.len()],
    };
    let across = within.columns();
    let (mut out, mut flow, mut wear, mut sediment) = (zero(), zero(), zero(), zero());
    for ((x, z), s) in blocks.iter().zip(&solved) {
        let w = x.last - x.first + 1;
        let wx: Vec<f32> = (x.first..=x.last)
            .map(|c| weight(x, a + c as i64))
            .collect();
        for r in z.first.max(margin)..=z.last.min(rows - 1 - margin) {
            let wz = weight(z, b + r as i64);
            if wz == 0.0 {
                continue;
            }
            for (k, c) in (x.first..=x.last).enumerate() {
                let wt = wx[k] * wz;
                if wt == 0.0 || c < margin || c >= cols - margin {
                    continue;
                }
                let i = (r - margin) * across + c - margin;
                let j = (r - z.first) * w + k;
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

/// What a block's solve is given per sample ([`fluvial_blocks`]).
struct Given {
    /// Its drainage area (m²): what carries its sediment on.
    area: Vec<f32>,
    /// The part of that area whose water cuts it.
    cutting: Vec<f32>,
    /// The share of each step's change kept off it.
    hold: Vec<f32>,
}

/// The stream-power solve over one grid, its edge and the sea fixed; the
/// drainage area gathered on the grid, or `given`.
fn solve(
    mut h: Vec<f32>,
    cols: usize,
    rows: usize,
    at: [f32; 2],
    p: &Fluvial,
    given: Option<&Given>,
) -> Solved {
    let n = cols * rows;
    let free = |i: usize| given.map_or(1.0, |g| 1.0 - g.hold[i].clamp(0.0, 1.0));
    let sea = p.sea.unwrap_or(f32::NEG_INFINITY);
    let cell = at[0] * at[1];
    let dist = distances(at);
    let outlet: Vec<bool> = (0..n)
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            c == 0 || r == 0 || c == cols - 1 || r == rows - 1 || h[i] <= sea
        })
        .collect();
    // The metres from a sample to each neighbour, by its index offset.
    let length = |i: usize, q: usize| {
        let (dc, dr) = (
            (q % cols) as i32 - (i % cols) as i32,
            (q / cols) as i32 - (i / cols) as i32,
        );
        let k = NEIGHBOURS
            .iter()
            .position(|&o| o == (dc, dr))
            .expect("a receiver is a neighbour");
        dist[k]
    };
    let mut d = Drainage::default();
    let mut area = vec![cell; n];
    let mut wear = vec![0.0f32; n];
    let mut sediment = vec![0.0f32; n];
    let mut worn = vec![0.0f32; n];
    let mut flux = vec![0.0f32; n];
    let mut lakes = LakeFloors::default();
    let mut prev = vec![0.0f32; if p.diffusion > 0.0 { n } else { 0 }];
    let creep = {
        let [cx, cz] = [p.diffusion / (at[0] * at[0]), p.diffusion / (at[1] * at[1])];
        let scale = (0.5 / (cx + cz)).min(1.0);
        [cx * scale, cz * scale]
    };
    for _ in 0..p.steps {
        d.solve(&h, cols, rows, at, &outlet, None);
        match given {
            Some(g) => area.copy_from_slice(&g.area),
            None => {
                for (a, &g) in area.iter_mut().zip(&d.gathered) {
                    *a = g * cell;
                }
            }
        }
        lakes.gather(&d);
        let wet = |i: usize| d.lake[i] != NONE;

        // The implicit stream-power step, receivers first: each receiver's
        // pull `F = K·√A·share / L` toward its base, the receiver or the
        // lake surface over it.
        for &i in &d.order {
            let i = i as usize;
            worn[i] = 0.0;
            if outlet[i] {
                continue;
            }
            let lifted = h[i] + p.uplift * free(i);
            if wet(i) {
                h[i] = lifted;
                continue;
            }
            let [ra, rb] = d.to[i];
            let cutting = given.map_or(area[i], |g| g.cutting[i]);
            let k = p.erosion * cutting.sqrt() * free(i);
            let (mut pull, mut sum) = (0.0f32, 0.0f32);
            for (r, s) in [(ra, d.share[i]), (rb, 1.0 - d.share[i])] {
                if r == NONE || s <= 0.0 {
                    continue;
                }
                let r = r as usize;
                let base = if wet(r) { h[r].max(d.level[r]) } else { h[r] };
                if base < lifted {
                    let f = k * s / length(i, r);
                    pull += f;
                    sum += f * base;
                }
            }
            let next = (lifted + sum) / (1.0 + pull);
            worn[i] = lifted - next;
            h[i] = next;
        }

        // Sediment carried downstream, deposited on the way and in lakes:
        // what reaches a lake runs on to its outlet, which lays it on the
        // lake floor flat (filling each submerged sample on the way would
        // build the deposit along the routes alone, a delta of one-sample
        // fingers with fronts as high as the lake is deep).
        flux.fill(0.0);
        lakes.inflow.fill(0.0);
        for &i in d.order.iter().rev() {
            let i = i as usize;
            let inflow = flux[i];
            if outlet[i] {
                continue;
            }
            let mut out = inflow + worn[i] * cell;
            if wet(i) {
                let l = d.lake[i] as usize;
                lakes.inflow[l] += out;
                if d.outlets[l] as usize != i {
                    wear[i] += worn[i];
                    continue;
                }
                let laid = lakes.fill(l, &d, &mut h, &mut sediment, lakes.inflow[l] / cell) * cell;
                out = (lakes.inflow[l] - laid).max(0.0);
            } else if inflow > 0.0 {
                // Never above a donor, so no new pit opens upstream.
                let top = d
                    .donors(i)
                    .iter()
                    .fold(f32::INFINITY, |m, &j| m.min(h[j as usize]));
                let dep = (p.deposition * inflow / area[i])
                    .min(inflow / cell)
                    .min((top - h[i]).max(0.0))
                    * free(i);
                h[i] += dep;
                sediment[i] += dep;
                out = (out - dep * cell).max(0.0);
            }
            wear[i] += worn[i];
            let [ra, rb] = d.to[i];
            if ra == NONE {
                continue;
            }
            if rb == NONE {
                flux[ra as usize] += out;
            } else {
                flux[ra as usize] += out * d.share[i];
                flux[rb as usize] += out * (1.0 - d.share[i]);
            }
        }

        // Hillslope diffusion, explicit over the four axis neighbours, the
        // grid's edge fixed. It creeps across the waterline too (the sea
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
                let dh = (creep[0] * lap_x + creep[1] * lap_z) * free(i);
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
        match given {
            Some(g) => area.copy_from_slice(&g.area),
            None => area.fill(cell),
        }
    }
    Solved {
        height: h,
        area,
        wear,
        sediment,
    }
}

/// The lakes' samples by lake, and the sediment (m³) reaching each.
#[derive(Default)]
struct LakeFloors {
    members: Vec<u32>,
    /// Where each lake's samples start in `members`, and one past the last.
    first: Vec<u32>,
    inflow: Vec<f32>,
    /// The heights a fill sorts.
    floor: Vec<f32>,
}

impl LakeFloors {
    fn gather(&mut self, d: &Drainage) {
        let k = d.outlets.len();
        self.first.clear();
        self.first.resize(k + 1, 0);
        for &l in &d.lake {
            if l != NONE {
                self.first[l as usize + 1] += 1;
            }
        }
        for l in 0..k {
            self.first[l + 1] += self.first[l];
        }
        self.members.clear();
        self.members.resize(self.first[k] as usize, 0);
        let mut fill: Vec<u32> = self.first[..k].to_vec();
        for (i, &l) in d.lake.iter().enumerate() {
            if l != NONE {
                self.members[fill[l as usize] as usize] = i as u32;
                fill[l as usize] += 1;
            }
        }
        self.inflow.clear();
        self.inflow.resize(k, 0.0);
    }

    /// Lays up to `amount` metres-of-a-sample of sediment on lake `l`'s
    /// floor, the lowest samples first, so the floor rises flat to at most
    /// the lake's surface. Returns what it laid; the rest spills on.
    fn fill(
        &mut self,
        l: usize,
        d: &Drainage,
        h: &mut [f32],
        sediment: &mut [f32],
        amount: f32,
    ) -> f32 {
        let members = &self.members[self.first[l] as usize..self.first[l + 1] as usize];
        let level = d.level[d.outlets[l] as usize];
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
            let t = (amount + below) / (k + 1) as f32;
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

/// [`fluvial_blocks`] as a detail stage: the heights, the macro drainage
/// under them (`gathered`, macro samples of `cell` m² each), the part of it
/// that cuts each sample and its hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluvialBlocks {
    pub fluvial: Fluvial,
    /// A macro sample's area (m²).
    pub cell: f32,
}

impl FluvialBlocks {
    /// The halo in samples a region needs for its interior to match its
    /// neighbours': the farthest a blended block reaches.
    pub fn reach() -> u32 {
        (BLOCK + 2 * BLEND) as u32
    }
}

impl Stage for FluvialBlocks {
    fn kind(&self) -> &'static str {
        "erode.fluvial"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["height", "gathered", "cutting", "hold"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["height", "wear", "sediment", "flow"]
    }
    /// Local, not global: the blocks stand on the lattice, so a tile with
    /// this halo computes its samples as any larger region does.
    fn reach(&self) -> Reach {
        Reach::Local(Self::reach())
    }
    fn params(&self, h: &mut StableHasher) {
        self.fluvial.hash(h);
        h.write_u32(self.cell.to_bits());
    }
    fn run(&self, cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String> {
        self.fluvial.check()?;
        let area = |k: usize| -> Result<Field<f32>, String> {
            let g = inputs[k].f32()?;
            Ok(Field {
                region: g.region,
                data: g.data.iter().map(|&a| a.max(0.0) * self.cell).collect(),
            })
        };
        let (height, hold) = (inputs[0].f32()?, inputs[3].f32()?);
        let (area, cutting) = (area(1)?, area(2)?);
        let (e, flow) = fluvial_blocks(
            height,
            &area,
            &cutting,
            hold,
            cx.region,
            cx.lattice,
            &self.fluvial,
        );
        Ok([e.height, e.wear, e.sediment, flow].map(Layer::F32).into())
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
