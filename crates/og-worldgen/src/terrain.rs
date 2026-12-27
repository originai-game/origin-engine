//! Procedural terrain heightfield and material control-map generator:
//! fractal Perlin noise with domain warp, island or ridge mask, fluvial
//! and thermal erosion ([`crate::simulate`]), terraces, a sea level with its shore flattened, lakes
//! and rivers where the water gathers ([`water`]), and material rules writing the control map.
//!
//! **Determinism.** Every step uses only IEEE-exact arithmetic (`+`, `-`,
//! `*`, `/`, `sqrt`, `floor`, `min`, `max`, comparisons) and integer
//! hashes — no platform `libm` calls, no hash-map iteration order, and
//! threads only where their order cannot show. The same inputs make the
//! same heightfield bit for bit on every host.

use og_core::noise::{Fbm, NoiseKind, perlin2};
use og_render_data::terrain::MAX_TERRAIN_LAYERS;

use crate::region::{Field, Lattice};

mod constraints;
mod recipe;
mod water;
pub use crate::road::Roads;
mod tiled;
pub use constraints::Channel;
pub(crate) use recipe::spurs;
pub use recipe::{Edge, Gullies, Outputs, Recipe, Source, Step};
pub use tiled::{Detail, DetailBreakup, DetailNoise, DetailStep, Ground, Macro, Tile, Tiled};
pub use water::{Bank, Lake, Reach, RiverPoint, Water, Waters, is_fall};

/// Extracted 3D surface mesh produced by a [`Step::Volumes`] stage (caves,
/// tunnels, overhangs, arches), in terrain-centred metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VolumeMesh {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// Axis-aligned volume envelope in terrain-centred metres for `og.WorldSemantics`
/// persistence and scatter/NavMesh exclusion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VolumeEnvelope {
    /// `0` = tunnel, `1` = cave, `2` = arch.
    pub kind: u32,
    pub min: [f64; 3],
    pub max: [f64; 3],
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

/// A field a material rule's band reads, each made from the heights as
/// the materials step finds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Input {
    /// Metres above the terrain's origin.
    Height,
    /// Degrees from level, 0 to 90.
    Slope,
    /// Metres the ground stands above the mean of the square
    /// [`Materials::convexity`] metres wide around it: positive on crests
    /// and ridges, negative in hollows, gullies and at the foot of a cliff.
    Convexity,
    /// The topographic wetness index `ln(a / tan β)` over the latest flow
    /// ([`crate::analyse::wetness`]): high in wet hollows and valley floors.
    Wetness,
    /// The moisture field ([`Moisture`]), 0 to 1.
    Moisture,
    /// The upslope area draining through the sample, in m².
    Flow,
    /// The cosine between the ground's normal and [`Materials::exposure`].
    Exposure,
    /// World-space fractal noise in -1..1 ([`Materials::breakup`]).
    Noise,
    /// Metres to the nearest water: the rivers, lakes and sea of the water
    /// stage before the materials (1e6 everywhere without one), so banks
    /// and shores take wet ground.
    Water,
    /// Metres of scree the latest thermal step laid on the sample
    /// ([`crate::simulate::scree`]): the talus aprons under cliffs.
    Talus,
    Ridge,
    Drainage,
    /// How much of the sample the latest slopes step left bare rock, and on
    /// its scree how coarse it lies (0 to 1, [`crate::steep::Made`]).
    Rock,
    Rubble,
    /// Metres past the edge of the nearest road of the roads stages before
    /// the materials ([`crate::pavement::Pavement::beside`]): 0 on it, 16 at
    /// the most.
    Road,
}

impl Input {
    /// Every input, in the order their breakup noises are seeded.
    pub const ALL: [Input; 15] = [
        Input::Height,
        Input::Slope,
        Input::Convexity,
        Input::Wetness,
        Input::Moisture,
        Input::Flow,
        Input::Exposure,
        Input::Noise,
        Input::Water,
        Input::Talus,
        Input::Ridge,
        Input::Drainage,
        Input::Rock,
        Input::Rubble,
        Input::Road,
    ];

