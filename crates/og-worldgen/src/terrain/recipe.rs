//! A terrain as a stage list: a source, then steps in the order the game
//! lists them, each a node of the stage graph, so a cache skips every step
//! before the first one that changed.

use super::water::{self, Lake, RiverPoint, Water, Waters};
use super::{
    Band, Generated, Input, Mask, Materials, NoiseSource, constraints, flow, material_inputs,
    material_page, noise, shore, terraces,
};
use crate::edit::{self, EditLayer};
use crate::graph::{Context, Graph, Layer, Port, Reach, Stage, Store, Table};
use crate::region::{Field, Lattice, Region};
use crate::simulate::{self, Fluvial, Thermal};
use og_core::hash::StableHasher;
use og_render_data::terrain::MAX_TERRAIN_LAYERS;
use std::sync::Arc;

mod beach;
mod check;
mod compile;
mod dunes;
mod edge;
mod erosion_filter;
mod evaluate;

pub use beach::Beach;
pub use dunes::Dunes;
pub use edge::Edge;

/// A terrain: `columns` × `rows` samples over `size` metres, made by its
/// source and then each step in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub columns: u32,
    pub rows: u32,
    /// Extent along x and z in metres; the samples span it edge to edge.
    pub size: [f32; 2],
    /// Seeds the noise, the erosion's drops and the moisture noise.
    pub seed: u32,
    /// The sea level: shore flattens around it, flow drains into it and
    /// rivers stop at it.
    pub sea: Option<f32>,
    pub source: Source,
    /// The control map the steps start from: pages of `columns` × `rows`
    /// RGBA8 samples, one after another (a materials step replaces it).
    pub control: Option<Arc<[u8]>>,
    /// The holes the steps start from: one byte per cell, `(columns - 1)`
    /// × `(rows - 1)`, non-zero cut out.
    pub holes: Option<Arc<[u8]>>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Noise(NoiseSource),
    /// Row-major metres, `columns` × `rows`, used as they are.
    Heights(Arc<[f32]>),
}

/// One step of a recipe. Each reads the heights the step before it wrote.
/// Whatever reads drainage routes the heights it reads on the one drainage
/// erosion routes on ([`crate::hydrology`]): `Water` the ground as it
/// stands, roads' fords and bridges the ground they are laid on, and
/// `Materials` bands on wetness, moisture or flow the final ground, so no
/// step reads a drainage the ground has since left. Bands on water read the
/// distance to the water of the `Water` step before them.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Fluvial erosion over the whole terrain (its edge and the sea are
    /// the outlets; the recipe's sea level is its `sea`).
    Erosion(Fluvial),
    Gullies(Gullies),
    Thermal(Thermal),
    /// Steps `step` metres tall counted from `base`, each rising over the
    /// last `blend` of its step.
    Terraces {
        base: f32,
        step: f32,
        blend: f32,
        run: f32,
    },
    /// Sand heaped on the ground by the wind ([`Dunes`]).
    Dunes(Dunes),
    /// A sandy shore along a waterline ([`Beach`]).
    Beach(Beach),
    /// Flattens the band `width` metres either side of the sea level.
    Shore {
        width: f32,
    },
    /// Lakes and rivers on the latest flow, their channels carved
    /// ([`water`]). At most one, and no step after it changes the ground
    /// but roads, which bridge its rivers or ford them in their beds,
    /// plots, which keep clear of its water, and streets.
    Water(Water),
    /// Limits the heights to `[low, high]` metres.
    Clamp([f32; 2]),
    /// The ground eased to one height at an outline ([`Edge`]).
    Edge(Edge),
    Channels(Vec<constraints::Channel>),
    /// Blends toward the source's heights: `weights` (empty: none) per
    /// sample, 1 within `border` samples of the edge.
    Preserve {
        weights: Arc<[f32]>,
        border: u32,
    },
    /// Roads routed over the heights as they stand (their rivers from the
    /// drainage, when they ford or bridge) and conformed into them as
    /// corridors ([`crate::corridor`]); each part of their section with a
    /// layer paints its band into the paint overlay laid over the
    /// materials, over what earlier steps painted and under what later ones
    /// paint.
    /// Points are terrain-centred metres. A later step that moves the
    /// ground carries the stored stations with it (bridges keep theirs).
    Roads(crate::road::Roads),
    /// Plots along the latest roads step's roads, near its sites; `layer`
    /// paints them on that layer into the paint overlay. Each
    /// plot's stored ground (mean, lowest, highest, slope) is measured on
    /// the final heights.
    Plots {
        plots: crate::settle::Plots,
        layer: Option<u32>,
    },
    /// The material control map over the heights as they stand. No step
    /// after it moves the ground: it classifies the final slopes, heights
    /// and cuts, and what roads, plots, streets and edits paint lies over
    /// it.
    Materials(Materials),
    /// An edit layer over the heights, the paint overlay and the holes as
    /// they stand, in metres about the terrain's centre
    /// ([`crate::edit`]).
    Edit(EditLayer),
    /// Streets laid where they are given (a district's) and conformed by
    /// the grader roads are, then the lots between them levelled as plots
    /// are; their sections' parts paint as a roads step's do. Points are
    /// terrain-centred metres.
    Streets(crate::road::Streets),
    /// The cliffs of the ground as it stands cut into scarps, each a
    /// stepped ground under a bedded rock face ([`crate::cliffs`]). After
    /// the corridors, before the materials. With a mask, as far as they lie in
    /// it; what an earlier step has built on stays that step's.
    Cliffs(crate::cliffs::Cliffs, Option<crate::edit::Mask>),
    /// Caves in the hills as they stand ([`crate::caves`]), each cutting
    /// the place before its mouth into the ground and the cells its rock
    /// replaces out as holes. After the cliffs, before the materials.
    /// Mouths are metres about the terrain's centre.
    Caves(Vec<crate::caves::Plan>),
    /// The ground steeper than loose earth lies cut by gullies and stepped
    /// by its beds ([`crate::steep`]). After the corridors and the cliffs,
    /// whose ground it keeps, as it does the water's.
    Slopes(crate::steep::Steep),
    /// Signed-distance 3D volumes (caves, tunnels, arches, overhangs) carved
    /// into or added onto the ground ([`crate::volume::Volumes`]). Points are
    /// terrain-centred metres; cuts terrain holes and extracts watertight meshes.
    Volumes(crate::volume::Volumes),
}

impl Step {
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Erosion(_) => "erosion",
            Step::Gullies(_) => "gullies",
            Step::Thermal(_) => "thermal",
            Step::Terraces { .. } => "terraces",
            Step::Dunes(_) => "dunes",
            Step::Beach(_) => "beach",
            Step::Shore { .. } => "shore",
            Step::Water(_) => "water",
            Step::Clamp(_) => "clamp",
            Step::Edge(_) => "edge",
            Step::Channels(_) => "channels",
            Step::Preserve { .. } => "preserve",
            Step::Roads(_) => "roads",
            Step::Plots { .. } => "plots",
            Step::Materials(_) => "materials",
            Step::Edit(_) => "edit",
            Step::Streets(_) => "streets",
            Step::Cliffs(..) => "cliffs",
            Step::Slopes(_) => "slopes",
            Step::Volumes(_) => "volumes",
            Step::Caves(_) => "caves",
        }
    }
}

