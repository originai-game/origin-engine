//! The kernel on the GPU: the job a placement uploads (one storage
//! buffer, [`JobGpu`]), the passes it runs ([`Step`]) and the WGSL
//! (`wgsl/*.wgsl`) that runs them. The host supplies the texels: a
//! function `cover_texel(raster: u32, c: u32, r: u32) -> u32` returning
//! what [`crate::raster::Texels::texel`] does.

use crate::fixed::NONE;
use crate::grid::{Area, Grid, order, rule_seed};
use crate::raster::Raster;
use crate::rules::{Box, Ground, MAX_BOXES, MAX_LAYERS, Rule, prepare};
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
    /// (1: cluster, 2: water clears it).
    pub rules: [u32; 4],
    /// The prepared seed, edge width, edge wander's inv and shift.
    pub edge: [u32; 4],
    /// The cluster's threshold, band, inv and shift.
    pub cluster: [u32; 4],
    /// Two masks: raster (NONE: none) and threshold each.
    pub masks: [u32; 4],
    /// Its grid's first cell (x, z) and cells along x and z.
    pub grid: [i32; 4],
    /// Its first cell in the cell buffer, how far above water it stands
    /// (height units, an i32's bits).
    pub place: [u32; 4],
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

/// A box turned about y (`CoverBox`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct BoxGpu {
    pub centre: [i32; 4],
    pub turn: [i32; 4],
    pub half: [i32; 4],
}

/// A placement's job (`CoverJob`), read-only storage.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct JobGpu {
    /// Rules, terrain layers, clearings, waters.
    pub counts: [u32; 4],
    /// The candidates' area (lo x, lo z, hi x, hi z; half-open, units).
    pub area: [i32; 4],
    /// The owned area, likewise; its lo is the origin `cover_shape` gives
    /// positions from.
    pub own: [i32; 4],
    /// Height raster, hole raster (NONE: none).
    pub ground: [u32; 4],
    pub rules: [RuleGpu; MAX_RULES],
    pub layers: [LayerGpu; MAX_LAYERS],
    pub rasters: [Raster; MAX_RASTERS],
    pub clearings: [BoxGpu; MAX_BOXES],
    pub waters: [BoxGpu; MAX_BOXES],
}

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

/// A job ready to upload: its buffer, its rules' grids (in placement
/// order, with the index each had among the rules given) and the cell
/// buffer's length in cells (four u32 each; the darts and copies buffers
/// take as many).
pub struct Job {
    pub gpu: JobGpu,
    pub order: Vec<usize>,
    pub grids: Vec<Grid>,
    pub cells: usize,
}

impl Job {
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

fn boxes(src: &[Box]) -> [BoxGpu; MAX_BOXES] {
    let mut out = [BoxGpu::default(); MAX_BOXES];
    for (o, b) in out.iter_mut().zip(src) {
        *o = BoxGpu {
            centre: [b.centre[0], b.centre[1], b.centre[2], 0],
            turn: [b.turn[0], b.turn[1], 0, 0],
            half: [b.half[0], b.half[1], b.half[2], 0],
        };
    }
    out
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
    if rules.len() > MAX_RULES
        || table.len() > MAX_RASTERS
        || ground.layers.len() > MAX_LAYERS
        || ground.clearings.len() > MAX_BOXES
        || ground.waters.len() > MAX_BOXES
    {
        return Err(format!(
            "a GPU placement takes up to {MAX_RULES} rules, {MAX_RASTERS} rasters, {MAX_LAYERS} layers and {MAX_BOXES} clearings and waters"
        ));
    }
    let order = order(rules);
    let mut gpu = JobGpu {
        counts: [
            rules.len() as u32,
            ground.layers.len() as u32,
            ground.clearings.len() as u32,
            ground.waters.len() as u32,
        ],
        area: [area.lo[0], area.lo[1], area.hi[0], area.hi[1]],
        own: [own.lo[0], own.lo[1], own.hi[0], own.hi[1]],
        ground: [
            ground.height.unwrap_or(NONE),
            ground.hole.unwrap_or(NONE),
            0,
            0,
        ],
        rules: [RuleGpu::default(); MAX_RULES],
        layers: [LayerGpu::default(); MAX_LAYERS],
        rasters: [Raster::default(); MAX_RASTERS],
        clearings: boxes(&ground.clearings),
        waters: boxes(&ground.waters),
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
        let flags = u32::from(r.cluster.is_some()) | (u32::from(r.avoid_water.is_some()) << 1);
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
            place: [cells as u32, r.avoid_water.unwrap_or(0) as u32, 0, 0],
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
        order,
        grids,
        cells,
    })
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

    /// The job's binding in `group` at `binding`, as `cover_job`.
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