    fn index(self) -> usize {
        Input::ALL.iter().position(|&i| i == self).unwrap_or(0)
    }

    /// Whether it reads the latest flow step.
    pub fn reads_flow(self) -> bool {
        matches!(self, Input::Wetness | Input::Moisture | Input::Flow)
    }
}

/// One condition of a material rule: `input` inside `range`, fading to
/// nothing over `fade` beyond each end, after the input's own breakup
/// noise times `breakup` (in the input's unit) is added to it, so the
/// edge wanders instead of following the field's contour. Every band of
/// one input shares that input's noise: two rules meeting at the same
/// value of it move together, with no gap or overlap between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub input: Input,
    pub range: [f32; 2],
    pub fade: f32,
    pub breakup: f32,
}

/// A rule painting layer `layer` with `weight` times every band.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialRule {
    pub layer: u32,
    pub weight: f32,
    pub bands: Vec<Band>,
}

/// The breakup noise: fbm of `octaves` with features `wavelength` metres
/// across, in world space (a sample's value depends on its position
/// alone).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakup {
    pub wavelength: f32,
    pub octaves: u32,
}

/// The material map: each rule's share of the rules that reach a sample
/// ([`crate::classify::biomes`]'s normalisation), summed on its layer's
/// channel of the control map.
#[derive(Clone, Debug, PartialEq)]
pub struct Materials {
    pub moisture: Moisture,
    /// Metres across the square [`Input::Convexity`] averages over.
    pub convexity: f32,
    /// The direction [`Input::Exposure`] measures against (y up).
    pub exposure: [f32; 3],
    pub breakup: Breakup,
    pub rules: Vec<MaterialRule>,
}

impl Materials {
    /// Whether any band reads `input`.
    pub fn reads(&self, input: Input) -> bool {
        self.rules
            .iter()
            .flat_map(|r| &r.bands)
            .any(|b| b.input == input)
    }

    /// Whether any band reads the latest flow.
    pub fn reads_flow(&self) -> bool {
        Input::ALL.iter().any(|&i| i.reads_flow() && self.reads(i))
    }

    fn reads_gullies(&self) -> bool {
        self.reads(Input::Ridge) || self.reads(Input::Drainage)
    }
}

/// A generated heightfield and optional material control map.
#[derive(Clone, Debug)]
pub struct Generated {
    /// Metres above the origin, row-major from -z to +z and -x to +x.
    pub heights: Vec<f32>,
    /// The materials' control map (`columns` × `rows` RGBA8 per page of
    /// four layers, enough pages for the highest layer a rule paints), with
    /// a materials step.
    pub control: Option<Vec<u8>>,
    /// The rivers' length in metres along their centrelines.
    pub river_length: f32,
    /// The latest water stage's rivers and lakes.
    pub water: Option<Waters>,
    /// The roads its roads stages laid.
    pub roads: Vec<Road>,
    /// The sites its roads stages chose: terrain-centred x, z and score.
    pub sites: Vec<[f32; 3]>,
    /// The plots its plots stages laid.
    pub plots: Vec<Plot>,
    /// The faces its cliffs stages built, in the lattice's frame (sample 0
    /// at 0).
    pub cliffs: Vec<crate::cliffs::CliffMesh>,
    /// The ground each cliffs stage with a mask read it on, in stage order.
    pub found: Vec<Vec<f32>>,
    /// One byte per cell (`(columns - 1)` × `(rows - 1)`), non-zero cut
    /// out: the recipe's holes with its edits' cuts and fills.
    pub holes: Option<Vec<u8>>,
    /// Metres to the nearest river or lake at each sample (0 in it), with a
    /// water stage.
    pub shore: Option<Vec<f32>>,
    /// Metres of scree the latest thermal stage left at each sample.
    pub scree: Option<Vec<f32>>,
    /// How much of each sample is a cliff's talus apron (0 to 1), the
    /// largest of the cliffs stages'.
    pub aprons: Option<Vec<f32>>,
    /// Extracted 3D volume meshes (caves, tunnels, overhangs, arches) from
    /// [`Step::Volumes`] stages, in terrain-centred metres.
    pub volumes: Vec<VolumeMesh>,
    /// Axis-aligned volume envelopes (caves, tunnels, arches) in terrain-centred
    /// metres for `og.WorldSemantics` persistence and exclusion zones.
    pub volume_envelopes: Vec<VolumeEnvelope>,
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
/// height, z) with their distance along it, the distance ranges it
/// bridges and fords, and its section. A spline of kind linear through the
/// stations is the road's line: the cook sweeps the section along it into
/// the road's mesh and collider.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Road {
    pub stations: Vec<[f32; 4]>,
    pub bridges: Vec<[f32; 2]>,
    pub fords: Vec<[f32; 2]>,
    pub section: crate::corridor::Section,
    /// How the section changes along it, over ground that lay so at each
    /// station.
    pub vary: crate::vary::Vary,
    pub lies: Vec<crate::vary::Lies>,
    /// Its stations where it bends tighter than its `cost.radius`, for want of
    /// room: x, z and the radius it has there.
    pub tight: Vec<[f32; 3]>,
    /// The recipe's step that laid it.
    pub step: usize,
}

