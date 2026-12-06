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
use crate::rules::{ANY_DEPTH, Box, Ground, MAX_LAYERS, Rule, prepare};
use bytemuck::{Pod, Zeroable};

/// The most rules and rasters one job holds.
pub const MAX_RULES: usize = 8;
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
    /// (1: cluster, 2: its depths bound it, 4: its shade, 8: its moisture).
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
    /// (f32 bits).
    pub place: [u32; 4],
    /// The depths of water it grows in, least and most (height units).
    pub depth: [i32; 4],
    /// The bands of the canopy and of the moisture it grows in (Q16).
    pub shade: [i32; 4],
    pub moisture: [i32; 4],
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
    /// bits, [`crate::rules::DRY`]: none).
    pub ground: [u32; 4],
    /// The ground's [`crate::rules::Moisture`]: open, slope, canopy and
    /// the patches' swing.
    pub moisture: [u32; 4],
    /// Its patches' reciprocal (inv, shift) and the wet bank's height.
    pub damp: [u32; 4],
    /// The water levels' raster.
    pub water: Raster,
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
        (size_of::<JobGpu>() + (self.clearings.len() + self.water.len()) * 4)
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
        out.resize(len, 0);
        out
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
            0,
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
            0,
        ],
        water: water.raster,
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
            | (u32::from(r.moisture.is_some()) << 3);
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
                0,
            ],
            depth: [r.depth[0], r.depth[1], 0, 0],
            shade: r.shade.unwrap_or_default(),
            moisture: r.moisture.unwrap_or_default(),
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
        order,
        grids,
        cells,
    })
}

/// One GPU-sized batch (up to [`MAX_RULES`] rules) inside a [`ChunkedCoverPlan`].
pub struct CoverBatch {
    /// The uploadable GPU job for this batch.
    pub job: Job,
    /// Original caller rule indices in `rules` corresponding 1:1 with `job.order` slots.
    pub rule_indices: Vec<usize>,
    /// Number of leading slots in `job` carried solely as prior footprint/canopy
    /// context from earlier batches (already emitted earlier).
    pub context_prefix: usize,
}

impl CoverBatch {
    /// Dispatches for this batch: leading context rules run darts+resolve only
    /// when needed for footprint blocking (never emit), and owned rules
    /// `context_prefix..` run darts+resolve+emit.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = Vec::new();
        let any_owned_footprint = self.job.gpu.rules[self.context_prefix..self.job.grids.len()]
            .iter()
            .any(|r| r.rules[0] > 0);
        for (k, g) in self.job.grids.iter().enumerate() {
            let is_context = k < self.context_prefix;
            let rule_footprint = self.job.gpu.rules[k].rules[0] > 0;
            if is_context && !rule_footprint && !any_owned_footprint {
                // Pure canopy context: `cover_rule` evaluates canopy analytically
                // from `cover_job.rules[k]` without reading `cover_cells`.
                continue;
            }
            let cells = g.cells() as u32;
            for round in 0..self.job.gpu.rules[k].ident[3] {
                for pass in [PASS_DARTS, PASS_RESOLVE] {
                    out.push(Step {
                        rule: k as u32,
                        round,
                        pass,
                        cells,
                    });
                }
            }
            if !is_context {
                out.push(Step {
                    rule: k as u32,
                    round: 0,
                    pass: PASS_EMIT,
                    cells,
                });
            }
        }
        out
    }

    /// Original caller rule indices emitted by this batch (excluding `context_prefix`).
    pub fn emitted_rule_indices(&self) -> &[usize] {
        &self.rule_indices[self.context_prefix..]
    }
}

/// Multi-batch GPU placement plan supporting more than [`MAX_RULES`] (8) rules
/// by deterministically chunking rules in placement order (`grid::order`) while
/// carrying transitive footprint/canopy dependencies as non-emitted leading
/// context slots in subsequent batches.
pub struct ChunkedCoverPlan {
    pub batches: Vec<CoverBatch>,
    /// Full placement order across all input rules (`grid::order(rules)`).
    pub order: Vec<usize>,
}

