//! A terrain larger than one field: a macro level and a detail level.
//!
//! **Macro.** The [`Recipe`] runs once over the whole world at a coarse
//! spacing: its source, then its global stages (erosion over the whole
//! world, flow, water, roads, plots), so drainage organises the continent
//! and does not stop at a tile's edge.
//!
//! **Detail.** The world is cut into `tiles` tiles of `samples` × `samples`
//! samples on the fine lattice, neighbours sharing their edge samples. A
//! tile reads the macro heights (and the macro flow) under each of its
//! samples by a cubic B-spline, adds fractal noise sampled in the
//! world frame, then runs the detail steps, each a stage of local reach
//! (fluvial erosion on lattice blocks, thermal, terraces, shore, clamp,
//! materials): the graph computes every tile with the halo its steps reach,
//! then the walking-scale breakup:
//! so a sample's value depends on its lattice index alone and adjacent
//! tiles agree at their shared edge bit for bit. A tile needs only the
//! macro map, so the runtime makes one tile as the cook makes all of them.
//!
//! **Graded ground.** What the macro level laid keeps its shape through the
//! detail: road beds and plot banks hold the macro heights, levelled pads
//! their height, lakes their basin under their level, and each river's
//! channel is carved again at the fine spacing from its macro centreline
//! (a bowl to its water level, banks at a soil's angle of repose). The
//! source's hold weight pulls every detail step back to them.

use super::recipe::decode_waters;
use super::recipe::{ClampStage, MaterialsStage, PAGES, ShoreStage, TerracesStage, compose, float};
use super::{Generated, Input, Materials, Plot, Recipe, Road, Step, Waters};
use crate::analyse::atan_degrees;
use crate::graph::{Context, Graph, Layer, Port, Reach, Stage, Store};
use crate::region::{Field, Lattice, Region};
use crate::simulate::{Fluvial, Thermal};
use og_core::hash::StableHasher;
use og_core::noise::Fbm;
use og_render_data::terrain::MAX_TERRAIN_LAYERS;
use std::sync::{Arc, Mutex};

/// Fractal noise added to the macro heights, in the world frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailNoise {
    /// Its frequency is in cycles per metre.
    pub fbm: Fbm,
    /// Metres the noise moves the ground up and down at most.
    pub amplitude: f32,
    /// Metres the noise's domain is pushed along x and z by two smooth
    /// noises of its first frequency (0: none). Past about a tenth of the
    /// wavelength the domain folds and draws parallel ridges.
    pub warp: f32,
    /// The macro heights over which the noise fades in, from `floor` of
    /// it at the first to all of it at the second (not ascending: all of it
    /// everywhere), so mountains are more rugged than plains.
    pub altitude: [f32; 2],
    /// The share of the noise kept below `altitude[0]` (0 to 1): the
    /// relief lowlands keep at walking scale.
    pub floor: f32,
}

/// One step of the detail level; each reads the heights the one before
/// it wrote.
#[derive(Clone, Debug, PartialEq)]
pub enum DetailStep {
    /// Fluvial erosion on the lattice's blocks (its `sea` is the world's).
    Erosion(Fluvial),
    Thermal(Thermal),
    Terraces {
        base: f32,
        step: f32,
        blend: f32,
        run: f32,
    },
    Shore {
        width: f32,
    },
    Clamp([f32; 2]),
    /// The control map: the materials' rules over the tile's heights, the
    /// macro flow and the distance to the macro water.
    Materials(Materials),
}

/// Walking-scale relief after the detail steps: short-wavelength noise
/// whose amplitude follows the ground, full where it is steep or the steps
/// scoured it (rock breaking through), `soil` of it where it is level and
/// undisturbed, and less again where the steps laid sediment down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailBreakup {
    /// Its frequency is in cycles per metre.
    pub fbm: Fbm,
    /// Metres the noise moves rock up and down at most.
    pub amplitude: f32,
    /// The share of the amplitude level, undisturbed ground keeps (0 to 1).
    pub soil: f32,
    /// Degrees over which the ground turns from soil to rock.
    pub slope: [f32; 2],
    /// Metres the detail steps lowered (scoured: rock) or raised (laid
    /// sediment: smooth) the ground by for the whole effect.
    pub scour: f32,
}

/// The detail level: how the world is cut into tiles and what each runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub tiles: [u32; 2],
    /// Samples along each side of a tile, its edges shared.
    pub samples: u32,
    pub noise: Option<DetailNoise>,
    pub steps: Vec<DetailStep>,
    /// Run after the last step that changes the ground, before the materials.
    pub breakup: Option<DetailBreakup>,
}

/// A terrain as a macro recipe over the world and a detail level over its
/// tiles. The macro recipe's `size` is the world's extent.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiled {
    pub macro_level: Recipe,
    pub detail: Detail,
}

