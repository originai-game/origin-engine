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
//! detail: roads are graded again at the fine spacing, plot banks hold the
//! macro heights, levelled pads their height, lakes their basin under their
//! level, and each river's channel is carved again at the fine spacing from
//! its macro centreline (a bowl to its water level, banks at a soil's angle
//! of repose). The source's hold weight pulls every detail step back to them.

use super::recipe::decode_waters;
use super::recipe::{ClampStage, MaterialsStage, PAGES, ShoreStage, TerracesStage, compose, float};
use super::water::{BANK_HOLD, Carve};
use super::{Generated, Input, Materials, Plot, Recipe, Road, Step, Waters};
use crate::analyse::atan_degrees;
use crate::corridor::{Banks, Bed, banks};
use crate::graph::{Context, Graph, Layer, Port, Reach, Stage, Store};
use crate::pavement::Pavement;
use crate::region::{Field, Lattice, Region};
use crate::simulate::{Fluvial, FluvialBlocks, Thermal};
use crate::vary::Vary;
use og_core::hash::StableHasher;
use og_core::noise::Fbm;
use og_render_data::TerrainData;
use og_render_data::terrain::MAX_TERRAIN_LAYERS;
use og_render_data::terrain_edits::{Edit, Edits, Rect};
use std::cell::RefCell;
use std::collections::BTreeMap;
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
    Gullies(super::Gullies),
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
    /// The address of the world's -x, -z tile. A tile's address is its
    /// place, not a count from the world's corner: tile `a`'s first sample
    /// stands at lattice index `a * (samples - 1)`, so the world's zero is
    /// the corner of tile 0, and a world grown on its -x or -z side keeps
    /// its tiles' addresses, noises, strata and erosion blocks.
    pub first: [i32; 2],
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
    /// `gathered` without the rivers' water, which runs in their channels:
    /// a sample a river runs over or beside carries its own alone. What cuts
    /// the ground past a waterline: read off `gathered`, the spacing between
    /// macro samples spread a river's water over its banks, and they were
    /// cut deeper than its bed (none: no rivers).
    beside: Option<Arc<Field<f32>>>,
    /// The macro heights' node key: a tile's cache key covers it.
    key: u64,
    /// The macro rivers' length in metres.
    pub river_length: f32,
    /// Each macro roads step's weight field, then each plots step's mask
    /// (and the lakes'), then what each edge step levelled: the ground the
    /// macro level graded.
    graded: Vec<Arc<Field<f32>>>,
    /// The macro level's paint overlay (roads, plots, edits), one field
    /// per layer channel, composed over each tile's materials.
    overlay: Arc<[Field<f32>]>,
    /// The levelled pads, which the detail level levels again at its own
    /// spacing.
    pads: Arc<[Pad]>,
    /// The roads the macro roads steps laid.
    pub roads: Vec<Road>,
    /// Those roads' beds, which the detail level grades again at its own
    /// spacing.
    beds: Arc<RoadBeds>,
    /// The sites the macro roads steps chose: x, z and score.
    pub sites: Vec<[f32; 3]>,
    /// The plots the macro plots steps laid.
    pub plots: Vec<Plot>,
    /// The macro water stage's rivers and lakes, in the lattice's frame
    /// (metres from the world's -x, -z corner, the fine lattice's too).
    pub water: Option<Waters>,
    /// Metres from each macro sample to the nearest water.
    shore: Option<Arc<Field<f32>>>,
    /// Metres of scree laid by the macro thermal stage, if any.
    scree: Option<Arc<Field<f32>>>,
    /// Each macro sample's lake (1 in one, else 0) and its level (NaN: no
    /// lake).
    lakes: Option<[Arc<Field<f32>>; 2]>,
    /// The macro rivers' channels, carved again at the fine spacing.
    carve: Arc<Carve>,
}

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

/// The roads to grade on the fine lattice, in lattice metres from the world's
/// -x, -z corner.
#[derive(Clone, Debug, Default)]
struct RoadBeds {
    roads: Pavement,
    /// Each road's banks on the macro level's ground, and its stations'
    /// lowest and highest x and z.
    beds: Vec<(Vec<Banks>, [[f64; 2]; 2])>,
}

impl RoadBeds {
    fn add(&mut self, road: &Road, half: [f64; 2], ground: crate::ground::Ground) {
        let stations: Vec<_> = (road.stations.iter())
            .map(|s| s.map(f64::from))
            .map(|[x, y, z, d]| [x + half[0], y, z + half[1], d])
            .collect();
        let bridges = road.bridges.iter().map(|b| b.map(f64::from)).collect();
        let Some(road) = crate::pavement::Road::new(
            &stations,
            bridges,
            road.section.clone(),
            &road.vary,
            &road.lies,
        ) else {
            return;
        };
        let end = |f: fn(f64, f64) -> f64, from: f64| {
            [0, 2].map(|k| stations.iter().map(|s| s[k]).fold(from, f))
        };
        self.beds.push((
            banks(ground, &road.line, &road.section),
            [end(f64::min, f64::MAX), end(f64::max, f64::MIN)],
        ));
        self.roads.add(road);
    }

    /// The beds on `lattice` that reach the box from `lo` to `hi`, each wide
    /// enough that no triangle under its section leaves it.
    fn near(&self, lattice: &Lattice, lo: [f64; 2], hi: [f64; 2]) -> Vec<Bed<'_>> {
        let [dx, dz] = lattice.spacing;
        let roads = self.roads.roads().iter().zip(&self.beds).enumerate();
        roads
            .filter_map(|(i, (road, (banks, [from, to])))| {
                let bed = Bed {
                    line: &road.line,
                    section: &road.section,
                    shape: road.shape.as_ref(),
                    // The macro level paints them.
                    vary: &Vary::EVEN,
                    lies: &[],
                    spreads: &[],
                    skip: &road.bridges,
                    banks,
                    wide: (dx * dx + dz * dz).sqrt(),
                    past: road.section.fade(dx.max(dz)),
                    after: Some((&self.roads, i)),
                };
                let band = bed.band();
                let near = (0..2).all(|k| from[k] - band <= hi[k] && to[k] + band >= lo[k]);
                near.then_some(bed)
            })
            .collect()
    }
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
    /// Metres to the nearest water over `region`, when the macro level has a
    /// water stage.
    pub shore: Option<Vec<f32>>,
    /// Metres of scree over `region`, when macro or detail ran thermal erosion.
    pub scree: Option<Vec<f32>>,
}

/// The detail graph's output ports for one tile.
struct DetailOutputs {
    heights: Port,
    control: Vec<Port>,
    shore: Option<Port>,
    scree: Option<Port>,
}

/// A store forked for one tile's thread.
type Forked = Box<dyn Store + Send>;