impl ChunkedCoverPlan {
    /// Builds a deterministic multi-batch plan for `rules` over `area`/`own`.
    /// Each batch fits within [`MAX_RULES`] and preserves exact CPU/GPU parity
    /// with [`crate::grid::place`].
    pub fn new(
        ground: &Ground,
        rules: &[Rule],
        table: &[Raster],
        area: Area,
        own: Area,
    ) -> Result<Self, String> {
        if table.len() > MAX_RASTERS || ground.layers.len() > MAX_LAYERS {
            return Err(format!(
                "a GPU placement takes up to {MAX_RASTERS} rasters and {MAX_LAYERS} layers"
            ));
        }
        let full_order = order(rules);
        if full_order.is_empty() {
            return Ok(Self {
                batches: Vec::new(),
                order: full_order,
            });
        }
        if full_order.len() <= MAX_RULES {
            let j = job(ground, rules, table, area, own)?;
            let rule_indices = j.order.clone();
            return Ok(Self {
                batches: vec![CoverBatch {
                    job: j,
                    rule_indices,
                    context_prefix: 0,
                }],
                order: full_order,
            });
        }

        // Compute transitive dependency closure in placement order:
        // - `footprint > 0` checks `max(self.footprint, earlier.footprint) > 0`
        //   against all earlier rules `0..p`.
        // - `footprint == 0` checks earlier rules with `footprint > 0`.
        // - `shade.is_some() || moisture.is_some()` reads earlier rules with
        //   `canopy > 0`.
        let n = full_order.len();
        let mut deps: Vec<Vec<usize>> = vec![Vec::new(); n];
        for p in 0..n {
            let r = &rules[full_order[p]];
            let reads_canopy = r.shade.is_some() || r.moisture.is_some();
            let mut set = vec![false; p];
            for q in 0..p {
                let earlier = &rules[full_order[q]];
                let direct = r.footprint > 0
                    || earlier.footprint > 0
                    || (reads_canopy && earlier.canopy > 0);
                if direct {
                    set[q] = true;
                    for &tr in &deps[q] {
                        set[tr] = true;
                    }
                }
            }
            deps[p] = (0..p).filter(|&q| set[q]).collect();
        }

        let mut batches = Vec::new();
        let mut start = 0usize;
        while start < n {
            // Find the largest contiguous slice `start..end` whose union of
            // external context dependencies plus `end - start` fits in MAX_RULES.
            let mut best_end = start;
            let mut best_context: Vec<usize> = Vec::new();
            let mut union_mask = vec![false; n];
            for end in (start + 1)..=n {
                let p = end - 1;
                for &d in &deps[p] {
                    if d < start {
                        union_mask[d] = true;
                    }
                }
                let context_count = union_mask[..start].iter().filter(|&&b| b).count();
                let owned_count = end - start;
                if context_count + owned_count <= MAX_RULES {
                    best_end = end;
                    best_context = (0..start).filter(|&q| union_mask[q]).collect();
                } else {
                    break;
                }
            }
            if best_end == start {
                let req = deps[start].len();
                return Err(format!(
                    "rule {} requires {req} prior context rules, leaving no room inside MAX_RULES={MAX_RULES}",
                    full_order[start]
                ));
            }

            let context_prefix = best_context.len();
            let mut batch_order_pos = Vec::with_capacity(context_prefix + (best_end - start));
            batch_order_pos.extend_from_slice(&best_context);
            batch_order_pos.extend(start..best_end);

            let mut batch_rules = Vec::with_capacity(batch_order_pos.len());
            let mut rule_indices = Vec::with_capacity(batch_order_pos.len());
            for (slot_idx, &pos) in batch_order_pos.iter().enumerate() {
                let orig_idx = full_order[pos];
                let mut r = rules[orig_idx].clone();
                // Pin priority strictly descending by slot_idx so `job()` keeps
                // the exact global placement order inside this batch.
                r.priority = (MAX_RULES - slot_idx) as u32;
                batch_rules.push(r);
                rule_indices.push(orig_idx);
            }

            let j = job(ground, &batch_rules, table, area, own)?;
            debug_assert_eq!(j.order, (0..batch_rules.len()).collect::<Vec<_>>());
            batches.push(CoverBatch {
                job: j,
                rule_indices,
                context_prefix,
            });
            start = best_end;
        }

        Ok(Self {
            batches,
            order: full_order,
        })
    }
}