/// The macro level, evaluated: what every tile reads.
#[derive(Clone, Debug)]
pub struct Macro {
    heights: Arc<Field<f32>>,
    /// Macro samples gathered through each macro sample (none: no flow).
    gathered: Option<Arc<Field<f32>>>,
    /// The macro heights' node key: a tile's cache key covers it.
    key: u64,
    /// The macro rivers' length in metres.
    pub river_length: f32,
    /// Each macro roads step's weight field, then each plots step's mask
    /// (and the lakes'): the ground the macro level graded.
    graded: Vec<Arc<Field<f32>>>,
    /// The macro level's paint overlay (roads, plots, edits), one field
    /// per layer channel, composed over each tile's materials.
    overlay: Arc<[Field<f32>]>,
    /// The levelled pads, which the detail level levels again at its own
    /// spacing.
    pads: Arc<[Pad]>,
    /// The roads the macro roads steps laid.
    pub roads: Vec<Road>,
    /// The sites the macro roads steps chose: x, z and score.
    pub sites: Vec<[f32; 3]>,
    /// The plots the macro plots steps laid.
    pub plots: Vec<Plot>,
    /// The macro water stage's rivers and lakes, in the lattice's frame
    /// (metres from the world's -x, -z corner, the fine lattice's too).
    pub water: Option<Waters>,
    /// Metres from each macro sample to the nearest water.
    shore: Option<Arc<Field<f32>>>,
    /// Each macro sample's lake (1 in one, else 0) and its level (NaN: no
    /// lake).
    lakes: Option<[Arc<Field<f32>>; 2]>,
    /// The rivers' centrelines, segment by segment.
    channels: Arc<[Channel]>,
}

/// One segment of a river's centreline on the fine lattice: its ends in
/// lattice metres, and at each end the water's level, half width and depth.
#[derive(Clone, Copy, Debug)]
struct Channel {
    ends: [[f64; 2]; 2],
    level: [f32; 2],
    half: [f32; 2],
    depth: [f32; 2],
    /// Its band (half width, bank reach and fade) around it: lowest and
    /// highest x and z.
    bounds: [[f64; 2]; 2],
}

/// Metres past the water's edge a fine channel's bank may cut, and the
/// metres it fades out over: J's banks reach up to some 60 m on the macro
/// level; 24 m at 35° is 17 m of bank, the incision a fine channel adds
/// below the macro one (stream I, 2048 m island).
const BANK_REACH: f32 = 24.0;
const BANK_FADE: f32 = 6.0;
/// A bank's rise per metre: 1 in 1.4, about 35°, a soil bank's angle of
/// repose (the water stage's `BANK_RUN`).
const BANK_RISE: f32 = 1.0 / 1.4;
/// Metres past the water's edge the hold keeps a channel as carved.
const BANK_HOLD: f32 = 4.0;
/// Metres a lake's ground stands under its level at least.
const LAKE_UNDER: f32 = 0.05;

/// A levelled plot on the fine lattice: its footprint in lattice metres,
/// its pad's height and the metres its bank blends back over.
#[derive(Clone, Copy, Debug)]
struct Pad {
    footprint: [[f64; 2]; 4],
    height: f32,
    bank: f64,
    /// Its footprint grown by its bank: lowest and highest x and z.
    bounds: [[f64; 2]; 2],
}

/// One tile of the detail level.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// Its samples on the fine lattice.
    pub region: Region,
    /// Row-major metres over `region`.
    pub heights: Vec<f32>,
    /// With materials, the control map's pages over `region` (RGBA8 per
    /// sample, page after page).
    pub control: Option<Vec<u8>>,
}

/// A store forked for one tile's thread.
type Forked = Box<dyn Store + Send>;

/// The most samples along a tiled terrain's side.
pub const MAX_TILED_SAMPLES: u32 = 16385;

impl Tiled {
    /// Samples along x of the whole world.
    pub fn columns(&self) -> u32 {
        self.detail.tiles[0] * (self.detail.samples - 1) + 1
    }

    /// Samples along z of the whole world.
    pub fn rows(&self) -> u32 {
        self.detail.tiles[1] * (self.detail.samples - 1) + 1
    }

    /// The fine lattice the tiles stand on: the world's extent over its
    /// samples, from its -x, -z corner.
    pub fn lattice(&self) -> Lattice {
        let [sx, sz] = self.extent();
        Lattice {
            spacing: [
                f64::from(sx / (self.columns() - 1) as f32),
                f64::from(sz / (self.rows() - 1) as f32),
            ],
        }
    }

    fn extent(&self) -> [f32; 2] {
        let s = self.macro_level.size;
        [s[0].max(1e-3), s[1].max(1e-3)]
    }

    /// Tile `at`'s samples.
    pub fn region(&self, at: [u32; 2]) -> Region {
        let q = self.detail.samples - 1;
        Region {
            start: [i64::from(at[0] * q), i64::from(at[1] * q)],
            size: [self.detail.samples; 2],
            halo: 0,
        }
    }