/// A roads stage's table's columns.
const ROAD_COLUMNS: [&str; 11] = [
    "road", "x", "y", "z", "distance", "crossing", "low", "rock", "left", "right", "tight",
];

impl Road {
    /// The laid roads as a table, one row per station (f32 bits; crossing
    /// 0 ground, 1 ford, 2 bridge), about `half` (the terrain's centre).
    pub(crate) fn table(laid: &[crate::corridor::Laid], half: [f64; 2]) -> crate::graph::Table {
        let mut data = Vec::new();
        for (k, l) in laid.iter().enumerate() {
            let within = |r: &[[f64; 2]], d: f64| r.iter().any(|[a, b]| d >= *a && d <= *b);
            // Each tight bend's radius at the station nearest it, 0 elsewhere.
            let mut tight = vec![0.0f32; l.line.stations.len()];
            for ([x, z], radius) in &l.tight {
                let off = |s: &crate::spline::Station| {
                    let (dx, dz) = (s.at[0] - x, s.at[2] - z);
                    dx * dx + dz * dz
                };
                let near = (l.line.stations.iter().enumerate())
                    .min_by(|a, b| off(a.1).total_cmp(&off(b.1)));
                if let Some((i, _)) = near {
                    // On the spot it is still one.
                    tight[i] = radius.max(1e-3) as f32;
                }
            }
            for (i, s) in l.line.stations.iter().enumerate() {
                let lies = l.lies.get(i).copied().unwrap_or_default();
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
                data.extend(lies.map(f32::to_bits));
                data.push(tight[i].to_bits());
            }
        }
        crate::graph::Table {
            columns: ROAD_COLUMNS.iter().map(|c| c.to_string()).collect(),
            data,
        }
    }

    /// It as laid over a terrain whose centre stands at `half`.
    pub(crate) fn pavement(&self, half: [f64; 2]) -> Option<crate::pavement::Road> {
        let stations: Vec<_> = (self.stations.iter())
            .map(|s| {
                let [x, y, z, d] = s.map(f64::from);
                [x + half[0], y, z + half[1], d]
            })
            .collect();
        let bridges = self.bridges.iter().map(|b| b.map(f64::from)).collect();
        let section = self.section.clone();
        crate::pavement::Road::new(&stations, bridges, section, &self.vary, &self.lies)
    }

