//! The kernel on the GPU: the job a placement uploads (one storage
//! buffer: its header, [`JobGpu`], then the words it carries,
//! [`Job::bytes`]), the passes it runs ([`Step`]) and the WGSL
//! (`wgsl/*.wgsl`) that runs them. The host supplies the texels: a
//! function `cover_texel(raster: u32, c: u32, r: u32) -> u32` returning
//! what [`crate::raster::Texels::texel`] does. The job carries the rest:
//! its clearings, binned on a grid so a point tests the few near it, and
//! the water's levels.

use crate::fixed::NONE;
use crate::grid::{Area, Grid, order, rule_seed};
use crate::raster::Raster;
use crate::rules::{ANY_DEPTH, Box, Ground, Laid, MAX_LAYERS, Rule, prepare};
use bytemuck::{Pod, Zeroable};

/// The most rules and rasters one job holds.
pub const MAX_RULES: usize = 32;
pub const MAX_RASTERS: usize = 32;
/// Threads in each pass's workgroup (one per cell).
pub const WORKGROUP: u32 = 64;

/// One rule, in placement order (`wgsl/structs.wgsl` `CoverRule`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct RuleGpu {
    /// kind, tags, the cells' seed ([`rule_seed`]), rounds.
    pub ident: [u32; 4],
    /// radius[0], radius[1], radius raster, cell (units).
    pub radius: [u32; 4],
    /// footprint, density raster, presence layer mask (0: none), flags
    /// (1: cluster, 2: its depths bound it, 4: its shade, 8: its moisture,
    /// 16: how near a road is, 32: its slope, 64: it is litter).
    pub rules: [u32; 4],
    /// The prepared seed, edge width, edge wander's inv and shift.
    pub edge: [u32; 4],
    /// The cluster's threshold, band, inv and shift.
    pub cluster: [u32; 4],
    /// Two masks: raster (NONE: none) and threshold each.
    pub masks: [u32; 4],
    /// Its grid's first cell (x, z) and cells along x and z.
    pub grid: [i32; 4],
    /// Its first cell in the cell buffer, its canopy (Q16), its edge scale
    /// and its girth (f32 bits).
    pub place: [u32; 4],
    /// The band of the depths of water it grows in (height units).
    pub depth: [i32; 4],
    /// The bands of the canopy and of the moisture it grows in (Q16); of
    /// litter, how thick it lies in place of the first: that share's first
    /// carried word (NONE: none).
    pub shade: [i32; 4],
    pub moisture: [i32; 4],
    /// The bands of how near a road is (Q16) and of the slopes
    /// (steepness) it grows in.
    pub road: [i32; 4],
    pub slope: [i32; 4],
    /// Scale range, align, tilt.
    pub shape: [f32; 4],
    /// Skew (Q8, an i32's bits), grade raster, jitter (Q16), sink (f32 bits).
    pub look: [u32; 4],
}

/// A terrain layer (`CoverLayer`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct LayerGpu {
    /// Control raster (NONE: whole).
    pub control: [u32; 4],
    pub slope: [i32; 4],
    pub altitude: [i32; 4],
}

/// A placement's job's header (`CoverJob`, read-only storage), the words
/// it carries after it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct JobGpu {
    /// Rules, terrain layers, the clearings' first carried word and the
    /// water levels' (NONE: none).
    pub counts: [u32; 4],
    /// The candidates' area (lo x, lo z, hi x, hi z; half-open, units).
    pub area: [i32; 4],
    /// The owned area, likewise; its lo is the origin `cover_shape` gives
    /// positions from.
    pub own: [i32; 4],
    /// Height raster, hole raster (NONE: none), the sea's level (an i32's
    /// bits, [`crate::rules::DRY`]: none), the standing trees' first
    /// carried word (NONE: none), four texels a word.
    pub ground: [u32; 4],
    /// The ground's [`crate::rules::Moisture`]: open, slope, canopy and
    /// the patches' swing.
    pub moisture: [u32; 4],
    /// Its patches' reciprocal (inv, shift), the wet bank's height and the
    /// roads' first carried word (NONE: none), four texels a word.
    pub damp: [u32; 4],
    /// The water levels' raster.
    pub water: Raster,
    /// The standing trees' ([`Ground::standing`]) and their litter's.
    pub standing: Raster,
    /// The roads' ([`Ground::road`]).
    pub road: Raster,
    pub rules: [RuleGpu; MAX_RULES],
    pub layers: [LayerGpu; MAX_LAYERS],
    pub rasters: [Raster; MAX_RASTERS],
}