    /// Refuses what the levels would not run as stated.
    pub fn check(&self) -> Result<(), String> {
        self.macro_level.check()?;
        let d = &self.detail;
        for (key, v) in [("detail.tilesX", d.tiles[0]), ("detail.tilesZ", d.tiles[1])] {
            if !(1..=64).contains(&v) {
                return Err(format!("{key}: expected an integer in 1..=64, got {v}"));
            }
        }
        if !(17..=4097).contains(&d.samples) {
            return Err(format!(
                "detail.samples: expected an integer in 17..=4097, got {}",
                d.samples
            ));
        }
        let (c, r) = (self.columns(), self.rows());
        if c.max(r) > MAX_TILED_SAMPLES {
            return Err(format!(
                "detail: the world is {c} × {r} samples; at most {MAX_TILED_SAMPLES} along a side"
            ));
        }
        if let Some(n) = &d.noise {
            let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
            if !(1..=12).contains(&n.fbm.octaves)
                || !ok(n.fbm.frequency, 1e-7, 1e3)
                || !ok(n.fbm.lacunarity, 1.0, 8.0)
                || !ok(n.fbm.gain, 0.0, 1.0)
                || !ok(n.amplitude, 0.0, 1e5)
                || !ok(n.warp, 0.0, 1e6)
                || !n.altitude.iter().all(|a| a.is_finite())
                || !ok(n.floor, 0.0, 1.0)
            {
                return Err("detail.noise: octaves 1..=12, a wavelength above 0, lacunarity 1..=8, gain 0..=1, amplitude 0..=100000 m, warp 0..=1000000 m, finite altitudes and a floor of 0..=1".into());
            }
        }
        // The steps' numbers as the single recipe checks them.
        let mut steps = vec![Step::Flow];
        steps.extend(d.steps.iter().map(|s| match s {
            DetailStep::Erosion(e) => Step::Erosion(*e),
            DetailStep::Thermal(t) => Step::Thermal(*t),
            &DetailStep::Terraces {
                base,
                step,
                blend,
                run,
            } => Step::Terraces {
                base,
                step,
                blend,
                run,
            },
            &DetailStep::Shore { width } => Step::Shore { width },
            &DetailStep::Clamp(r) => Step::Clamp(r),
            DetailStep::Materials(m) => Step::Materials(m.clone()),
        }));
        Recipe {
            columns: 2,
            rows: 2,
            size: [1.0; 2],
            seed: 0,
            sea: self.macro_level.sea,
            control: None,
            holes: None,
            source: super::Source::Heights(Arc::from([0.0f32; 4])),
            steps,
        }
        .check()
        .map_err(|e| format!("detail.{e}"))
    }

