//! Matérn's type II thinning on a grid fixed to the world (Matérn 1960;
//! Wei 2008's parallel darts): each rule's candidates stand one to a cell
//! of a grid of `radius[0] / √2`, each drawn from a hash of its cell and
//! round; a round's candidate becomes a dart where its chance keeps it,
//! clear of every copy kept before (its own rule's by the larger radius,
//! an earlier rule's by the larger footprint), and is kept where no
//! conflicting dart of its round outranks it. A decision reads only what
//! lies within [`reach`] of it, so an area whose margin covers the reach
//! decides its interior exactly as any larger area does.
//!
//! Each cell's state is four words, the layout `wgsl/grid.wgsl` keeps on
//! the GPU: x and z (units, an i32's bits), the radius (low 15 bits) and
//! the edge (Q16, from bit 15; 0 for none), and a fourth word (a dart's
//! rank; a kept point's 1).

use crate::fixed::{NONE, ONE, draw16, hash, mix, mul_shr, nearer};
use crate::raster::Rasters;
use crate::rules::{Ground, MAX_DISTANCE, Placed, Rule, chance, prepare};

/// A half-open rectangle of the world, in units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub lo: [i32; 2],
    pub hi: [i32; 2],
}

impl Area {
    /// It with `margin` units more on every side.
    pub fn grown(self, margin: i32) -> Area {
        Area {
            lo: self.lo.map(|v| v - margin),
            hi: self.hi.map(|v| v + margin),
        }
    }
}

/// One cell's state (see the module's doc).
pub type Slot = [u32; 4];

/// A copy a placement keeps: where (units), in which cell of which rule
/// (its index in the rules given), how far apart it keeps, its edge (Q16)
/// and the hash its shape draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copy {
    pub x: i32,
    pub z: i32,
    pub rule: u32,
    pub cell: [i32; 2],
    pub radius: u32,
    pub edge: u32,
    pub draw: u32,
}

/// A rule's grid over an area: its cell (units), its first cell and its
/// cells along x and z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub cell: u32,
    pub first: [i32; 2],
    pub size: [u32; 2],
}

/// `floor(a / b)` for `b` above 0.
pub fn floor_div(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}

impl Grid {
    /// `rule`'s grid over `area`: cells of `radius[0] · 46340 / 2^16`
    /// (just under `1 / √2` of it, so no two kept points share one).
    pub fn of(rule: &Rule, area: Area) -> Grid {
        let cell = ((rule.radius[0] * 46_340) >> 16).max(1);
        let c = cell as i32;
        let first = [floor_div(area.lo[0], c), floor_div(area.lo[1], c)];
        let last = [floor_div(area.hi[0] - 1, c), floor_div(area.hi[1] - 1, c)];
        Grid {
            cell,
            first,
            size: [
                (last[0] - first[0] + 1) as u32,
                (last[1] - first[1] + 1) as u32,
            ],
        }
    }

    pub fn cells(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize
    }

    /// The cells within `d` of `(x, z)`: columns `[c0, c1)`, rows `[r0, r1)`.
    pub fn around(&self, x: i32, z: i32, d: u32) -> ([u32; 2], [u32; 2]) {
        let c = self.cell as i32;
        let d = d as i32;
        let span = |v: i32, k: usize| {
            let lo = floor_div(v.wrapping_sub(d), c) - self.first[k];
            let hi = floor_div(v.wrapping_add(d), c) - self.first[k] + 1;
            let n = self.size[k] as i32;
            [lo.clamp(0, n) as u32, hi.clamp(0, n) as u32]
        };
        (span(x, 0), span(z, 1))
    }
}

/// How far a decision reads (units): twice each rule's rounds times its
/// widest radius and footprint, summed.
pub fn reach(rules: &[Rule]) -> u32 {
    rules
        .iter()
        .map(|l| 2 * l.rounds * (l.radius[0].max(l.radius[1]) + l.footprint))
        .sum()
}

/// The rules in placement order: higher priority first, equal in order.
pub fn order(rules: &[Rule]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rules.len()).collect();
    order.sort_by(|a, b| rules[*b].priority.cmp(&rules[*a].priority).then(a.cmp(b)));
    order
}

