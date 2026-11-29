//! A modular kit laid over a 3D grid of cells: the mechanism behind tile
//! dungeons and interiors, never a kit or a level. The game fills the
//! grid (stacked levels of og.procgen.bsp's, roomGraph's, caves' or wfc's
//! cells, or its own) and names which values are space and which are
//! stairs; this finds every floor, ceiling, wall face, inner and outer
//! corner, threshold between two kinds of space and flight of stairs, and
//! places the piece the game's first matching rule draws there. With a
//! shell it also builds those surfaces as meshes by label (`floor`,
//! `ceiling`, `wall`, `cap`, `stairs`), one collision mesh and one
//! walkable mesh (a navmesh bake's input), so a kit without models, or a
//! blockout, still stands and is walked.
//!
//! Cell `(x, z)` of level `l` spans `x·size..(x+1)·size` and
//! `z·size..(z+1)·size`, its floor at `l·storey`. A piece's +z points into
//! the space it serves (a wall's into its cell, a corner's +x+z quadrant
//! into the corner's odd cell, a flight's up its rise); quarter turns run
//! clockwise seen from above, as og.procgen.wfc's.

use glam::{DVec2, DVec3};
use og_core::hash::splitmix64;

use super::acc::{Acc, FLOOR, SOLID};
use super::face;
use crate::generators::Mesh;

/// Where a rule places its piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// A space cell's floor, at its centre (`outside`: the cell below).
    Floor,
    /// A space cell's ceiling, at its centre under the level above
    /// (`outside`: the cell above).
    Ceiling,
    /// The face between a space cell and a solid one, at the edge's middle
    /// (`outside`: the solid cell).
    Wall,
    /// A corner where one of the four cells is space: a room's corner.
    CornerIn,
    /// A corner where three of the four cells are space: a wall's end.
    CornerOut,
    /// The edge between two space cells of different values (`inside` and
    /// `outside`: the two, either way round): a doorway.
    Threshold,
    /// A stairs cell, at its centre on its floor (`outside`: the cell above).
    Stairs,
}

/// One piece a rule may draw and how often.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub kind: u32,
    pub weight: f64,
}

/// Where a piece goes and which: the first rule at a place whose
/// `inside` holds the space's value and `outside` the other cell's (each
/// empty: any) draws one of its pieces by weight (none: the place stays
/// bare).
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub at: At,
    pub inside: Vec<u32>,
    pub outside: Vec<u32>,
    pub pieces: Vec<Pick>,
}

/// The surfaces built as meshes.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    /// The slab between levels: a ceiling stands this far under the floor
    /// above.
    pub slab: f64,
    /// The greatest riser a flight's steps may have.
    pub riser: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub seed: u64,
    pub width: u32,
    pub depth: u32,
    pub levels: u32,
    /// `width · depth · levels` values, level 0 first, each level row-major
    /// along x then z.
    pub cells: Vec<u32>,
    /// Quarter turns per cell (empty: none): a floor's, ceiling's and
    /// flight's.
    pub turns: Vec<u8>,
    /// A cell's side, metres.
    pub size: f64,
    /// A level's height, metres.
    pub storey: f64,
    /// The values that are space.
    pub space: Vec<u32>,
    /// The values that are a flight rising one level towards their turned
    /// +z (space too); a run of them with one turn is one flight.
    pub stairs: Vec<u32>,
    pub rules: Vec<Rule>,
    pub shell: Option<Shell>,
}

/// A piece placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub kind: u32,
    pub at: At,
    pub position: DVec3,
    /// Quarter turns clockwise seen from above.
    pub turns: u8,
    pub level: u32,
    /// The cell it serves (a corner's: its odd cell).
    pub cell: [u32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub pieces: Vec<Placed>,
    /// One mesh per label, by label.
    pub parts: Vec<(String, Mesh)>,
    pub collision: Mesh,
    pub walkable: Mesh,
}

/// Each quarter turn's +z in cells (x, z): +z, -x, -z, +x.
const DIRS: [(i64, i64); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// The cells beyond the grid: solid, matching only an empty `outside`.
const BEYOND: Option<u32> = None;

struct View<'a> {
    g: &'a Grid,
}

impl View<'_> {
    fn value(&self, l: i64, x: i64, z: i64) -> Option<u32> {
        let g = self.g;
        if l < 0
            || x < 0
            || z < 0
            || l >= g.levels as i64
            || x >= g.width as i64
            || z >= g.depth as i64
        {
            return BEYOND;
        }
        Some(g.cells[((l * g.depth as i64 + z) * g.width as i64 + x) as usize])
    }
    fn turn(&self, l: i64, x: i64, z: i64) -> u8 {
        let g = self.g;
        if g.turns.is_empty() {
            return 0;
        }
        g.turns[((l * g.depth as i64 + z) * g.width as i64 + x) as usize] & 3
    }
    fn stair(&self, v: Option<u32>) -> bool {
        v.is_some_and(|v| self.g.stairs.contains(&v))
    }
    fn space(&self, v: Option<u32>) -> bool {
        v.is_some_and(|v| self.g.space.contains(&v) || self.g.stairs.contains(&v))
    }
}