/// The ports a recipe's graph answers.
pub struct Outputs {
    pub heights: Port,
    /// One RGBA8 page per four layers, up to the highest layer a rule
    /// paints: the overlay composed over the base; empty with neither.
    pub control: Vec<Port>,
    /// The control map under the overlay: the given one or the latest
    /// materials step's (empty: none, which composes as layer 0).
    pub base: Vec<Port>,
    /// What the roads, plots and edit steps paint, composed in step
    /// order: pages of premultiplied layer weights, each sample's sum the
    /// share of the base it replaces (empty: nothing painted).
    pub overlay: Vec<Port>,
    /// River lengths in metres, summed in order as `f32`.
    pub lengths: Vec<Port>,
    /// Each roads step's roads' stations (a table), the heights it left
    /// (which later steps' moves of the ground are read against) and its
    /// weight field.
    pub roads: Vec<(Port, Port, Port)>,
    /// Each roads step's sites (a table).
    pub sites: Vec<Port>,
    /// Each plots step's plots (a table) and its mask.
    pub plots: Vec<(Port, Port)>,
    /// The water step's rivers, lakes and lake map.
    pub water: Option<[Port; 3]>,
    /// Each cliffs step's faces' vertices and triangles and its steep
    /// samples (tables), and the layer they are drawn with.
    pub cliffs: Vec<([Port; 3], Option<u32>, f32)>,
    /// The ground each cliffs step with a mask reads it on.
    pub found: Vec<Port>,
    /// The water step's metres to the nearest water (0 in it).
    pub shore: Option<Port>,
    /// The latest thermal step's scree.
    pub scree: Option<Port>,
    /// How far each edge step levelled each sample (0 to 1).
    pub levelled: Vec<Port>,
    /// Every cliffs step's aprons, read as their largest.
    pub aprons: Vec<Port>,
    /// The latest flow step's samples gathered through each sample.
    pub gathered: Option<Port>,
    /// The holes (one byte per cell), when the recipe starts from some or
    /// an edit or volume stage cuts them.
    pub holes: Option<Port>,
    /// Each cave's vertices, triangles, meshes and spots (tables).
    pub caves: Vec<[Port; 4]>,
    /// Each volumes stage's extracted surface mesh port (`Layer::Mesh`).
    pub volumes: Vec<Port>,
}

impl Recipe {
    /// The lattice its samples stand on: the f32 cell size, widened.
    pub fn lattice(&self) -> Lattice {
        let [sx, sz] = self.extent();
        Lattice {
            spacing: [
                f64::from(sx / (self.columns - 1) as f32),
                f64::from(sz / (self.rows - 1) as f32),
            ],
        }
    }

    /// Its samples: one tile from the lattice's origin, no halo.
    pub fn region(&self) -> Region {
        Region {
            start: [0, 0],
            size: [self.columns, self.rows],
            halo: 0,
        }
    }

    fn extent(&self) -> [f32; 2] {
        [self.size[0].max(1e-3), self.size[1].max(1e-3)]
    }
}

/// Paints `weight` onto layer `layer` of the control pages: each sample's
/// weights scaled by 1 − w, then w added to the layer's channel.
pub(super) fn paint(control: &mut [u8], weight: &[f32], layer: usize) {
    let n = weight.len();
    let pages = control.len() / (n * 4);
    if layer / 4 >= pages {
        return;
    }
    for (i, &w) in weight.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        let w = w.min(1.0);
        for page in 0..pages {
            for k in 0..4 {
                let at = (page * n + i) * 4 + k;
                let mut v = f32::from(control[at]) * (1.0 - w);
                if page * 4 + k == layer {
                    v += w * 255.0;
                }
                control[at] = (v + 0.5).floor().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// A paint node over `control` (no pages yet: blank ones) writing
/// `weight` onto `layer`; its control pages.
fn paint_step(
    g: &mut Graph,
    weight: Port,
    layer: u32,
    control: &[Port],
) -> Result<Vec<Port>, String> {
    let pages = [control.len(), control.len().max(layer as usize / 4 + 1)];
    let mut inputs = vec![weight];
    inputs.extend(control);
    let at = g.add(PaintStage { layer, pages }, &inputs)?;
    Ok((0..pages[1]).map(|slot| Port { node: at, slot }).collect())
}

// ── stages ───────────────────────────────────────────────────────────────

pub(super) fn float(h: &mut StableHasher, values: &[f32]) {
    for v in values {
        h.write_u32(v.to_bits());
    }
}

fn option(h: &mut StableHasher, v: Option<f32>) {
    match v {
        Some(v) => {
            h.write_u32(1);
            float(h, &[v]);
        }
        None => h.write_u32(0),
    }
}

/// The cell size in metres, as f32 (the lattice holds it exactly).
fn cell(cx: &Context) -> [f32; 2] {
    [cx.lattice.spacing[0] as f32, cx.lattice.spacing[1] as f32]
}

fn heights(cx: &Context, data: Vec<f32>) -> Layer {
    Layer::F32(Field {
        region: cx.region,
        data,
    })
}

fn u32s<'a>(layer: &'a Layer, what: &str) -> Result<&'a [u32], String> {
    match layer {
        Layer::U32(f) => Ok(&f.data),
        _ => Err(format!("{what}: expected a u32 field")),
    }
}

macro_rules! slots {
    ($kind:literal, [$($r:literal),*], [$($w:literal),*], $reach:expr) => {
        fn kind(&self) -> &'static str {
            $kind
        }
        fn reads(&self) -> &'static [&'static str] {
            &[$($r),*]
        }
        fn writes(&self) -> &'static [&'static str] {
            &[$($w),*]
        }
        fn reach(&self) -> Reach {
            $reach
        }
    };
}

struct NoiseStage {
    noise: NoiseSource,
    size: [f32; 2],
}

impl Stage for NoiseStage {
    // Normalised over the whole field, so global.
    slots!("noise", [], ["heights"], Reach::Global);
    fn params(&self, h: &mut StableHasher) {
        let NoiseSource {
            height,
            octaves,
            frequency,
            lacunarity,
            gain,
            warp,
            mask,
        } = self.noise;
        float(h, &self.size);
        float(h, &height);
        h.write_u32(octaves);
        float(h, &[frequency, lacunarity, gain, warp]);
        match mask {
            Mask::None => h.write_u32(0),
            Mask::Island(v) => {
                h.write_u32(1);
                float(h, &[v]);
            }
            Mask::Ridge(v) => {
                h.write_u32(2);
                float(h, &[v]);
            }
        }
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let r = cx.region;
        let (cols, rows, halo) = (r.size[0] as usize, r.size[1] as usize, r.halo as usize);
        let v = noise(&self.noise, cx.seed, cols, rows, halo, self.size);
        Ok(vec![heights(cx, v)])
    }
}

/// The given heights, `size` samples from lattice index 0.
struct HeightsStage {
    heights: Arc<[f32]>,
    size: [u32; 2],
}

impl Stage for HeightsStage {
    slots!("source", [], ["heights"], Reach::Global);
    fn params(&self, h: &mut StableHasher) {
        float(h, &self.heights);
    }
    /// The given samples over the terrain; a halo a later stage's reach
    /// asks for holds the nearest edge sample, as the slope fields clamp.
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        Ok(vec![Layer::F32(given(cx.region, self.size, &self.heights))])
    }
}

/// `data`, `size` samples row-major from lattice index 0, over `region`,
/// any halo past the terrain's edge holding the nearest edge sample: the
/// one fill of every given field (heights, control map, holes).
fn given<T: Copy>(region: Region, size: [u32; 2], data: &[T]) -> Field<T> {
    let at = |v: i64, n: u32| v.clamp(0, i64::from(n) - 1) as usize;
    Field::from_fn(region, |c, r| {
        let [x, z] = region.index(c, r);
        data[at(z, size[1]) * size[0] as usize + at(x, size[0])]
    })
}

/// [`Fluvial`] over the region it is given, the terrain's own edge and the
/// sea its outlets: one drainage over the whole terrain, global.
struct ErosionStage(Fluvial);

impl Stage for ErosionStage {
    slots!("erosion", ["heights"], ["heights"], Reach::Global);
    fn params(&self, h: &mut StableHasher) {
        self.0.hash(h);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let e = simulate::fluvial(i[0].f32()?, cx.lattice, &self.0).0;
        Ok(vec![heights(cx, e.height.data)])
    }
}