/// The hash a rule's cells draw from.
pub fn rule_seed(rule: &Rule) -> u32 {
    hash((rule.seed << 16) ^ u32::from(rule.kind) ^ 0x5bd1_e995)
}

/// Cell `(ci, cj)`'s own hash: its copy's shape and edge spread.
pub fn cell_hash(seed: u32, ci: i32, cj: i32) -> u32 {
    mix(mix(seed, ci as u32), cj as u32)
}

/// Checks a rule as the kernel takes it.
pub fn check(rule: &Rule) -> Result<(), String> {
    let [r0, r1] = rule.radius;
    if !(r0 >= 1 && r1 >= r0 && r1 <= MAX_DISTANCE)
        || !(1..=64).contains(&rule.rounds)
        || rule.footprint > MAX_DISTANCE
        || !(-1024..=1024).contains(&rule.shape.skew)
        || rule.shape.jitter > ONE
        || rule.presence.is_some_and(|p| p.edge > 64 * 256)
        || rule
            .cluster
            .is_some_and(|c| c.scale == 0 || c.threshold > ONE || c.band > ONE)
    {
        return Err(format!(
            "needs a radius of 1 unit to {MAX_DISTANCE} with radius[1] ≥ radius[0], 1 to 64 rounds, a footprint up to {MAX_DISTANCE}, a skew of -4 to 4, a jitter up to 1, an edge up to 64 radii and a cluster scale above 0"
        ));
    }
    Ok(())
}

/// Each rule's cells after placing `rules` (in [`order`]) over `area`:
/// what `wgsl/grid.wgsl` leaves in its cell buffer, rule by rule in
/// placement order.
pub fn place_cells(
    ground: &Ground,
    rules: &[Rule],
    rasters: &Rasters,
    area: Area,
) -> Result<Vec<(usize, Grid, Vec<Slot>)>, String> {
    for (i, r) in rules.iter().enumerate() {
        check(r).map_err(|e| format!("rule {i}: {e}"))?;
    }
    let mut done: Vec<(usize, Grid, Vec<Slot>)> = Vec::new();
    let order = order(rules);
    let placed: Vec<Placed> = order
        .iter()
        .map(|&li| (&rules[li], prepare(&rules[li], ground, rasters.table)))
        .collect();
    for (k, &li) in order.iter().enumerate() {
        let rule = &rules[li];
        let grid = Grid::of(rule, area);
        if grid.cells() > 1 << 24 {
            return Err(format!(
                "rule {li}: {} × {} candidate cells over this area, past 2^24",
                grid.size[0], grid.size[1]
            ));
        }
        let mut cells = vec![[0u32; 4]; grid.cells()];
        let mut darts = vec![[0u32; 4]; grid.cells()];
        let excl_boxes: Vec<Option<[i64; 4]>> = rule
            .exclude
            .iter()
            .map(|e| match e {
                crate::rules::Exclusion::Circle { centre, radius } => Some([
                    i64::from(centre[0]) - i64::from(*radius),
                    i64::from(centre[1]) - i64::from(*radius),
                    i64::from(centre[0]) + i64::from(*radius),
                    i64::from(centre[1]) + i64::from(*radius),
                ]),
                crate::rules::Exclusion::Polygon { points } => {
                    let mut it = points.iter();
                    let first = it.next()?;
                    let (mut x0, mut z0) = (i64::from(first[0]), i64::from(first[1]));
                    let (mut x1, mut z1) = (x0, z0);
                    for p in it {
                        x0 = x0.min(i64::from(p[0]));
                        z0 = z0.min(i64::from(p[1]));
                        x1 = x1.max(i64::from(p[0]));
                        z1 = z1.max(i64::from(p[1]));
                    }
                    Some([x0, z0, x1, z1])
                }
                crate::rules::Exclusion::Path { points, width } => {
                    let mut it = points.iter();
                    let first = it.next()?;
                    let pad = (i64::from(*width) + 1) / 2 + 1;
                    let (mut x0, mut z0) = (i64::from(first[0]), i64::from(first[1]));
                    let (mut x1, mut z1) = (x0, z0);
                    for p in it {
                        x0 = x0.min(i64::from(p[0]));
                        z0 = z0.min(i64::from(p[1]));
                        x1 = x1.max(i64::from(p[0]));
                        z1 = z1.max(i64::from(p[1]));
                    }
                    Some([x0 - pad, z0 - pad, x1 + pad, z1 + pad])
                }
            })
            .collect();
        let cx = Ctx {
            ground,
            rules,
            placed: &placed,
            rasters,
            done: &done,
            area,
            excl_boxes: &excl_boxes,
        };
        let total = grid.cells();
        let grain = 1024usize;
        for round in 0..rule.rounds {
            let chunk_size = if total >= grain * 2 {
                grain
            } else {
                total.max(1)
            };
            let mut dart_chunks: Vec<(usize, &mut [Slot])> = darts
                .chunks_mut(chunk_size)
                .enumerate()
                .map(|(ci, s)| (ci * chunk_size, s))
                .collect();
            og_lanes::for_each_mut(og_lanes::Site::Worldgen, &mut dart_chunks, 1, |part| {
                let (base, slice) = part;
                for (off, d) in slice.iter_mut().enumerate() {
                    *d = dart(&cx, k, &grid, &cells, round, *base + off);
                }
            });
            let mut cell_chunks: Vec<(usize, &mut [Slot])> = cells
                .chunks_mut(chunk_size)
                .enumerate()
                .map(|(ci, s)| (ci * chunk_size, s))
                .collect();
            og_lanes::for_each_mut(og_lanes::Site::Worldgen, &mut cell_chunks, 1, |part| {
                let (base, slice) = part;
                for (off, cell) in slice.iter_mut().enumerate() {
                    let slot = *base + off;
                    if won(&grid, rule, &darts, slot) {
                        let d = darts[slot];
                        *cell = [d[0], d[1], d[2], 1];
                    }
                }
            });
        }
        done.push((li, grid, cells));
    }
    Ok(done)
}