/// The most cells along each side of the clearings' bins.
const BINS: i64 = 64;
/// Words a carried clearing takes: its centre, turn and half extents.
const BOX_WORDS: usize = 8;

/// One dispatch: a pass over one rule's cells (`cover_step`, a uniform).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Step {
    /// The rule (its place in the job), the round, the pass
    /// ([`PASS_DARTS`], [`PASS_RESOLVE`], [`PASS_EMIT`]) and its cells.
    pub rule: u32,
    pub round: u32,
    pub pass: u32,
    pub cells: u32,
}

/// [`RuleGpu::rules`]'s flag of litter ([`Rule::fallen`]).
const LITTER: u32 = 64;

pub const PASS_DARTS: u32 = 0;
pub const PASS_RESOLVE: u32 = 1;
pub const PASS_EMIT: u32 = 2;

/// A job ready to upload: its header and the words it carries, its
/// rules' grids (in placement order, with the index each had among the
/// rules given) and the cell buffer's length in cells (four u32 each; the
/// darts and copies buffers take as many).
pub struct Job {
    pub gpu: JobGpu,
    clearings: Vec<u32>,
    water: std::sync::Arc<[i32]>,
    standing: std::sync::Arc<[u8]>,
    road: std::sync::Arc<[u8]>,
    /// The litter its rules read, each on whole words.
    fallen: Vec<std::sync::Arc<[u8]>>,
    pub order: Vec<usize>,
    pub grids: Vec<Grid>,
    pub cells: usize,
}

/// The fewest bytes a job's binding holds: `CoverJob` with one carried
/// word, rounded up to its alignment (a job that carries none still binds
/// as many).
pub const JOB_MIN_BYTES: u64 = std::mem::size_of::<JobGpu>() as u64 + 16;
const _: () = assert!(std::mem::size_of::<JobGpu>() % 16 == 0);

impl Job {
    /// The binding size, without copying the water raster to measure it.
    pub fn byte_len(&self) -> usize {
        (size_of::<JobGpu>()
            + (self.clearings.len() + self.water.len()) * 4
            + self.standing.len().next_multiple_of(4)
            + self.road.len().next_multiple_of(4)
            + (self.fallen.iter())
                .map(|f| f.len().next_multiple_of(4))
                .sum::<usize>())
        .next_multiple_of(16)
        .max(JOB_MIN_BYTES as usize)
    }

    /// Its buffer: the header, then the carried words, to
    /// [`JOB_MIN_BYTES`] at least.
    pub fn bytes(&self) -> Vec<u8> {
        let len = self.byte_len();
        let mut out = Vec::with_capacity(len);
        out.extend_from_slice(bytemuck::bytes_of(&self.gpu));
        out.extend_from_slice(bytemuck::cast_slice(&self.clearings));
        out.extend_from_slice(bytemuck::cast_slice(&self.water));
        out.extend_from_slice(&self.standing);
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend_from_slice(&self.road);
        for fallen in &self.fallen {
            out.resize(out.len().next_multiple_of(4), 0);
            out.extend_from_slice(fallen);
        }
        out.resize(len, 0);
        out
    }

    /// The rows `rows` of its standing trees' shares and of their litter as
    /// [`Self::bytes`] holds them, whole words, and the byte each begins at:
    /// what trees that come or go write again.
    pub fn tree_rows(&self, rows: std::ops::RangeInclusive<u32>) -> Vec<(u64, Vec<u8>)> {
        let wide = self.gpu.standing.size[0] as usize;
        let from = *rows.start() as usize * wide / 4 * 4;
        let words = |l: &[u8]| l.len().next_multiple_of(4);
        let standing = size_of::<JobGpu>() + (self.clearings.len() + self.water.len()) * 4;
        let mut fallen = standing + words(&self.standing) + words(&self.road);
        let mut out = Vec::new();
        let mut part = |head: usize, shares: &[u8]| {
            let to = ((*rows.end() as usize + 1) * wide).next_multiple_of(4);
            if let Some(held) = shares.get(from..to.min(shares.len())) {
                let mut held = held.to_vec();
                held.resize(held.len().next_multiple_of(4), 0);
                out.push(((head + from) as u64, held));
            }
        };
        part(standing, &self.standing);
        for f in &self.fallen {
            part(fallen, f);
            fallen += words(f);
        }
        out
    }