fn accepts(list: &[u32], v: Option<u32>) -> bool {
    list.is_empty() || v.is_some_and(|v| list.contains(&v))
}

/// The first rule at `at` accepting the values, and the piece it draws
/// for `key` (None: no rule, or a rule drawing nothing).
fn draw(g: &Grid, at: At, inside: Option<u32>, outside: Option<u32>, key: u64) -> Option<u32> {
    let rule = g
        .rules
        .iter()
        .find(|r| r.at == at && accepts(&r.inside, inside) && accepts(&r.outside, outside))?;
    let total: f64 = rule.pieces.iter().map(|p| p.weight).sum();
    if rule.pieces.is_empty() || total <= 0.0 {
        return None;
    }
    let h = splitmix64(g.seed ^ splitmix64(key));
    let mut t = (h >> 11) as f64 / (1u64 << 53) as f64 * total;
    for p in &rule.pieces {
        if t < p.weight {
            return Some(p.kind);
        }
        t -= p.weight;
    }
    rule.pieces.last().map(|p| p.kind)
}

/// A place's draw key: what it is and where.
fn key(at: At, l: i64, x: i64, z: i64, side: u64) -> u64 {
    let mut k = at as u64;
    for v in [l as u64, x as u64, z as u64, side] {
        k = splitmix64(k ^ v);
    }
    k
}