/// What every dart of a placement reads.
struct Ctx<'a> {
    ground: &'a Ground,
    rules: &'a [Rule],
    /// The rules in placement order.
    placed: &'a [Placed<'a>],
    rasters: &'a Rasters<'a>,
    done: &'a [(usize, Grid, Vec<Slot>)],
    area: Area,
    excl_boxes: &'a [Option<[i64; 4]>],
}

/// Cell `slot`'s dart in `round` of the `k`-th rule placed (zero where
/// none).
fn dart(cx: &Ctx, k: usize, grid: &Grid, cells: &[Slot], round: u32, slot: usize) -> Slot {
    let rule = cx.placed[k].0;
    let none = [0u32; 4];
    if cells[slot][3] != 0 {
        return none;
    }
    let ci = grid.first[0] + (slot as u32 % grid.size[0]) as i32;
    let cj = grid.first[1] + (slot as u32 / grid.size[0]) as i32;
    let seed = rule_seed(rule);
    let cell = cell_hash(seed, ci, cj);
    let h = mix(cell, round);
    let x = ci
        .wrapping_mul(grid.cell as i32)
        .wrapping_add(mul_shr(draw16(h, 1), grid.cell, 16) as i32);
    let z = cj
        .wrapping_mul(grid.cell as i32)
        .wrapping_add(mul_shr(draw16(h, 2), grid.cell, 16) as i32);
    let a = cx.area;
    if x < a.lo[0] || z < a.lo[1] || x >= a.hi[0] || z >= a.hi[1] {
        return none;
    }
    let (xi, zi) = (i64::from(x), i64::from(z));
    if rule
        .exclude
        .iter()
        .zip(cx.excl_boxes)
        .any(|(e, bb)| match bb {
            Some([x0, z0, x1, z1]) if xi < *x0 || xi > *x1 || zi < *z0 || zi > *z1 => false,
            _ => e.holds(x, z),
        })
    {
        return none;
    }
    let [keep, edge] = chance(cx.placed, k, cx.ground, cx.rasters, x, z);
    // Rounds retry the position, not the cell's density draw. Retrying
    // both fills in a sparse fringe as if its density were nearly one.
    if draw16(cell, 3) >= keep {
        return none;
    }
    for (ei, eg, ecells) in cx.done {
        let d = rule.footprint.max(cx.rules[*ei].footprint);
        if d > 0 && near(eg, ecells, x, z, d, |_| d) {
            return none;
        }
    }
    let share = cx.rasters.share(rule.radius_raster, x, z, 0);
    let radius = rule.radius[0] + mul_shr(rule.radius[1] - rule.radius[0], share, 16);
    if near(grid, cells, x, z, rule.radius[1], |kr| radius.max(kr)) {
        return none;
    }
    [
        x as u32,
        z as u32,
        radius | (edge << 15),
        hash(h ^ 0x27d4_eb2f),
    ]
}