    /// Its header but for where the standing trees' shares and their litter's
    /// lie: what every
    /// root reads that no tree's coming or going changes.
    pub fn still(&self) -> JobGpu {
        let mut gpu = self.gpu;
        gpu.standing = Raster::default();
        gpu.ground[3] = NONE;
        for r in gpu.rules.iter_mut().filter(|r| r.rules[3] & LITTER != 0) {
            r.shade[0] = 0;
        }
        gpu.damp[3] = if self.road.is_empty() { NONE } else { 0 };
        gpu
    }

    /// Its dispatches in order: per rule, per round, the darts then the
    /// resolve pass; then the rule's emit pass. Each covers
    /// `ceil(cells / WORKGROUP)` workgroups; the cell buffer starts zeroed.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = Vec::new();
        for (k, g) in self.grids.iter().enumerate() {
            let cells = g.cells() as u32;
            for round in 0..self.gpu.rules[k].ident[3] {
                for pass in [PASS_DARTS, PASS_RESOLVE] {
                    out.push(Step {
                        rule: k as u32,
                        round,
                        pass,
                        cells,
                    });
                }
            }
            out.push(Step {
                rule: k as u32,
                round: 0,
                pass: PASS_EMIT,
                cells,
            });
        }
        out
    }
}

/// `boxes` carried onto `data` (`wgsl/rules.wgsl` `cover_cleared`): a
/// grid of bins over them, cells a power of two units wide, each listing
/// the boxes whose footprint reaches it. Its first word in `data`.
fn carry_clearings(boxes: &[Box], data: &mut Vec<u32>) -> u32 {
    let at = data.len() as u32;
    let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
    for b in boxes {
        let (a, c) = b.bounds();
        lo = [lo[0].min(a[0]), lo[1].min(a[1])];
        hi = [hi[0].max(c[0]), hi[1].max(c[1])];
    }
    let lo = lo.map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)));
    let hi = hi.map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)));
    let wide = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let mut shift = 0u32;
    while (wide >> shift) >= BINS {
        shift += 1;
    }
    let n = [0, 1].map(|k| ((hi[k] - lo[k]) >> shift) as usize + 1);
    let mut bins: Vec<Vec<u32>> = vec![Vec::new(); n[0] * n[1]];
    for (i, b) in boxes.iter().enumerate() {
        let (a, c) = b.bounds();
        let span = |k: usize| {
            let from = ((a[k].max(lo[k]) - lo[k]) >> shift) as usize;
            let to = ((c[k].min(hi[k]) - lo[k]) >> shift) as usize;
            from..=to
        };
        for r in span(1) {
            for col in span(0) {
                bins[r * n[0] + col].push(i as u32);
            }
        }
    }
    // [lo x, lo z, shift, bins along x, along z, the boxes' first word],
    // each bin's first index (and the end), the indices, the boxes.
    let head = 6 + n[0] * n[1] + 1;
    let listed: usize = bins.iter().map(Vec::len).sum();
    let first_box = at as usize + head + listed;
    data.extend([
        lo[0] as i32 as u32,
        lo[1] as i32 as u32,
        shift,
        n[0] as u32,
        n[1] as u32,
        first_box as u32,
    ]);
    let mut start = 0u32;
    for bin in &bins {
        data.push(start);
        start += bin.len() as u32;
    }
    data.push(start);
    for bin in &bins {
        data.extend_from_slice(bin);
    }
    for b in boxes {
        data.extend(
            [
                b.centre[0],
                b.centre[1],
                b.centre[2],
                b.turn[0],
                b.turn[1],
                b.half[0],
                b.half[1],
                b.half[2],
            ]
            .map(|v| v as u32),
        );
    }
    debug_assert_eq!(data.len(), first_box + boxes.len() * BOX_WORDS);
    at
}