/// The filter reads one extra sample for the gradient, never a neighbouring output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gullies {
    pub wavelength: f32,
    pub strength: f32,
    pub octaves: u32,
    pub fade: [f32; 2],
}

impl Stage for Gullies {
    slots!(
        "gullies",
        ["heights"],
        ["heights", "ridges"],
        Reach::Local(1)
    );
    fn params(&self, h: &mut StableHasher) {
        float(h, &[self.wavelength, self.strength]);
        float(h, &self.fade);
        h.write_u32(self.octaves);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        use og_core::glam::Vec2;
        let input = i[0].f32()?;
        let [low, high] = self.fade;
        let mut ridges = Vec::with_capacity(cx.region.len());
        let ground = Field::from_fn(cx.region, |c, r| {
            let h = input.at(c + 1, r + 1);
            let weight = if high > low {
                og_core::math::smoothstep01((h - low) / (high - low))
            } else {
                1.0
            };
            if weight == 0.0 {
                ridges.push(0.0);
                return h;
            }
            let p = cx.lattice.position(cx.region.index(c, r));
            let slope = crate::analyse::gradient(cell(cx), input, c + 1, r + 1);
            let (delta, ridge) = erosion_filter::sample(
                Vec2::new(p[0] as f32, p[1] as f32),
                Vec2::from_array(slope),
                cx.seed,
                self.wavelength,
                self.strength,
                self.octaves,
            );
            ridges.push(weight * ridge);
            h + weight * delta
        });
        Ok(vec![Layer::F32(ground), heights(cx, ridges)])
    }
}

/// [`Thermal`] over the region it is given, its edge closed: global. Also
/// writes the scree it laid ([`simulate::scree`]).
struct ThermalStage(Thermal);

impl Stage for ThermalStage {
    slots!("thermal", ["heights"], ["heights", "scree"], Reach::Global);
    fn params(&self, h: &mut StableHasher) {
        self.0.params(h);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let e = simulate::thermal(i[0].f32()?, cx.lattice, &self.0);
        let scree = simulate::scree(&e).data;
        Ok(vec![heights(cx, e.height.data), heights(cx, scree)])
    }
}

pub(super) struct TerracesStage {
    pub(super) base: f32,
    pub(super) step: f32,
    pub(super) blend: f32,
    pub(super) run: f32,
}

impl Stage for TerracesStage {
    // One sample around for the slope the riser's run reads.
    slots!("terraces", ["heights"], ["heights"], Reach::Local(1));
    fn params(&self, h: &mut StableHasher) {
        float(h, &[self.base, self.step, self.blend, self.run]);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let out = terraces(
            cx.lattice,
            i[0].f32()?,
            self.base,
            self.step,
            self.blend,
            self.run,
        );
        Ok(vec![Layer::F32(crate::analyse::inner(&out, cx.region))])
    }
}

pub(super) struct ShoreStage {
    pub(super) sea: f32,
    pub(super) width: f32,
}

impl Stage for ShoreStage {
    slots!("shore", ["heights"], ["heights"], Reach::Local(0));
    fn params(&self, h: &mut StableHasher) {
        float(h, &[self.sea, self.width]);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut v = i[0].f32()?.data.clone();
        if self.width > 0.0 {
            shore(&mut v, self.sea, self.width);
        }
        Ok(vec![heights(cx, v)])
    }
}

struct FlowStage {
    sea: Option<f32>,
}

