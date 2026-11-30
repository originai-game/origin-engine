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
    Thermal(Thermal),
    /// Steps `step` metres tall counted from `base`, each rising over the
    /// last `blend` of its step.
    Terraces {
        base: f32,
        step: f32,
        blend: f32,
        run: f32,
    },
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
    Channels(Vec<constraints::Channel>),
    /// Blends toward the source's heights: `weights` (empty: none) per
    /// sample, 1 within `border` samples of the edge.
    Preserve {
        weights: Arc<[f32]>,
        border: u32,
    },
    /// Roads routed over the heights as they stand (their rivers from the
    /// drainage, when they ford or bridge) and conformed into them; each of
    /// `parts`, outward from the line, paints its band of the road's bed
    /// and shoulders on its layer into the paint overlay laid over the
    /// materials, over what earlier steps painted and under what later ones
    /// paint.
    /// Points are terrain-centred metres. A later step that moves the
    /// ground carries the stored stations with it (bridges keep theirs).
    Roads {
        roads: crate::road::Roads,
        parts: Vec<Part>,
    },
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
    /// are; each of `parts` paints its band of the streets as a roads
    /// step's parts do. Points are terrain-centred metres.
    Streets {
        streets: crate::road::Streets,
        parts: Vec<Part>,
    },
    /// The cliffs of the ground as it stands cut into scarps, each a
    /// stepped ground under a bedded rock face ([`crate::cliffs`]). After
    /// the corridors, before the materials.
    Cliffs(crate::cliffs::Cliffs),
}

impl Step {
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Erosion(_) => "erosion",
            Step::Thermal(_) => "thermal",
            Step::Terraces { .. } => "terraces",
            Step::Shore { .. } => "shore",
            Step::Water(_) => "water",
            Step::Clamp(_) => "clamp",
            Step::Channels(_) => "channels",
            Step::Preserve { .. } => "preserve",
            Step::Roads { .. } => "roads",
            Step::Plots { .. } => "plots",
            Step::Materials(_) => "materials",
            Step::Edit(_) => "edit",
            Step::Streets { .. } => "streets",
            Step::Cliffs(_) => "cliffs",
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
    /// Each cliffs step's faces' vertices and triangles (tables) and the
    /// layer they are drawn with.
    pub cliffs: Vec<([Port; 2], Option<u32>, f32)>,
    /// The water step's metres to the nearest water (0 in it).
    pub shore: Option<Port>,
    /// The latest thermal step's scree.
    pub scree: Option<Port>,
    /// Every cliffs step's aprons, read as their largest.
    pub aprons: Vec<Port>,
    /// The latest flow step's samples gathered through each sample.
    pub gathered: Option<Port>,
    /// The holes (one byte per cell), when the recipe starts from some or
    /// an edit cuts them.
    pub holes: Option<Port>,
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