fn check(g: &Grid) -> Result<(), String> {
    let n = g.width as u64 * g.depth as u64 * g.levels as u64;
    if g.width == 0 || g.depth == 0 || g.levels == 0 || n > 16_777_216 {
        return Err(format!(
            "the grid is {} x {} x {} cells; each side must be at least 1 and the whole at most 16,777,216",
            g.width, g.depth, g.levels
        ));
    }
    if g.cells.len() as u64 != n {
        return Err(format!(
            "cells holds {} values; the grid needs width x depth x levels = {n}",
            g.cells.len()
        ));
    }
    if !g.turns.is_empty() && g.turns.len() as u64 != n {
        return Err(format!(
            "turns holds {} values; it must be empty or hold one per cell ({n})",
            g.turns.len()
        ));
    }
    if !(g.size > 0.0 && g.size.is_finite() && g.storey > 0.0 && g.storey.is_finite()) {
        return Err("size and storey must be above 0".into());
    }
    for (i, r) in g.rules.iter().enumerate() {
        if r.pieces
            .iter()
            .any(|p| !(p.weight >= 0.0 && p.weight.is_finite()))
        {
            return Err(format!("rule {i}: a piece's weight must be 0 or more"));
        }
    }
    if let Some(s) = &g.shell
        && !(s.slab >= 0.0 && s.slab < g.storey && s.riser > 0.0 && s.riser.is_finite())
    {
        return Err(
            "the shell's slab must be 0 or more and under a storey, its riser above 0".into(),
        );
    }
    let v = View { g };
    for l in 0..g.levels as i64 {
        for z in 0..g.depth as i64 {
            for x in 0..g.width as i64 {
                if !v.stair(v.value(l, x, z)) {
                    continue;
                }
                if !v.space(v.value(l + 1, x, z)) {
                    return Err(format!(
                        "the stairs at level {l}, cell ({x}, {z}) rise into no space: the cell above must be space"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Lays the kit over the grid.
pub fn lay(g: &Grid) -> Result<Laid, String> {
    check(g)?;
    let v = View { g };
    let s = g.size;
    let mut pieces = Vec::new();
    let mut acc = Acc::default();
    // A world point from cell units at a height.
    let w = |x: f64, y: f64, z: f64| DVec3::new(x * s, y, z * s);
    for l in 0..g.levels as i64 {
        let y0 = l as f64 * g.storey;
        let y1 = y0 + g.storey;
        let under = g.shell.as_ref().map_or(y1, |sh| y1 - sh.slab);
        for z in 0..g.depth as i64 {
            for x in 0..g.width as i64 {
                let here = v.value(l, x, z);
                if !v.space(here) {
                    continue;
                }
                let cell = [x as u32, z as u32];
                let below = v.value(l - 1, x, z);
                let above = v.value(l + 1, x, z);
                let stair = v.stair(here);
                // A flight from below rises through this floor.
                let hole = v.stair(below);
                let centre = |y: f64| w(x as f64 + 0.5, y, z as f64 + 0.5);
                let mut out = |at: At, inside, outside, position, turns, cell: [u32; 2], k: u64| {
                    if let Some(kind) = draw(g, at, inside, outside, k) {
                        pieces.push(Placed {
                            kind,
                            at,
                            position,
                            turns,
                            level: l as u32,
                            cell,
                        });
                    }
                };
                let own = |at: At, side: u64| key(at, l, x, z, side);
                if stair {
                    out(
                        At::Stairs,
                        here,
                        above,
                        centre(y0),
                        v.turn(l, x, z),
                        cell,
                        own(At::Stairs, 0),
                    );
                } else if !hole {
                    out(
                        At::Floor,
                        here,
                        below,
                        centre(y0),
                        v.turn(l, x, z),
                        cell,
                        own(At::Floor, 0),
                    );
                }
                if !stair {
                    out(
                        At::Ceiling,
                        here,
                        above,
                        centre(under),
                        v.turn(l, x, z),
                        cell,
                        own(At::Ceiling, 0),
                    );
                }
                for (k, &(dx, dz)) in DIRS.iter().enumerate() {
                    let other = v.value(l, x + dx, z + dz);
                    // The edge's middle, and the piece turned to face here.
                    let mid = w(
                        x as f64 + 0.5 + dx as f64 / 2.0,
                        y0,
                        z as f64 + 0.5 + dz as f64 / 2.0,
                    );
                    let facing = ((k + 2) % 4) as u8;
                    if !v.space(other) {
                        out(
                            At::Wall,
                            here,
                            other,
                            mid,
                            facing,
                            cell,
                            own(At::Wall, k as u64),
                        );
                    } else if other != here && k < 2 {
                        // Each threshold once (from its -z or +x cell),
                        // drawn either way round: facing the rule's inside.
                        let (nx, nz) = (x + dx, z + dz);
                        let at = At::Threshold;
                        let shared = key(at, l, x.min(nx), z.min(nz), (dx != 0) as u64);
                        let ahead = [nx as u32, nz as u32];
                        if draw(g, at, here, other, shared).is_some() {
                            out(at, here, other, mid, facing, cell, shared);
                        } else {
                            out(at, other, here, mid, k as u8, ahead, shared);
                        }
                    }
                }
            }
        }
        // Corners, at each lattice point of the level.
        for vz in 0..=g.depth as i64 {
            for vx in 0..=g.width as i64 {
                // The four cells round the point, by their diagonal.
                let quad = [(1i64, 1i64), (-1, 1), (-1, -1), (1, -1)];
                let cell_of = |(sx, sz): (i64, i64)| (vx + (sx - 1) / 2, vz + (sz - 1) / 2);
                let open: Vec<bool> = quad
                    .iter()
                    .map(|&d| {
                        let (cx, cz) = cell_of(d);
                        v.space(v.value(l, cx, cz))
                    })
                    .collect();
                let count = open.iter().filter(|o| **o).count();
                let (at, odd) = match count {
                    1 => (At::CornerIn, open.iter().position(|o| *o).unwrap()),
                    3 => (
                        At::CornerOut,
                        (open.iter().position(|o| !*o).unwrap() + 2) % 4,
                    ),
                    _ => continue,
                };
                let (cx, cz) = cell_of(quad[odd]);
                let inside = v.value(l, cx, cz);
                // The solid cell opposite the odd one: an inner corner's
                // across from its space, an outer corner's only one.
                let (sx, sz) = cell_of(quad[(odd + 2) % 4]);
                let solid = v.value(l, sx, sz);
                if let Some(kind) = draw(g, at, inside, solid, key(at, l, vx, vz, 0)) {
                    pieces.push(Placed {
                        kind,
                        at,
                        position: w(vx as f64, y0, vz as f64),
                        turns: odd as u8,
                        level: l as u32,
                        cell: [cx as u32, cz as u32],
                    });
                }
            }
        }
        if let Some(sh) = &g.shell {
            shell(&mut acc, &v, sh, l, y0, under);
        }
    }
    let Acc {
        parts,
        collision,
        walkable,
        ..
    } = acc;
    Ok(Laid {
        pieces,
        parts: parts.into_iter().collect(),
        collision,
        walkable,
    })
}

/// One level's surfaces: floors, ceilings, wall faces, the slab's edges
/// round a stair hole, caps over the top level's solid cells and the
/// flights.
fn shell(acc: &mut Acc, v: &View, sh: &Shell, l: i64, y0: f64, under: f64) {
    let g = v.g;
    let s = g.size;
    let y1 = y0 + g.storey;
    let top = l + 1 == g.levels as i64;
    let w = |x: f64, y: f64, z: f64| DVec3::new(x * s, y, z * s);
    let flat = |p: DVec3| DVec2::new(p.x, p.z);
    for z in 0..g.depth as i64 {
        for x in 0..g.width as i64 {
            let here = v.value(l, x, z);
            let (fx, fz) = (x as f64, z as f64);
            let square = |y: f64| {
                [
                    w(fx, y, fz),
                    w(fx + 1.0, y, fz),
                    w(fx + 1.0, y, fz + 1.0),
                    w(fx, y, fz + 1.0),
                ]
            };
            if !v.space(here) {
                // The top level's solid cells next to space are capped.
                let near =
                    (-1..=1).any(|dz| (-1..=1).any(|dx| v.space(v.value(l, x + dx, z + dz))));
                if top && near {
                    acc.poly("cap", &square(y1), &[], DVec3::Y, &flat, SOLID);
                }
                continue;
            }
            let stair = v.stair(here);
            let hole = v.stair(v.value(l - 1, x, z));
            if !stair && !hole {
                acc.poly("floor", &square(y0), &[], DVec3::Y, &flat, FLOOR);
            }
            if !stair {
                acc.poly("ceiling", &square(under), &[], DVec3::NEG_Y, &flat, SOLID);
            }
            for &(dx, dz) in &DIRS {
                let other = v.value(l, x + dx, z + dz);
                // The edge, along +e with the cell on its n side.
                let n = DVec3::new(-dx as f64, 0.0, -dz as f64);
                let e = DVec3::new(dz as f64, 0.0, -dx as f64);
                let c = w(fx + 0.5 + dx as f64 / 2.0, 0.0, fz + 0.5 + dz as f64 / 2.0);
                let a = c - e * (s / 2.0);
                let u0 = a.dot(e);
                if !v.space(other) {
                    // Up through the slab, so levels' faces meet.
                    acc.panel("wall", a, e, n, [0.0, s], [y0, y1], &[], [u0, 0.0], SOLID);
                } else if hole && !v.stair(v.value(l - 1, x + dx, z + dz)) {
                    // A stair hole's rim: the slab's edge under a floor.
                    let rim = [y0 - sh.slab, y0];
                    acc.panel("ceiling", a, e, n, [0.0, s], rim, &[], [u0, 0.0], SOLID);
                }
            }
            if stair && is_first(v, l, x, z) {
                flight(acc, v, sh, l, x, z, y0);
            }
        }
    }
}

/// Whether the stairs cell starts its flight (no stairs of its turn
/// behind it).
fn is_first(v: &View, l: i64, x: i64, z: i64) -> bool {
    let t = v.turn(l, x, z);
    let (dx, dz) = DIRS[t as usize];
    let (bx, bz) = (x - dx, z - dz);
    !(v.stair(v.value(l, bx, bz)) && v.turn(l, bx, bz) == t)
}

/// A flight's steps, from the cell at `(x, z)` along its turn over every
/// stairs cell of that turn ahead, up one storey: each step a block down
/// to the floor, the last at the floor above.
fn flight(acc: &mut Acc, v: &View, sh: &Shell, l: i64, x: i64, z: i64, y0: f64) {
    let g = v.g;
    let t = v.turn(l, x, z);
    let (dx, dz) = DIRS[t as usize];
    let mut run = 1;
    while v.stair(v.value(l, x + dx * run, z + dz * run))
        && v.turn(l, x + dx * run, z + dz * run) == t
    {
        run += 1;
    }
    let steps = (g.storey / sh.riser).ceil().max(1.0) as usize;
    let rise = g.storey / steps as f64;
    let tread = run as f64 * g.size / steps as f64;
    let d = DVec2::new(dx as f64, dz as f64);
    let side = DVec2::new(-d.y, d.x);
    // The flight's back edge's one end, in world x and z.
    let centre = DVec2::new((x as f64 + 0.5) * g.size, (z as f64 + 0.5) * g.size);
    let back = centre - d * (g.size / 2.0) - side * (g.size / 2.0);
    for j in 1..=steps {
        let (d0, d1) = ((j - 1) as f64 * tread, j as f64 * tread);
        // In plan (x, -z), counter-clockwise.
        let q = [
            back + d * d0,
            back + d * d1,
            back + d * d1 + side * g.size,
            back + d * d0 + side * g.size,
        ]
        .map(|p| DVec2::new(p.x, -p.y));
        let q = if face::area2(&q) < 0.0 {
            [q[3], q[2], q[1], q[0]]
        } else {
            q
        };
        acc.block("stairs", q, y0 + j as f64 * rise, y0, true);
    }
}