impl Stage for FlowStage {
    slots!(
        "flow",
        ["heights"],
        ["downstream", "order", "gathered", "filled"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        option(h, self.sea);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let v = &i[0].f32()?.data;
        let (cols, rows) = (cx.region.columns(), cx.region.rows());
        let (d, o, a, f) = flow(v, cols, rows, cell(cx), self.sea);
        let field = |data| {
            Layer::U32(Field {
                region: cx.region,
                data,
            })
        };
        Ok(vec![field(d), field(o), heights(cx, a), heights(cx, f)])
    }
}

struct WaterStage {
    sea: Option<f32>,
    water: Water,
}

const RIVER_COLUMNS: [&str; 14] = [
    "river", "from", "x", "z", "level", "width", "depth", "speed", "white", "run_0", "rise_0",
    "run_1", "rise_1", "flow",
];
/// A lake without an outlet has NaN for its outlet's x and z.
const LAKE_COLUMNS: [&str; 5] = ["level", "area", "depth", "outlet_x", "outlet_z"];

fn table(columns: &[&str], data: Vec<u32>) -> Layer {
    Layer::Table(Table {
        columns: columns.iter().map(|c| (*c).to_string()).collect(),
        data,
    })
}

/// The water stage's tables back as its rivers and lakes.
pub(super) fn decode_waters(
    rivers: &Table,
    lakes: &Table,
    lake_map: Vec<u32>,
    lattice: &Lattice,
    region: Region,
) -> Result<Waters, String> {
    if rivers.columns.len() != RIVER_COLUMNS.len() || lakes.columns.len() != LAKE_COLUMNS.len() {
        return Err("the water stage's tables have the wrong columns".into());
    }
    let f = f32::from_bits;
    let mut out: Vec<(Option<u32>, Vec<RiverPoint>)> = Vec::new();
    for row in rivers.data.as_chunks::<{ RIVER_COLUMNS.len() }>().0 {
        let k = row[0] as usize;
        if k >= out.len() {
            out.resize_with(k + 1, Default::default);
        }
        out[k].0 = (row[1] != u32::MAX).then_some(row[1]);
        out[k].1.push(RiverPoint {
            x: f(row[2]),
            z: f(row[3]),
            level: f(row[4]),
            width: f(row[5]),
            depth: f(row[6]),
            speed: f(row[7]),
            white: f(row[8]),
            banks: [9, 11].map(|k| water::Bank {
                run: f(row[k]),
                rise: f(row[k + 1]),
            }),
            flow: f(row[13]),
        });
    }
    Ok(Waters {
        rivers: out
            .into_iter()
            .map(|(from, stations)| water::Reach::new(stations, from))
            .collect(),
        lakes: lakes
            .data
            .as_chunks::<{ LAKE_COLUMNS.len() }>()
            .0
            .iter()
            .map(|r| Lake {
                level: f(r[0]),
                area: f(r[1]),
                depth: f(r[2]),
                outlet: (!f(r[3]).is_nan()).then(|| [f(r[3]), f(r[4])]),
            })
            .collect(),
        lake_map,
        columns: region.columns(),
        rows: region.rows(),
        cell: [lattice.spacing[0] as f32, lattice.spacing[1] as f32],
    })
}

impl Stage for WaterStage {
    slots!(
        "water",
        ["heights"],
        ["heights", "rivers", "lakes", "lakemap", "shore", "length"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        option(h, self.sea);
        let Water {
            source,
            width,
            max_width,
            depth,
            max_depth,
            bank,
            freeboard,
            roughness,
            min_length,
            lake_depth,
            lake_area,
            falls,
        } = &self.water;
        float(
            h,
            &[
                *source,
                *width,
                *max_width,
                *depth,
                *max_depth,
                *bank,
                *freeboard,
                *roughness,
                *min_length,
                *lake_depth,
                *lake_area,
            ],
        );
        for f in falls {
            float(h, &[f.at[0], f.at[1], f.width]);
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let v = &i[0].f32()?.data;
        let (cols, rows) = (cx.region.columns(), cx.region.rows());
        let made = water::water(v, cols, rows, cell(cx), self.sea, &self.water)?;
        let mut rivers = Vec::new();
        for (k, reach) in made.waters.rivers.iter().enumerate() {
            for p in &reach.stations {
                rivers.push(k as u32);
                rivers.push(reach.from.unwrap_or(u32::MAX));
                let [a, b] = p.banks;
                rivers.extend(
                    [
                        p.x, p.z, p.level, p.width, p.depth, p.speed, p.white, a.run, a.rise,
                        b.run, b.rise, p.flow,
                    ]
                    .map(f32::to_bits),
                );
            }
        }
        let lakes = made
            .waters
            .lakes
            .iter()
            .flat_map(|l| {
                let [x, z] = l.outlet.unwrap_or([f32::NAN; 2]);
                [l.level, l.area, l.depth, x, z].map(f32::to_bits)
            })
            .collect();
        Ok(vec![
            heights(cx, made.heights),
            table(&RIVER_COLUMNS, rivers),
            table(&LAKE_COLUMNS, lakes),
            Layer::U32(Field {
                region: cx.region,
                data: made.waters.lake_map,
            }),
            heights(cx, made.shore),
            Layer::Number(f64::from(made.length)),
        ])
    }
}

const CLIFF_VERTEX_COLUMNS: [&str; 12] = [
    "face", "x", "y", "z", "nx", "ny", "nz", "u", "v", "bed", "rise", "ground",
];
const CLIFF_TRIANGLE_COLUMNS: [&str; 4] = ["face", "a", "b", "c"];

/// The larger of two weights at each sample, the one before absent.
fn union(g: &mut Graph, before: Option<Port>, w: Port) -> Result<Port, String> {
    match before {
        None => Ok(w),
        Some(b) => {
            let at = g.add(UnionStage, &[b, w])?;
            g.port(at, "weight")
        }
    }
}

struct UnionStage;

impl Stage for UnionStage {
    slots!("union", ["weight", "weight"], ["weight"], Reach::Local(0));
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let (a, b) = (&i[0].f32()?.data, &i[1].f32()?.data);
        Ok(vec![heights(
            cx,
            a.iter().zip(b).map(|(a, b)| a.max(*b)).collect(),
        )])
    }
}

/// A cliffs step ([`crate::cliffs`]): its faces as two tables, vertices
/// and triangles, each row naming its face. It reads the water's distance
/// and the corridors' weight when steps before it made them.
struct CliffsStage {
    cliffs: crate::cliffs::Cliffs,
    mask: Option<crate::edit::Mask>,
    /// The lattice position of the mask's origin.
    origin: [f64; 2],
    /// Whether it follows another: it reads the ground that one found and the
    /// samples taken so far.
    follows: bool,
    /// The cliffs and masks of those that follow it.
    later: Vec<(crate::cliffs::Cliffs, Option<crate::edit::Mask>)>,
    water: bool,
    corridor: bool,
}

impl Stage for CliffsStage {
    fn kind(&self) -> &'static str {
        "cliffs"
    }
    fn reads(&self) -> &'static [&'static str] {
        match (self.follows, self.water, self.corridor) {
            (false, true, true) => &["heights", "shore", "weight"],
            (false, true, false) => &["heights", "shore"],
            (false, false, true) => &["heights", "weight"],
            (false, false, false) => &["heights"],
            (true, true, true) => &["heights", "heights", "weight", "shore", "weight"],
            (true, true, false) => &["heights", "heights", "weight", "shore"],
            (true, false, true) => &["heights", "heights", "weight", "weight"],
            (true, false, false) => &["heights", "heights", "weight"],
        }
    }
    fn writes(&self) -> &'static [&'static str] {
        &[
            "heights",
            "vertices",
            "triangles",
            "apron",
            "wall",
            "weight",
            "steep",
        ]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        let c = &self.cliffs;
        h.write_u32(u32::from(self.water) | u32::from(self.corridor) << 1);
        float(
            h,
            &[
                c.slope, c.height, c.step, c.relief, c.bed, c.hard, c.joint, c.batter, c.talus,
            ],
        );
        let r = &c.rock;
        float(
            h,
            &[r.fracture, r.disorder, r.wear, r.lamina, r.etch, r.swell],
        );
        h.write_u32(u32::from(c.ledges.is_some()));
        if let Some(l) = &c.ledges {
            float(h, &[l.slope, l.rise, l.fallen, l.reach, l.fill]);
        }
        c.strata.params(h);
        h.write_u32(c.layer.unwrap_or(u32::MAX));
        h.write_u32(c.apron.unwrap_or(u32::MAX));
        h.write_u32(c.seed);
        h.write_u32(u32::from(self.follows));
        let mask = |h: &mut StableHasher, mask: &Option<crate::edit::Mask>| {
            h.write_u32(u32::from(mask.is_some()));
            if let Some(mask) = mask {
                mask.feed(h);
                h.write_u64(self.origin[0].to_bits());
                h.write_u64(self.origin[1].to_bits());
            }
        };
        mask(h, &self.mask);
        h.write_u32(self.later.len() as u32);
        for (c, of) in &self.later {
            float(h, &[c.slope, c.height]);
            mask(h, of);
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut field = i[0].f32()?.clone();
        // Faces in the lattice's frame, sample 0 at 0 (as the rivers are).
        let origin = cx.lattice.position(cx.region.index(0, 0));
        let mut owned = vec![false; field.data.len()];
        let (before, taken) = if self.follows {
            (i[1].f32()?, Some(&i[2].f32()?.data))
        } else {
            (i[0].f32()?, None)
        };
        let over = |m: &Option<crate::edit::Mask>| {
            (m.as_ref()).map(|m| m.over(cx.lattice, self.origin, before))
        };
        let mask = over(&self.mask);
        let masks: Vec<_> = self.later.iter().map(|l| over(&l.1)).collect();
        let later: Vec<_> = (self.later.iter().zip(&masks))
            .map(|((c, _), mask)| crate::cliffs::Later {
                mask: mask.as_ref().map(|m| m.data.as_slice()),
                slope: c.slope,
                height: c.height,
            })
            .collect();
        let share = crate::cliffs::Share {
            before: Some(before),
            taken: taken.map(Vec::as_slice),
            mask: mask.as_ref().map(|m| m.data.as_slice()),
            later: &later,
        };
        let mut k = if self.follows { 3 } else { 1 };
        if self.water {
            for (o, d) in owned.iter_mut().zip(&i[k].f32()?.data) {
                *o |= *d < crate::cliffs::WATER_CLEAR;
            }
            k += 1;
        }
        if self.corridor {
            for (o, w) in owned.iter_mut().zip(&i[k].f32()?.data) {
                *o |= *w > 0.0;
            }
        }
        let built = crate::cliffs::cliffs(cx.lattice, &mut field, &owned, share, &self.cliffs)?;
        let faces = &built.faces;
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for (k, m) in faces.iter().enumerate() {
            for j in 0..m.positions.len() {
                let [x, y, z] = m.positions[j];
                vertices.push(k as u32);
                vertices.extend(
                    [
                        x - origin[0] as f32,
                        y,
                        z - origin[1] as f32,
                        m.normals[j][0],
                        m.normals[j][1],
                        m.normals[j][2],
                        m.uvs[j][0],
                        m.uvs[j][1],
                    ]
                    .map(f32::to_bits),
                );
                let bed = m.beds[j].cast_unsigned();
                vertices.extend([bed, m.rise.to_bits(), u32::from(m.ground)]);
            }
            for t in m.indices.chunks(3) {
                triangles.extend([k as u32, t[0], t[1], t[2]]);
            }
        }
        Ok(vec![
            heights(cx, field.data),
            table(&CLIFF_VERTEX_COLUMNS, vertices),
            table(&CLIFF_TRIANGLE_COLUMNS, triangles),
            Layer::F32(Field {
                region: cx.region,
                data: built.aprons,
            }),
            heights(cx, built.walls),
            heights(cx, built.taken),
            table(&["steep", "own"], built.steep.to_vec()),
        ])
    }
}