    /// Refuses what the stages would not run as stated: dimensions, ranges,
    /// a step whose sea or flow is missing, and sample arrays of the wrong
    /// size, instead of clamping one host's copy.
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
        fn range(name: &str, [a, b]: [f32; 2]) -> Result<(), String> {
            if a.is_finite() && b.is_finite() && a <= b {
                Ok(())
            } else {
                Err(format!("{name}: expected an ascending finite range"))
            }
        }
        whole("columns", self.columns, 2, 4097)?;
        whole("rows", self.rows, 2, 4097)?;
        for (key, v) in [("size.x", self.size[0]), ("size.y", self.size[1])] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{key}: expected a finite number above 0, got {v}"));
            }
        }
        if self.sea.is_some_and(|s| !s.is_finite()) {
            return Err("sea must be finite".into());
        }
        let n = u64::from(self.columns) * u64::from(self.rows);
        match &self.source {
            Source::Noise(s) => {
                range("noise height", s.height)?;
                whole("noise.octaves", s.octaves, 1, 12)?;
                number("noise.frequency", s.frequency, 1e-3, 1e4)?;
                number("noise.lacunarity", s.lacunarity, 1.0, 8.0)?;
                number("noise.gain", s.gain, 0.0, 1.0)?;
                number("noise.warp", s.warp, 0.0, 100.0)?;
                match s.mask {
                    Mask::None => {}
                    Mask::Island(v) if v > 0.0 => number("mask.falloff", v, 0.0, 1.0)?,
                    Mask::Island(_) => return Err("mask.falloff must be above zero".into()),
                    Mask::Ridge(v) => number("mask.strength", v, 0.0, 1.0)?,
                }
            }
            Source::Heights(h) => {
                if h.len() as u64 != n || h.iter().any(|v| !v.is_finite()) {
                    return Err("heights: needs columns × rows finite metres".into());
                }
            }
        }
        let page = n * 4;
        if let Some(c) = &self.control
            && (c.is_empty() || !(c.len() as u64).is_multiple_of(page) || c.len() as u64 / page > 4)
        {
            return Err(format!(
                "control: needs 1 to 4 pages of columns × rows × 4 bytes ({page} each), got {} bytes",
                c.len()
            ));
        }
        let cells = u64::from(self.columns - 1) * u64::from(self.rows - 1);
        if self.holes.as_ref().is_some_and(|h| h.len() as u64 != cells) {
            return Err(format!(
                "holes: needs (columns - 1) × (rows - 1) = {cells} cells"
            ));
        }
        let mut watered = false;
        let mut reached = 0usize;
        let mut slumped = false;
        // The latest materials step: it reads the final ground, so no
        // later step may move it.
        let mut laid: Option<usize> = None;
        for (i, step) in self.steps.iter().enumerate() {
            let at = |key: &str| format!("stages[{i}].{key}");
            let moves = match step {
                Step::Edit(layer) => layer.moves(),
                _ => !matches!(step, Step::Materials(_)),
            };
            if let Some(m) = laid.filter(|_| moves) {
                return Err(format!(
                    "stages[{i}]: {} moves the ground the materials of stages[{m}] classify (its slopes, heights and cuts); list the materials after it",
                    step.kind()
                ));
            }
            let ground = moves
                && !matches!(
                    step,
                    Step::Water(_)
                        | Step::Roads { .. }
                        | Step::Plots { .. }
                        | Step::Streets { .. }
                        | Step::Cliffs(_)
                );
            if watered && ground {
                return Err(format!(
                    "stages[{i}]: {} changes the ground under the water; list it before the water stage",
                    step.kind()
                ));
            }
            // The phases run in order: relief, water, corridors (roads,
            // plots, streets), geology (cliffs, built on the ground the
            // corridors left), materials. A corridor is laid on the
            // ground the relief and the water left, so nothing reshapes or
            // re-routes it after; an edit layer may sculpt the relief or
            // dress the corridors, wherever it stands before the materials.
            let phase = match step {
                Step::Water(_) => Some(1),
                Step::Roads { .. } | Step::Plots { .. } | Step::Streets { .. } => Some(2),
                Step::Cliffs(_) => Some(3),
                Step::Materials(_) | Step::Edit(_) => None,
                _ => Some(0),
            };
            if let Some(p) = phase {
                if p < reached {
                    const PHASES: [&str; 4] = ["relief", "water", "corridors", "geology"];
                    return Err(format!(
                        "stages[{i}]: {} is a {} stage after a {} stage; the phases run relief, water, corridors, geology, materials",
                        step.kind(),
                        PHASES[p],
                        PHASES[reached]
                    ));
                }
                reached = p;
            }
            match step {
                Step::Cliffs(c) => {
                    for (k, v, lo, hi) in [
                        ("slope", c.slope, 10.0, 89.0),
                        ("height", c.height, 0.0, 1e6),
                        ("step", c.step, 0.25, 8.0),
                        ("relief", c.relief, 0.0, 4.0),
                        ("bed", c.bed, 0.1, 50.0),
                        ("hard", c.hard, 0.0, 1.0),
                        ("joint", c.joint, 0.2, 100.0),
                        ("batter", c.batter, 0.0, 40.0),
                        ("talus", c.talus, 0.0, 0.6),
                    ] {
                        number(&at(k), v, lo, hi)?;
                    }
                    if let Some(l) = c.layer.or(c.apron).filter(|&l| l >= 16) {
                        return Err(format!(
                            "{}: expected a layer of 0 to 15, got {l}",
                            at("layer")
                        ));
                    }
                }
                Step::Erosion(e) => e.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Thermal(t) => {
                    t.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    slumped = true;
                }
                Step::Terraces {
                    base,
                    step,
                    blend,
                    run,
                } => {
                    number(&at("base"), *base, -1e9, 1e9)?;
                    number(&at("step"), *step, 1e-3, 1e6)?;
                    number(&at("blend"), *blend, 0.0, 1.0)?;
                    number(&at("run"), *run, 0.0, 1e6)?;
                }
                Step::Shore { width } => {
                    if self.sea.is_none() {
                        return Err(format!("stages[{i}]: shore needs the sea level"));
                    }
                    number(&at("width"), *width, 0.0, 1e6)?;
                }
                Step::Water(w) => {
                    if watered {
                        return Err(format!("stages[{i}]: a terrain has one water stage"));
                    }
                    watered = true;
                    for (key, v, lo, hi) in [
                        ("source", w.source, 1e-3, 1e12),
                        ("width", w.width, 1e-3, 1e4),
                        ("maxWidth", w.max_width, w.width, 1e4),
                        ("depth", w.depth, 1e-3, 1e3),
                        ("maxDepth", w.max_depth, w.depth, 1e3),
                        ("bank", w.bank, 0.0, 1e4),
                        ("freeboard", w.freeboard, 0.0, 1e3),
                        ("roughness", w.roughness, 1e-3, 1.0),
                        ("minLength", w.min_length, 0.0, 1e7),
                        ("lakeDepth", w.lake_depth, 0.0, 1e4),
                        ("lakeArea", w.lake_area, 0.0, 1e12),
                    ] {
                        number(&at(key), v, lo, hi)?;
                    }
                }
                Step::Clamp(r) => range(&at("minHeight..maxHeight"), *r)?,
                Step::Channels(c) => {
                    constraints::check_channels(c).map_err(|e| format!("stages[{i}]: {e}"))?
                }
                Step::Preserve { weights, border } => {
                    constraints::check_preserve(weights, *border, self.columns, self.rows)
                        .map_err(|e| format!("stages[{i}]: {e}"))?
                }
                Step::Roads { roads, parts } => {
                    roads.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    check_parts(i, parts, roads.section.level())?;
                }
                Step::Streets { streets, parts } => {
                    streets.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    check_parts(i, parts, streets.level())?;
                }
                Step::Plots { plots, layer } => {
                    plots.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    if !self.steps[..i]
                        .iter()
                        .any(|s| matches!(s, Step::Roads { .. }))
                    {
                        return Err(format!(
                            "stages[{i}]: plots stand along roads; list a roads stage before them"
                        ));
                    }
                    if let Some(l) = layer {
                        whole(&at("layer"), *l, 0, MAX_TERRAIN_LAYERS as u32 - 1)?;
                    }
                }
                Step::Edit(layer) => layer.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Materials(m) => {
                    laid = Some(i);
                    if self.control.is_some() {
                        return Err(format!(
                            "stages[{i}]: materials make the control map the recipe is given; give one or the other"
                        ));
                    }
                    if m.reads(Input::Talus) && !slumped {
                        return Err(format!(
                            "stages[{i}]: a band on talus reads the scree of a thermal stage; list one before the materials"
                        ));
                    }
                    let mo = &m.moisture;
                    for (key, v, lo, hi) in [
                        ("moisture.flow", mo.flow, 0.0, 1e6),
                        ("moisture.scale", mo.scale, 1e-3, 1e9),
                        ("moisture.noise", mo.noise, 0.0, 1e6),
                        ("moisture.frequency", mo.frequency, 1e-3, 1e4),
                        ("moisture.lacunarity", mo.lacunarity, 1.0, 8.0),
                        ("moisture.gain", mo.gain, 0.0, 1.0),
                        ("convexity", m.convexity, 0.0, 1e6),
                        ("breakup.wavelength", m.breakup.wavelength, 1e-3, 1e7),
                    ] {
                        number(&at(key), v, lo, hi)?;
                    }
                    whole(&at("breakup.octaves"), m.breakup.octaves, 1, 12)?;
                    if m.exposure.iter().any(|v| !v.is_finite()) {
                        return Err(format!("{}: must be finite", at("exposure")));
                    }
                    if m.rules.is_empty() {
                        return Err(format!("{}: at least one rule", at("rules")));
                    }
                    for (j, r) in m.rules.iter().enumerate() {
                        let at = |key: &str| format!("stages[{i}].rules[{j}].{key}");
                        whole(&at("layer"), r.layer, 0, MAX_TERRAIN_LAYERS as u32 - 1)?;
                        number(&at("weight"), r.weight, 0.0, 1e6)?;
                        for (
                            k,
                            Band {
                                range: rg,
                                fade,
                                breakup,
                                ..
                            },
                        ) in r.bands.iter().enumerate()
                        {
                            range(&at(&format!("bands[{k}].range")), *rg)?;
                            number(&at(&format!("bands[{k}].fade")), *fade, 0.0, 1e9)?;
                            number(&at(&format!("bands[{k}].breakup")), *breakup, -1e9, 1e9)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The stage graph: one node per step (materials: one node writing
    /// every control page).
    pub fn graph(&self) -> Result<(Graph, Outputs), String> {
        let mut g = Graph::new();
        let size = self.extent();
        let source = match &self.source {
            Source::Noise(n) => g.add(NoiseStage { noise: *n, size }, &[])?,
            Source::Heights(h) => {
                if h.len() as u64 != u64::from(self.columns) * u64::from(self.rows) {
                    return Err("heights: needs columns × rows samples".into());
                }
                g.add(
                    HeightsStage {
                        heights: h.clone(),
                        size: [self.columns, self.rows],
                    },
                    &[],
                )?
            }
        };
        let original = g.port(source, "heights")?;
        let mut heights = original;
        // The drainage of a heights port, routed once per port: what reads
        // drainage reads the ground it stands on, never a stale route.
        let mut routed: Vec<(Port, [Port; 4])> = Vec::new();
        let mut flow_of = |g: &mut Graph, h: Port| -> Result<[Port; 4], String> {
            if let Some((_, f)) = routed.iter().find(|(p, _)| *p == h) {
                return Ok(*f);
            }
            let at = g.add(FlowStage { sea: self.sea }, &[h])?;
            let f = [
                g.port(at, "downstream")?,
                g.port(at, "order")?,
                g.port(at, "gathered")?,
                g.port(at, "filled")?,
            ];
            routed.push((h, f));
            Ok(f)
        };
        let mut water = None;
        let mut shore = None;
        // The control map under the overlay: given, or the latest materials'.
        let mut control = Vec::new();
        // What roads, plots and edits paint over it, composed in step order:
        // pages of premultiplied layer weights whose sum is how much of the
        // control map under them each sample replaces ([`compose`]).
        let mut overlay: Vec<Port> = Vec::new();
        if let Some(c) = &self.control {
            let page = self.columns as usize * self.rows as usize * 4;
            let pages = c.len() / page;
            if pages == 0 || pages > PAGES.len() || c.len() % page != 0 {
                return Err("control: needs 1 to 4 pages of columns × rows × 4 bytes".into());
            }
            let at = g.add(
                ControlStage {
                    data: c.clone(),
                    pages,
                    size: [self.columns, self.rows],
                },
                &[],
            )?;
            control.extend((0..pages).map(|slot| Port { node: at, slot }));
        }
        let mut holes = match &self.holes {
            Some(h) => {
                let at = g.add(
                    HolesStage {
                        data: h.clone(),
                        size: [self.columns - 1, self.rows - 1],
                    },
                    &[],
                )?;
                Some(g.port(at, "holes")?)
            }
            None => None,
        };
        let mut lengths = Vec::new();
        let mut roads = Vec::new();
        let mut sites = Vec::new();
        let mut plots = Vec::new();
        let mut cliffs = Vec::new();
        // Every roads and streets step's weight so far, as one.
        let mut corridor: Option<Port> = None;
        // The latest roads step's blocked field, lines and sites.
        let mut laid: Option<[Port; 3]> = None;
        // The latest thermal step's scree.
        let mut scree: Option<Port> = None;
        // Every cliffs step's aprons.
        let mut aprons: Vec<Port> = Vec::new();
        let sea = self.sea;
        let lattice = self.lattice();
        // Edits are metres about the terrain's centre.
        let centre = [
            f64::from(self.columns - 1) * lattice.spacing[0] * 0.5,
            f64::from(self.rows - 1) * lattice.spacing[1] * 0.5,
        ];
        for step in &self.steps {
            let node = match step {
                Step::Erosion(e) => g.add(ErosionStage(Fluvial { sea, ..*e }), &[heights])?,
                Step::Thermal(t) => {
                    let at = g.add(ThermalStage(*t), &[heights])?;
                    scree = Some(g.port(at, "scree")?);
                    at
                }
                Step::Terraces {
                    base,
                    step,
                    blend,
                    run,
                } => g.add(
                    TerracesStage {
                        base: *base,
                        step: *step,
                        blend: *blend,
                        run: *run,
                    },
                    &[heights],
                )?,
                Step::Shore { width } => {
                    let sea = sea.ok_or("shore: needs the sea level")?;
                    g.add(ShoreStage { sea, width: *width }, &[heights])?
                }
                Step::Water(w) => {
                    let at = g.add(WaterStage { sea, water: *w }, &[heights])?;
                    lengths.push(g.port(at, "length")?);
                    water = Some([
                        g.port(at, "rivers")?,
                        g.port(at, "lakes")?,
                        g.port(at, "lakemap")?,
                    ]);
                    shore = Some(g.port(at, "shore")?);
                    at
                }
                Step::Clamp(range) => g.add(ClampStage(*range), &[heights])?,
                Step::Cliffs(c) => {
                    let mut inputs = vec![heights];
                    inputs.extend(shore);
                    inputs.extend(corridor);
                    let stage = CliffsStage {
                        cliffs: *c,
                        water: shore.is_some(),
                        corridor: corridor.is_some(),
                    };
                    let at = g.add(stage, &inputs)?;
                    cliffs.push((
                        [g.port(at, "vertices")?, g.port(at, "triangles")?],
                        c.layer,
                        c.bed,
                    ));
                    let w = g.port(at, "apron")?;
                    aprons.push(w);
                    if let Some(l) = c.apron {
                        overlay = paint_step(&mut g, w, l, &overlay)?;
                    }
                    at
                }
                Step::Channels(c) => {
                    let at = g.add(
                        ChannelsStage {
                            size,
                            channels: c.clone(),
                        },
                        &[heights],
                    )?;
                    lengths.push(g.port(at, "length")?);
                    at
                }
                Step::Preserve { weights, border } => g.add(
                    PreserveStage {
                        weights: weights.clone(),
                        border: *border,
                    },
                    &[heights, original],
                )?,
                Step::Roads { roads: r, parts } => {
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let shift = |p: &[f64; 2]| [p[0] + half[0], p[1] + half[1]];
                    let mut r = r.clone();
                    r.points = r.points.iter().map(shift).collect();
                    r.paths = r
                        .paths
                        .iter()
                        .map(|p| p.iter().map(shift).collect())
                        .collect();
                    r.sea = sea;
                    let wet = r.ford_at > 0.0 || r.deep_at > 0.0;
                    let gathered = if wet {
                        Some(flow_of(&mut g, heights)?[2])
                    } else {
                        None
                    };
                    let standing = water.zip(shore).map(|([_, _, m], s)| [m, s]);
                    let mut inputs = vec![heights];
                    inputs.extend(gathered);
                    inputs.extend(standing.iter().flatten());
                    let at = g.add(
                        RoadsStage {
                            roads: r,
                            half,
                            rivers: gathered.is_some(),
                            standing: standing.is_some(),
                        },
                        &inputs,
                    )?;
                    let w = g.port(at, "weight")?;
                    corridor = Some(union(&mut g, corridor, w)?);
                    roads.push((g.port(at, "lines")?, g.port(at, "heights")?, w));
                    sites.push(g.port(at, "sites")?);
                    let distance = g.port(at, "distance")?;
                    overlay = paint_parts(&mut g, distance, parts, overlay)?;
                    laid = Some([
                        g.port(at, "blocked")?,
                        g.port(at, "lines")?,
                        g.port(at, "sites")?,
                    ]);
                    at
                }
                Step::Plots { plots: p, layer } => {
                    let [b, l, s] = laid.ok_or("plots: list a roads step before them")?;
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let at = g.add(PlotsStage { plots: *p, half }, &[heights, b, l, s])?;
                    let w = g.port(at, "mask")?;
                    plots.push((g.port(at, "plots")?, w));
                    if let Some(l) = layer {
                        overlay = paint_step(&mut g, w, *l, &overlay)?;
                    }
                    at
                }
                Step::Materials(m) => {
                    let pages = m
                        .rules
                        .iter()
                        .map(|r| (r.layer as usize).min(MAX_TERRAIN_LAYERS - 1) / 4 + 1)
                        .max()
                        .unwrap_or(1);
                    control.clear();
                    let stage = MaterialsStage {
                        materials: m.clone(),
                        pages,
                        flow: m.reads_flow(),
                        water: m.reads(Input::Water),
                        talus: m.reads(Input::Talus),
                        longer: size[0].max(size[1]),
                        reach: {
                            let l = self.lattice();
                            let half = |d: f64| {
                                ((f64::from(m.convexity) * 0.5 / d.max(1e-6)).round() as u32).max(1)
                            };
                            if m.reads(Input::Convexity) {
                                half(l.spacing[0]).max(half(l.spacing[1]))
                            } else {
                                1
                            }
                        },
                    };
                    let mut inputs = vec![heights];
                    if stage.flow {
                        let [_, _, a, _] = flow_of(&mut g, heights)?;
                        inputs.push(a);
                    }
                    if stage.water {
                        inputs.push(match shore {
                            Some(p) => p,
                            None => {
                                let at = g.add(DryStage, &[])?;
                                g.port(at, "shore")?
                            }
                        });
                    }
                    if stage.talus {
                        inputs.push(scree.ok_or("materials: talus reads a thermal step's scree")?);
                    }
                    let at = g.add(stage, &inputs)?;
                    for port in &PAGES[..pages] {
                        control.push(g.port(at, port)?);
                    }
                    continue;
                }
                Step::Edit(layer) => {
                    let stage = EditStage {
                        layer: layer.clone(),
                        origin: centre,
                        pages: [overlay.len(), overlay.len().max(layer.pages())],
                        holes: [holes.is_some(), holes.is_some() || layer.holes()],
                    };
                    let mut inputs = vec![heights];
                    inputs.extend(holes);
                    inputs.extend(&overlay);
                    let (pages, cut) = (stage.pages[1], stage.holes[1]);
                    let at = g.add(stage, &inputs)?;
                    let first = 1 + usize::from(cut);
                    if cut {
                        holes = Some(Port { node: at, slot: 1 });
                    }
                    overlay = (0..pages)
                        .map(|p| Port {
                            node: at,
                            slot: first + p,
                        })
                        .collect();
                    at
                }
                Step::Streets { streets: st, parts } => {
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let shift = |p: &[f64; 2]| [p[0] + half[0], p[1] + half[1]];
                    let mut st = st.clone();
                    for s in &mut st.streets {
                        s.points = s.points.iter().map(shift).collect();
                    }
                    st.lots = st
                        .lots
                        .iter()
                        .map(|l| l.iter().map(shift).collect())
                        .collect();
                    let at = g.add(StreetsStage(st), &[heights])?;
                    let w = g.port(at, "weight")?;
                    corridor = Some(union(&mut g, corridor, w)?);
                    let distance = g.port(at, "distance")?;
                    overlay = paint_parts(&mut g, distance, parts, overlay)?;
                    at
                }
            };
            heights = g.port(node, "heights")?;
        }
        // The overlay over the control map (none: layer 0 everywhere).
        let base = control.clone();
        if !overlay.is_empty() {
            let pages = [base.len(), overlay.len(), base.len().max(overlay.len())];
            let mut inputs = base.clone();
            inputs.extend(&overlay);
            let at = g.add(ComposeStage { pages }, &inputs)?;
            control = (0..pages[2]).map(|slot| Port { node: at, slot }).collect();
        }
        // The final ground's drainage (computed only when read).
        let gathered = flow_of(&mut g, heights)?[2];
        Ok((
            g,
            Outputs {
                heights,
                control,
                base,
                overlay,
                lengths,
                roads,
                sites,
                plots,
                water,
                cliffs,
                shore,
                scree,
                aprons,
                gathered: Some(gathered),
                holes,
            },
        ))
    }

    /// Runs the recipe, reading and keeping finished steps in `store`.
    /// `stage` sees the heights after each step that writes them, by its
    /// kind (first the source's), then `materials` with the final heights
    /// once the control map is made.
    pub fn run(
        &self,
        store: &mut dyn Store,
        stage: &mut dyn FnMut(&str, &[f32]),
    ) -> Result<Generated, String> {
        self.check()?;
        let (g, out) = self.graph()?;
        let mut wanted = vec![out.heights];
        wanted.extend(&out.control);
        wanted.extend(out.holes);
        wanted.extend(&out.lengths);
        for (l, h, _) in &out.roads {
            wanted.extend([*l, *h]);
        }
        wanted.extend(&out.sites);
        wanted.extend(out.plots.iter().map(|p| p.0));
        wanted.extend(out.water.iter().flatten());
        wanted.extend(out.cliffs.iter().flat_map(|c| c.0));
        wanted.extend(out.shore);
        wanted.extend(out.scree);
        wanted.extend(&out.aprons);
        let region = self.region();
        let eval = g.eval_observed(
            &self.lattice(),
            region,
            self.seed,
            &wanted,
            store,
            &mut |node, layers| {
                let s = g.stage(node);
                if s.writes().first() == Some(&"heights") {
                    // A step a Local stage reads runs over that stage's
                    // halo too: `stage` sees the recipe's region alone.
                    if let Layer::F32(f) = layers[0].crop(region.halo) {
                        stage(s.kind(), &f.data);
                    }
                }
            },
        )?;
        let mut layers = eval.layers.into_iter();
        let heights = match layers.next() {
            Some(Layer::F32(f)) => f.data,
            _ => return Err("the recipe's heights are not a field".into()),
        };
        let mut control: Option<Vec<u8>> = None;
        for _ in &out.control {
            let Some(Layer::Rgba8(page)) = layers.next() else {
                return Err("a control page is not an RGBA8 field".into());
            };
            control
                .get_or_insert_with(Vec::new)
                .extend(page.data.iter().flatten());
        }
        let holes = match out.holes {
            Some(_) => match layers.next() {
                Some(Layer::U8(h)) => Some(h.data),
                _ => return Err("the recipe's holes are not a u8 field".into()),
            },
            None => None,
        };
        let mut river_length = 0.0f32;
        for _ in &out.lengths {
            river_length += layers.next().ok_or("a river length is missing")?.number()? as f32;
        }
        let lattice = self.lattice();
        let last = Field {
            region: self.region(),
            data: heights.clone(),
        };
        let half = [
            f64::from(self.extent()[0]) * 0.5,
            f64::from(self.extent()[1]) * 0.5,
        ];
        let mut roads = Vec::new();
        for _ in &out.roads {
            let (Some(Layer::Table(lines)), Some(Layer::F32(laid))) =
                (layers.next(), layers.next())
            else {
                return Err("a roads stage's lines or heights are missing".into());
            };
            for mut road in super::Road::from_table(&lines) {
                // The ground later steps moved carries the road with it.
                for s in &mut road.stations {
                    let bridged = road.bridges.iter().any(|b| s[3] >= b[0] && s[3] <= b[1]);
                    if !bridged {
                        let (x, z) = (f64::from(s[0]) + half[0], f64::from(s[2]) + half[1]);
                        s[1] += sample(&lattice, &last, x, z) - sample(&lattice, &laid, x, z);
                    }
                }
                roads.push(road);
            }
        }
        let mut sites = Vec::new();
        for _ in &out.sites {
            let Some(Layer::Table(t)) = layers.next() else {
                return Err("a roads stage's sites are missing".into());
            };
            sites.extend(
                t.data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|r| r.map(f32::from_bits)),
            );
        }
        let mut plots = Vec::new();
        for _ in &out.plots {
            let Some(Layer::Table(table)) = layers.next() else {
                return Err("a plots stage's plots are missing".into());
            };
            for mut p in super::Plot::from_table(&table) {
                // Its ground as the last step left it.
                let q = p
                    .footprint
                    .map(|[x, z]| [f64::from(x) + half[0], f64::from(z) + half[1]]);
                if let Some((height, low, high, slope)) =
                    crate::settle::measure(&lattice, &last, &q)
                {
                    (p.height, p.low, p.high, p.slope) = (height, low, high, slope);
                }
                plots.push(p);
            }
        }
        let water = match out.water {
            Some(_) => {
                let (r, l, m) = (layers.next(), layers.next(), layers.next());
                match (r, l, m) {
                    (Some(Layer::Table(r)), Some(Layer::Table(l)), Some(Layer::U32(m))) => Some(
                        decode_waters(&r, &l, m.data, &self.lattice(), self.region())?,
                    ),
                    _ => return Err("the water stage's outputs are not its tables".into()),
                }
            }
            None => None,
        };
        let mut cliffs = Vec::new();
        for (_, layer, bed) in &out.cliffs {
            let (Some(Layer::Table(v)), Some(Layer::Table(t))) = (layers.next(), layers.next())
            else {
                return Err("a cliffs stage's faces are missing".into());
            };
            cliffs.extend(
                decode_cliffs(&v, &t)?
                    .into_iter()
                    .map(|f| crate::cliffs::CliffMesh {
                        layer: *layer,
                        bed: *bed,
                        ..f
                    }),
            );
        }
        let shore = match out.shore {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("the water stage's shore is not a field".into()),
            },
            None => None,
        };
        let scree = match out.scree {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("the thermal stage's scree is not a field".into()),
            },
            None => None,
        };
        let mut aprons: Option<Vec<f32>> = None;
        for _ in &out.aprons {
            let Some(Layer::F32(f)) = layers.next() else {
                return Err("a cliffs stage's aprons are missing".into());
            };
            match &mut aprons {
                Some(a) => a.iter_mut().zip(&f.data).for_each(|(a, v)| *a = a.max(*v)),
                None => aprons = Some(f.data),
            }
        }
        if control.is_some() {
            stage("materials", &heights);
        }
        Ok(Generated {
            heights,
            control,
            river_length,
            roads,
            sites,
            plots,
            water,
            cliffs,
            holes,
            shore,
            scree,
            aprons,
        })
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

/// The ground `f` draws at lattice metres (x, z) ([`crate::place::drawn`]),
/// clamped to its edge.
fn sample(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> f32 {
    let first = lattice.position(f.region.index(0, 0));
    let last = [
        first[0] + (f.region.columns() - 1) as f64 * lattice.spacing[0],
        first[1] + (f.region.rows() - 1) as f64 * lattice.spacing[1],
    ];
    let (x, z) = (x.clamp(first[0], last[0]), z.clamp(first[1], last[1]));
    crate::place::drawn(lattice, f, x, z).map_or(0.0, |(h, _, _)| h)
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

const RIVER_COLUMNS: [&str; 9] = [
    "river", "x", "z", "level", "width", "depth", "speed", "white", "bank",
];
const LAKE_COLUMNS: [&str; 3] = ["level", "area", "depth"];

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
    let mut out: Vec<Vec<RiverPoint>> = Vec::new();
    for row in rivers.data.as_chunks::<{ RIVER_COLUMNS.len() }>().0 {
        let k = row[0] as usize;
        if k >= out.len() {
            out.resize_with(k + 1, Vec::new);
        }
        out[k].push(RiverPoint {
            x: f(row[1]),
            z: f(row[2]),
            level: f(row[3]),
            width: f(row[4]),
            depth: f(row[5]),
            speed: f(row[6]),
            white: f(row[7]),
            bank: f(row[8]),
        });
    }
    Ok(Waters {
        rivers: out,
        lakes: lakes
            .data
            .as_chunks::<{ LAKE_COLUMNS.len() }>()
            .0
            .iter()
            .map(|r| Lake {
                level: f(r[0]),
                area: f(r[1]),
                depth: f(r[2]),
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
        } = self.water;
        float(
            h,
            &[
                source, width, max_width, depth, max_depth, bank, freeboard, roughness, min_length,
                lake_depth, lake_area,
            ],
        );
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let v = &i[0].f32()?.data;
        let (cols, rows) = (cx.region.columns(), cx.region.rows());
        let made = water::water(v, cols, rows, cell(cx), self.sea, &self.water);
        let mut rivers = Vec::new();
        for (k, line) in made.waters.rivers.iter().enumerate() {
            for p in line {
                rivers.push(k as u32);
                rivers.extend(
                    [
                        p.x, p.z, p.level, p.width, p.depth, p.speed, p.white, p.bank,
                    ]
                    .map(f32::to_bits),
                );
            }
        }
        let lakes = made
            .waters
            .lakes
            .iter()
            .flat_map(|l| [l.level, l.area, l.depth].map(f32::to_bits))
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

const CLIFF_VERTEX_COLUMNS: [&str; 9] = ["face", "x", "y", "z", "nx", "ny", "nz", "u", "v"];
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
    water: bool,
    corridor: bool,
}

impl Stage for CliffsStage {
    fn kind(&self) -> &'static str {
        "cliffs"
    }
    fn reads(&self) -> &'static [&'static str] {
        match (self.water, self.corridor) {
            (true, true) => &["heights", "shore", "weight"],
            (true, false) => &["heights", "shore"],
            (false, true) => &["heights", "weight"],
            (false, false) => &["heights"],
        }
    }
    fn writes(&self) -> &'static [&'static str] {
        &["heights", "vertices", "triangles", "apron"]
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
        h.write_u32(c.layer.unwrap_or(u32::MAX));
        h.write_u32(c.apron.unwrap_or(u32::MAX));
        h.write_u32(c.seed);
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let mut field = i[0].f32()?.clone();
        // Faces in the lattice's frame, sample 0 at 0 (as the rivers are).
        let origin = cx.lattice.position(cx.region.index(0, 0));
        let mut owned = vec![false; field.data.len()];
        let mut k = 1;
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
        let built = crate::cliffs::cliffs(cx.lattice, &mut field, &owned, &self.cliffs)?;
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
        // heights, then gathered, shore and scree when read, in that order.
        const READS: [&[&str]; 8] = [
            &["heights"],
            &["heights", "gathered"],
            &["heights", "shore"],
            &["heights", "gathered", "shore"],
            &["heights", "scree"],
            &["heights", "gathered", "scree"],
            &["heights", "shore", "scree"],
            &["heights", "gathered", "shore", "scree"],
        ];
        READS[usize::from(self.flow) | usize::from(self.water) << 1 | usize::from(self.talus) << 2]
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
            [gathered, water, talus],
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
        &["heights", "weight", "lines", "blocked", "sites", "distance"]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        let crate::road::Roads {
            points,
            sites,
            paths,
            network,
            ford_at,
            deep_at,
            sea,
            section,
            smooth,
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
                *loops,
                *simplify,
                *ford_at,
                *deep_at,
                *smooth,
            ],
        );
        option(h, *sea);
        let crate::spline::Section {
            width,
            shoulder,
            depth,
            bowl,
            cut,
            fill,
            reach,
            round,
            lower,
            raise,
        } = section;
        float(h, &[*width, *shoulder, *depth, *cut, *fill, *reach, *round]);
        h.write_u32(u32::from(*bowl) | u32::from(*lower) << 1 | u32::from(*raise) << 2);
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
        Ok(vec![
            Layer::F32(heights),
            Layer::F32(done.weight),
            Layer::Table(super::Road::table(&done.roads, self.half)),
            Layer::U8(blocked),
            Layer::Table(crate::graph::Table {
                columns: ["x", "z", "score"].map(String::from).to_vec(),
                data: sites,
            }),
            Layer::F32(done.distance),
        ])
    }
}

/// The most parts a roads step paints.
const PARTS: usize = 8;

/// Refuses more than [`PARTS`] parts of step `i`, a layer out of range, and
/// a part that does not reach past the last or reaches past `level`, the
/// level zone's edge.
fn check_parts(i: usize, parts: &[Part], level: f64) -> Result<(), String> {
    if parts.len() > PARTS {
        return Err(format!("stages[{i}].parts: at most {PARTS} parts"));
    }
    let mut inner = 0.0f32;
    for (k, p) in parts.iter().enumerate() {
        let at = |key: &str| format!("stages[{i}].parts[{k}].{key}");
        if p.layer >= MAX_TERRAIN_LAYERS as u32 {
            return Err(format!(
                "{}: expected an integer in 0..={}, got {}",
                at("layer"),
                MAX_TERRAIN_LAYERS - 1,
                p.layer
            ));
        }
        let hi = level as f32;
        if !(p.to.is_finite() && p.to >= inner + 1e-3 && p.to <= hi) {
            return Err(format!(
                "{}: expected a finite number in {}..={hi}, got {} (each part reaches past the last, at most to the shoulder's edge)",
                at("to"),
                inner + 1e-3,
                p.to
            ));
        }
        inner = p.to;
    }
    Ok(())
}

/// Each of `parts`, outward from the line, painted by its band of a
/// distance field over `overlay`.
fn paint_parts(
    g: &mut Graph,
    distance: Port,
    parts: &[Part],
    mut overlay: Vec<Port>,
) -> Result<Vec<Port>, String> {
    let mut inner = 0.0;
    for p in parts {
        let band = g.add(
            PartStage {
                band: [inner, p.to],
            },
            &[distance],
        )?;
        let w = g.port(band, "weight")?;
        overlay = paint_step(g, w, p.layer, &overlay)?;
        inner = p.to;
    }
    Ok(overlay)
}

/// A band of a road's bed and shoulders a roads step paints: from the
/// last part's `to` (the line, for the first) out to its own, in metres
/// from the road's line, on `layer`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub to: f32,
    pub layer: u32,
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
