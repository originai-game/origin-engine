//! The surface where a function is zero, as a closed mesh: dual contouring
//! (Ju et al., 2002) over the blocks of a lattice the surface passes through.
//! A cell's vertex stands where the planes of its crossings meet, so an edge
//! the function makes sharp is sharp in the mesh; a cell two sheets pass
//! through has a vertex for each, so the mesh stays manifold.

use super::Field;
use glam::{DVec3, Vec3};
use std::collections::BTreeSet;

/// Cells to a block's side, and samples to it: a block owns its far faces'
/// samples too, so that it is read alone.
const SIDE: usize = 4;
const AT: usize = SIDE + 1;
/// The most samples the box may hold: 512 a side.
const MAX_CELLS: f64 = 134_217_728.0;
/// Shells smaller than this many cells are noise the lattice caught.
const CRUMB: f64 = 3.0;
const NONE: u32 = u32::MAX;

pub struct Net {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

struct Block {
    at: [i32; 3],
    value: Vec<f32>,
    /// Each cell's first vertex, and which of them each of its corners is in.
    cells: Vec<(u32, [u8; 8])>,
}

/// The separate pieces of inside among a cell's corners.
fn pieces(inside: [bool; 8]) -> ([u8; 8], u8) {
    let mut label = [u8::MAX; 8];
    let mut n = 0;
    for start in 0..8 {
        if !inside[start] || label[start] != u8::MAX {
            continue;
        }
        label[start] = n;
        let mut open = vec![start];
        while let Some(c) = open.pop() {
            for o in [c ^ 1, c ^ 2, c ^ 4] {
                if inside[o] && label[o] == u8::MAX {
                    label[o] = n;
                    open.push(o);
                }
            }
        }
        n += 1;
    }
    (label, n)
}

const fn sample(x: usize, y: usize, z: usize) -> usize {
    x + AT * (y + AT * z)
}

const fn cell_of(x: usize, y: usize, z: usize) -> usize {
    x + SIDE * (y + SIDE * z)
}

/// The lattice: `blocks` along each axis from `low`, `cell` metres a step.
struct Lattice {
    low: DVec3,
    cell: f64,
    blocks: [i32; 3],
}

impl Lattice {
    fn place(&self, block: [i32; 3], [x, y, z]: [usize; 3]) -> Vec3 {
        let i = |a: usize, x: usize| f64::from(block[a]) * SIDE as f64 + x as f64;
        (self.low + DVec3::new(i(0, x), i(1, y), i(2, z)) * self.cell).as_vec3()
    }