/// A cliffs stage's tables back as its faces.
fn decode_cliffs(
    vertices: &Table,
    triangles: &Table,
) -> Result<Vec<crate::cliffs::CliffMesh>, String> {
    if vertices.columns.len() != CLIFF_VERTEX_COLUMNS.len()
        || triangles.columns.len() != CLIFF_TRIANGLE_COLUMNS.len()
    {
        return Err("a cliffs stage's tables have the wrong columns".into());
    }
    let f = f32::from_bits;
    let mut out: Vec<crate::cliffs::CliffMesh> = Vec::new();
    for r in vertices
        .data
        .as_chunks::<{ CLIFF_VERTEX_COLUMNS.len() }>()
        .0
    {
        let k = r[0] as usize;
        if k >= out.len() {
            out.resize_with(k + 1, Default::default);
        }
        let m = &mut out[k];
        m.positions.push([f(r[1]), f(r[2]), f(r[3])]);
        m.normals.push([f(r[4]), f(r[5]), f(r[6])]);
        m.uvs.push([f(r[7]), f(r[8])]);
        m.beds.push(r[9].cast_signed());
        m.rise = f(r[10]);
        m.ground = r[11] != 0;
    }
    for r in triangles
        .data
        .as_chunks::<{ CLIFF_TRIANGLE_COLUMNS.len() }>()
        .0
    {
        let m = out
            .get_mut(r[0] as usize)
            .ok_or("a cliff triangle names no face")?;
        if r[1..].iter().any(|&i| i as usize >= m.positions.len()) {
            return Err("a cliff triangle's vertex is out of range".into());
        }
        m.indices.extend_from_slice(&r[1..]);
    }
    Ok(out)
}

/// [`crate::steep`] round what the steps before it built: the ground the
/// cliffs took, the water and the corridors, each when it was made.
struct SlopesStage {
    steep: crate::steep::Steep,
    taken: bool,
    water: bool,
    corridor: bool,
}

impl Stage for SlopesStage {
    fn kind(&self) -> &'static str {
        "slopes"
    }
    fn reads(&self) -> &'static [&'static str] {
        match (self.taken, self.water, self.corridor) {
            (false, false, false) => &["heights"],
            (false, true, false) => &["heights", "shore"],
            (true, false, false) | (false, false, true) => &["heights", "weight"],
            (true, true, false) => &["heights", "weight", "shore"],
            (true, false, true) => &["heights", "weight", "weight"],
            (false, true, true) => &["heights", "shore", "weight"],
            (true, true, true) => &["heights", "weight", "shore", "weight"],
        }
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "bare", "coarse"]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        let s = &self.steep;
        let given = [self.taken, self.water, self.corridor];
        h.write_u32(given.iter().fold(0, |n, &g| n << 1 | u32::from(g)));
        float(h, &[s.repose, s.gully, s.cut, s.bed, s.ledge]);
        s.strata.params(h);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let field = i[0].f32()?;
        let mut held = vec![false; field.data.len()];
        let mut k = 1;
        for (given, below) in [
            (self.taken, None),
            (self.water, Some(crate::cliffs::WATER_CLEAR)),
            (self.corridor, None),
        ] {
            if given {
                for (held, &v) in held.iter_mut().zip(&i[k].f32()?.data) {
                    *held |= below.map_or(v > 0.0, |b| v < b);
                }
                k += 1;
            }
        }
        let made = crate::steep::steep(cx.lattice, field, &held, &self.steep, cx.seed);
        Ok(vec![
            heights(cx, made.heights),
            heights(cx, made.bare),
            heights(cx, made.coarse),
        ])
    }
}

/// The distance to water where no water stage ran: everywhere far.
struct DryStage;

impl Stage for DryStage {
    slots!("dry", [], ["shore"], Reach::Local(0));
    fn params(&self, _: &mut StableHasher) {}
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        Ok(vec![heights(cx, vec![1.0e6; cx.region.len()])])
    }
}

pub(super) struct ClampStage(pub(super) [f32; 2]);

impl Stage for ClampStage {
    slots!("clamp", ["heights"], ["heights"], Reach::Local(0));
    fn params(&self, h: &mut StableHasher) {
        float(h, &self.0);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let [a, b] = self.0;
        let v = i[0].f32()?.data.iter().map(|x| x.clamp(a.min(b), a.max(b)));
        Ok(vec![heights(cx, v.collect())])
    }
}

/// The inputs of a paint node: its weight, then the control pages.
const PAINT_READS: [&str; 5] = ["weight", "control0", "control1", "control2", "control3"];

/// [`crate::road::Streets`] over the region (its points lattice metres):
/// global (its lines cross it).
struct StreetsStage(crate::road::Streets);