/// The most samples along a side of a tiled terrain joined into one field
/// ([`Tiled::run`]); its tiles made one by one have no such bound.
pub const MAX_TILED_SAMPLES: u32 = 16385;

/// The most tiles along a side.
pub const MAX_TILES: u32 = 4096;

/// How far from the world's zero a sample may stand, in samples and in
/// metres: og.terrain.create's own bound.
const MAX_AWAY: f64 = 4.0e6;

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
    /// samples, index 0 the world's zero.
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

    /// The lattice index of the world's -x, -z corner sample.
    fn start(&self) -> [i64; 2] {
        self.region(self.detail.first).start
    }

    /// Tile `at`'s samples on the lattice.
    pub fn region(&self, at: [i32; 2]) -> Region {
        let q = i64::from(self.detail.samples - 1);
        Region {
            start: at.map(|a| i64::from(a) * q),
            size: [self.detail.samples; 2],
            halo: 0,
        }
    }

    /// Metres from the world's zero to its middle, which its macro level
    /// lays its roads, sites and plots about.
    pub fn middle(&self) -> [f32; 2] {
        let l = self.lattice();
        let (start, size) = (self.start(), [self.columns(), self.rows()]);
        [0, 1].map(|k| ((start[k] as f64 + f64::from(size[k] - 1) * 0.5) * l.spacing[k]) as f32)
    }

    /// Refuses what the levels would not run as stated.
    pub fn check(&self) -> Result<(), String> {
        self.macro_level.check()?;
        let d = &self.detail;
        for (key, v) in [("detail.tilesX", d.tiles[0]), ("detail.tilesZ", d.tiles[1])] {
            if !(1..=MAX_TILES).contains(&v) {
                return Err(format!(
                    "{key}: expected an integer in 1..={MAX_TILES}, got {v}"
                ));
            }
        }
        if !(17..=4097).contains(&d.samples) {
            return Err(format!(
                "detail.samples: expected an integer in 17..=4097, got {}",
                d.samples
            ));
        }
        let (start, spacing) = (self.start(), self.lattice().spacing);
        for (k, n) in [self.columns(), self.rows()].into_iter().enumerate() {
            let far = start[k].abs().max((start[k] + i64::from(n - 1)).abs()) as f64;
            if far.max(far * spacing[k]) > MAX_AWAY {
                return Err(format!(
                    "detail: the world reaches {far} samples, {:.0} m, from its zero; at most {MAX_AWAY} of either",
                    far * spacing[k]
                ));
            }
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
        // The steps' numbers as the single recipe checks them. If the macro
        // level ran a thermal step, detail materials reading `Input::Talus`
        // can read its upsampled scree even without a detail thermal step.
        let macro_thermal = self.macro_level.steps.iter().find_map(|s| match s {
            Step::Thermal(t) => Some(*t),
            _ => None,
        });
        let mut steps = Vec::new();
        if let Some(t) = macro_thermal {
            steps.push(Step::Thermal(t));
        }
        steps.extend(d.steps.iter().map(|s| match s {
            DetailStep::Erosion(e) => Step::Erosion(*e),
            DetailStep::Gullies(t) => Step::Gullies(*t),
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
        .map_err(|e| {
            let adjusted = if macro_thermal.is_some()
                && let Some(rest) = e.strip_prefix("stages[")
                && let Some((idx, tail)) = rest.split_once(']')
                && let Ok(n) = idx.parse::<usize>()
                && n > 0
            {
                format!("stages[{}]{tail}", n - 1)
            } else {
                e
            };
            format!("detail.{adjusted}")
        })
    }

    /// Runs the macro level over the whole world, reading and keeping its
    /// stages in `store`.
    pub fn run_macro(&self, store: &mut dyn Store) -> Result<Macro, String> {
        let m = &self.macro_level;
        let (g, out) = m.graph()?;
        if !out.cliffs.is_empty() {
            return Err("cliffs: a tiled terrain's detail moves the ground its macro cliffs would stand on; list cliffs on an untiled terrain".into());
        }
        if !out.caves.is_empty() {
            return Err("caves: a tiled terrain's detail moves the ground they open in; list caves on an untiled terrain".into());
        }
        let mut wanted = vec![out.heights];
        wanted.extend(&out.lengths);
        wanted.extend(out.gathered);
        for (l, h, w) in &out.roads {
            wanted.extend([*w, *l, *h]);
        }
        wanted.extend(&out.sites);
        for (p, k) in &out.plots {
            wanted.extend([*k, *p]);
        }
        wanted.extend(&out.overlay);
        wanted.extend(out.water.iter().flatten());
        wanted.extend(out.shore);
        wanted.extend(out.scree);
        wanted.extend(&out.levelled);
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
        let mut beds = RoadBeds::default();
        let half = self.extent().map(|v| f64::from(v) * 0.5);
        let lattice = m.lattice();
        let ground = crate::ground::Ground::new(&lattice, &heights);
        let sections = m.steps.iter().enumerate().filter_map(|(k, s)| match s {
            Step::Roads(r) => Some((k, r)),
            _ => None,
        });
        for (_, (step, r)) in out.roads.iter().zip(sections) {
            let (Some(Layer::F32(weight)), Some(Layer::Table(lines)), Some(Layer::F32(laid))) =
                (layers.next(), layers.next(), layers.next())
            else {
                return Err("a macro roads stage's weight, lines or heights are missing".into());
            };
            graded.push(Arc::new(weight));
            for mut road in Road::from_table(&lines, &r.section, &r.vary, step) {
                let laid = crate::ground::Ground::new(&lattice, &laid);
                road.carry(half, laid, ground);
                beds.add(&road, half, ground);
                roads.push(road);
            }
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
        let scree = match out.scree {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(Arc::new(f)),
                _ => return Err("the macro thermal stage's scree is not a field".into()),
            },
            None => None,
        };
        for _ in &out.levelled {
            match layers.next() {
                Some(Layer::F32(f)) => graded.push(Arc::new(f)),
                _ => return Err("a macro edge stage's weight is not a field".into()),
            }
        }
        let mut carve = Carve::default();
        let (mut lakes, mut beside) = (None, None);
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
            // The channels as the macro water stage carved them: its
            // levee stands its freeboard over the water.
            let rise = m
                .steps
                .iter()
                .find_map(|s| match s {
                    Step::Water(w) => Some(w.freeboard),
                    _ => None,
                })
                .unwrap_or(0.0);
            let l = m.lattice();
            let small = l.spacing[0].min(l.spacing[1]) as f32;
            carve = Carve::new(&w.rivers, rise, small);
            let source = m.steps.iter().find_map(|s| match s {
                Step::Water(w) => Some(w.source),
                _ => None,
            });
            if let (Some(g), Some(shore), Some(source)) = (&gathered, &shore, source) {
                let [dx, dz] = l.spacing;
                let (most, near) = (source / (dx * dz) as f32, 2.0 * dx.max(dz) as f32);
                beside = Some(Arc::new(Field::from_fn(region, |c, r| {
                    let (x, z) = ((c as f64 * dx) as f32, (r as f64 * dz) as f32);
                    let reached = carve.at(x, z, 0.0, false, 0.0).edge.is_finite();
                    let carried = g.at(c, r) >= most && shore.at(c, r) <= near;
                    if reached || carried { 1.0 } else { g.at(c, r) }
                })));
            }
        }
        Ok(Macro {
            heights,
            gathered,
            beside,
            key,
            river_length,
            graded,
            overlay: overlay.into(),
            pads: pads.into(),
            roads,
            beds: Arc::new(beds),
            sites,
            plots,
            water,
            shore,
            scree,
            lakes,
            carve: Arc::new(carve),
        })
    }

    fn source(&self, m: &Macro) -> SourceStage {
        SourceStage {
            m: m.clone(),
            fine: [self.columns(), self.rows()],
            start: self.start(),
            noise: self.detail.noise,
            seed: self.macro_level.seed,
        }
    }

    /// The ground under `m`'s rivers, at any point of the world, with the
    /// `edits` made to it.
    pub fn ground<'a>(&self, m: &Macro, edits: Option<&'a Edits>) -> Ground<'a> {
        let source = self.source(m);
        Ground {
            noise: source.warped(),
            lattice: self.lattice(),
            read: RefCell::default(),
            edits,
            source,
        }
    }

    /// The detail graph over `m`: the heights', control pages', shore and scree ports.
    fn graph(&self, m: &Macro) -> Result<(Graph, DetailOutputs), String> {
        let mut g = Graph::new();
        let sea = self.macro_level.sea;
        let [sx, sz] = self.extent();
        let src = g.add(self.source(m), &[])?;
        let mut h = g.port(src, "heights")?;
        let (source, hold) = (h, g.port(src, "hold")?);
        let (gathered, cutting) = (g.port(src, "gathered")?, g.port(src, "cutting")?);
        let shore = m
            .shore
            .is_some()
            .then(|| g.port(src, "shore"))
            .transpose()?;
        let macro_cell = {
            let l = self.macro_level.lattice();
            (l.spacing[0] * l.spacing[1]) as f32
        };
        let mut control = Vec::new();
        let mut ridges = None;
        // Macro scree baseline, accumulated with any detail thermal steps.
        let mut scree = m
            .scree
            .is_some()
            .then(|| g.port(src, "scree"))
            .transpose()?;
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
                    let stage = FluvialBlocks {
                        fluvial: Fluvial { sea, ..*e },
                        cell: macro_cell,
                    };
                    let n = g.add(stage, &[h, gathered, cutting, hold])?;
                    g.port(n, "height")?
                }
                DetailStep::Gullies(filter) => {
                    let n = g.add(*filter, &[h])?;
                    ridges = Some(g.port(n, "ridges")?);
                    g.port(n, "heights")?
                }
                DetailStep::Thermal(t) => {
                    let n = g.add(*t, &[h])?;
                    let s = g.port(n, "scree")?;
                    scree = Some(match scree {
                        Some(prev) => {
                            let sum = g.add(AddStage, &[prev, s])?;
                            g.port(sum, "sum")?
                        }
                        None => s,
                    });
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
                        ridges: m.reads_gullies(),
                        rock: false,
                        rubble: false,
                        walls: false,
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
                        inputs.push(match shore {
                            Some(p) => p,
                            None => {
                                let dry = g.add(DryStage, &[])?;
                                g.port(dry, "shore")?
                            }
                        });
                    }
                    if stage.talus {
                        inputs.push(scree.ok_or("detail materials: talus reads a thermal step's scree; list one before them")?);
                    }
                    if stage.ridges {
                        inputs.push(ridges.ok_or(
                            "detail materials: ridge and drainage require a gullies stage",
                        )?);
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
        Ok((
            g,
            DetailOutputs {
                heights: h,
                control,
                shore,
                scree,
            },
        ))
    }

    /// Tile `at` over the macro level `m`, reading and keeping its stages
    /// in `store`.
    pub fn tile(&self, m: &Macro, at: [i32; 2], store: &mut dyn Store) -> Result<Tile, String> {
        self.tile_with_halo(m, at, 0, store)
    }

    /// [`Self::tile`] and `halo` samples more on every side: its
    /// neighbours' own, bit for bit, and past the world's edges the same
    /// ground continued.
    pub fn tile_with_halo(
        &self,
        m: &Macro,
        at: [i32; 2],
        halo: u32,
        store: &mut dyn Store,
    ) -> Result<Tile, String> {
        let Detail { tiles, first, .. } = &self.detail;
        let inside =
            |k: usize| (0..i64::from(tiles[k])).contains(&(i64::from(at[k]) - i64::from(first[k])));
        if !(inside(0) && inside(1)) {
            return Err(format!(
                "tile {at:?} is outside the world's {} × {} tiles from {first:?}",
                tiles[0], tiles[1]
            ));
        }
        let (g, out) = self.graph(m)?;
        let region = self.region(at).with_halo(halo);
        let mut wanted = vec![out.heights];
        wanted.extend(out.shore);
        wanted.extend(out.scree);
        wanted.extend(&out.control);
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
        let shore = match out.shore {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("a tile's shore distance is not a field".into()),
            },
            None => None,
        };
        let scree = match out.scree {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("a tile's scree is not a field".into()),
            },
            None => None,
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
            shore,
            scree,
        })
    }

    /// The sites and plots tile `at` owns: those whose point (a plot's
    /// footprint's centre) lies in it, a point on a shared edge owned by
    /// the tile on its +x or +z side, so each belongs to one tile.
    pub fn owned(&self, m: &Macro, at: [i32; 2]) -> (Vec<[f32; 3]>, Vec<Plot>) {
        let [sx, sz] = self.extent();
        let ([tx, tz], [fx, fz]) = (self.detail.tiles, self.detail.first);
        let owns = |x: f32, z: f32| {
            let cell = |v: f32, s: f32, n: u32, first: i32| {
                first + (((v / s + 0.5) * n as f32).floor().max(0.0) as u32).min(n - 1) as i32
            };
            [cell(x, sx, tx, fx), cell(z, sz, tz, fz)] == at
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
        let [x, z] = self.start();
        let mut out = Vec::with_capacity(region.len());
        for row in 0..region.rows() {
            for col in 0..region.columns() {
                let [i, j] = region.index(col, row);
                out.push(f(
                    ratio(i - x, mc.size[0], fine[0]),
                    ratio(j - z, mc.size[1], fine[1]),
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
        let (c, r) = (self.columns(), self.rows());
        if c.max(r) > MAX_TILED_SAMPLES {
            return Err(format!(
                "detail: the world is {c} × {r} samples; at most {MAX_TILED_SAMPLES} along a side in one field: make its tiles one by one (og.terrain.stream, og.procgen.terrainTile)"
            ));
        }
        let m = self.run_macro(store)?;
        let ([tx, tz], first) = (self.detail.tiles, self.detail.first);
        let jobs: Vec<([i32; 2], Mutex<Forked>)> = (0..tz as i32)
            .flat_map(|z| (0..tx as i32).map(move |x| [first[0] + x, first[1] + z]))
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
        let mut shore: Option<Vec<f32>> = None;
        let mut scree: Option<Vec<f32>> = None;
        for ((at, _), tile) in jobs.iter().zip(tiles) {
            let tile = tile?;
            let side = tile.region.size[0] as usize;
            let [c0, r0] = [0, 1].map(|k| (at[k] - first[k]) as usize * (side - 1));
            let stitch = |dst: &mut [f32], src: &[f32]| {
                for j in 0..side {
                    let at = (r0 + j) * cols + c0;
                    dst[at..at + side].copy_from_slice(&src[j * side..][..side]);
                }
            };
            stitch(&mut heights, &tile.heights);
            if let Some(src) = &tile.shore {
                let dst = shore.get_or_insert_with(|| vec![0.0; n]);
                stitch(dst, src);
            }
            if let Some(src) = &tile.scree {
                let dst = scree.get_or_insert_with(|| vec![0.0; n]);
                stitch(dst, src);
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
            cliffs: Vec::new(),
            faceless: Vec::new(),
            spots: Vec::new(),
            found: Vec::new(),
            shore,
            scree,
            aprons: None,
            volumes: Vec::new(),
            volume_envelopes: Vec::new(),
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

use og_core::math::smoothstep01 as smoothstep;

/// The detail level's source: the macro heights under each fine sample
/// plus the detail noise, and the macro flow under it.
struct SourceStage {
    m: Macro,
    /// The world's fine samples along x and z.
    fine: [u32; 2],
    /// The world's first sample: the macro level's index 0 stands there.
    start: [i64; 2],
    noise: Option<DetailNoise>,
    seed: u32,
}

/// The source at one fine sample.
struct Sourced {
    /// The macro sample coordinates under it.
    under: [f64; 2],
    height: f32,
    /// How much of `height` every detail step keeps (0 to 1).
    held: f32,
    /// Metres past the nearest river's waterline (under 0: in its water).
    edge: f32,
    /// How much of `height` is a river's or a lake's bed (0 to 1).
    bed: f32,
    /// How much of it is a levelled pad's (1 on the pad, less on its bank).
    pad: f32,
}

/// The detail noise and the two that push its domain.
type Warped = Option<(DetailNoise, Fbm, Fbm)>;

impl SourceStage {
    /// A lattice index from the world's corner, as the macro level lays things.
    fn local(&self, [i, j]: [i64; 2]) -> [i64; 2] {
        [i - self.start[0], j - self.start[1]]
    }

    fn warped(&self) -> Warped {
        // One smooth Perlin octave at the noise's first wavelength: a
        // warp's finer octaves (or a ridged one's creases) steepen its
        // gradient past 1, where the domain folds over itself and every
        // crease of the noise repeats as parallel ridges along the slopes
        // (stream I, 80 m of three-octave warp at 420 m).
        let warp = |seed: u32, f: &Fbm| Fbm {
            seed,
            kind: og_core::noise::NoiseKind::Perlin,
            octaves: 1,
            ping_pong: 0.0,
            ..*f
        };
        self.noise.map(|n| {
            (
                n,
                warp(n.fbm.seed ^ 0x5bd1_e995, &n.fbm),
                warp(n.fbm.seed ^ 0x1b87_3593, &n.fbm),
            )
        })
    }

    /// The source at lattice index `index`; `pads` holds those that reach it.
    fn at<'a>(
        &self,
        lattice: &Lattice,
        index: [i64; 2],
        noise: &Warped,
        pads: impl Iterator<Item = &'a Pad>,
    ) -> Sourced {
        let mc = self.m.heights.region;
        let [i, j] = self.local(index);
        let (u, v) = (
            ratio(i, mc.size[0], self.fine[0]),
            ratio(j, mc.size[1], self.fine[1]),
        );
        let base = upsample(&self.m.heights, u, v);
        let mut h = base;
        let p = lattice.position([i, j]);
        if let Some((n, wx, wz)) = noise {
            let [x, z] = lattice.position(index);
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
        let mut level = 0.0f32;
        for pad in pads {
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
                level = w;
            }
        }
        // A lake's ground under its level.
        let mut lake = false;
        if let Some([mask, levels]) = &self.m.lakes {
            let at = |v: f64, n: u32| (v.round() as i64).clamp(0, i64::from(n) - 1) as usize;
            let level = levels.at(at(u, mc.size[0]), at(v, mc.size[1]));
            if !level.is_nan() && upsample(mask, u, v) >= 0.5 {
                h = h.min(level - LAKE_UNDER);
                lake = true;
            }
        }
        // A river's channel at the fine spacing: the macro water
        // stage's own profile ([`Carve`]).
        let [dx, dz] = lattice.spacing;
        let apart = (dx * dx + dz * dz).sqrt() as f32;
        let [x, z] = [p[0] as f32, p[1] as f32];
        let c = self.m.carve.at(x, z, h, lake, apart);
        // A point of the bed lies on a triangle whose corners stand up to a
        // cell's diagonal off it.
        let past = c.past_bed - apart;
        let bed = smoothstep((BANK_HOLD - past) / BANK_HOLD);
        Sourced {
            under: [u, v],
            height: c.height,
            held: held.max(bed),
            edge: c.edge,
            bed: bed.max(f32::from(u8::from(lake))),
            pad: level,
        }
    }

    /// Grades the roads' beds into `sourced`, the source over `region` (from
    /// the world's corner): a macro cell may be wider than the road.
    fn pave(&self, lattice: &Lattice, region: Region, sourced: &mut [Sourced]) {
        let lo = lattice.position(region.index(0, 0));
        let hi = lattice.position(region.index(region.columns() - 1, region.rows() - 1));
        let near = self.m.beds.near(lattice, lo, hi);
        if near.is_empty() {
            return;
        }
        let field = |data| Field { region, data };
        let mut heights = field(sourced.iter().map(|s| s.height).collect());
        let mut weight = field(vec![0.0; region.len()]);
        for bed in near {
            let mut from = field(vec![f32::INFINITY; region.len()]);
            bed.grade(
                lattice,
                &mut heights,
                Some(&mut weight),
                Some(&mut from),
                None,
            );
            let level = (bed.section.half() + bed.wide) as f32;
            for (s, d) in sourced.iter_mut().zip(from.data) {
                s.held = s.held.max(smoothstep(1.0 - (d - level) / bed.past as f32));
            }
        }
        for ((s, h), road) in sourced.iter_mut().zip(heights.data).zip(weight.data) {
            // A plot is laid after the roads: its pad holds, and its bank
            // gives way to a road's section.
            let pad = if s.pad < 1.0 {
                s.pad * (1.0 - road)
            } else {
                1.0
            };
            s.height = h + (s.height - h) * s.bed.max(pad);
        }
    }
}

/// The ground a tiled world's detail steps start from, at any point and
/// with no tile made. Every step keeps it under a river's water and a
/// quarter of the river's width past it, so there it is the ground the
/// tiles draw; elsewhere erosion moves theirs from it.
pub struct Ground<'a> {
    source: SourceStage,
    noise: Warped,
    lattice: Lattice,
    edits: Option<&'a Edits>,
    /// The fine samples read so far: points along a river share theirs, and
    /// each costs some 10 µs. Kept as long as the ground is.
    read: RefCell<BTreeMap<[i64; 2], f32>>,
}

/// Samples along a side of the squares edited ground is read in.
const EDITED: u32 = 16;

impl Ground<'_> {
    /// Metres up at `x`, `z` metres from the world's -x, -z corner (the
    /// frame of [`Macro::water`]), on the triangles a terrain draws between
    /// its fine samples.
    pub fn height(&self, x: f64, z: f64) -> f32 {
        let [u, v] = [x / self.lattice.spacing[0], z / self.lattice.spacing[1]];
        let (c, r) = (u.floor(), v.floor());
        let [i0, j0] = self.source.start;
        let at = |i: i64, j: i64| self.sample([i0 + c as i64 + i, j0 + r as i64 + j]);
        let corners = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
        og_core::math::heightfield_triangle(corners, (u - c) as f32, (v - r) as f32).0
    }

    /// The height at a lattice index.
    fn sample(&self, index: [i64; 2]) -> f32 {
        if let Some(&h) = self.read.borrow().get(&index) {
            return h;
        }
        let side = i64::from(EDITED);
        let block = Rect {
            start: index.map(|i| (i.div_euclid(side) * side) as i32),
            size: [EDITED; 2],
        };
        let mut read = Vec::new();
        match self.edits.filter(|e| !e.over(block).is_empty()) {
            None => read.push((index, self.bare(index))),
            Some(edits) => {
                let d = self.edited(edits, block);
                let past = i64::from(block.start[0] - d.start[0]);
                for (i, j) in (0..side).flat_map(|j| (0..side).map(move |i| (i, j))) {
                    let at = [i + i64::from(block.start[0]), j + i64::from(block.start[1])];
                    read.push((at, d.at(i + past, j + past)));
                }
            }
        }
        let mut kept = self.read.borrow_mut();
        kept.extend(read);
        kept[&index]
    }

    /// `block` with its edits made, and around it what they read there: a
    /// smoothing brush reads a sample's neighbours, one more for each such
    /// brush laid over another.
    fn edited(&self, edits: &Edits, block: Rect) -> TerrainData {
        let grown = |n: u32| Rect {
            start: block.start.map(|v| v - n as i32),
            size: block.size.map(|v| v + 2 * n),
        };
        let smooth = |e: &&&Edit| matches!(e, Edit::Brush(b) if b.mode == 3);
        let mut past = 0;
        let (rect, over) = loop {
            let rect = grown(past);
            let over = edits.over(rect);
            let n = over.iter().filter(smooth).count() as u32;
            if n <= past {
                break (rect, over);
            }
            past = n;
        };
        let [columns, rows] = rect.size;
        let size = edits.cell * og_core::glam::UVec2::new(columns - 1, rows - 1).as_vec2();
        let mut d = TerrainData::flat(size, columns, rows);
        d.start = rect.start;
        d.heights = (0..columns * rows)
            .map(|k| [k % columns, k / columns])
            .map(|k| self.bare([0, 1].map(|a| i64::from(rect.start[a]) + i64::from(k[a]))))
            .collect();
        for e in over {
            e.apply(&mut d, 1);
        }
        d
    }

    /// The recipe's height at a lattice index.
    fn bare(&self, index: [i64; 2]) -> f32 {
        let [x, z] = self.lattice.position(self.source.local(index));
        let pads = self.source.m.pads.iter().filter(|p| {
            let [lo, hi] = p.bounds;
            (lo[0]..=hi[0]).contains(&x) && (lo[1]..=hi[1]).contains(&z)
        });
        let mut one = [self.source.at(&self.lattice, index, &self.noise, pads)];
        let region = Region {
            start: self.source.local(index),
            size: [1, 1],
            halo: 0,
        };
        self.source.pave(&self.lattice, region, &mut one);
        one[0].height
    }
}

impl Stage for SourceStage {
    fn kind(&self) -> &'static str {
        "detail.source"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        match (self.m.shore.is_some(), self.m.scree.is_some()) {
            (false, false) => &["heights", "gathered", "cutting", "hold"],
            (true, false) => &["heights", "gathered", "cutting", "hold", "shore"],
            (false, true) => &["heights", "gathered", "cutting", "hold", "scree"],
            (true, true) => &["heights", "gathered", "cutting", "hold", "shore", "scree"],
        }
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u64(self.m.key);
        h.write_u32(u32::from(self.m.gathered.is_some()));
        h.write_u32(u32::from(self.m.shore.is_some()));
        h.write_u32(u32::from(self.m.scree.is_some()));
        h.write_u32(self.fine[0]);
        h.write_u32(self.fine[1]);
        h.write_u64(self.start[0] as u64);
        h.write_u64(self.start[1] as u64);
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
                        n.fbm.ping_pong,
                        n.fbm.height_weight,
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
        let noise = self.warped();
        let mut heights = Vec::with_capacity(r.len());
        let mut gathered = Vec::with_capacity(r.len());
        let mut cutting = Vec::with_capacity(r.len());
        let mut hold = Vec::with_capacity(r.len());
        let mut shore = self.m.shore.as_ref().map(|_| Vec::with_capacity(r.len()));
        let mut scree = self.m.scree.as_ref().map(|_| Vec::with_capacity(r.len()));
        // Metres from the world's corner, as the macro level lays things.
        let local = |index| self.local(index);
        // The pads that reach this region (with its halo).
        let (lo, hi) = (
            cx.lattice.position(local(r.index(0, 0))),
            cx.lattice
                .position(local(r.index(r.columns() - 1, r.rows() - 1))),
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
        let lines: Vec<usize> = (0..r.rows()).collect();
        let sourced: Vec<Vec<Sourced>> =
            og_lanes::map(og_lanes::Site::Worldgen, &lines, 8, |&row| {
                (0..r.columns())
                    .map(|col| self.at(cx.lattice, r.index(col, row), &noise, pads.iter().copied()))
                    .collect::<Vec<_>>()
            });
        let mut sourced: Vec<Sourced> = sourced.into_iter().flatten().collect();
        let from_corner = Region {
            start: local(r.start),
            ..r
        };
        self.pave(cx.lattice, from_corner, &mut sourced);
        for Sourced {
            under: [u, v],
            height,
            held,
            edge,
            ..
        } in sourced
        {
            heights.push(height);
            hold.push(held);
            if let (Some(macro_shore), Some(out)) = (&self.m.shore, &mut shore) {
                let wet = upsample(macro_shore, u, v).max(0.0).min(edge.max(0.0));
                out.push(wet);
            }
            if let (Some(macro_scree), Some(out)) = (&self.m.scree, &mut scree) {
                out.push(upsample(macro_scree, u, v).max(0.0));
            }
            let flow = |f: &Option<Arc<Field<f32>>>| f.as_ref().map(|g| upsample(g, u, v).max(0.0));
            let all = flow(&self.m.gathered).unwrap_or(0.0);
            gathered.push(all);
            // Under a river's water its own; past it the ground's.
            let own = flow(&self.m.beside).filter(|_| edge > 0.0);
            cutting.push(own.map_or(all, |v| v.min(all)));
        }
        let field = |data| Layer::F32(Field { region: r, data });
        let mut out = vec![field(heights), field(gathered), field(cutting), field(hold)];
        if let Some(shore) = shore {
            out.push(field(shore));
        }
        if let Some(scree) = scree {
            out.push(field(scree));
        }
        Ok(out)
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
                b.fbm.ping_pong,
                b.fbm.height_weight,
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

/// Distance to water for detail materials when the macro level has no water
/// stage: everywhere far, never surfaced as `Tile::shore`.
struct DryStage;

impl Stage for DryStage {
    fn kind(&self) -> &'static str {
        "detail.dry"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["shore"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        Ok(vec![Layer::F32(Field {
            region: cx.region,
            data: vec![1.0e6; cx.region.len()],
        })])
    }
}

/// Sums two non-negative fields (macro scree baseline plus detail thermal
/// scree) pointwise so adjacent tiles agree bit for bit.
struct AddStage;

impl Stage for AddStage {
    fn kind(&self) -> &'static str {
        "detail.add"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["a", "b"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["sum"]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (a, b) = (i[0].f32()?, i[1].f32()?);
        Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
            a.at(c, r) + b.at(c, r)
        }))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::NoStore;
    use crate::terrain::{Source, Water};

    fn sloped_heights(cols: u32, rows: u32) -> Arc<[f32]> {
        let mut h = Vec::with_capacity((cols * rows) as usize);
        for r in 0..rows {
            for c in 0..cols {
                let x = c as f32 / (cols - 1) as f32;
                let z = r as f32 / (rows - 1) as f32;
                // Steep hill on one side sloping down to a basin below sea level.
                let hill = (1.0 - x) * 40.0 + ((z - 0.5).abs() * 12.0);
                h.push(hill - 10.0);
            }
        }
        h.into()
    }

    fn base_tiled(
        macro_steps: Vec<Step>,
        detail_steps: Vec<DetailStep>,
        sea: Option<f32>,
    ) -> Tiled {
        let (cols, rows) = (17, 17);
        Tiled {
            macro_level: Recipe {
                columns: cols,
                rows,
                size: [64.0, 64.0],
                seed: 7,
                sea,
                control: None,
                holes: None,
                source: Source::Heights(sloped_heights(cols, rows)),
                steps: macro_steps,
            },
            detail: Detail {
                tiles: [2, 2],
                samples: 17,
                first: [0; 2],
                noise: None,
                steps: detail_steps,
                breakup: None,
            },
        }
    }

    #[test]
    fn gullies_follow_the_same_gradient_across_a_tile_edge() {
        let filter = super::super::Gullies {
            wavelength: 24.0,
            strength: 0.1,
            octaves: 2,
            fade: [0.0; 2],
        };
        let tiled = base_tiled(Vec::new(), vec![DetailStep::Gullies(filter)], None);
        let m = tiled.run_macro(&mut NoStore).unwrap();
        let west = tiled.tile(&m, [0, 0], &mut NoStore).unwrap();
        let east = tiled.tile(&m, [1, 0], &mut NoStore).unwrap();
        let side = tiled.detail.samples as usize;
        for r in 0..side {
            assert_eq!(
                west.heights[r * side + side - 1].to_bits(),
                east.heights[r * side].to_bits()
            );
        }
    }

    #[test]
    fn a_tiled_world_ends_level_at_its_edge_and_keeps_its_bits_inside() {
        use crate::terrain::Edge;
        use og_core::bounds::Form;
        // Off the middle and longer along x, so x and z cannot be swapped.
        let (lo, hi) = ([-22.0f32, -28.0], [30.0f32, 16.0]);
        let world = |edge: bool| {
            let steps = edge.then(|| {
                Step::Edge(Edge {
                    form: Form::Ellipse,
                    min: Some(lo),
                    max: Some(hi),
                    corners: Vec::new(),
                    height: -20.0,
                    keep: 0.0,
                    width: 3.0,
                    wander: 2.0,
                    wavelength: 12.0,
                })
            });
            let mut t = base_tiled(
                steps.into_iter().collect(),
                vec![DetailStep::Terraces {
                    base: 0.3,
                    step: 3.0,
                    blend: 0.4,
                    run: 0.0,
                }],
                None,
            );
            t.detail.first = [-3, 5];
            t.detail.noise = Some(DetailNoise {
                fbm: Fbm {
                    frequency: 0.1,
                    ..Fbm::default()
                },
                amplitude: 25.0,
                warp: 0.0,
                altitude: [0.0; 2],
                floor: 1.0,
            });
            t
        };
        let make = |t: &Tiled| t.run(&mut NoStore, &mut |_, _| {}).unwrap().heights;
        let (ended, open) = (make(&world(true)), make(&world(false)));
        let side = 33;
        let (mut past, mut within, mut rough) = (0, 0, 0.0f32);
        for (k, (&h, &o)) in ended.iter().zip(&open).enumerate() {
            let p = [k % side, k / side].map(|v| v as f32 * 2.0 - 32.0);
            let far = |grow: f32| -> f32 {
                (0..2)
                    .map(|a| {
                        let half = (hi[a] - lo[a]) * 0.5 + grow;
                        let v = (p[a] - (lo[a] + hi[a]) * 0.5) / half;
                        v * v
                    })
                    .sum()
            };
            // The macro samples stand 4 m apart: two of them past what they say.
            if far(8.0) > 1.0 {
                past += 1;
                rough = rough.max((o + 20.0).abs());
                assert!((h + 20.0).abs() < 1e-3, "{p:?}: {h}");
            } else if far(-14.0) < 1.0 {
                within += 1;
                assert_eq!(h.to_bits(), o.to_bits(), "{p:?}");
            }
        }
        assert!(
            past > 100 && within > 15 && rough > 30.0,
            "{past} {within} {rough}"
        );
    }

    #[test]
    fn tiled_without_water_or_thermal_returns_none_not_sentinel() {
        let tiled = base_tiled(Vec::new(), Vec::new(), None);
        let made = tiled.run(&mut NoStore, &mut |_, _| {}).unwrap();
        assert!(
            made.shore.is_none(),
            "no water stage must yield shore: None"
        );
        assert!(
            made.scree.is_none(),
            "no thermal stage must yield scree: None"
        );
    }

    #[test]
    fn the_ground_under_a_river_is_the_one_its_tiles_draw() {
        use og_core::glam::{DVec2, Vec2};
        use og_render_data::terrain::TerrainHalo;
        use og_render_data::terrain::edit::Brush;
        let mut tiled = river_valley();
        let fbm = Fbm {
            seed: 5,
            frequency: 1.0 / 40.0,
            ..Fbm::default()
        };
        tiled.detail.first = [-2, 1];
        tiled.detail.noise = Some(DetailNoise {
            fbm,
            amplitude: 3.0,
            warp: 2.0,
            altitude: [0.0; 2],
            floor: 1.0,
        });
        tiled.detail.breakup = Some(DetailBreakup {
            fbm: Fbm {
                frequency: 0.2,
                ..fbm
            },
            amplitude: 0.5,
            soil: 0.5,
            slope: [20.0, 40.0],
            scour: 1.0,
        });
        // Wide enough that its bed ends past what its banks are cut over.
        let Step::Water(water) = &mut tiled.macro_level.steps[0] else {
            unreachable!()
        };
        water.width = 25.0;
        let m = tiled.run_macro(&mut NoStore).unwrap();
        let side = tiled.detail.samples;
        // Dug across the tiles' shared edges, in the river and beside it: a
        // stamp, two smoothing brushes over it and one raising the ground.
        let mid = m.water.as_ref().unwrap().rivers[0].stations.clone();
        let cross = mid
            .iter()
            .min_by(|a, b| (a.x - 256.0).abs().total_cmp(&(b.x - 256.0).abs()))
            .unwrap();
        let corner = tiled.region(tiled.detail.first).start;
        let origin = DVec2::new(corner[0] as f64, corner[1] as f64);
        let on = |x: f32, z: f32| DVec2::new(f64::from(x) * 0.5, f64::from(z) * 0.5) + origin;
        let brush = |mode, dx, dz, radius, strength| {
            Edit::Brush(Brush {
                mode,
                center: on(cross.x + dx, cross.z + dz),
                height: 0.0,
                radius,
                falloff: 0.5,
                strength,
                layer: 0,
            })
        };
        let at = on(cross.x, cross.z).as_ivec2();
        let mut edits = Edits::new(Vec2::splat(2.0), 1);
        let stamp = Edit::Stamp {
            hole: false,
            rect: Rect {
                start: [at.x - 6, at.y - 3],
                size: [11, 8],
            },
            values: (0..88)
                .map(|k| cross.level - 3.0 - (k % 7) as f32 * 0.2)
                .collect(),
        };
        for (n, e) in [
            stamp,
            brush(3, 3.0, 1.0, 14.0, 0.9),
            brush(0, -5.0, 6.0, 9.0, 1.5),
            brush(3, 1.0, -4.0, 11.0, 0.7),
        ]
        .into_iter()
        .enumerate()
        {
            edits.insert(n as u32 + 1, e);
        }
        let ground = tiled.ground(&m, Some(&edits));
        let bare = tiled.ground(&m, None);
        let mut dug = [0; 4];
        let across = (side - 1) as f32 * 2.0;
        // Made last to first: what is loaded does not matter to the ground.
        let mut tiles: Vec<_> = (0..4)
            .rev()
            .map(|k| {
                let at = [k % 2 - 2, k / 2 + 1];
                let tile = tiled.tile_with_halo(&m, at, 4, &mut NoStore).unwrap();
                let mut drawn = TerrainData::flat(Vec2::splat(across), side, side);
                let around = tile.region.size[0] + 8;
                let own = |k: u32| ((k / side + 4) * around + k % side + 4) as usize;
                drawn.start = tile.region.start.map(|v| v as i32);
                drawn.heights = (0..side * side).map(|k| tile.heights[own(k)]).collect();
                drawn.halo = Some(TerrainHalo {
                    samples: 4,
                    heights: tile.heights.into(),
                    holes: None,
                });
                for e in edits.over(Rect::of(&drawn)) {
                    e.apply(&mut drawn, 1);
                }
                drawn
            })
            .collect();
        tiles.reverse();
        let mut read = [0; 4];
        let mut widest = 0.0f32;
        for w in m
            .water
            .iter()
            .flat_map(|w| &w.rivers)
            .flat_map(|r| r.stations.windows(2))
        {
            let [a, b] = [&w[0], &w[1]].map(|p| Vec2::new(p.x, p.z));
            let Some(along) = (b - a).try_normalize() else {
                continue;
            };
            let width = w[0].width.min(w[1].width);
            widest = widest.max(width);
            for t in [0.0, 0.3, 0.7] {
                // The water, and a quarter of its width past each side.
                for k in -30..=30 {
                    let p = a.lerp(b, t) + along.perp() * (width * 0.025 * k as f32);
                    if p.min_element() < 0.0 || p.max_element() >= 2.0 * across {
                        continue;
                    }
                    let at = (p / across).floor();
                    let tile = (at.y * 2.0 + at.x) as usize;
                    let want = tiles[tile].height(p - (at + 0.5) * across);
                    let got = ground.height(f64::from(p.x), f64::from(p.y));
                    read[tile] += 1;
                    let was = bare.height(f64::from(p.x), f64::from(p.y));
                    dug[tile] += u32::from((got - was).abs() > 0.1);
                    assert!(
                        (got - want).abs() < 0.01,
                        "{k} at {p}: {got} against {want}"
                    );
                }
            }
        }
        assert!(dug.iter().filter(|&&n| n > 20).count() >= 2, "{dug:?}");
        assert!(widest > 20.0, "{widest} m wide");
        assert!(read.iter().filter(|&&n| n > 100).count() >= 2, "{read:?}");
    }

    /// A river down a bent valley, eroded: 2 × 2 tiles of 2 m cells.
    fn river_valley() -> Tiled {
        // A valley running down x, its floor bent, 8 m a macro sample.
        let (cols, rows) = (65u32, 65u32);
        let height = |i: u32| {
            let (x, z) = ((i % cols) as f32 * 8.0, (i / cols) as f32 * 8.0);
            let bend = (x - 256.0) * (x - 256.0) / 2048.0;
            60.0 - 0.04 * x + 0.5 * (z - 230.0 - bend).abs()
        };
        let water = Water {
            source: 8000.0,
            ..Water::default()
        };
        let erosion = Fluvial {
            steps: 40,
            erosion: 0.004,
            ..Fluvial::default()
        };
        let mut tiled = base_tiled(
            vec![Step::Water(water)],
            vec![DetailStep::Erosion(erosion)],
            None,
        );
        let heights: Vec<f32> = (0..cols * rows).map(height).collect();
        tiled.macro_level.columns = cols;
        tiled.macro_level.rows = rows;
        tiled.macro_level.size = [512.0; 2];
        tiled.macro_level.source = Source::Heights(heights.into());
        tiled.detail.samples = 129;
        tiled
    }

    #[test]
    fn detail_erosion_cuts_no_trench_beside_a_river() {
        let tiled = river_valley();
        let made = tiled.run(&mut NoStore, &mut |_, _| {}).unwrap();
        // What erosion took beside the river, and what it took further off.
        let mut bare = tiled.clone();
        bare.detail.steps.clear();
        let before = bare.run(&mut NoStore, &mut |_, _| {}).unwrap().heights;
        let shore = made.shore.as_ref().unwrap();
        let side = tiled.columns() as usize;
        let (mut beside, mut off) = (Vec::new(), Vec::new());
        for r in 20..side - 20 {
            for c in 20..side - 20 {
                let i = r * side + c;
                let cut = before[i] - made.heights[i];
                match shore[i] {
                    d if d > 0.0 && d < 24.0 => beside.push(cut),
                    d if d > 48.0 => off.push(cut),
                    _ => {}
                }
            }
        }
        let least = |v: &[f32]| v.iter().copied().fold(f32::INFINITY, f32::min);
        let most = |v: &[f32]| v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(beside.len() > 1000 && off.len() > 1000);
        // The river's own water runs in its channel: it neither digs a trench
        // beside it nor leaves its load there.
        assert!(
            most(&beside) <= most(&off),
            "{} against {}",
            most(&beside),
            most(&off)
        );
        assert!(least(&beside) >= -1.0, "raised by {}", -least(&beside));
    }

    #[test]
    fn tiled_with_water_produces_fine_shore_matching_macro_water() {
        let water = Water {
            source: 32.0,
            ..Water::default()
        };
        let tiled = base_tiled(vec![Step::Water(water)], Vec::new(), Some(2.0));
        let m = tiled.run_macro(&mut NoStore).unwrap();
        assert!(m.shore.is_some());
        let t00 = tiled.tile(&m, [0, 0], &mut NoStore).unwrap();
        let t10 = tiled.tile(&m, [1, 0], &mut NoStore).unwrap();
        let s00 = t00.shore.as_ref().expect("tile shore");
        let s10 = t10.shore.as_ref().expect("tile shore");
        let side = tiled.detail.samples as usize;
        // Shared vertical seam between tile (0,0) right edge and tile (1,0) left edge.
        for r in 0..side {
            assert_eq!(s00[r * side + (side - 1)], s10[r * side]);
        }

        let made = tiled.run(&mut NoStore, &mut |_, _| {}).unwrap();
        let shore = made.shore.expect("stitched shore");
        assert_eq!(shore.len(), (tiled.columns() * tiled.rows()) as usize);
        assert!(shore.iter().all(|&v| v.is_finite() && v >= 0.0));
        // Must have real wet samples near water (0 m) and dry samples (> 0 m), not 1e6 sentinel.
        assert!(shore.iter().any(|&v| v < 1.0));
        assert!(shore.iter().any(|&v| v > 2.0 && v < 1.0e5));
    }

    #[test]
    fn tiled_thermal_macro_and_detail_produce_seamless_scree() {
        let thermal = Thermal {
            iterations: 8,
            talus: 20.0,
            rate: 0.5,
            ..Thermal::default()
        };

        // 1. Macro-only Thermal
        let macro_only = base_tiled(vec![Step::Thermal(thermal)], Vec::new(), None);
        let m = macro_only.run_macro(&mut NoStore).unwrap();
        assert!(m.scree.is_some());
        let t00 = macro_only.tile(&m, [0, 0], &mut NoStore).unwrap();
        let t10 = macro_only.tile(&m, [1, 0], &mut NoStore).unwrap();
        let side = macro_only.detail.samples as usize;
        for r in 0..side {
            assert_eq!(
                t00.scree.as_ref().unwrap()[r * side + (side - 1)],
                t10.scree.as_ref().unwrap()[r * side],
                "macro scree must agree across shared tile edge"
            );
        }
        let made_macro = macro_only.run(&mut NoStore, &mut |_, _| {}).unwrap();
        let macro_scree = made_macro.scree.expect("macro-only scree");
        assert_eq!(
            macro_scree.len(),
            (macro_only.columns() * macro_only.rows()) as usize
        );
        assert!(macro_scree.iter().any(|&v| v > 0.0));

        // 2. Detail-only Thermal
        let detail_only = base_tiled(Vec::new(), vec![DetailStep::Thermal(thermal)], None);
        let m = detail_only.run_macro(&mut NoStore).unwrap();
        assert!(m.scree.is_none());
        let t00 = detail_only.tile(&m, [0, 0], &mut NoStore).unwrap();
        let t10 = detail_only.tile(&m, [1, 0], &mut NoStore).unwrap();
        for r in 0..side {
            assert_eq!(
                t00.scree.as_ref().unwrap()[r * side + (side - 1)],
                t10.scree.as_ref().unwrap()[r * side],
                "detail scree must agree across shared tile edge"
            );
        }
        let made_detail = detail_only.run(&mut NoStore, &mut |_, _| {}).unwrap();
        let detail_scree = made_detail.scree.expect("detail-only scree");
        assert!(detail_scree.iter().any(|&v| v > 0.0));

        // 3. Macro + Detail Thermal accumulates cleanly and agrees across seams
        let both = base_tiled(
            vec![Step::Thermal(thermal)],
            vec![DetailStep::Thermal(thermal)],
            None,
        );
        let m = both.run_macro(&mut NoStore).unwrap();
        let t00 = both.tile(&m, [0, 0], &mut NoStore).unwrap();
        let t10 = both.tile(&m, [1, 0], &mut NoStore).unwrap();
        for r in 0..side {
            assert_eq!(
                t00.scree.as_ref().unwrap()[r * side + (side - 1)],
                t10.scree.as_ref().unwrap()[r * side],
                "accumulated scree must agree across shared tile edge"
            );
        }
        let made_both = both.run(&mut NoStore, &mut |_, _| {}).unwrap();
        let both_scree = made_both.scree.expect("combined scree");
        assert!(both_scree.iter().any(|&v| v > 0.0));
    }
}