/// The job that places `rules` on `ground` over `area`, owning `own`, its
/// rasters `table` (what `place` reads on the CPU likewise).
pub fn job(
    ground: &Ground,
    rules: &[Rule],
    table: &[Raster],
    area: Area,
    own: Area,
) -> Result<Job, String> {
    if rules.len() > MAX_RULES || table.len() > MAX_RASTERS || ground.layers.len() > MAX_LAYERS {
        return Err(format!(
            "a GPU placement takes up to {MAX_RULES} rules, {MAX_RASTERS} rasters and {MAX_LAYERS} layers"
        ));
    }
    let order = order(rules);
    let mut data = Vec::new();
    let clearings = if ground.clearings.is_empty() {
        NONE
    } else {
        carry_clearings(&ground.clearings, &mut data)
    };
    let water = &ground.water;
    let levels = if water.levels.is_empty() {
        NONE
    } else {
        data.len() as u32
    };
    // Where a carried share's words begin, past the water's and `more`.
    let carried = data.len() + water.levels.len();
    let first = |l: &Laid, more: usize| match l.shares.is_empty() {
        true => NONE,
        false => (carried + more) as u32,
    };
    let mut gpu = JobGpu {
        counts: [
            rules.len() as u32,
            ground.layers.len() as u32,
            clearings,
            levels,
        ],
        area: [area.lo[0], area.lo[1], area.hi[0], area.hi[1]],
        own: [own.lo[0], own.lo[1], own.hi[0], own.hi[1]],
        ground: [
            ground.height.unwrap_or(NONE),
            ground.hole.unwrap_or(NONE),
            water.sea as u32,
            first(&ground.standing, 0),
        ],
        moisture: [
            ground.moisture.open,
            ground.moisture.slope,
            ground.moisture.canopy,
            ground.moisture.patches,
        ],
        damp: [
            ground.moisture.patch.inv,
            ground.moisture.patch.shift,
            ground.moisture.bank as u32,
            first(&ground.road, ground.standing.shares.len().div_ceil(4)),
        ],
        water: water.raster,
        standing: match ground.fallen.iter().find(|l| !l.shares.is_empty()) {
            Some(l) => l.raster,
            None => ground.standing.raster,
        },
        road: ground.road.raster,
        rules: [RuleGpu::default(); MAX_RULES],
        layers: [LayerGpu::default(); MAX_LAYERS],
        rasters: [Raster::default(); MAX_RASTERS],
    };
    gpu.rasters[..table.len()].copy_from_slice(table);
    for (o, l) in gpu.layers.iter_mut().zip(&ground.layers) {
        *o = LayerGpu {
            control: [l.control, 0, 0, 0],
            slope: l.slope,
            altitude: l.altitude,
        };
    }
    let mut grids = Vec::new();
    let mut cells = 0usize;
    let mut fallen: Vec<std::sync::Arc<[u8]>> = Vec::new();
    let mut lies =
        carried + (ground.standing.shares.len().div_ceil(4) + ground.road.shares.len().div_ceil(4));
    for (k, &li) in order.iter().enumerate() {
        let r = &rules[li];
        crate::grid::check(r).map_err(|e| format!("rule {li}: {e}"))?;
        if !r.exclude.is_empty() || r.masks.len() > 2 {
            return Err(format!(
                "rule {li}: a GPU placement takes no circles, polygons or paths and up to 2 masks"
            ));
        }
        let p = prepare(r, ground, table);
        let g = Grid::of(r, area);
        let mask = |i: usize| {
            r.masks
                .get(i)
                .map_or([NONE, 0], |m| [m.raster, m.threshold])
        };
        let [m0, t0] = mask(0);
        let [m1, t1] = mask(1);
        let flags = u32::from(r.cluster.is_some())
            | (u32::from(r.depth != ANY_DEPTH) << 1)
            | (u32::from(r.shade.is_some()) << 2)
            | (u32::from(r.moisture.is_some()) << 3)
            | (u32::from(r.road.is_some()) << 4)
            | (u32::from(r.slope.is_some()) << 5)
            | if r.fallen.is_some() { LITTER } else { 0 };
        let mut shade = r.shade.unwrap_or_default();
        if let Some(k) = r.fallen {
            if r.shade.is_some() {
                return Err(format!("rule {li}: litter has no band of shade"));
            }
            let shares = ground.fallen.get(k as usize).map(|l| l.shares.clone());
            shade[0] = NONE as i32;
            if let Some(shares) = shares.filter(|s| !s.is_empty()) {
                shade[0] = lies as i32;
                lies += shares.len().div_ceil(4);
                fallen.push(shares);
            }
        }
        let cluster = r.cluster.map_or([0; 2], |c| [c.threshold, c.band]);
        gpu.rules[k] = RuleGpu {
            ident: [u32::from(r.kind), r.tags, rule_seed(r), r.rounds],
            radius: [r.radius[0], r.radius[1], r.radius_raster, g.cell],
            rules: [
                r.footprint,
                r.density,
                r.presence.map_or(0, |p| p.layers),
                flags,
            ],
            edge: [p.seed, p.width, p.warp.inv, p.warp.shift],
            cluster: [cluster[0], cluster[1], p.cluster.inv, p.cluster.shift],
            masks: [m0, t0, m1, t1],
            grid: [g.first[0], g.first[1], g.size[0] as i32, g.size[1] as i32],
            place: [
                cells as u32,
                r.canopy.min(crate::fixed::ONE),
                r.shape.edge_scale.clamp(0.0, 1.0).to_bits(),
                r.shape.girth.to_bits(),
            ],
            depth: r.depth,
            shade,
            moisture: r.moisture.unwrap_or_default(),
            road: r.road.unwrap_or_default(),
            slope: r.slope.unwrap_or_default(),
            shape: [
                r.shape.scale[0],
                r.shape.scale[1],
                r.shape.align,
                r.shape.tilt,
            ],
            look: [
                r.shape.skew as u32,
                r.shape.grade,
                r.shape.jitter,
                r.shape.sink.to_bits(),
            ],
        };
        cells += g.cells();
        grids.push(g);
    }
    Ok(Job {
        gpu,
        clearings: data,
        water: water.levels.clone(),
        standing: ground.standing.shares.clone(),
        road: ground.road.shares.clone(),
        fallen,
        order,
        grids,
        cells,
    })
}