    fn index(&self, b: [i32; 3]) -> Option<usize> {
        (0..3).all(|a| b[a] >= 0 && b[a] < self.blocks[a]).then(|| {
            b[0] as usize
                + self.blocks[0] as usize
                    * (b[1] as usize + self.blocks[1] as usize * b[2] as usize)
        })
    }
}

/// The surface of `field` within `low..high`.
pub fn net(field: &Field<'_>, low: DVec3, high: DVec3, cell: f64) -> Result<Net, String> {
    // A cell's room all round, so that a shape filling its box still closes.
    let cells = ((high - low) / cell).ceil() + 2.0;
    if cells.element_product() > MAX_CELLS {
        return Err(format!(
            "cell {cell} splits the box into {:.0} x {:.0} x {:.0} cells, more than 512 a side: raise cell or shrink min and max",
            cells.x, cells.y, cells.z
        ));
    }
    let blocks = (cells / SIDE as f64).ceil();
    let middle = (low + high) * 0.5;
    let lattice = Lattice {
        low: middle - blocks * SIDE as f64 * cell * 0.5,
        cell,
        blocks: blocks.as_ivec3().to_array(),
    };
    let every: Vec<[i32; 3]> = (0..lattice.blocks[2])
        .flat_map(|z| (0..lattice.blocks[1]).map(move |y| (y, z)))
        .flat_map(|(y, z)| (0..lattice.blocks[0]).map(move |x| [x, y, z]))
        .collect();
    let centres: Vec<Vec3> = every
        .iter()
        .map(|&b| lattice.place(b, [SIDE / 2; 3]))
        .collect();
    let at_centre = field.at(&centres)?;
    // The box's own faces bound the shape: outside it there is none.
    let bounded = |p: Vec3, f: f32| -> f32 {
        let p = p.as_dvec3();
        let out = (low - p).max(p - high).max_element();
        f.max(out as f32)
    };
    // A block is passed over when the function at its middle says the surface
    // is further than its corners, taking it to change `steep` metres a metre
    // at most. What it is found to change by is checked, and a steeper one is
    // sampled again.
    let half = SIDE as f64 * cell * 0.5 * 3f64.sqrt();
    let mut steep = 1.5f64;
    let mut open: BTreeSet<usize> = BTreeSet::new();
    let mut held: Vec<Option<Block>> = (0..every.len()).map(|_| None).collect();
    let mut asked = vec![false; every.len()];
    loop {
        for (i, (&f, &p)) in at_centre.iter().zip(&centres).enumerate() {
            if !asked[i] && f64::from(bounded(p, f).abs()) <= steep * half {
                open.insert(i);
            }
        }
        // Then its neighbours wherever the surface leaves through a face.
        while !open.is_empty() {
            let batch: Vec<usize> = std::mem::take(&mut open).into_iter().collect();
            for &i in &batch {
                asked[i] = true;
            }
            let points: Vec<Vec3> = batch
                .iter()
                .flat_map(|&i| {
                    let lattice = &lattice;
                    let b = every[i];
                    (0..AT * AT * AT)
                        .map(move |k| lattice.place(b, [k % AT, k / AT % AT, k / (AT * AT)]))
                })
                .collect();
            let mut value = field.at(&points)?;
            for (f, &p) in value.iter_mut().zip(&points) {
                *f = bounded(p, *f);
            }
            for (&i, v) in batch.iter().zip(value.as_chunks::<{ AT * AT * AT }>().0) {
                for axis in 0..3 {
                    for (far, plane) in [(-1, 0), (1, SIDE)] {
                        let mut b = every[i];
                        b[axis] += far;
                        let Some(next) = lattice.index(b) else {
                            continue;
                        };
                        if asked[next] {
                            continue;
                        }
                        let mut signs = (false, false);
                        for k in 0..AT * AT {
                            let mut c = [0; 3];
                            c[axis] = plane;
                            c[(axis + 1) % 3] = k % AT;
                            c[(axis + 2) % 3] = k / AT;
                            if v[sample(c[0], c[1], c[2])] < 0.0 {
                                signs.0 = true;
                            } else {
                                signs.1 = true;
                            }
                        }
                        if signs.0 && signs.1 {
                            open.insert(next);
                        }
                    }
                }
                held[i] = Some(Block {
                    at: every[i],
                    value: v.to_vec(),
                    cells: Vec::new(),
                });
            }
        }
        // A step in the function, as between two beds of rock, is no slope:
        // the steepest few blocks are left out.
        let mut slopes: Vec<f64> = (held.iter().flatten())
            .map(|b| steepest(&b.value, cell))
            .collect();
        slopes.sort_by(f64::total_cmp);
        let most = (slopes.len() * 49 / 50)
            .checked_sub(1)
            .map_or(0.0, |i| slopes[i]);
        if most <= steep || steep >= 8.0 {
            break;
        }
        steep = (most * 1.1).min(8.0);
    }

    // Every crossing of a lattice edge, block by block.
    let mut from: Vec<(Vec3, Vec3)> = Vec::new();
    let mut ends: Vec<(f32, f32)> = Vec::new();
    let mut edges: Vec<Vec<u32>> = Vec::new();
    for b in held.iter().flatten() {
        let mut own = vec![NONE; AT * AT * AT * 3];
        for z in 0..AT {
            for y in 0..AT {
                for x in 0..AT {
                    let v = b.value[sample(x, y, z)];
                    for axis in 0..3 {
                        let mut to = [x, y, z];
                        to[axis] += 1;
                        if to[axis] > SIDE {
                            continue;
                        }
                        let w = b.value[sample(to[0], to[1], to[2])];
                        if (v < 0.0) != (w < 0.0) {
                            own[sample(x, y, z) * 3 + axis] = from.len() as u32;
                            from.push((lattice.place(b.at, [x, y, z]), lattice.place(b.at, to)));
                            ends.push((v, w));
                        }
                    }
                }
            }
        }
        edges.push(own);
    }
    if from.is_empty() {
        return Err(format!(
            "`shape` has no surface in the box: it is {} everywhere cells of {cell} m can see; it must be negative inside and positive outside, in metres",
            if at_centre.iter().all(|&f| f > 0.0) {
                "positive"
            } else {
                "of one sign"
            }
        ));
    }
    // Where each is crossed, closer than a straight line has it.
    let mut crossed: Vec<Vec3> = Vec::with_capacity(from.len());
    for _ in 0..3 {
        crossed = (from.iter().zip(&ends))
            .map(|(&(a, b), &(f, g))| a.lerp(b, (f / (f - g)).clamp(0.02, 0.98)))
            .collect();
        let v = field.at(&crossed)?;
        for (((ab, fg), &p), f) in from.iter_mut().zip(&mut ends).zip(&crossed).zip(v) {
            let f = bounded(p, f);
            if (f < 0.0) == (fg.0 < 0.0) {
                (ab.0, fg.0) = (p, f);
            } else {
                (ab.1, fg.1) = (p, f);
            }
        }
    }
    let slope = field.slope(&crossed, cell * 0.08)?;
    let normal: Vec<DVec3> = (crossed.iter().zip(slope))
        .map(|(&p, g)| {
            // On the box's own face the shape was cut off flat.
            let p = p.as_dvec3();
            let (under, over) = (low - p, p - high);
            let deep = under.max(over);
            if deep.max_element() > -cell * 1e-3 {
                let a = deep.max_position();
                let mut n = DVec3::ZERO;
                n[a] = if over[a] > under[a] { 1.0 } else { -1.0 };
                n
            } else {
                g.as_dvec3().normalize_or_zero()
            }
        })
        .collect();

    let mut points: Vec<Vec3> = Vec::new();
    for (b, own) in held.iter_mut().flatten().zip(&edges) {
        b.cells = vec![(NONE, [u8::MAX; 8]); SIDE * SIDE * SIDE];
        for z in 0..SIDE {
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let corner = |c: usize| [x + (c & 1), y + ((c >> 1) & 1), z + (c >> 2)];
                    let inside = core::array::from_fn(|c| {
                        let [i, j, k] = corner(c);
                        b.value[sample(i, j, k)] < 0.0
                    });
                    if inside == [false; 8] || inside == [true; 8] {
                        continue;
                    }
                    let (label, n) = pieces(inside);
                    b.cells[cell_of(x, y, z)] = (points.len() as u32, label);
                    let low = lattice.place(b.at, [x, y, z]).as_dvec3();
                    for piece in 0..n {
                        let mut planes = [(DVec3::ZERO, DVec3::ZERO); 12];
                        let mut count = 0;
                        for (a, own_piece) in label.iter().enumerate() {
                            if *own_piece != piece {
                                continue;
                            }
                            for axis in 0..3 {
                                let o = a ^ (1 << axis);
                                if inside[o] {
                                    continue;
                                }
                                let [i, j, k] = corner(a.min(o));
                                let e = own[sample(i, j, k) * 3 + axis] as usize;
                                planes[count] = (crossed[e].as_dvec3(), normal[e]);
                                count += 1;
                            }
                        }
                        points.push(meet(&planes[..count], low, cell).as_vec3());
                    }
                }
            }
        }
    }

    // A face across each crossed edge, from the four cells round it.
    let mut quads: Vec<[u32; 4]> = Vec::new();
    for b in held.iter().flatten() {
        for z in 0..SIDE {
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let here = b.value[sample(x, y, z)] < 0.0;
                    for axis in 0..3 {
                        let mut to = [x, y, z];
                        to[axis] += 1;
                        if here == (b.value[sample(to[0], to[1], to[2])] < 0.0) {
                            continue;
                        }
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        let mut quad = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dv)| {
                            let c = (du << u) | (dv << v) | (usize::from(!here) << axis);
                            let mut at = [x as i32, y as i32, z as i32];
                            at[u] -= du as i32;
                            at[v] -= dv as i32;
                            let mut home = b.at;
                            for a in 0..3 {
                                if at[a] < 0 {
                                    at[a] += SIDE as i32;
                                    home[a] -= 1;
                                }
                            }
                            let block = lattice.index(home).and_then(|i| held[i].as_ref());
                            let Some(block) = block else {
                                return NONE;
                            };
                            let (base, label) = &block.cells
                                [cell_of(at[0] as usize, at[1] as usize, at[2] as usize)];
                            if *base == NONE {
                                NONE
                            } else {
                                base + u32::from(label[c])
                            }
                        });
                        if quad.contains(&NONE) {
                            return Err("`shape` gives different values at one place: it may depend on nothing but p".into());
                        }
                        if !here {
                            quad.reverse();
                        }
                        quads.push(quad);
                    }
                }
            }
        }
    }
    // Cut each along the diagonal the surface follows.
    let half: Vec<Vec3> = quads
        .iter()
        .flat_map(|q| {
            let p = q.map(|i| points[i as usize]);
            [(p[0] + p[2]) * 0.5, (p[1] + p[3]) * 0.5]
        })
        .collect();
    let off = field.at(&half)?;
    let mut triangles = Vec::with_capacity(quads.len() * 2);
    for ([a, b, c, d], f) in quads.iter().zip(off.as_chunks::<2>().0) {
        if f[0].abs() <= f[1].abs() {
            triangles.extend([[*a, *b, *c], [*a, *c, *d]]);
        } else {
            triangles.extend([[*a, *b, *d], [*b, *c, *d]]);
        }
    }
    crumbs(&mut points, &mut triangles, CRUMB * cell);
    Ok(Net { points, triangles })
}