/// The kernel's WGSL modules, in the order they compose.
pub mod wgsl {
    /// Hashes, wide products and the fade curve.
    pub const FIXED: &str = include_str!("../wgsl/fixed.wgsl");
    /// The job's structures (no bindings).
    pub const STRUCTS: &str = include_str!("../wgsl/structs.wgsl");
    /// Rasters, their sampling and slopes.
    pub const RASTER: &str = include_str!("../wgsl/raster.wgsl");
    /// Value noise.
    pub const NOISE: &str = include_str!("../wgsl/noise.wgsl");
    /// Presence and a rule's chance: `cover_chance`.
    pub const RULES: &str = include_str!("../wgsl/rules.wgsl");
    /// A copy's shape: `cover_shape`.
    pub const COPY: &str = include_str!("../wgsl/copy.wgsl");
    /// The placement's passes: `cover_darts`, `cover_resolve`, `cover_emit`.
    pub const GRID: &str = include_str!("../wgsl/grid.wgsl");

    /// The job's binding in `group` at `binding`, as `cover_job` (its
    /// header and its carried words, [`super::Job::bytes`]).
    pub fn job_binding(group: u32, binding: u32) -> String {
        format!("@group({group}) @binding({binding}) var<storage, read> cover_job: CoverJob;\n")
    }