    /// Runs the macro level over the whole world, reading and keeping its
    /// stages in `store`.
    pub fn run_macro(&self, store: &mut dyn Store) -> Result<Macro, String> {
        let m = &self.macro_level;
        let (g, out) = m.graph()?;
        let mut wanted = vec![out.heights];
        wanted.extend(&out.lengths);
        wanted.extend(out.gathered);
        for (l, _, w) in &out.roads {
            wanted.extend([*w, *l]);
        }
        wanted.extend(&out.sites);
        for (p, k) in &out.plots {
            wanted.extend([*k, *p]);
        }
        wanted.extend(&out.overlay);
        wanted.extend(out.water.iter().flatten());
        wanted.extend(out.shore);
        let eval = g.eval(&m.lattice(), m.region(), m.seed, &wanted, store)?;
        let key = eval.keys[out.heights.node];
        let mut layers = eval.layers.into_iter();
        let heights = match layers.next() {
            Some(Layer::F32(f)) => Arc::new(f),
            _ => return Err("the macro heights are not a field".into()),
        };
        let mut river_length = 0.0f32;
        for _ in &out.lengths {
            river_length += layers.next().ok_or("a river length")?.number()? as f32;
        }
        let gathered = match out.gathered {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(Arc::new(f)),
                _ => return Err("the macro flow is not a field".into()),
            },
            None => None,
        };
        let mut graded = Vec::new();
        let mut roads = Vec::new();
        for _ in &out.roads {
            let (Some(Layer::F32(weight)), Some(Layer::Table(lines))) =
                (layers.next(), layers.next())
            else {
                return Err("a macro roads stage's weight or lines are missing".into());
            };
            graded.push(Arc::new(weight));
            roads.extend(Road::from_table(&lines));
        }
        let mut sites = Vec::new();
        for _ in &out.sites {
            let Some(Layer::Table(t)) = layers.next() else {
                return Err("a macro roads stage's sites are missing".into());
            };
            sites.extend(
                t.data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|r| r.map(f32::from_bits)),
            );
        }
        // Each plots step's bank, in step order, for its levelled pads.
        let banks = m.steps.iter().filter_map(|s| match s {
            Step::Plots { plots, .. } => Some(plots.level.then_some(f64::from(plots.bank))),
            _ => None,
        });
        let half = self.extent().map(|v| f64::from(v) * 0.5);
        let mut plots = Vec::new();
        let mut pads = Vec::new();
        for (_, bank) in out.plots.iter().zip(banks) {
            let (Some(Layer::F32(mask)), Some(Layer::Table(table))) =
                (layers.next(), layers.next())
            else {
                return Err("a macro plots stage's mask or plots are missing".into());
            };
            graded.push(Arc::new(mask));
            let laid = Plot::from_table(&table);
            if let Some(bank) = bank {
                pads.extend(laid.iter().map(|p| {
                    let footprint = p
                        .footprint
                        .map(|q| [f64::from(q[0]) + half[0], f64::from(q[1]) + half[1]]);
                    let lo = |k: usize| footprint.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
                    let hi = |k: usize| footprint.iter().map(|q| q[k]).fold(f64::MIN, f64::max);
                    Pad {
                        footprint,
                        height: p.height,
                        bank,
                        bounds: [[lo(0) - bank, lo(1) - bank], [hi(0) + bank, hi(1) + bank]],
                    }
                }));
            }
            plots.extend(laid);
        }
        let mut overlay = Vec::new();
        for _ in &out.overlay {
            let Some(Layer::Rgba8(page)) = layers.next() else {
                return Err("a macro overlay page is not an RGBA8 field".into());
            };
            for k in 0..4 {
                overlay.push(Field {
                    region: page.region,
                    data: page.data.iter().map(|v| f32::from(v[k])).collect(),
                });
            }
        }
        let water = match out.water {
            Some(_) => match (layers.next(), layers.next(), layers.next()) {
                (Some(Layer::Table(r)), Some(Layer::Table(l)), Some(Layer::U32(map))) => {
                    Some(decode_waters(&r, &l, map.data, &m.lattice(), m.region())?)
                }
                _ => return Err("the macro water stage's outputs are not its tables".into()),
            },
            None => None,
        };
        let shore = match out.shore {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(Arc::new(f)),
                _ => return Err("the macro distance to water is not a field".into()),
            },
            None => None,
        };
        let mut channels = Vec::new();
        let mut lakes = None;
        if let Some(w) = &water {
            let region = heights.region;
            // Lakes: graded to their macro basin, each sample's level.
            let mask = Arc::new(Field {
                region,
                data: w
                    .lake_map
                    .iter()
                    .map(|&k| f32::from(u8::from(k != 0)))
                    .collect(),
            });
            graded.push(mask.clone());
            let levels = Arc::new(Field {
                region,
                data: w
                    .lake_map
                    .iter()
                    .map(|&k| match k {
                        0 => f32::NAN,
                        k => w.lakes[k as usize - 1].level,
                    })
                    .collect(),
            });
            lakes = Some([mask, levels]);
            let band = f64::from(BANK_REACH + BANK_FADE);
            for line in &w.rivers {
                for pair in line.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let reach = f64::from(a.width.max(b.width) * 0.5) + band;
                    channels.push(Channel {
                        ends: [
                            [f64::from(a.x), f64::from(a.z)],
                            [f64::from(b.x), f64::from(b.z)],
                        ],
                        level: [a.level, b.level],
                        half: [a.width * 0.5, b.width * 0.5],
                        depth: [a.depth, b.depth],
                        bounds: [
                            [
                                f64::from(a.x.min(b.x)) - reach,
                                f64::from(a.z.min(b.z)) - reach,
                            ],
                            [
                                f64::from(a.x.max(b.x)) + reach,
                                f64::from(a.z.max(b.z)) + reach,
                            ],
                        ],
                    });
                }
            }
        }
        Ok(Macro {
            heights,
            gathered,
            key,
            river_length,
            graded,
            overlay: overlay.into(),
            pads: pads.into(),
            roads,
            sites,
            plots,
            water,
            shore,
            lakes,
            channels: channels.into(),
        })
    }

    /// The detail graph over `m`: the heights' port and the control pages'.
    fn graph(&self, m: &Macro) -> Result<(Graph, Port, Vec<Port>), String> {
        let mut g = Graph::new();
        let sea = self.macro_level.sea;
        let [sx, sz] = self.extent();
        let src = g.add(
            SourceStage {
                m: m.clone(),
                fine: [self.columns(), self.rows()],
                noise: self.detail.noise,
                seed: self.macro_level.seed,
            },
            &[],
        )?;
        let mut h = g.port(src, "heights")?;
        let (source, hold) = (h, g.port(src, "hold")?);
        let gathered = g.port(src, "gathered")?;
        let shore = g.port(src, "shore")?;
        let mut control = Vec::new();
        // The latest thermal step's scree.
        let mut scree = None;
        // The breakup follows the last step that changes the ground.
        let last = self
            .detail
            .steps
            .iter()
            .rposition(|s| !matches!(s, DetailStep::Materials(_)));
        let breakup = |g: &mut Graph, h: Port| -> Result<Port, String> {
            let Some(b) = self.detail.breakup else {
                return Ok(h);
            };
            let n = g.add(BreakupStage(b), &[h, source])?;
            let h = g.port(n, "heights")?;
            let n = g.add(HoldStage, &[h, source, hold])?;
            g.port(n, "heights")
        };
        if last.is_none() {
            h = breakup(&mut g, h)?;
        }
        for (i, step) in self.detail.steps.iter().enumerate() {
            h = match step {
                DetailStep::Erosion(e) => {
                    let n = g.add(Fluvial { sea, ..*e }, &[h])?;
                    g.port(n, "height")?
                }
                DetailStep::Thermal(t) => {
                    let n = g.add(*t, &[h])?;
                    scree = Some(g.port(n, "scree")?);
                    g.port(n, "height")?
                }
                &DetailStep::Terraces {
                    base,
                    step,
                    blend,
                    run,
                } => {
                    let n = g.add(
                        TerracesStage {
                            base,
                            step,
                            blend,
                            run,
                        },
                        &[h],
                    )?;
                    g.port(n, "heights")?
                }
                &DetailStep::Shore { width } => {
                    let sea = sea.ok_or("detail shore: needs the sea level")?;
                    let n = g.add(ShoreStage { sea, width }, &[h])?;
                    g.port(n, "heights")?
                }
                &DetailStep::Clamp(r) => {
                    let n = g.add(ClampStage(r), &[h])?;
                    g.port(n, "heights")?
                }
                DetailStep::Materials(m) => {
                    let pages = m
                        .rules
                        .iter()
                        .map(|r| (r.layer as usize).min(MAX_TERRAIN_LAYERS - 1) / 4 + 1)
                        .max()
                        .unwrap_or(1);
                    let l = self.lattice();
                    let half = |d: f64| {
                        ((f64::from(m.convexity) * 0.5 / d.max(1e-6)).round() as u32).max(1)
                    };
                    let stage = MaterialsStage {
                        materials: m.clone(),
                        pages,
                        flow: m.reads_flow(),
                        water: m.reads(Input::Water),
                        talus: m.reads(Input::Talus),
                        longer: sx.max(sz),
                        reach: if m.reads(Input::Convexity) {
                            half(l.spacing[0]).max(half(l.spacing[1]))
                        } else {
                            1
                        },
                    };
                    let mut inputs = vec![h];
                    if stage.flow {
                        inputs.push(gathered);
                    }
                    if stage.water {
                        inputs.push(shore);
                    }
                    if stage.talus {
                        inputs.push(scree.ok_or("detail materials: talus reads a thermal step's scree; list one before them")?);
                    }
                    let n = g.add(stage, &inputs)?;
                    control = PAGES[..pages]
                        .iter()
                        .map(|p| g.port(n, p))
                        .collect::<Result<_, _>>()?;
                    continue;
                }
            };
            // Graded ground (road beds, levelled pads) keeps the source's
            // heights through every step.
            let n = g.add(HoldStage, &[h, source, hold])?;
            h = g.port(n, "heights")?;
            if Some(i) == last {
                h = breakup(&mut g, h)?;
            }
        }
        Ok((g, h, control))
    }

    /// Tile `at` over the macro level `m`, reading and keeping its stages
    /// in `store`.
    pub fn tile(&self, m: &Macro, at: [u32; 2], store: &mut dyn Store) -> Result<Tile, String> {
        let [tx, tz] = self.detail.tiles;
        if at[0] >= tx || at[1] >= tz {
            return Err(format!(
                "tile {at:?} is outside the world's {tx} × {tz} tiles"
            ));
        }
        let (g, heights, control) = self.graph(m)?;
        let region = self.region(at);
        let mut wanted = vec![heights];
        wanted.extend(&control);
        let eval = g.eval(
            &self.lattice(),
            region,
            self.macro_level.seed,
            &wanted,
            store,
        )?;
        let mut layers = eval.layers.into_iter();
        let heights = match layers.next() {
            Some(Layer::F32(f)) => f.data,
            _ => return Err("a tile's heights are not a field".into()),
        };
        let mut pages: Option<Vec<u8>> = None;
        for layer in layers {
            let Layer::Rgba8(p) = layer else {
                return Err("a control page is not an RGBA8 field".into());
            };
            pages
                .get_or_insert_with(Vec::new)
                .extend(p.data.iter().flatten());
        }
        // The macro level's paint over the tile's materials, as a single
        // terrain composes its overlay.
        if !m.overlay.is_empty() {
            let n = region.len();
            let channels: Vec<Vec<f32>> = m
                .overlay
                .iter()
                .map(|f| self.under(region, |u, v| upsample(f, u, v).clamp(0.0, 255.0)))
                .collect();
            let mut over = vec![0u8; channels.len() * n];
            for (ch, values) in channels.iter().enumerate() {
                for (s, v) in values.iter().enumerate() {
                    over[((ch / 4) * n + s) * 4 + ch % 4] = (v + 0.5).floor() as u8;
                }
            }
            let base = pages.take().unwrap_or_default();
            let count = (base.len() / (n * 4)).max(channels.len() / 4);
            pages = Some(compose(&base, &over, n, count));
        }
        Ok(Tile {
            region,
            heights,
            control: pages,
        })
    }

    /// The sites and plots tile `at` owns: those whose point (a plot's
    /// footprint's centre) lies in it, a point on a shared edge owned by
    /// the tile on its +x or +z side, so each belongs to one tile.
    pub fn owned(&self, m: &Macro, at: [u32; 2]) -> (Vec<[f32; 3]>, Vec<Plot>) {
        let [sx, sz] = self.extent();
        let [tx, tz] = self.detail.tiles;
        let owns = |x: f32, z: f32| {
            let cell = |v: f32, s: f32, n: u32| {
                (((v / s + 0.5) * n as f32).floor().max(0.0) as u32).min(n - 1)
            };
            [cell(x, sx, tx), cell(z, sz, tz)] == at
        };
        let sites = m
            .sites
            .iter()
            .copied()
            .filter(|s| owns(s[0], s[1]))
            .collect();
        let plots = m
            .plots
            .iter()
            .copied()
            .filter(|p| {
                let c = p
                    .footprint
                    .iter()
                    .fold([0.0f32; 2], |a, q| [a[0] + q[0], a[1] + q[1]]);
                owns(c[0] * 0.25, c[1] * 0.25)
            })
            .collect();
        (sites, plots)
    }

    /// `f` at macro sample coordinates under each sample of `region`.
    fn under(&self, region: Region, f: impl Fn(f64, f64) -> f32) -> Vec<f32> {
        let mc = self.macro_level.region();
        let fine = [self.columns(), self.rows()];
        let mut out = Vec::with_capacity(region.len());
        for row in 0..region.rows() {
            for col in 0..region.columns() {
                let [i, j] = region.index(col, row);
                out.push(f(
                    ratio(i, mc.size[0], fine[0]),
                    ratio(j, mc.size[1], fine[1]),
                ));
            }
        }
        out
    }

    /// Runs both levels and joins the tiles into the world's field (tiles
    /// in parallel, each through a fork of `store`). `stage` sees the
    /// joined heights as `tiles`.
    pub fn run(
        &self,
        store: &mut dyn Store,
        stage: &mut dyn FnMut(&str, &[f32]),
    ) -> Result<Generated, String> {
        self.check()?;
        let m = self.run_macro(store)?;
        let [tx, tz] = self.detail.tiles;
        let jobs: Vec<([u32; 2], Mutex<Forked>)> = (0..tz)
            .flat_map(|z| (0..tx).map(move |x| [x, z]))
            .map(|at| (at, Mutex::new(store.fork())))
            .collect();
        let tiles = og_lanes::map(og_lanes::Site::Worldgen, &jobs, 1, |(at, s)| {
            let mut s = s.lock().expect("a tile's store");
            self.tile(&m, *at, &mut **s)
        });
        let (cols, rows) = (self.columns() as usize, self.rows() as usize);
        let n = cols * rows;
        let mut heights = vec![0.0f32; n];
        let mut control: Option<Vec<u8>> = None;
        for tile in tiles {
            let tile = tile?;
            let side = tile.region.size[0] as usize;
            let [c0, r0] = tile.region.start.map(|v| v as usize);
            for j in 0..side {
                let at = (r0 + j) * cols + c0;
                heights[at..at + side].copy_from_slice(&tile.heights[j * side..][..side]);
            }
            if let Some(pages) = &tile.control {
                let per = side * side * 4;
                let count = pages.len() / per;
                let out = control.get_or_insert_with(|| vec![0; n * 4 * count]);
                for (p, page) in pages.chunks(per).enumerate() {
                    for j in 0..side {
                        let at = (p * n + (r0 + j) * cols + c0) * 4;
                        out[at..at + side * 4].copy_from_slice(&page[j * side * 4..][..side * 4]);
                    }
                }
            }
        }
        stage("tiles", &heights);
        Ok(Generated {
            heights,
            control,
            river_length: m.river_length,
            holes: None,
            water: m.water.clone(),
            roads: m.roads.clone(),
            sites: m.sites.clone(),
            plots: m.plots.clone(),
        })
    }
}