/// The most the function changes along a lattice edge near the surface.
fn steepest(value: &[f32], cell: f64) -> f64 {
    let mut most = 0f32;
    for z in 0..AT {
        for y in 0..AT {
            for x in 0..SIDE {
                let (a, b) = (value[sample(x, y, z)], value[sample(x + 1, y, z)]);
                let (c, d) = (value[sample(y, x, z)], value[sample(y, x + 1, z)]);
                let (e, f) = (value[sample(y, z, x)], value[sample(y, z, x + 1)]);
                most = most
                    .max((a - b).abs())
                    .max((c - d).abs())
                    .max((e - f).abs());
            }
        }
    }
    f64::from(most) / cell
}

/// The point nearest to all of a cell's planes, no further from the middle of
/// its crossings than they fix it.
fn meet(planes: &[(DVec3, DVec3)], low: DVec3, cell: f64) -> DVec3 {
    let middle = planes.iter().map(|p| p.0).sum::<DVec3>() / planes.len().max(1) as f64;
    let mut m = [[0.0f64; 3]; 3];
    let mut r = DVec3::ZERO;
    for &(p, n) in planes {
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += n[i] * n[j];
            }
        }
        r += n * n.dot(p - middle);
    }
    let (values, vectors) = eigen(m);
    let most = values.into_iter().fold(0.0, f64::max);
    let mut x = DVec3::ZERO;
    for (l, v) in values.into_iter().zip(vectors) {
        if l > 0.08 * most && l > 1e-9 {
            x += v * (v.dot(r) / l);
        }
    }
    (middle + x).clamp(low, low + DVec3::splat(cell))
}