impl Stage for StreetsStage {
    slots!(
        "streets",
        ["heights"],
        ["heights", "weight", "distance"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        self.0.params(h);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut heights = i[0].f32()?.clone();
        let (weight, distance) = self.0.run(cx.lattice, &mut heights)?;
        Ok(vec![
            Layer::F32(heights),
            Layer::F32(weight),
            Layer::F32(distance),
        ])
    }
}

/// The control map with the overlay over it: each sample's base weights
/// scaled by what the overlay leaves (1 − its weights' sum), then the
/// overlay's added. No base is layer 0 everywhere. `pages`: the base's,
/// the overlay's and those it writes.
pub(super) struct ComposeStage {
    pub(super) pages: [usize; 3],
}

/// A compose node's inputs: the base's pages, then the overlay's.
const COMPOSE_READS: [&str; 8] = [
    "page0", "page1", "page2", "page3", "page4", "page5", "page6", "page7",
];

impl Stage for ComposeStage {
    fn kind(&self) -> &'static str {
        "compose"
    }
    fn reads(&self) -> &'static [&'static str] {
        &COMPOSE_READS[..self.pages[0] + self.pages[1]]
    }
    fn writes(&self) -> &'static [&'static str] {
        &PAGES[..self.pages[2]]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        for p in self.pages {
            h.write_u32(p as u32);
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let flat = |ls: &[&Layer]| {
            ls.iter()
                .map(|l| match l {
                    Layer::Rgba8(p) => Ok(p.data.iter().flatten().copied().collect::<Vec<u8>>()),
                    _ => Err("compose: expected a control page".to_string()),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|v| v.concat())
        };
        let (base, over) = i.split_at(self.pages[0]);
        let n = cx.region.len();
        let out = compose(&flat(base)?, &flat(over)?, n, self.pages[2]);
        Ok(out
            .chunks_exact(n * 4)
            .map(|page| {
                let px = page.as_chunks::<4>().0;
                Layer::Rgba8(Field::from_fn(cx.region, |c, r| {
                    px[r * cx.region.columns() + c]
                }))
            })
            .collect())
    }
}

/// `overlay` (premultiplied layer weights, `n` samples a page) over the
/// control map `base` (empty: layer 0 everywhere) as `pages` pages: each
/// sample's base scaled by what the overlay leaves (1 − its weights'
/// sum), then the overlay's weights added.
pub(super) fn compose(base: &[u8], overlay: &[u8], n: usize, pages: usize) -> Vec<u8> {
    let mut out = vec![0u8; pages * n * 4];
    let at = |v: &[u8], ch: usize, s: usize| {
        v.get(((ch / 4) * n + s) * 4 + ch % 4)
            .map_or(0.0, |&b| f32::from(b))
    };
    let channels = pages * 4;
    for s in 0..n {
        let cover: f32 = (0..overlay.len() / n).map(|ch| at(overlay, ch, s)).sum();
        let left = (1.0 - cover / 255.0).clamp(0.0, 1.0);
        for ch in 0..channels {
            let b = if base.is_empty() {
                if ch == 0 { 255.0 } else { 0.0 }
            } else {
                at(base, ch, s)
            };
            let v = b * left + at(overlay, ch, s);
            out[((ch / 4) * n + s) * 4 + ch % 4] = (v + 0.5).floor().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// A roads or plots step's weight painted into the overlay on one layer:
/// each sample's overlay scaled by 1 − w, then w added to the layer's
/// channel, so the overlay's weights are premultiplied by its coverage
/// and a later paint lies over an earlier one. `pages`: those it reads
/// and those it writes (blank ones, covering nothing, added up to the
/// layer's).
struct PaintStage {
    layer: u32,
    pages: [usize; 2],
}

impl Stage for PaintStage {
    fn kind(&self) -> &'static str {
        "paint"
    }
    fn reads(&self) -> &'static [&'static str] {
        &PAINT_READS[..1 + self.pages[0]]
    }
    fn writes(&self) -> &'static [&'static str] {
        &PAGES[..self.pages[1]]
    }
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.layer);
        h.write_u32(self.pages[1] as u32);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let weight = i[0].f32()?;
        let mut pages = i[1..]
            .iter()
            .map(|l| match l {
                Layer::Rgba8(p) => Ok(p.clone()),
                _ => Err("paint: expected a control page".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        while pages.len() < self.pages[1] {
            pages.push(Field::from_fn(cx.region, |_, _| [0; 4]));
        }
        let n = weight.data.len();
        let mut flat: Vec<u8> = pages
            .iter()
            .flat_map(|p| p.data.iter().flatten())
            .copied()
            .collect();
        paint(&mut flat, &weight.data, self.layer as usize);
        for (page, bytes) in pages.iter_mut().zip(flat.chunks_exact(n * 4)) {
            for (v, b) in page.data.iter_mut().zip(bytes.as_chunks::<4>().0) {
                *v = *b;
            }
        }
        Ok(pages.into_iter().map(Layer::Rgba8).collect())
    }
}

struct ChannelsStage {
    size: [f32; 2],
    channels: Vec<constraints::Channel>,
}

impl Stage for ChannelsStage {
    // Terrain-centred coordinates, so global.
    slots!(
        "channels",
        ["heights"],
        ["heights", "length"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        float(h, &self.size);
        h.write_u64(self.channels.len() as u64);
        for constraints::Channel {
            points,
            width,
            depth,
            river,
        } in &self.channels
        {
            h.write_u64(points.len() as u64);
            for p in points {
                float(h, p);
            }
            float(h, &[*width, *depth]);
            h.write_u32(u32::from(*river));
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut v = i[0].f32()?.data.clone();
        let (cols, rows) = (cx.region.columns() as u32, cx.region.rows() as u32);
        let length = constraints::carve(&self.channels, cols, rows, self.size, &mut v);
        Ok(vec![heights(cx, v), Layer::Number(f64::from(length))])
    }
}

struct PreserveStage {
    weights: Arc<[f32]>,
    border: u32,
}

impl Stage for PreserveStage {
    // The border is the region's edge, so global.
    slots!(
        "preserve",
        ["heights", "original"],
        ["heights"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.border);
        h.write_u64(self.weights.len() as u64);
        float(h, &self.weights);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut v = i[0].f32()?.data.clone();
        let (cols, rows) = (cx.region.columns() as u32, cx.region.rows() as u32);
        constraints::preserve(
            &self.weights,
            self.border,
            cols,
            rows,
            &i[1].f32()?.data,
            &mut v,
        );
        Ok(vec![heights(cx, v)])
    }
}

pub(super) const PAGES: [&str; MAX_TERRAIN_LAYERS / 4] =
    ["control0", "control1", "control2", "control3"];

/// The materials over the heights (and the latest flow's gathered samples,
/// when a band reads it): every control page in one node, so the fields the
/// bands read are made once.
pub(super) struct MaterialsStage {
    pub(super) materials: Materials,
    pub(super) pages: usize,
    pub(super) flow: bool,
    /// Whether a band reads the distance to water (the water stage's
    /// `shore`, or everywhere far without one).
    pub(super) water: bool,
    /// Whether a band reads the latest thermal step's scree.
    pub(super) talus: bool,
    pub(super) ridges: bool,
    /// Whether a band reads the latest slopes step's bare rock, and how
    /// coarse its scree lies.
    pub(super) rock: bool,
    pub(super) rubble: bool,
    /// Whether a band reads the slope where cliffs are drawn over the ground.
    pub(super) walls: bool,
    /// The terrain's longer extent in metres: moisture's noise scale.
    pub(super) longer: f32,
    /// Samples the local inputs read around each one: the gradients' 1,
    /// or convexity's half box. Flow and the distance to water come in as
    /// fields, so a tile with this halo paints its edge exactly.
    pub(super) reach: u32,
}

impl Stage for MaterialsStage {
    fn kind(&self) -> &'static str {
        "materials"
    }
    fn reads(&self) -> &'static [&'static str] {
        // heights, then each of these when read, in this order.
        const GIVEN: [&str; 7] = [
            "gathered", "shore", "scree", "ridges", "wall", "bare", "coarse",
        ];
        static READS: [[&str; 8]; 128] = {
            let mut reads = [["heights"; 8]; 128];
            let mut set = 0;
            while set < 128 {
                let (mut n, mut k) = (1, 0);
                while k < GIVEN.len() {
                    if set >> k & 1 == 1 {
                        reads[set][n] = GIVEN[k];
                        n += 1;
                    }
                    k += 1;
                }
                set += 1;
            }
            reads
        };
        let set = usize::from(self.flow)
            | usize::from(self.water) << 1
            | usize::from(self.talus) << 2
            | usize::from(self.ridges) << 3
            | usize::from(self.walls) << 4
            | usize::from(self.rock) << 5
            | usize::from(self.rubble) << 6;
        &READS[set][..=set.count_ones() as usize]
    }
    fn writes(&self) -> &'static [&'static str] {
        &PAGES[..self.pages]
    }
    fn reach(&self) -> Reach {
        Reach::Local(self.reach)
    }
    fn params(&self, h: &mut StableHasher) {
        let Materials {
            moisture: mo,
            convexity,
            exposure,
            breakup,
            rules,
        } = &self.materials;
        float(
            h,
            &[
                mo.flow,
                mo.scale,
                mo.noise,
                mo.frequency,
                mo.lacunarity,
                mo.gain,
                *convexity,
                self.longer,
            ],
        );
        float(h, exposure);
        float(h, &[breakup.wavelength]);
        h.write_u32(breakup.octaves);
        h.write_u64(rules.len() as u64);
        for r in rules {
            h.write_u32(r.layer);
            float(h, &[r.weight]);
            h.write_u64(r.bands.len() as u64);
            for b in &r.bands {
                h.write_u32(Input::ALL.iter().position(|&i| i == b.input).unwrap_or(0) as u32);
                float(h, &[b.range[0], b.range[1], b.fade, b.breakup]);
            }
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut next = i[1..].iter();
        let mut read = |wanted: bool| -> Result<Option<&Field<f32>>, String> {
            match wanted {
                true => Ok(Some(
                    next.next().ok_or("materials: an input is missing")?.f32()?,
                )),
                false => Ok(None),
            }
        };
        let gathered = read(self.flow)?;
        let water = read(self.water)?;
        let talus = read(self.talus)?;
        let inputs = material_inputs(
            &self.materials,
            cx.lattice,
            i[0].f32()?,
            [
                gathered,
                water,
                talus,
                read(self.ridges)?,
                read(self.walls)?,
                read(self.rock)?,
                read(self.rubble)?,
            ],
            self.longer,
            cx.seed,
        )?;
        // The pages are painted over the inputs' region, `reach` samples
        // past this stage's own on every side; that margin is cut off.
        let over = i[0].f32()?.region;
        let skip = (over.halo - cx.region.halo) as usize;
        (0..self.pages)
            .map(|page| {
                let page = Field {
                    region: over,
                    data: material_page(&self.materials, page, &inputs, cx.lattice, cx.seed)?,
                };
                Ok(Layer::Rgba8(Field::from_fn(cx.region, |c, r| {
                    page.at(c + skip, r + skip)
                })))
            })
            .collect()
    }
}

/// What a roads stage writes, its surfaces last.
const ROAD_PORTS: [&str; 8 + crate::surface::SURFACES] = [
    "heights", "weight", "lines", "blocked", "sites", "distance", "mud", "rock", "surface0",
    "surface1", "surface2", "surface3", "surface4", "surface5", "surface6", "surface7",
];

/// [`crate::road::Roads`] over the region: global (routes cross it).
struct RoadsStage {
    roads: crate::road::Roads,
    /// Half the terrain's size: lattice metres minus it are terrain-centred.
    half: [f64; 2],
    /// It reads the latest flow's gathered samples.
    rivers: bool,
    /// It reads the water stage's lake map and distance to water: lakes
    /// are deep, river beds at least fordable, and no site or plot stands
    /// in them.
    standing: bool,
}

impl Stage for RoadsStage {
    fn kind(&self) -> &'static str {
        "roads"
    }
    fn reads(&self) -> &'static [&'static str] {
        match (self.rivers, self.standing) {
            (true, true) => &["heights", "gathered", "lakemap", "shore"],
            (true, false) => &["heights", "gathered"],
            (false, true) => &["heights", "lakemap", "shore"],
            (false, false) => &["heights"],
        }
    }
    fn writes(&self) -> &'static [&'static str] {
        &ROAD_PORTS[..8 + self.roads.surfaces.len()]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        let crate::road::Roads {
            points,
            sites,
            paths,
            landmarks,
            network,
            ford_at,
            deep_at,
            sea,
            section,
            vary,
            surfaces,
            smooth,
            camber,
        } = &self.roads;
        h.write_u32(u32::from(self.rivers) | u32::from(self.standing) << 1);
        h.write_u64(points.len() as u64);
        for p in points {
            h.write_u64(p[0].to_bits());
            h.write_u64(p[1].to_bits());
        }
        h.write_u64(paths.len() as u64);
        for path in paths {
            h.write_u64(path.len() as u64);
            for p in path {
                h.write_u64(p[0].to_bits());
                h.write_u64(p[1].to_bits());
            }
        }
        h.write_u64(landmarks.len() as u64);
        for m in landmarks {
            m.params(h);
        }
        let crate::road::Network {
            cost,
            loops,
            simplify,
        } = network;
        let crate::road::Cost {
            step,
            reach,
            grade,
            slope,
            turn,
            hairpin,
            reuse,
            ford,
            bridge,
            bridge_cost,
            radius,
        } = cost;
        h.write_u32(*step);
        h.write_u32(*reach);
        float(
            h,
            &[
                *grade,
                *slope,
                *turn,
                *hairpin,
                *reuse,
                *ford,
                *bridge,
                *bridge_cost,
                *radius,
                *loops,
                *simplify,
                *ford_at,
                *deep_at,
                *smooth,
                *camber,
            ],
        );
        option(h, *sea);
        section.params(h);
        vary.params(h);
        h.write_u64(surfaces.len() as u64);
        for s in surfaces {
            s.params(h);
        }
        h.write_u64(self.half[0].to_bits());
        h.write_u64(self.half[1].to_bits());
        match sites {
            None => h.write_u32(0),
            Some(crate::settle::Sites {
                count,
                spacing,
                least,
                slope,
                flatness,
                height,
                water,
            }) => {
                h.write_u32(1);
                h.write_u32(*count);
                float(h, &[*spacing, *least, *flatness]);
                for b in [slope, height, water] {
                    float(h, &[b.min, b.max, b.fade]);
                }
            }
        }
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut heights = i[0].f32()?.clone();
        let gathered = if self.rivers { Some(i[1].f32()?) } else { None };
        let standing = if self.standing {
            let k = 1 + usize::from(self.rivers);
            let lakes = u32s(i[k], "lakemap")?;
            let shore = i[k + 1].f32()?;
            Some(Field {
                region: shore.region,
                data: lakes
                    .iter()
                    .zip(&shore.data)
                    .map(|(&l, &d)| {
                        if l != 0 {
                            crate::road::DEEP
                        } else if d <= 0.0 {
                            crate::road::FORD
                        } else {
                            crate::road::DRY
                        }
                    })
                    .collect(),
            })
        } else {
            None
        };
        let done = self
            .roads
            .run(cx.lattice, &mut heights, gathered, standing.as_ref())?;
        let blocked = Field {
            region: done.blocked.region,
            data: done.blocked.data.iter().map(|&b| u8::from(b)).collect(),
        };
        let mut sites = Vec::new();
        for s in &done.sites {
            sites.extend([
                ((s.at[0] - self.half[0]) as f32).to_bits(),
                ((s.at[1] - self.half[1]) as f32).to_bits(),
                s.score.to_bits(),
            ]);
        }
        let mut out = vec![
            Layer::F32(heights),
            Layer::F32(done.weight),
            Layer::Table(super::Road::table(&done.roads, self.half)),
            Layer::U8(blocked),
            Layer::Table(crate::graph::Table {
                columns: ["x", "z", "score"].map(String::from).to_vec(),
                data: sites,
            }),
            Layer::F32(done.distance),
        ];
        out.extend(done.marks.into_iter().map(Layer::F32));
        Ok(out)
    }
}

