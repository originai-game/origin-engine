//! A field's zero surface as an even closed mesh: naive surface nets
//! (Gibson, *Constrained Elastic Surface Nets*, 1998) with one vertex per
//! separate piece of inside in a cell, then relaxed along the surface and
//! put back on the field.

use super::desc::MAX_SAMPLES;
use super::field::{Field, Tiles};
use glam::DVec3;

pub(super) struct Net {
    pub points: Vec<DVec3>,
    pub normals: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
}

/// Rounds of evening out.
const RELAX: usize = 3;

/// A shell shorter than this many cells is not a limb's.
const CRUMB: f64 = 3.5;

/// The lattice samples a block's side holds.
const BLOCK: usize = 4;

const NONE: u32 = u32::MAX;

/// Each cell corner's three neighbours along the cube's edges.
fn neighbours(c: usize) -> [usize; 3] {
    [c ^ 1, c ^ 2, c ^ 4]
}

/// Which separate piece of the inside each of a cell's corners is in.
fn pieces(inside: [bool; 8]) -> ([u8; 8], u8) {
    let mut label = [u8::MAX; 8];
    let mut n = 0;
    for start in 0..8 {
        if !inside[start] || label[start] != u8::MAX {
            continue;
        }
        let mut stack = vec![start];
        label[start] = n;
        while let Some(c) = stack.pop() {
            for o in neighbours(c) {
                if inside[o] && label[o] == u8::MAX {
                    label[o] = n;
                    stack.push(o);
                }
            }
        }
        n += 1;
    }
    (label, n)
}

pub(super) fn net(part: &str, field: &Field<'_>, cell: f64) -> Result<Net, String> {
    let who = if part.is_empty() { "the body" } else { part };
    let (low, high) = field.bounds();
    // x = 0 is a lattice plane, so a mirrored body samples both sides alike.
    let first = ((low / cell).floor() - DVec3::splat(2.0)).as_i64vec3();
    let last = ((high / cell).ceil() + DVec3::splat(2.0)).as_i64vec3();
    let dims = (last - first).as_usizevec3() + glam::USizeVec3::ONE;
    let samples = (dims.x as f64) * (dims.y as f64) * (dims.z as f64);
    if samples > MAX_SAMPLES as f64 {
        return Err(format!(
            "cell is too fine for {who}: {samples:.0} samples, at most {MAX_SAMPLES}"
        ));
    }
    let place = |x: usize, y: usize, z: usize| {
        (first + glam::I64Vec3::new(x as i64, y as i64, z as i64)).as_dvec3() * cell
    };
    let index = |x: usize, y: usize, z: usize| x + dims.x * (y + dims.y * z);
    let mut value = vec![f64::INFINITY; dims.x * dims.y * dims.z];
    let reach = cell * BLOCK as f64;
    for bz in (0..dims.z).step_by(BLOCK) {
        for by in (0..dims.y).step_by(BLOCK) {
            for bx in (0..dims.x).step_by(BLOCK) {
                let middle = place(bx, by, bz) + DVec3::splat(reach * 0.5);
                let near = field.within(middle, 0.867 * reach);
                if near.is_empty() {
                    continue;
                }
                // Half its diagonal, half as much again for what an
                // ellipse's distance is off by: past that it is all one side.
                let f = near.at(middle);
                let whole = f.abs() > 1.3 * reach;
                if whole && f > 0.0 {
                    continue;
                }
                for z in bz..(bz + BLOCK).min(dims.z) {
                    for y in by..(by + BLOCK).min(dims.y) {
                        for x in bx..(bx + BLOCK).min(dims.x) {
                            value[index(x, y, z)] = if whole {
                                f64::NEG_INFINITY
                            } else {
                                near.at(place(x, y, z))
                            };
                        }
                    }
                }
            }
        }
    }
    let mut points: Vec<DVec3> = Vec::new();
    // Each cell's first vertex and its corners' pieces.
    let mut cells = vec![(NONE, [u8::MAX; 8]); value.len()];
    for z in 0..dims.z - 1 {
        for y in 0..dims.y - 1 {
            for x in 0..dims.x - 1 {
                let corner = |c: usize| (x + (c & 1), y + ((c >> 1) & 1), z + (c >> 2));
                let v: [f64; 8] = core::array::from_fn(|c| {
                    let (i, j, k) = corner(c);
                    value[index(i, j, k)]
                });
                let inside = v.map(|f| f < 0.0);
                if inside == [false; 8] || inside == [true; 8] {
                    continue;
                }
                let (label, n) = pieces(inside);
                cells[index(x, y, z)] = (points.len() as u32, label);
                for piece in 0..n {
                    let (mut sum, mut count) = (DVec3::ZERO, 0.0);
                    for a in 0..8 {
                        if label[a] != piece {
                            continue;
                        }
                        for b in neighbours(a) {
                            if inside[b] {
                                continue;
                            }
                            let (i, j, k) = corner(a);
                            let (l, m, o) = corner(b);
                            // A corner not sampled is far off: halfway.
                            let t = v[a] / (v[a] - v[b]);
                            let t = if t.is_finite() { t } else { 0.5 };
                            sum += place(i, j, k).lerp(place(l, m, o), t);
                            count += 1.0;
                        }
                    }
                    points.push(if count > 0.0 {
                        sum / count
                    } else {
                        place(x, y, z)
                    });
                }
            }
        }
    }
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for z in 1..dims.z - 1 {
        for y in 1..dims.y - 1 {
            for x in 1..dims.x - 1 {
                let here = value[index(x, y, z)] < 0.0;
                for axis in 0..3 {
                    let step = [(1, 0, 0), (0, 1, 0), (0, 0, 1)][axis];
                    let there = value[index(x + step.0, y + step.1, z + step.2)] < 0.0;
                    if here == there {
                        continue;
                    }
                    // The four cells round the edge, and the inside end's
                    // corner in each.
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let quad = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dv)| {
                        let mut at = [x, y, z];
                        at[u] -= du;
                        at[v] -= dv;
                        let c = (du << u) | (dv << v) | (usize::from(!here) << axis);
                        let (base, label) = &cells[index(at[0], at[1], at[2])];
                        base + u32::from(label[c])
                    });
                    let quad = if here {
                        quad
                    } else {
                        [quad[3], quad[2], quad[1], quad[0]]
                    };
                    let p = quad.map(|i| points[i as usize]);
                    let [a, b, c, d] = quad;
                    if (p[0] - p[2]).length_squared() <= (p[1] - p[3]).length_squared() {
                        triangles.extend([[a, b, c], [a, c, d]]);
                    } else {
                        triangles.extend([[a, b, d], [b, c, d]]);
                    }
                }
            }
        }
    }
    if triangles.is_empty() {
        return Err(format!("{who} is thinner than its cell everywhere"));
    }
    crumbs(&mut points, &mut triangles, CRUMB * cell);
    let count = shells(points.len(), &triangles).1;
    let want = if field.strands.is_empty() {
        field.loose.len()
    } else {
        islands(field)
    };
    if count > want {
        return Err(format!(
            "{who} comes apart into {count} pieces, more than its {want}: a section is thinner than its cell (lower cell or thicken it), or a limb does not reach its parent"
        ));
    }
    let h = cell * 0.25;
    // A point is asked where it was first found: it moves by a cell or two.
    let homes = points.clone();
    let tiles = Tiles::of(field, &homes, 2.0 * reach, 3.0 * cell);
    let settle = |p: DVec3, home: DVec3| {
        let (f, g) = tiles.at(home).slope(p, h);
        let step = g * (f / g.length_squared().max(1e-6));
        p - step.clamp_length_max(cell * 0.5)
    };
    for _ in 0..RELAX {
        let mut sum = vec![(DVec3::ZERO, 0.0); points.len()];
        for t in &triangles {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                sum[a].0 += points[b];
                sum[a].1 += 1.0;
            }
        }
        for ((p, (s, n)), home) in points.iter_mut().zip(&sum).zip(&homes) {
            if *n > 0.0 {
                *p = settle(p.lerp(*s / *n, 0.5), *home);
            }
        }
    }
    let normals = points
        .iter()
        .zip(&homes)
        .map(|(&p, &home)| tiles.at(home).slope(p, h).1.normalize_or(DVec3::Y))
        .collect();
    Ok(Net {
        points,
        normals,
        triangles,
    })
}