    /// The modules a reader of chances needs (a blade field, the cover
    /// field), with the job at `group`/`binding` and the host's
    /// `cover_texel` in `host`.
    pub fn rules_source(group: u32, binding: u32, host: &str) -> String {
        [
            FIXED,
            STRUCTS,
            &job_binding(group, binding),
            RASTER,
            NOISE,
            RULES,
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
        let bindings = format!(
            "@group({group}) @binding(1) var<storage, read_write> cover_cells: array<vec4<u32>>;\n\
             @group({group}) @binding(2) var<storage, read_write> cover_dart_buf: array<vec4<u32>>;\n\
             @group({group}) @binding(3) var<storage, read_write> cover_copies: array<vec4<u32>>;\n\
             @group({group}) @binding(4) var<uniform> cover_step: vec4<u32>;\n"
        );
        [rules_source(group, 0, host), bindings, GRID.to_string()].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed::ONE;
    use crate::grid::{self, Area};
    use crate::raster::{Rasters, Texels};
    use crate::rules::{Ground, Moisture, Rule, Water};

    struct EmptyTexels;
    impl Texels for EmptyTexels {
        fn texel(&self, _raster: u32, _c: u32, _r: u32) -> u32 {
            0
        }
    }

    fn flat_ground() -> Ground {
        Ground {
            height: None,
            hole: None,
            layers: Vec::new(),
            clearings: Vec::new(),
            water: Water::default(),
            moisture: Moisture::default(),
        }
    }

    fn make_rule(seed: u32, priority: u32, radius_m: u32, footprint_m: u32, canopy: u32) -> Rule {
        Rule {
            kind: seed as u16,
            seed,
            priority,
            radius: [radius_m * 256, radius_m * 256],
            rounds: 2,
            footprint: footprint_m * 256,
            canopy,
            ..Rule::default()
        }
    }

    #[test]
    fn chunked_cover_plan_12_independent_rules_matches_cpu_place_bit_for_bit() {
        let ground = flat_ground();
        let rules: Vec<Rule> = (0..12u32)
            .map(|i| make_rule(100 + i, 12 - i, 4 + (i % 3), 0, 0))
            .collect();
        let own = Area {
            lo: [0, 0],
            hi: [32 * 256, 32 * 256],
        };
        let area = own.grown(grid::reach(&rules) as i32);

        let plan = ChunkedCoverPlan::new(&ground, &rules, &[], area, own).unwrap();
        assert_eq!(plan.batches.len(), 2);
        assert_eq!(plan.batches[0].context_prefix, 0);
        assert_eq!(plan.batches[0].emitted_rule_indices().len(), MAX_RULES);
        assert_eq!(plan.batches[1].context_prefix, 0);
        assert_eq!(plan.batches[1].emitted_rule_indices().len(), 4);

        // Verify bit-identical placement parity against single-pass CPU `grid::place`.
        let rasters = Rasters {
            table: &[],
            texels: &EmptyTexels,
        };
        let expected = grid::place(&ground, &rules, &rasters, area, own).unwrap();
        let mut combined = Vec::new();
        for batch in &plan.batches {
            let batch_rules: Vec<Rule> = batch
                .rule_indices
                .iter()
                .enumerate()
                .map(|(k, &idx)| {
                    let mut r = rules[idx].clone();
                    r.priority = (MAX_RULES - k) as u32;
                    r
                })
                .collect();
            for mut c in grid::place(&ground, &batch_rules, &rasters, area, own).unwrap() {
                if (c.rule as usize) >= batch.context_prefix {
                    c.rule = batch.rule_indices[c.rule as usize] as u32;
                    combined.push(c);
                }
            }
        }
        assert!(!expected.is_empty());
        assert_eq!(combined, expected);
    }

    #[test]
    fn chunked_cover_plan_carries_canopy_and_footprint_context_past_max_rules() {
        let ground = flat_ground();
        let mut rules = Vec::new();
        // 3 high-priority canopy trees with footprints (positions 0, 1, 2).
        for i in 0..3u32 {
            rules.push(make_rule(10 + i, 100 - i, 6, 3, ONE / 2));
        }
        // 10 understory species reading canopy shade (positions 3..13), > MAX_RULES total.
        for i in 0..10u32 {
            let mut r = make_rule(200 + i, 50 - i, 3, 0, 0);
            r.shade = Some([0, ONE as i32 / 8, ONE as i32, ONE as i32]);
            rules.push(r);
        }
        let own = Area {
            lo: [0, 0],
            hi: [32 * 256, 32 * 256],
        };
        let area = own.grown(grid::reach(&rules) as i32);

        let plan = ChunkedCoverPlan::new(&ground, &rules, &[], area, own).unwrap();
        assert_eq!(plan.batches.len(), 2);
        assert_eq!(plan.batches[0].context_prefix, 0);
        assert_eq!(
            plan.batches[0].emitted_rule_indices(),
            &[0, 1, 2, 3, 4, 5, 6, 7]
        );
        assert_eq!(plan.batches[1].context_prefix, 3);
        assert_eq!(
            plan.batches[1].rule_indices,
            vec![0, 1, 2, 8, 9, 10, 11, 12]
        );
        assert_eq!(plan.batches[1].emitted_rule_indices(), &[8, 9, 10, 11, 12]);

        // Context prefix rules in batch 1 must NOT schedule PASS_EMIT.
        let batch1_steps = plan.batches[1].steps();
        assert!(
            batch1_steps
                .iter()
                .filter(|s| s.pass == PASS_EMIT)
                .all(|s| s.rule >= 3)
        );
        // Footprint-blocking context rules (0, 1, 2) DO schedule darts+resolve.
        assert!(
            batch1_steps
                .iter()
                .any(|s| s.rule == 0 && s.pass == PASS_DARTS)
        );

        let rasters = Rasters {
            table: &[],
            texels: &EmptyTexels,
        };
        let expected = grid::place(&ground, &rules, &rasters, area, own).unwrap();
        let mut combined = Vec::new();
        for batch in &plan.batches {
            let batch_rules: Vec<Rule> = batch
                .rule_indices
                .iter()
                .enumerate()
                .map(|(k, &idx)| {
                    let mut r = rules[idx].clone();
                    r.priority = (MAX_RULES - k) as u32;
                    r
                })
                .collect();
            for mut c in grid::place(&ground, &batch_rules, &rasters, area, own).unwrap() {
                if (c.rule as usize) >= batch.context_prefix {
                    c.rule = batch.rule_indices[c.rule as usize] as u32;
                    combined.push(c);
                }
            }
        }
        assert!(!expected.is_empty());
        assert_eq!(combined, expected);
    }

    #[test]
    fn chunked_cover_plan_rejects_impossible_footprint_chain_instead_of_truncating() {
        let ground = flat_ground();
        // 9 rules all carrying footprints: rule 8 depends on all 8 earlier rules -> exceeds MAX_RULES.
        let rules: Vec<Rule> = (0..9u32)
            .map(|i| make_rule(300 + i, 20 - i, 4, 2, 0))
            .collect();
        let area = Area {
            lo: [0, 0],
            hi: [16 * 256, 16 * 256],
        };
        let err = ChunkedCoverPlan::new(&ground, &rules, &[], area, area)
            .err()
            .expect("9 mutually blocking footprint rules must fail explicitly");
        assert!(err.contains("MAX_RULES=8"), "unexpected error: {err}");
    }
}