/// A symmetric matrix's eigenvalues and vectors, by Jacobi's rotations.
fn eigen(mut m: [[f64; 3]; 3]) -> ([f64; 3], [DVec3; 3]) {
    let mut v = [DVec3::X, DVec3::Y, DVec3::Z];
    for _ in 0..6 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q].abs() < 1e-15 {
                continue;
            }
            let t = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = if t >= 0.0 { 1.0 } else { -1.0 } / (t.abs() + (t * t + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in &mut m {
                let (a, b) = (row[p], row[q]);
                (row[p], row[q]) = (c * a - s * b, s * a + c * b);
            }
            for k in 0..3 {
                let (a, b) = (m[p][k], m[q][k]);
                (m[p][k], m[q][k]) = (c * a - s * b, s * a + c * b);
            }
            let (a, b) = (v[p], v[q]);
            (v[p], v[q]) = (a * c - b * s, a * s + b * c);
        }
    }
    ([m[0][0], m[1][1], m[2][2]], v)
}

/// Leaves out shells smaller than `size`, beside the largest.
fn crumbs(points: &mut Vec<Vec3>, triangles: &mut Vec<[u32; 3]>, size: f64) {
    let mut root: Vec<u32> = (0..points.len() as u32).collect();
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    for t in triangles.iter() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
            let (a, b) = (find(&mut root, a), find(&mut root, b));
            root[a.max(b) as usize] = a.min(b);
        }
    }
    let of: Vec<u32> = (0..points.len() as u32)
        .map(|i| find(&mut root, i))
        .collect();
    let mut span = vec![(Vec3::INFINITY, Vec3::NEG_INFINITY); points.len()];
    for (p, &s) in points.iter().zip(&of) {
        let b = &mut span[s as usize];
        *b = (b.0.min(*p), b.1.max(*p));
    }
    let long = |s: u32| f64::from((span[s as usize].1 - span[s as usize].0).length());
    let most = of.iter().map(|&s| long(s)).fold(0.0, f64::max);
    let keep: Vec<bool> = of.iter().map(|&s| long(s) >= size.min(most)).collect();
    triangles.retain(|t| keep[t[0] as usize]);
    compact(points, triangles);
}

/// Drops the points no triangle has.
pub fn compact(points: &mut Vec<Vec3>, triangles: &mut [[u32; 3]]) {
    let mut to = vec![NONE; points.len()];
    let mut kept = Vec::new();
    for i in triangles.iter_mut().flatten() {
        let t = &mut to[*i as usize];
        if *t == NONE {
            *t = kept.len() as u32;
            kept.push(points[*i as usize]);
        }
        *i = *t;
    }
    *points = kept;
}