/// The kernel's WGSL modules, in the order they compose.
pub mod wgsl {
    /// Hashes, wide products and the fade curve.
    pub const FIXED: &str = include_str!("../../wgsl/fixed.wgsl");
    /// The job's structures (no bindings).
    pub const STRUCTS: &str = include_str!("../../wgsl/structs.wgsl");
    /// Rasters, their sampling and slopes.
    pub const RASTER: &str = include_str!("../../wgsl/raster.wgsl");
    /// Value noise.
    pub const NOISE: &str = include_str!("../../wgsl/noise.wgsl");
    /// Presence and a rule's chance: `cover_chance`.
    pub const RULES: &str = include_str!("../../wgsl/rules.wgsl");
    /// A copy's shape: `cover_shape`.
    pub const COPY: &str = include_str!("../../wgsl/copy.wgsl");
    /// The placement's passes: `cover_darts`, `cover_resolve`, `cover_emit`.
    pub const GRID: &str = include_str!("../../wgsl/grid.wgsl");

    /// The job's binding in `group` at `binding`, as `cover_job` (its
    /// header and its carried words, [`super::Job::bytes`]).
    pub fn job_binding(group: u32, binding: u32) -> String {
        format!("@group({group}) @binding({binding}) var<storage, read> cover_job: CoverJob;\n")
    }

    /// The growth kernel, with the job at `group`/`binding`.
    pub fn rules_source(group: u32, binding: u32, host: &str) -> String {
        [copy_source(group, binding, host).as_str(), NOISE, RULES].concat()
    }

    /// Consumers of precomputed chances need the shape but not the rules.
    pub fn copy_source(group: u32, binding: u32, host: &str) -> String {
        [
            &format!("const COVER_RULES: u32 = {}u;\n", super::MAX_RULES),
            FIXED,
            STRUCTS,
            &job_binding(group, binding),
            RASTER,
            COPY,
            host,
        ]
        .concat()
    }

    /// The placement's compute module: the job at `group` binding 0, the
    /// cells (1), darts (2) and copies (3) as `array<vec4<u32>>`
    /// read-write storage and the step (4) a uniform; the host's
    /// `cover_texel` in `host` (its own bindings in another group).
    pub fn placement_source(group: u32, host: &str) -> String {
        let direct = "fn cover_dart_chance(slot: u32, k: u32, x: i32, z: i32) -> vec2<u32> { return cover_chance(k, x, z); }\n";
        [grid_source(group, host).as_str(), NOISE, RULES, direct].concat()
    }

    /// The grid with a host-supplied `cover_dart_chance(slot, k, x, z)`.
    pub fn grid_source(group: u32, host: &str) -> String {
        let bindings = format!(
            "@group({group}) @binding(1) var<storage, read_write> cover_cells: array<vec4<u32>>;\n\
             @group({group}) @binding(2) var<storage, read_write> cover_dart_buf: array<vec4<u32>>;\n\
             @group({group}) @binding(3) var<storage, read_write> cover_copies: array<vec4<u32>>;\n\
             @group({group}) @binding(4) var<uniform> cover_step: vec4<u32>;\n"
        );
        [copy_source(group, 0, host), bindings, GRID.to_string()].concat()
    }
}