    /// Moves it off its bridges as later steps moved the ground it was laid
    /// on, from `laid` to `last`; its stations stand about `half`.
    pub(crate) fn carry(
        &mut self,
        half: [f64; 2],
        laid: crate::ground::Ground,
        last: crate::ground::Ground,
    ) {
        for s in &mut self.stations {
            if !self.bridges.iter().any(|b| s[3] >= b[0] && s[3] <= b[1]) {
                let (x, z) = (f64::from(s[0]) + half[0], f64::from(s[2]) + half[1]);
                s[1] += last.clamped(x, z).height - laid.clamped(x, z).height;
            }
        }
    }

    /// The lines of a table [`Road::table`] wrote, in lattice metres.
    pub(crate) fn lines(t: &crate::graph::Table, half: [f64; 2]) -> Vec<crate::spline::Line> {
        Road::from_table(t, &Default::default(), &Default::default(), 0)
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

    /// The roads of a table [`Road::table`] wrote, all of one `section` and
    /// one stage's `vary`, laid by one `step`.
    pub(crate) fn from_table(
        t: &crate::graph::Table,
        section: &crate::corridor::Section,
        vary: &crate::vary::Vary,
        step: usize,
    ) -> Vec<Road> {
        let mut roads: Vec<Road> = Vec::new();
        let mut last: Option<(u32, u32, f32)> = None;
        for row in t.data.as_chunks::<{ ROAD_COLUMNS.len() }>().0 {
            let f = |k: usize| f32::from_bits(row[k]);
            if last.is_none_or(|(r, _, _)| r != row[0]) {
                roads.push(Road {
                    section: section.clone(),
                    vary: vary.road(roads.len()),
                    step,
                    ..Road::default()
                });
                last = None;
            }
            let road = roads.last_mut().expect("a road");
            let d = f(4);
            road.stations.push([f(1), f(2), f(3), d]);
            road.lies.push([6, 7, 8, 9].map(f));
            if f(10) > 0.0 {
                road.tight.push([f(1), f(3), f(10)]);
            }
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

// ── deterministic arithmetic ─────────────────────────────────────────────

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

use og_core::math::smoothstep01 as smoothstep;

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

// ── kernels ──────────────────────────────────────────────────────────────

/// The noise source's field: fbm (with its domain warp) and mask over the
/// terrain's own 0..1 extent of `cols` × `rows` samples, normalised to the
/// terrain's own extrema and mapped onto `height`. Terrain-relative, so two
/// terrains do not join. A `halo` a later stage's reach asks for continues
/// the noise past the edge, so the terrain's samples stay as they are.
fn noise(
    n: &NoiseSource,
    seed: u32,
    cols: usize,
    rows: usize,
    halo: usize,
    size: [f32; 2],
) -> Vec<f32> {
    let sx = size[0].max(1e-3);
    let sz = size[1].max(1e-3);
    let longer = sx.max(sz);
    let [lo, hi] = [n.height[0].min(n.height[1]), n.height[0].max(n.height[1])];
    let (wide, tall) = (cols + 2 * halo, rows + 2 * halo);
    let mut v = vec![0.0f32; wide * tall];
    let at = |i: usize, n: usize| (i as f32 - halo as f32) / (n - 1) as f32;
    let warp_o = n.octaves.clamp(1, 4);
    let warp_x = Fbm {
        seed: seed ^ 0x5bd1_e995,
        kind: NoiseKind::Perlin,
        octaves: warp_o,
        frequency: 1.0,
        lacunarity: n.lacunarity,
        gain: n.gain,
        ..Fbm::default()
    };
    let warp_y = Fbm {
        seed: seed ^ 0x1b87_3593,
        kind: NoiseKind::Perlin,
        octaves: warp_o,
        frequency: 1.0,
        lacunarity: n.lacunarity,
        gain: n.gain,
        ..Fbm::default()
    };
    for r in 0..tall {
        for c in 0..wide {
            let (u, w) = (at(c, cols), at(r, rows));
            let mut x = u * sx / longer * n.frequency;
            let mut y = w * sz / longer * n.frequency;
            if n.warp > 0.0 {
                let qx = warp_x.at(x + 5.2, y + 1.3, 0.0, true);
                let qy = warp_y.at(x + 1.7, y + 9.2, 0.0, true);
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
            v[r * wide + c] = h;
        }
    }
    let (vmin, vmax) = (halo..halo + rows)
        .flat_map(|r| v[r * wide + halo..r * wide + halo + cols].iter())
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    let span = vmax - vmin;
    v.iter()
        .map(|&x| {
            let t = if span > 0.0 { (x - vmin) / span } else { 0.0 };
            lo + t * (hi - lo)
        })
        .collect()
}

/// The most of its step a riser widened by `run` takes: half, so its tread
/// keeps the other half and the riser stands at least twice as steep as
/// the ground it was cut from. A riser that took the whole step was the
/// source slope again: on ground steeper than step / run every terrace
/// vanished back into the slope (the widening as ce4128b4 left it). A
/// blend the game sets above half is its own and stays.
pub const RISER_MAX: f32 = 0.5;

/// Steps of `step` metres counted from `base`, each rising over the last
/// `blend` of its step, and over at least `run` metres across the ground:
/// where the source slope g would squeeze a riser into blend · step / g
/// metres, the sample's blend grows to run · g / step, but never past
/// [`RISER_MAX`] of its step. A riser one sample wide crosses the mesh's
/// triangle diagonals as a sawtooth lip, so `run` of two samples or more
/// keeps every riser a ramp the mesh can draw; where the ground is too
/// steep for that run the riser stays steep (as steep as 2 g at least) and
/// its tread stays flat, a real step a cliff module can stand on, never
/// melting back into the source slope.
fn terraces(
    lattice: &Lattice,
    h: &Field<f32>,
    base: f32,
    step: f32,
    blend: f32,
    run: f32,
) -> Field<f32> {
    let spacing = crate::analyse::spacing(lattice);
    Field::from_fn(h.region, |c, r| {
        let b = if run > 0.0 {
            let [gx, gz] = crate::analyse::gradient(spacing, h, c, r);
            blend.max((run * (gx * gx + gz * gz).sqrt() / step).min(RISER_MAX))
        } else {
            blend
        };
        let x = h.at(c, r);
        let s = (x - base) / step;
        let k = s.floor();
        let f = s - k;
        let ramp = if b > 0.0 {
            smoothstep((f - (1.0 - b)) / b)
        } else {
            0.0
        };
        base + (k + ramp) * step
    })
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

/// The routed flow ([`crate::hydrology`], the drainage erosion routes on):
/// each sample's main receiver (`NONE` at the edge and in the sea), the
/// samples upstream first, the samples gathered through each (itself
/// included; split by D∞ between a facet's two corners) and the levels
/// water stands at (the heights, lakes filled to their spill level).
fn flow(
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    sea: Option<f32>,
) -> (Vec<u32>, Vec<u32>, Vec<f32>, Vec<f32>) {
    let root: Vec<bool> = (0..h.len())
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            c == 0 || r == 0 || c == cols - 1 || r == rows - 1 || sea.is_some_and(|s| h[i] < s)
        })
        .collect();
    let mut d = crate::hydrology::Drainage::default();
    d.solve(h, cols, rows, cell, &root, None);
    let downstream = (0..h.len()).map(|i| d.main(i)).collect();
    let order = d.order.iter().rev().copied().collect();
    (downstream, order, d.gathered, d.level)
}

/// Moisture in 0..1: the flow gathered through each sample, eased by
/// `scale`, mixed with fbm of `frequency` features across the terrain's
/// longer extent.
/// The noise is placed by each sample's lattice position, so a tile of the
/// terrain reads the same values as the whole.
fn moisture(
    m: &Moisture,
    gathered: &Field<f32>,
    lattice: &Lattice,
    longer: f32,
    seed: u32,
) -> Field<f32> {
    let region = gathered.region;
    let k = f64::from(m.frequency) / f64::from(longer.max(1e-6));
    Field::from_fn(region, |c, r| {
        let a = gathered.at(c, r);
        let flow = a / (a + m.scale.max(1e-3));
        let [x, z] = lattice.position(region.index(c, r));
        let (x, z) = ((x * k) as f32, (z * k) as f32);
        let noise = 0.5 + 0.5 * fbm(seed ^ 0x6d6f_6973, x, z, 4, m.lacunarity, m.gain).0;
        let weights = m.flow + m.noise;
        if weights > 0.0 {
            ((m.flow * flow + m.noise * noise) / weights).clamp(0.0, 1.0)
        } else {
            0.0
        }
    })
}

/// The inputs of a materials step over the final heights: each one a band
/// reads, as a field (None for the rest). `given` holds, when a band reads
/// them, the latest flow's samples gathered through each sample, the
/// distance to water, scree, signed ridge map, the slope of the cliffs
/// drawn over the ground, which stands for the ground's own, the slopes
/// step's bare rock and coarseness, and the distance to a road; `longer` the
/// terrain's longer
/// extent in metres (moisture's noise scale).
pub(crate) fn material_inputs(
    m: &Materials,
    lattice: &Lattice,
    height: &Field<f32>,
    given: [Option<&Field<f32>>; 8],
    longer: f32,
    seed: u32,
) -> Result<[Option<Field<f32>>; Input::ALL.len()], String> {
    use crate::analyse;
    let [gathered, water, talus, ridges, walls, rock, rubble, road] = given;
    let region = height.region;
    let cell = [lattice.spacing[0] as f32, lattice.spacing[1] as f32];
    let flow = |what: &str| {
        gathered.ok_or_else(|| format!("{what} reads flow; list a flow step before the materials"))
    };
    let mut out: [Option<Field<f32>>; Input::ALL.len()] = Default::default();
    for input in Input::ALL {
        if !m.reads(input) {
            continue;
        }
        let f = match input {
            Input::Height => height.clone(),
            Input::Slope => {
                let mut slope = analyse::slope(lattice, height);
                for (s, &w) in slope
                    .data
                    .iter_mut()
                    .zip(walls.iter().flat_map(|w| &w.data))
                {
                    if w >= 0.0 {
                        *s = w;
                    }
                }
                slope
            }
            Input::Convexity => convexity(height, cell, m.convexity),
            Input::Wetness => {
                let a = flow("wetness")?;
                analyse::wetness(lattice, height, &area(a, cell))
            }
            Input::Flow => area(flow("flow")?, cell),
            Input::Moisture => moisture(&m.moisture, flow("moisture")?, lattice, longer, seed),
            Input::Exposure => analyse::exposure(lattice, height, m.exposure),
            Input::Noise => breakup_noise(lattice, region, &m.breakup, seed, Input::Noise),
            Input::Water => water
                .ok_or("water: the materials read no distance to water")?
                .clone(),
            Input::Talus => talus
                .ok_or("talus reads the scree of a thermal step; list one before the materials")?
                .clone(),
            Input::Rock | Input::Rubble => if input == Input::Rock { rock } else { rubble }
                .ok_or("rock and rubble require a slopes stage")?
                .clone(),
            Input::Road => road.ok_or("road requires a roads stage")?.clone(),
            Input::Ridge | Input::Drainage => {
                let map = ridges.ok_or("ridge and drainage require a gullies stage")?;
                let sign = if input == Input::Ridge { 1.0 } else { -1.0 };
                Field::from_fn(region, |c, r| (map.at(c, r) * sign).clamp(0.0, 1.0))
            }
        };
        out[input.index()] = Some(f);
    }
    Ok(out)
}

/// Samples gathered (a count) as upslope area in m².
fn area(gathered: &Field<f32>, cell: [f32; 2]) -> Field<f32> {
    let a = cell[0] * cell[1];
    Field {
        region: gathered.region,
        data: gathered.data.iter().map(|g| g * a).collect(),
    }
}

/// The breakup noise of `input` over `region`: world-space fbm in -1..1,
/// seeded by the terrain's seed and the input.
fn breakup_noise(
    lattice: &Lattice,
    region: crate::region::Region,
    b: &Breakup,
    seed: u32,
    input: Input,
) -> Field<f32> {
    let k = 1.0 / f64::from(b.wavelength.max(1e-3));
    let s = (seed ^ 0x6272_6b75).wrapping_add((input.index() as u32).wrapping_mul(0x85eb_ca6b));
    Field::from_fn(region, |c, r| {
        let [x, z] = lattice.position(region.index(c, r));
        fbm(s, (x * k) as f32, (z * k) as f32, b.octaves, 2.0, 0.5).0
    })
}

/// How far each sample stands above the mean of the heights in the square
/// `width` metres wide around it (at least the 3 × 3 samples around it;
/// clamped at the field's edge): two passes of a running box sum, so its
/// cost does not grow with the width.
pub fn convexity(height: &Field<f32>, cell: [f32; 2], width: f32) -> Field<f32> {
    let (cols, rows) = (height.region.columns(), height.region.rows());
    let half = |d: f32| ((width * 0.5 / d.max(1e-6)).round() as usize).max(1);
    let (kx, kz) = (half(cell[0]), half(cell[1]));
    // f64 running sums, re-summed per row and column: exact enough that
    // every host takes the same rounding, as every step is IEEE-exact.
    let box1 = |line: &[f32], k: usize| -> Vec<f32> {
        let n = line.len();
        let mut prefix = vec![0.0f64; n + 1];
        for (i, &v) in line.iter().enumerate() {
            prefix[i + 1] = prefix[i] + f64::from(v);
        }
        (0..n)
            .map(|i| {
                let (a, b) = (i.saturating_sub(k), (i + k + 1).min(n));
                ((prefix[b] - prefix[a]) / (b - a) as f64) as f32
            })
            .collect()
    };
    let mut rowsum = vec![0.0f32; cols * rows];
    for r in 0..rows {
        let line = &height.data[r * cols..(r + 1) * cols];
        rowsum[r * cols..(r + 1) * cols].copy_from_slice(&box1(line, kx));
    }
    let mut mean = vec![0.0f32; cols * rows];
    let mut column = vec![0.0f32; rows];
    for c in 0..cols {
        for r in 0..rows {
            column[r] = rowsum[r * cols + c];
        }
        for (r, v) in box1(&column, kz).into_iter().enumerate() {
            mean[r * cols + c] = v;
        }
    }
    Field {
        region: height.region,
        data: height.data.iter().zip(&mean).map(|(h, m)| h - m).collect(),
    }
}

/// One page of the materials' control map (layers `4 · page` to
/// `4 · page + 3`): each rule's weight over `inputs` ([`material_inputs`]), each band
/// reading its input plus that input's breakup noise times its `breakup`,
/// normalised over the rules ([`crate::classify::biomes`]), so a layer's
/// channel is the share of all the rules that paint it (the shares sum to
/// 1 where any rule reaches; all 0 where none does).
pub(crate) fn material_page(
    m: &Materials,
    page: usize,
    inputs: &[Option<Field<f32>>; Input::ALL.len()],
    lattice: &Lattice,
    seed: u32,
) -> Result<Vec<[u8; 4]>, String> {
    use crate::classify::{self, Band as ClassBand, Rule};
    let region = inputs
        .iter()
        .flatten()
        .next()
        .ok_or("materials: no rule reads a field")?
        .region;
    // One field per (input, breakup) pair the bands read: the input with
    // its noise times the breakup added.
    let mut keys: Vec<(Input, u32)> = Vec::new();
    let mut fields: Vec<Field<f32>> = Vec::new();
    let mut noises: [Option<Field<f32>>; Input::ALL.len()] = Default::default();
    let mut table = Vec::with_capacity(m.rules.len());
    for rule in &m.rules {
        let mut bands = Vec::with_capacity(rule.bands.len());
        for b in &rule.bands {
            let key = (b.input, b.breakup.to_bits());
            let at = match keys.iter().position(|k| *k == key) {
                Some(at) => at,
                None => {
                    let base = inputs[b.input.index()]
                        .as_ref()
                        .ok_or("materials: an input was not made")?;
                    let field = if b.breakup == 0.0 {
                        base.clone()
                    } else {
                        let n = noises[b.input.index()].get_or_insert_with(|| {
                            breakup_noise(lattice, region, &m.breakup, seed, b.input)
                        });
                        Field {
                            region,
                            data: base
                                .data
                                .iter()
                                .zip(&n.data)
                                .map(|(v, n)| v + n * b.breakup)
                                .collect(),
                        }
                    };
                    keys.push(key);
                    fields.push(field);
                    keys.len() - 1
                }
            };
            bands.push(ClassBand {
                input: at,
                range: b.range,
                fade: b.fade,
            });
        }
        table.push(Rule {
            weight: rule.weight,
            bands,
        });
    }
    if fields.is_empty() {
        // No band anywhere: each rule its weight alone, over a field of
        // the region's size.
        fields.push(Field {
            region,
            data: vec![0.0; region.len()],
        });
    }
    let refs: Vec<&Field<f32>> = fields.iter().collect();
    let shares = classify::biomes(&refs, &table)?;
    let mut weights = vec![[0.0f32; 4]; region.len()];
    for (rule, share) in m.rules.iter().zip(&shares) {
        let k = (rule.layer as usize).min(MAX_TERRAIN_LAYERS - 1);
        if k / 4 != page {
            continue;
        }
        for (w, s) in weights.iter_mut().zip(&share.data) {
            w[k % 4] += s;
        }
    }
    Ok(weights
        .iter()
        .map(|w| w.map(|v| (v * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8))
        .collect())
}

#[cfg(test)]
mod volumes_tests {
    use super::*;
    use crate::graph::NoStore;
    use crate::volume::{Tunnel, Volume, Volumes};
    use std::sync::Arc;

    #[test]
    fn volumes_step_cuts_holes_and_extracts_mesh() {
        let cols = 17u32;
        let rows = 17u32;
        let heights = Arc::from(vec![12.0f32; (cols * rows) as usize]);
        let recipe = Recipe {
            columns: cols,
            rows,
            size: [32.0, 32.0],
            seed: 7,
            sea: None,
            source: Source::Heights(heights),
            control: None,
            holes: None,
            steps: vec![Step::Volumes(Volumes {
                volumes: vec![Volume::Tunnel(Tunnel {
                    points: vec![[-10.0, 11.0, 0.0], [10.0, 11.0, 0.0]],
                    radius: vec![3.5, 3.5],
                    spline: false,
                    blend: 0.5,
                })],
                subdivide: 2,
                step: 1.0,
            })],
        };
        let generated = recipe
            .run(&mut NoStore, &mut |_, _| {})
            .expect("run volumes recipe");
        let holes = generated
            .holes
            .as_ref()
            .expect("volumes step must emit holes mask");
        assert!(
            holes.iter().any(|&b| b != 0),
            "tunnel breaching surface must cut at least one terrain hole cell"
        );
        assert_eq!(generated.volumes.len(), 1);
        assert!(
            !generated.volumes[0].indices.is_empty(),
            "volumes step must extract a non-empty 3D surface mesh"
        );
        assert_eq!(generated.volume_envelopes.len(), 1);
        assert_eq!(generated.volume_envelopes[0].kind, 0);
    }
}