/// Leaves out the shells smaller than `size`, beside the largest: where a
/// limb tapers to a point thinner than a cell, the lattice finds only beads
/// of it, and its flesh ends before them.
fn crumbs(points: &mut Vec<DVec3>, triangles: &mut Vec<[u32; 3]>, size: f64) {
    let (shell, count) = shells(points.len(), triangles);
    if count == 1 {
        return;
    }
    let mut boxes = vec![(DVec3::INFINITY, DVec3::NEG_INFINITY); points.len()];
    for (p, &s) in points.iter().zip(&shell) {
        let b = &mut boxes[s as usize];
        *b = (b.0.min(*p), b.1.max(*p));
    }
    let long = |s: u32| (boxes[s as usize].1 - boxes[s as usize].0).length();
    let most = shell.iter().map(|&s| long(s)).fold(0.0, f64::max);
    let kept = |i: u32| long(shell[i as usize]) >= size.min(most);
    let mut to = vec![NONE; points.len()];
    let mut n = 0;
    for i in 0..points.len() {
        if kept(i as u32) {
            to[i] = n;
            points[n as usize] = points[i];
            n += 1;
        }
    }
    points.truncate(n as usize);
    triangles.retain(|t| kept(t[0]));
    triangles
        .iter_mut()
        .for_each(|t| *t = t.map(|i| to[i as usize]));
}

/// Which closed shell of a mesh each point is on, and how many there are.
fn shells(points: usize, triangles: &[[u32; 3]]) -> (Vec<u32>, usize) {
    let mut root: Vec<u32> = (0..points as u32).collect();
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    let mut n = points;
    for t in triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
            let (a, b) = (find(&mut root, a), find(&mut root, b));
            if a != b {
                root[a as usize] = b;
                n -= 1;
            }
        }
    }
    let of = (0..points as u32).map(|i| find(&mut root, i)).collect();
    (of, n)
}

/// The most shells a part's limbs should make (they may touch and make
/// fewer): a limb whose parent is of another part starts its own.
fn islands(field: &Field<'_>) -> usize {
    let own = |bone: Option<usize>| {
        bone.is_some_and(|b| {
            field
                .strands
                .iter()
                .any(|s| (s.first_bone..s.first_bone + s.bones).contains(&b))
        })
    };
    field.strands.iter().filter(|s| !own(s.parent)).count() + field.loose.len()
}