/// Each of `parts`, outward from the line, painted by its band of a
/// distance field over `overlay`.
fn paint_parts(
    g: &mut Graph,
    distance: Port,
    parts: &[(f32, Option<u32>)],
    mut overlay: Vec<Port>,
) -> Result<Vec<Port>, String> {
    let mut inner = 0.0;
    for &(to, layer) in parts {
        if let Some(layer) = layer {
            let band = g.add(PartStage { band: [inner, to] }, &[distance])?;
            let w = g.port(band, "weight")?;
            overlay = paint_step(g, w, layer, &overlay)?;
        }
        inner = to;
    }
    Ok(overlay)
}

/// A part's weight from the roads' distance field: 1 within its band,
/// easing to 0 over half a sample's spacing either side of each edge, so
/// neighbouring parts sum to 1 across their shared edge and the last one
/// fades into what lies beyond.
struct PartStage {
    band: [f32; 2],
}

impl Stage for PartStage {
    slots!("part", ["distance"], ["weight"], Reach::Local(0));
    fn params(&self, h: &mut StableHasher) {
        float(h, &self.band);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let d = i[0].f32()?;
        let soft = (0.5 * cx.lattice.spacing[0].min(cx.lattice.spacing[1])) as f32;
        // How much of a sample `v` metres out lies within `e` of the line.
        let edge = |e: f32, v: f32| {
            if e <= 0.0 {
                0.0
            } else {
                ((e - v) / soft.max(1e-6) + 0.5).clamp(0.0, 1.0)
            }
        };
        let [a, b] = self.band;
        Ok(vec![Layer::F32(Field {
            region: d.region,
            data: d
                .data
                .iter()
                .map(|&v| {
                    if v.is_finite() {
                        (edge(b, v) - edge(a, v)).max(0.0)
                    } else {
                        0.0
                    }
                })
                .collect(),
        })])
    }
}

/// [`crate::settle::plots`] along the latest roads stage's roads: global.
struct PlotsStage {
    plots: crate::settle::Plots,
    /// The latest roads stage's.
    landmarks: Vec<crate::landmark::Landmark>,
    half: [f64; 2],
}