/// Whether a kept point of `cells` stands nearer `(x, z)` than `gap(its
/// radius)`, looking `reach` around.
fn near(grid: &Grid, cells: &[Slot], x: i32, z: i32, reach: u32, gap: impl Fn(u32) -> u32) -> bool {
    let ([c0, c1], [r0, r1]) = grid.around(x, z, reach);
    for r in r0..r1 {
        for c in c0..c1 {
            let k = cells[(r * grid.size[0] + c) as usize];
            if k[3] == 0 {
                continue;
            }
            let (dx, dz) = ((k[0] as i32).wrapping_sub(x), (k[1] as i32).wrapping_sub(z));
            if nearer(dx, dz, gap(k[2] & 0x7fff)) {
                return true;
            }
        }
    }
    false
}

/// Whether cell `slot`'s dart survives its round: no conflicting dart
/// (nearer than the larger radius) outranks it by rank, then row, then
/// column.
fn won(grid: &Grid, rule: &Rule, darts: &[Slot], slot: usize) -> bool {
    let d = darts[slot];
    if d[2] == 0 {
        return false;
    }
    let (x, z) = (d[0] as i32, d[1] as i32);
    let me = (d[3], slot as u32 / grid.size[0], slot as u32 % grid.size[0]);
    let ([c0, c1], [r0, r1]) = grid.around(x, z, rule.radius[1]);
    for r in r0..r1 {
        for c in c0..c1 {
            let o = (r * grid.size[0] + c) as usize;
            let od = darts[o];
            if o == slot || od[2] == 0 {
                continue;
            }
            let g = (d[2] & 0x7fff).max(od[2] & 0x7fff);
            let (dx, dz) = (
                (od[0] as i32).wrapping_sub(x),
                (od[1] as i32).wrapping_sub(z),
            );
            if nearer(dx, dz, g) && (od[3], r, c) > me {
                return false;
            }
        }
    }
    true
}

/// The copies `rules` keep over `area` that stand in `own` (half-open),
/// rule by rule in placement order, each rule's in the order of its cells
/// (rows from -z, then columns from -x).
pub fn place(
    ground: &Ground,
    rules: &[Rule],
    rasters: &Rasters,
    area: Area,
    own: Area,
) -> Result<Vec<Copy>, String> {
    let mut out = Vec::new();
    for (li, grid, cells) in place_cells(ground, rules, rasters, area)? {
        let seed = rule_seed(&rules[li]);
        for (slot, k) in cells.iter().enumerate() {
            if let Some(c) = owned(&grid, k, slot, own, seed) {
                out.push(Copy {
                    rule: li as u32,
                    ..c
                });
            }
        }
    }
    Ok(out)
}

/// Cell `slot`'s copy where it is kept and stands in `own`.
pub fn owned(grid: &Grid, k: &Slot, slot: usize, own: Area, seed: u32) -> Option<Copy> {
    let (x, z) = (k[0] as i32, k[1] as i32);
    if k[3] == 0 || x < own.lo[0] || x >= own.hi[0] || z < own.lo[1] || z >= own.hi[1] {
        return None;
    }
    let cell = [
        grid.first[0] + (slot as u32 % grid.size[0]) as i32,
        grid.first[1] + (slot as u32 / grid.size[0]) as i32,
    ];
    Some(Copy {
        x,
        z,
        rule: NONE,
        cell,
        radius: k[2] & 0x7fff,
        edge: k[2] >> 15,
        draw: cell_hash(seed, cell[0], cell[1]),
    })
}