// ── stages ───────────────────────────────────────────────────────────────

/// The uniform cubic B-spline of control points `p` at `t` (0 to 1
/// between `p[1]` and `p[2]`). It does not pass through them: it damps
/// what changes from one macro sample to the next (a coast or a river cut
/// a sample wide, which an interpolating spline draws as the macro grid's
/// staircase) and keeps what spans several, so the macro grid never shows
/// in the detail (stream I, 2048 m island at 8 m macro samples).
fn cubic([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    let u = 1.0 - t;
    (u * u * u * a
        + (3.0 * t3 - 6.0 * t2 + 4.0) * b
        + (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) * c
        + t3 * d)
        * (1.0 / 6.0)
}

/// `f` (a macro field, no halo) at macro sample coordinates `[u, v]`,
/// bicubic B-spline, clamped at its edges.
fn upsample(f: &Field<f32>, u: f64, v: f64) -> f32 {
    let (cols, rows) = (f.region.columns() as i64, f.region.rows() as i64);
    let (iu, iv) = (u.floor(), v.floor());
    let (tu, tv) = ((u - iu) as f32, (v - iv) as f32);
    let (iu, iv) = (iu as i64, iv as i64);
    let at = |c: i64, r: i64| f.at(c.clamp(0, cols - 1) as usize, r.clamp(0, rows - 1) as usize);
    let row = |r: i64| cubic([at(iu - 1, r), at(iu, r), at(iu + 1, r), at(iu + 2, r)], tu);
    cubic([row(iv - 1), row(iv), row(iv + 1), row(iv + 2)], tv)
}

/// Fine sample `i` of `f` along an axis of `m` macro samples, in macro
/// sample coordinates: a ratio of whole counts, the same in every tile.
fn ratio(i: i64, m: u32, f: u32) -> f64 {
    (i as f64 * f64::from(m - 1)) / f64::from(f - 1)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The detail level's source: the macro heights under each fine sample
/// plus the detail noise, and the macro flow under it.
struct SourceStage {
    m: Macro,
    /// The world's fine samples along x and z.
    fine: [u32; 2],
    noise: Option<DetailNoise>,
    seed: u32,
}

impl Stage for SourceStage {
    fn kind(&self) -> &'static str {
        "detail.source"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "gathered", "hold", "shore"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u64(self.m.key);
        h.write_u32(u32::from(self.m.gathered.is_some()));
        h.write_u32(self.fine[0]);
        h.write_u32(self.fine[1]);
        match &self.noise {
            None => h.write_u32(0),
            Some(n) => {
                h.write_u32(1);
                h.write_u32(n.fbm.seed);
                h.write_u32(n.fbm.kind as u32);
                h.write_u32(n.fbm.octaves);
                float(
                    h,
                    &[
                        n.fbm.frequency,
                        n.fbm.lacunarity,
                        n.fbm.gain,
                        n.amplitude,
                        n.warp,
                        n.altitude[0],
                        n.altitude[1],
                        n.floor,
                    ],
                );
            }
        }
        h.write_u32(self.seed);
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let r = cx.region;
        let mc = self.m.heights.region;
        // One smooth Perlin octave at the noise's first wavelength: a
        // warp's finer octaves (or a ridged one's creases) steepen its
        // gradient past 1, where the domain folds over itself and every
        // crease of the noise repeats as parallel ridges along the slopes
        // (stream I, 80 m of three-octave warp at 420 m).
        let warp = |seed: u32, f: &Fbm| Fbm {
            seed,
            kind: og_core::noise::NoiseKind::Perlin,
            octaves: 1,
            ..*f
        };
        let noise = self.noise.map(|n| {
            (
                n,
                warp(n.fbm.seed ^ 0x5bd1_e995, &n.fbm),
                warp(n.fbm.seed ^ 0x1b87_3593, &n.fbm),
            )
        });
        let mut heights = Vec::with_capacity(r.len());
        let mut gathered = Vec::with_capacity(r.len());
        let mut hold = Vec::with_capacity(r.len());
        let mut shore = Vec::with_capacity(r.len());
        // Each sample's nearest river segment within its band: its
        // distance, index and position along it (the earlier on a tie).
        let near = self.nearest(cx);
        // The pads that reach this region (with its halo).
        let (lo, hi) = (
            cx.lattice.position(r.index(0, 0)),
            cx.lattice.position(r.index(r.columns() - 1, r.rows() - 1)),
        );
        let pads: Vec<&Pad> = self
            .m
            .pads
            .iter()
            .filter(|p| {
                p.bounds[1][0] >= lo[0]
                    && p.bounds[0][0] <= hi[0]
                    && p.bounds[1][1] >= lo[1]
                    && p.bounds[0][1] <= hi[1]
            })
            .collect();
        for row in 0..r.rows() {
            for col in 0..r.columns() {
                let [i, j] = r.index(col, row);
                let (u, v) = (
                    ratio(i, mc.size[0], self.fine[0]),
                    ratio(j, mc.size[1], self.fine[1]),
                );
                let base = upsample(&self.m.heights, u, v);
                let mut h = base;
                let p = cx.lattice.position([i, j]);
                if let Some((n, wx, wz)) = &noise {
                    let [x, z] = p;
                    let (x, z) = if n.warp > 0.0 {
                        (
                            x + f64::from(n.warp * wx.at_world(x, z)),
                            z + f64::from(n.warp * wz.at_world(x, z)),
                        )
                    } else {
                        (x, z)
                    };
                    let [a, b] = n.altitude;
                    let fade = if a < b {
                        n.floor + (1.0 - n.floor) * smoothstep((base - a) / (b - a))
                    } else {
                        1.0
                    };
                    h += fade * n.amplitude * n.fbm.at_world(x, z);
                }
                // Graded ground: a road's bed and a plot's bank keep the
                // macro heights, a plot's pad its own height, re-levelled
                // at the fine spacing (the macro grid would round it).
                let mut held = 0.0f32;
                for w in &self.m.graded {
                    held = held.max(upsample(w, u, v).clamp(0.0, 1.0));
                }
                h += (base - h) * held;
                for pad in &pads {
                    let d = crate::settle::outside(&pad.footprint, p);
                    if d > pad.bank {
                        continue;
                    }
                    let t = if pad.bank > 0.0 {
                        (1.0 - d / pad.bank) as f32
                    } else {
                        1.0
                    };
                    let w = smoothstep(t);
                    // Its own mask holds it at the macro heights too:
                    // the pad re-levels wherever it weighs as much.
                    if w > 0.0 && w >= held {
                        h += (pad.height - h) * w;
                        held = w;
                    }
                }
                // A lake's ground under its level.
                if let Some([mask, levels]) = &self.m.lakes {
                    let at =
                        |v: f64, n: u32| (v.round() as i64).clamp(0, i64::from(n) - 1) as usize;
                    let level = levels.at(at(u, mc.size[0]), at(v, mc.size[1]));
                    if !level.is_nan() && upsample(mask, u, v) >= 0.5 {
                        h = h.min(level - LAKE_UNDER);
                    }
                }
                // A river's channel at the fine spacing: a bowl from its
                // water's edge to its depth, banks cut at their angle of
                // repose and faded out past their reach; only lowered.
                let mut wet = self
                    .m
                    .shore
                    .as_ref()
                    .map_or(1.0e6, |s| upsample(s, u, v).max(0.0));
                let (d, k, t) = near[row * r.columns() + col];
                if k != u32::MAX {
                    let c = &self.m.channels[k as usize];
                    let lerp = |p: [f32; 2]| p[0] + (p[1] - p[0]) * t;
                    let (level, depth) = (lerp(c.level), lerp(c.depth));
                    let half = lerp(c.half).max(0.75 * cx.lattice.spacing[0] as f32);
                    let d = d as f32;
                    let (profile, keep) = if d <= half {
                        let u = d / half;
                        (level - depth * (1.0 - u * u), 1.0)
                    } else {
                        let out = d - half;
                        (
                            level + out * BANK_RISE,
                            smoothstep((BANK_REACH + BANK_FADE - out) / BANK_FADE),
                        )
                    };
                    h += (h.min(profile) - h) * keep;
                    held = held.max(smoothstep((half + BANK_HOLD - d) / BANK_HOLD));
                    wet = wet.min((d - half).max(0.0));
                }
                heights.push(h);
                hold.push(held);
                shore.push(wet);
                gathered.push(
                    self.m
                        .gathered
                        .as_ref()
                        .map_or(0.0, |g| upsample(g, u, v).max(0.0)),
                );
            }
        }
        let field = |data| Layer::F32(Field { region: r, data });
        Ok(vec![
            field(heights),
            field(gathered),
            field(hold),
            field(shore),
        ])
    }
}

impl SourceStage {
    /// Each sample of `cx.region`'s nearest river segment within its band
    /// (distance, index, position along it; `u32::MAX`: none). A segment
    /// reaches a sample by its distance alone, so every tile finds the
    /// same one.
    fn nearest(&self, cx: &Context) -> Vec<(f64, u32, f32)> {
        let r = cx.region;
        let (cols, rows) = (r.columns(), r.rows());
        let first = r.index(0, 0);
        let sp = cx.lattice.spacing;
        let mut near = vec![(f64::INFINITY, u32::MAX, 0.0f32); cols * rows];
        let band = f64::from(BANK_REACH + BANK_FADE);
        for (k, c) in self.m.channels.iter().enumerate() {
            let axis = |lo: f64, hi: f64, s: f64, first: i64, n: usize| {
                let a = (lo / s).ceil() as i64 - first;
                let b = (hi / s).floor() as i64 - first;
                (a.max(0), b.min(n as i64 - 1))
            };
            let (c0, c1) = axis(c.bounds[0][0], c.bounds[1][0], sp[0], first[0], cols);
            let (r0, r1) = axis(c.bounds[0][1], c.bounds[1][1], sp[1], first[1], rows);
            if c1 < c0 || r1 < r0 {
                continue;
            }
            let [a, b] = c.ends;
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dz * dz;
            for row in r0 as usize..=r1 as usize {
                for col in c0 as usize..=c1 as usize {
                    let [x, z] = cx.lattice.position(r.index(col, row));
                    let t = if l2 > 0.0 {
                        (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (px, pz) = (a[0] + dx * t - x, a[1] + dz * t - z);
                    let d = (px * px + pz * pz).sqrt();
                    let t = t as f32;
                    let half = f64::from(c.half[0] + (c.half[1] - c.half[0]) * t);
                    let slot = &mut near[row * cols + col];
                    if d <= half + band && d < slot.0 {
                        *slot = (d, k as u32, t);
                    }
                }
            }
        }
        near
    }
}

/// Walking-scale breakup over the detail steps' heights (`heights`) given
/// the source's (`source`): [`DetailBreakup`].
struct BreakupStage(DetailBreakup);

impl Stage for BreakupStage {
    fn kind(&self) -> &'static str {
        "detail.breakup"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights", "source"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(1)
    }
    fn params(&self, h: &mut StableHasher) {
        let b = &self.0;
        h.write_u32(b.fbm.seed);
        h.write_u32(b.fbm.kind as u32);
        h.write_u32(b.fbm.octaves);
        float(
            h,
            &[
                b.fbm.frequency,
                b.fbm.lacunarity,
                b.fbm.gain,
                b.amplitude,
                b.soil,
                b.slope[0],
                b.slope[1],
                b.scour,
            ],
        );
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (h, s) = (i[0].f32()?, i[1].f32()?);
        let b = &self.0;
        let sp = [cx.lattice.spacing[0] as f32, cx.lattice.spacing[1] as f32];
        let [lo, hi] = b.slope;
        Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
            let (c1, r1) = (c + 1, r + 1);
            let v = h.at(c1, r1);
            let gx = (h.at(c1 + 1, r1) - h.at(c1 - 1, r1)) / (2.0 * sp[0]);
            let gz = (h.at(c1, r1 + 1) - h.at(c1, r1 - 1)) / (2.0 * sp[1]);
            let slope = atan_degrees((gx * gx + gz * gz).sqrt());
            let steep = if lo < hi {
                smoothstep((slope - lo) / (hi - lo))
            } else {
                f32::from(u8::from(slope >= lo))
            };
            let moved = (v - s.at(c1, r1)) / b.scour;
            let rock = steep.max(smoothstep(-moved)) * (1.0 - smoothstep(moved));
            let [x, z] = cx.lattice.position(cx.region.index(c, r));
            let a = b.amplitude * (b.soil + (1.0 - b.soil) * rock);
            v + a * b.fbm.at_world(x, z)
        }))])
    }
}

/// Graded ground through a detail step: the step's heights pulled back to
/// the source's by the source's hold, so a road bed or a levelled pad
/// stays as graded after erosion and the rest.
struct HoldStage;

impl Stage for HoldStage {
    fn kind(&self) -> &'static str {
        "detail.hold"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights", "source", "hold"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (h, s, w) = (i[0].f32()?, i[1].f32()?, i[2].f32()?);
        Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
            let (h, w) = (h.at(c, r), w.at(c, r));
            if w > 0.0 { h + (s.at(c, r) - h) * w } else { h }
        }))])
    }
}