impl Stage for PlotsStage {
    slots!(
        "plots",
        ["heights", "blocked", "lines", "sites"],
        ["heights", "mask", "plots"],
        Reach::Global
    );
    fn params(&self, h: &mut StableHasher) {
        let crate::settle::Plots {
            seed,
            radius,
            width,
            depth,
            setback,
            gap,
            slope,
            level,
            bank,
        } = self.plots;
        h.write_u32(seed);
        h.write_u32(u32::from(level));
        float(
            h,
            &[
                radius, width[0], width[1], depth[0], depth[1], setback, gap, slope, bank,
            ],
        );
        h.write_u64(self.landmarks.len() as u64);
        for m in &self.landmarks {
            m.params(h);
        }
        h.write_u64(self.half[0].to_bits());
        h.write_u64(self.half[1].to_bits());
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut heights = i[0].f32()?.clone();
        let Layer::U8(blocked) = i[1] else {
            return Err("blocked: expected a u8 field".into());
        };
        let blocked = Field {
            region: blocked.region,
            data: blocked.data.iter().map(|&b| b != 0).collect(),
        };
        let (Layer::Table(lines), Layer::Table(sites)) = (i[2], i[3]) else {
            return Err("lines and sites: expected tables".into());
        };
        let lines = super::Road::lines(lines, self.half);
        let sites: Vec<crate::settle::Site> = sites
            .data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|r| crate::settle::Site {
                at: [
                    f64::from(f32::from_bits(r[0])) + self.half[0],
                    f64::from(f32::from_bits(r[1])) + self.half[1],
                ],
                score: f32::from_bits(r[2]),
            })
            .collect();
        let (plots, mask) = crate::settle::plots(
            cx.lattice,
            &mut heights,
            &blocked,
            &lines,
            &sites,
            &self.landmarks,
            &self.plots,
        )?;
        Ok(vec![
            Layer::F32(heights),
            Layer::F32(mask),
            Layer::Table(super::Plot::table(&plots, self.half)),
        ])
    }
}

/// The control map a recipe starts from, one page per slot.
struct ControlStage {
    data: Arc<[u8]>,
    pages: usize,
    /// Samples along x and z, from lattice index 0.
    size: [u32; 2],
}

impl Stage for ControlStage {
    fn kind(&self) -> &'static str {
        "control"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &PAGES[..self.pages]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u64(self.data.len() as u64);
        h.write(&self.data);
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let size = self.size;
        let n = size[0] as usize * size[1] as usize * 4;
        if self.data.len() != n * self.pages {
            return Err("control: not whole pages of the terrain's samples".into());
        }
        Ok(self
            .data
            .chunks_exact(n)
            .map(|page| Layer::Rgba8(given(cx.region, size, page.as_chunks::<4>().0)))
            .collect())
    }
}

/// The holes a recipe starts from, one byte per cell.
struct HolesStage {
    data: Arc<[u8]>,
    /// Cells along x and z, from lattice index 0.
    size: [u32; 2],
}

impl Stage for HolesStage {
    slots!("holes", [], ["holes"], Reach::Global);
    fn params(&self, h: &mut StableHasher) {
        h.write_u64(self.data.len() as u64);
        h.write(&self.data);
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        let cells = Region {
            size: [cx.region.size[0] - 1, cx.region.size[1] - 1],
            ..cx.region
        };
        if self.data.len() != self.size[0] as usize * self.size[1] as usize {
            return Err("holes: not one byte per cell of the terrain".into());
        }
        Ok(vec![Layer::U8(given(cells, self.size, &self.data))])
    }
}

struct HolesOrStage;

impl Stage for HolesOrStage {
    slots!("holes-or", ["a", "b"], ["holes"], Reach::Local(0));
    fn params(&self, _h: &mut StableHasher) {}
    fn run(&self, _cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String> {
        let a = match inputs[0] {
            Layer::U8(f) => f,
            _ => return Err("holes-or: expected a u8 field".into()),
        };
        let b = match inputs[1] {
            Layer::U8(f) => f,
            _ => return Err("holes-or: expected a u8 field".into()),
        };
        let data = a
            .data
            .iter()
            .zip(&b.data)
            .map(|(&x, &y)| u8::from(x != 0 || y != 0))
            .collect();
        Ok(vec![Layer::U8(Field {
            region: a.region,
            data,
        })])
    }
}

/// The slots of an edit stage that reads and writes holes, then pages.
const EDIT_HOLES: [&str; 6] = [
    "heights", "holes", "control0", "control1", "control2", "control3",
];
/// The slots of one without holes.
const EDIT_PLAIN: [&str; 5] = ["heights", "control0", "control1", "control2", "control3"];

fn edit_slots(holes: bool, pages: usize) -> &'static [&'static str] {
    if holes {
        &EDIT_HOLES[..2 + pages]
    } else {
        &EDIT_PLAIN[..1 + pages]
    }
}

/// An edit layer ([`edit::apply`]): reads the heights, the holes and the
/// overlay pages as they stand (`[0]`), writes them with what it made
/// (`[1]`: a painting layer adds pages, a cutting one holes).
struct EditStage {
    layer: EditLayer,
    /// The lattice position of the authored frame's origin.
    origin: [f64; 2],
    pages: [usize; 2],
    holes: [bool; 2],
}

impl Stage for EditStage {
    fn kind(&self) -> &'static str {
        "edit"
    }
    fn reads(&self) -> &'static [&'static str] {
        edit_slots(self.holes[0], self.pages[0])
    }
    fn writes(&self) -> &'static [&'static str] {
        edit_slots(self.holes[1], self.pages[1])
    }
    // A smooth op clamps at the region's edge.
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        self.layer.feed(h);
        h.write_u64(self.origin[0].to_bits());
        h.write_u64(self.origin[1].to_bits());
        h.write_u32(self.pages[1] as u32);
        h.write_u32(u32::from(self.holes[1]));
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut inputs = i.iter();
        let heights = inputs.next().ok_or("edit reads heights")?.f32()?.clone();
        let holes = match self.holes[0] {
            true => match inputs.next() {
                Some(Layer::U8(h)) => Some(h.clone()),
                _ => return Err("edit: expected the holes".into()),
            },
            false => None,
        };
        let overlay = inputs
            .map(|l| match l {
                Layer::Rgba8(p) => Ok(p.clone()),
                _ => Err("edit: expected an overlay page".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut surface = edit::Surface {
            heights,
            overlay,
            holes,
        };
        edit::apply(cx.lattice, self.origin, &self.layer, &mut surface)?;
        // The pages it states, all of them, and the holes when it has any.
        while surface.overlay.len() < self.pages[1] {
            surface
                .overlay
                .push(Field::from_fn(cx.region, |_, _| [0; 4]));
        }
        let mut out = vec![Layer::F32(surface.heights)];
        if self.holes[1] {
            let cells = Region {
                size: [cx.region.size[0] - 1, cx.region.size[1] - 1],
                ..cx.region
            };
            out.push(Layer::U8(
                surface
                    .holes
                    .unwrap_or_else(|| Field::from_fn(cells, |_, _| 0)),
            ));
        }
        out.extend(surface.overlay.into_iter().map(Layer::Rgba8));
        Ok(out)
    }
}

/// The spurs (1) and gullies (-1) water leaves down a hillside that climbs by
/// `slope` at `at`, `apart` metres from one to the next and `deep` metres
/// deep, then `scales` times finer.
pub(crate) fn spurs(
    at: [f32; 2],
    slope: [f32; 2],
    seed: u32,
    [apart, deep]: [f32; 2],
    scales: u32,
) -> f32 {
    let strength = 0.5 * deep / apart;
    let (delta, _) = erosion_filter::sample(at.into(), slope.into(), seed, apart, strength, scales);
    delta / (0.5 * deep)
}
