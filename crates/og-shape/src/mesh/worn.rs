//! Skin weights for a garment from the body it is worn on.
//!
//! The method is that of Abdrashitov, Raichstat, Monsen and Hill, "Robust
//! Skin Weights Transfer via Weight Inpainting" (SIGGRAPH Asia 2023): weights
//! are copied only where the body is near and faces the same way, and the
//! rest of the cloth is filled in smoothly from there. So a sleeve takes
//! nothing from the chest beside it. The filling and its factorization follow
//! symplect3d (MIT, third_party/symplect3d).
//!
//! Real garments are not clean: what the method cannot take is settled here.
//! A piece that touches no body (a button, a buckle, a strap) follows the
//! cloth it lies on; flat triangles and edges of many triangles have bounded
//! pull; the hub of a wide fan gives up its bending; a lining is told from a
//! sleeve's far side by what lies behind it.

mod cholesky;
mod hang;
mod under;

use super::{Solid, Weights, tree};
use crate::math::DVec3;
use cholesky::{Cholesky, Row};
pub use hang::{Hang, Leg, flesh, hangs};
use std::collections::{BTreeMap, BTreeSet};
pub use under::{Under, drawn_in};

/// How near the body must be, over the diagonal of the garment's box.
const REACH: f64 = 0.05;
/// The cosine of the widest angle between cloth and body, 30 degrees.
const FACING: f64 = 0.866_025_403_784_438_6;
/// Cloth that lies nearer than this share of the reach touches the body: it
/// keeps the body's weights as they are, or the skin comes through.
const TOUCH: f64 = 0.2;
/// A piece smaller than this share of the reach is hard: it moves as one.
const HARD: f64 = 0.6;
/// The least and the most an edge pulls: a flat triangle has no cotangent.
const PULL: [f64; 2] = [1e-2, 1e2];
/// A vertex with more neighbours than this to fill does not bend: each pair
/// of them would be an entry of the matrix.
const FAN: usize = 48;
/// Passes that even out the filled weights and those beside them, and how far
/// each goes towards the neighbours' mean.
const PASSES: usize = 10;
const EVEN: f64 = 0.2;

/// What a garment's points follow.
#[derive(Clone, Debug)]
pub struct Worn {
    /// Per point, in the body's bones.
    pub weights: Vec<Weights>,
    /// Whether the point took them from the body; the others were filled in.
    pub sure: Vec<bool>,
    /// The pieces that touch no body and follow the cloth nearest to them.
    pub hung: usize,
}

/// Weights for the cloth over `points` and `triangles` from the body it lies
/// on, both at rest and in metres, seams welded. `None` when no point of the
/// cloth lies on the body.
pub fn wear(
    body: &Solid,
    weights: &[Weights],
    points: &[DVec3],
    triangles: &[[u32; 3]],
) -> Option<Worn> {
    let (low, high) = points
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(a, b), p| {
            (a.min(*p), b.max(*p))
        });
    let reach = REACH * (high - low).length();
    let around = around(points.len(), triangles);
    let pieces = pieces(&around);
    let (mut rows, touch) = on_body(body, weights, points, triangles, &pieces, reach);
    let sure: Vec<bool> = rows.iter().map(Option::is_some).collect();
    if !sure.contains(&true) {
        return None;
    }

    let touching = |piece: &Vec<u32>| piece.iter().any(|&i| sure[i as usize]);
    let hard = |piece: &Vec<u32>| {
        let (a, b) = piece
            .iter()
            .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(a, b), &i| {
                (a.min(points[i as usize]), b.max(points[i as usize]))
            });
        (b - a).length() < HARD * reach
    };
    fill(
        points, triangles, &around, &pieces, &touch, reach, &mut rows,
    );
    for piece in pieces.iter().filter(|p| touching(p) && hard(p)) {
        let all: Vec<(Weights, f64)> = piece
            .iter()
            .filter(|&&i| sure[i as usize])
            .map(|&i| (rows[i as usize].unwrap_or_default(), 1.0))
            .collect();
        let one = Weights::blend(&all);
        for &i in piece {
            rows[i as usize] = Some(one);
        }
    }

    // What touches no body hangs from the cloth that does.
    let mut settled = Solid {
        positions: points.to_vec(),
        ..Solid::default()
    };
    settled.triangles = triangles
        .iter()
        .copied()
        .filter(|t| t.iter().all(|&i| rows[i as usize].is_some()))
        .collect();
    let tree = tree::Tree::new(&settled);
    let nearest = |p: DVec3| -> Weights {
        match tree.nearest(p, f64::INFINITY) {
            Some((t, q, _)) => at(&settled, t, q, |i| rows[i as usize].unwrap_or_default()),
            None => {
                let near = (0..points.len())
                    .filter(|&i| rows[i].is_some())
                    .min_by(|&a, &b| {
                        let d = |i: usize| points[i].distance_squared(p);
                        d(a).total_cmp(&d(b))
                    });
                near.and_then(|i| rows[i]).unwrap_or_default()
            }
        }
    };
    let mut hanging = Vec::new();
    let mut hung = 0;
    for piece in pieces.iter().filter(|p| !touching(p)) {
        hung += 1;
        if hard(piece) {
            let middle = piece
                .iter()
                .fold(DVec3::ZERO, |sum, &i| sum + points[i as usize])
                / piece.len() as f64;
            let one = nearest(middle);
            hanging.extend(piece.iter().map(|&i| (i, one)));
        } else {
            hanging.extend(piece.iter().map(|&i| (i, nearest(points[i as usize]))));
        }
    }
    for (i, w) in hanging {
        rows[i as usize] = Some(w);
    }
    Some(Worn {
        weights: rows.into_iter().map(Option::unwrap_or_default).collect(),
        sure,
        hung,
    })
}

/// A triangle's corner values at its point `q`.
fn at(s: &Solid, t: u32, q: DVec3, of: impl Fn(u32) -> Weights) -> Weights {
    let share = shares(tree::tri(s, t), q);
    let corners = s.triangles[t as usize];
    Weights::blend(&[0, 1, 2].map(|k| (of(corners[k]), share[k])))
}

/// How much of each corner a point of a triangle is.
fn shares([a, b, c]: [DVec3; 3], q: DVec3) -> [f64; 3] {
    let n = (b - a).cross(c - a);
    let area = n.length_squared();
    if area > 0.0 {
        let u = (c - b).cross(q - b).dot(n) / area;
        let v = (a - c).cross(q - c).dot(n) / area;
        let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        return [u, v, (1.0 - u - v).max(0.0)];
    }
    let d = [a, b, c].map(|p| p.distance_squared(q));
    let k = (0..3).fold(0, |k, i| if d[i] < d[k] { i } else { k });
    [0, 1, 2].map(|i| if i == k { 1.0 } else { 0.0 })
}

/// The points that share an edge with each, ascending.
fn around(count: usize, triangles: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let mut around = vec![Vec::new(); count];
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a != b {
                around[a as usize].push(b);
                around[b as usize].push(a);
            }
        }
    }
    for a in &mut around {
        a.sort_unstable();
        a.dedup();
    }
    around
}

/// The connected pieces, each by its points.
fn pieces(around: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut met = vec![false; around.len()];
    let mut out = Vec::new();
    for first in 0..around.len() {
        if met[first] {
            continue;
        }
        met[first] = true;
        let mut piece = vec![first as u32];
        let mut next = 0;
        while let Some(&i) = piece.get(next) {
            next += 1;
            for &j in &around[i as usize] {
                if !met[j as usize] {
                    met[j as usize] = true;
                    piece.push(j);
                }
            }
        }
        out.push(piece);
    }
    out
}

/// Each point's normal, the triangles' by their areas.
fn normals(points: &[DVec3], triangles: &[[u32; 3]]) -> Vec<DVec3> {
    let mut out = vec![DVec3::ZERO; points.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let n = (b - a).cross(c - a);
        for &i in t {
            out[i as usize] += n;
        }
    }
    for n in &mut out {
        *n = n.normalize_or_zero();
    }
    out
}

/// The body's weights where the cloth surely lies on it, and whether it
/// touches it there.
fn on_body(
    body: &Solid,
    weights: &[Weights],
    points: &[DVec3],
    triangles: &[[u32; 3]],
    pieces: &[Vec<u32>],
    reach: f64,
) -> (Vec<Option<Weights>>, Vec<bool>) {
    let skin = normals(&body.positions, &body.triangles);
    let cloth = normals(points, triangles);
    let tree = tree::Tree::new(body);
    let met: Vec<Option<(Weights, f64, bool)>> = points
        .iter()
        .zip(&cloth)
        .map(|(&p, n)| {
            let (t, q, far) = tree.nearest(p, reach)?;
            let share = shares(tree::tri(body, t), q);
            let corners = body.triangles[t as usize];
            let way = (0..3).fold(DVec3::ZERO, |sum, k| {
                sum + skin[corners[k] as usize] * share[k]
            });
            let row = at(body, t, q, |i| weights[i as usize]);
            let known = row.weights[0] > 0.0;
            let touches = far.sqrt() < TOUCH * reach;
            known.then(|| (row, way.normalize_or_zero().dot(*n), touches))
        })
        .collect();
    let mut out = vec![None; points.len()];
    let mut touch = vec![false; points.len()];
    let mut crossed = Vec::new();
    for piece in pieces {
        // A piece may be wound inside out, as a lining of its own is.
        let count = |sign: f64| {
            let faces = |i: &&u32| met[**i as usize].is_some_and(|m| sign * m.1 >= FACING);
            piece.iter().filter(faces).count()
        };
        let sign = if count(-1.0) > count(1.0) { -1.0 } else { 1.0 };
        for &i in piece {
            let i = i as usize;
            let Some((row, facing, touches)) = met[i] else {
                continue;
            };
            let lies = sign * facing >= FACING || {
                // The inside of thick cloth faces the body it lies on, and so
                // does a sleeve's far side the chest; but that has the arm
                // behind it.
                sign * facing <= -FACING && {
                    let behind = points[i] - cloth[i] * (sign * 2.0 * reach);
                    tree.crossings(points[i], behind, &mut crossed);
                    crossed.is_empty()
                }
            };
            if lies {
                out[i] = Some(row);
                touch[i] = touches;
            }
        }
    }
    (out, touch)
}

/// Fills in the pieces that are sure somewhere: each bone's weight takes the
/// values that bend and stretch least between the sure ones.
fn fill(
    points: &[DVec3],
    triangles: &[[u32; 3]],
    around: &[Vec<u32>],
    pieces: &[Vec<u32>],
    touch: &[bool],
    reach: f64,
    rows: &mut [Option<Weights>],
) {
    let sure: Vec<bool> = rows.iter().map(Option::is_some).collect();
    // The first sure point of the piece each point to fill belongs to.
    let mut anchor = vec![u32::MAX; points.len()];
    let mut free = Vec::new();
    for piece in pieces {
        let Some(first) = piece.iter().copied().filter(|&i| sure[i as usize]).min() else {
            continue;
        };
        for &i in piece {
            anchor[i as usize] = first;
            if !sure[i as usize] {
                free.push(i);
            }
        }
    }
    if free.is_empty() {
        return;
    }
    free.sort_unstable();
    let energy = Energy::new(points, triangles, &sure, &free);

    // The filled points, and the sure ones near them that hang clear.
    let mut even: Vec<bool> = vec![false; points.len()];
    for &i in &free {
        even[i as usize] = true;
    }
    for &seed in &free {
        let mut open = vec![seed];
        while let Some(i) = open.pop() {
            for &j in &around[i as usize] {
                let near = points[seed as usize].distance(points[j as usize]) < reach;
                if !even[j as usize] && near {
                    even[j as usize] = true;
                    open.push(j);
                }
            }
        }
    }
    let changed: Vec<usize> = (0..points.len())
        .filter(|&i| even[i] && !touch[i])
        .collect();

    let bones: BTreeSet<u32> = rows
        .iter()
        .flatten()
        .flat_map(|w| w.pairs().map(|p| p.0))
        .collect();
    let mut made: Vec<Vec<(u32, f64)>> = vec![Vec::new(); changed.len()];
    for bone in bones {
        let mut values: Vec<f64> = rows
            .iter()
            .map(|row| {
                let own = row.iter().flat_map(|w| w.pairs()).find(|p| p.0 == bone);
                own.map_or(0.0, |p| p.1)
            })
            .collect();
        energy.fill(&mut values, &anchor);
        for _ in 0..PASSES {
            for &i in &changed {
                let sum: f64 = around[i].iter().map(|&j| values[j as usize]).sum();
                values[i] += (sum / around[i].len() as f64 - values[i]) * EVEN;
            }
        }
        for (row, &i) in made.iter_mut().zip(&changed) {
            if values[i] > 0.0 {
                row.push((bone, values[i]));
            }
        }
    }
    for (row, &i) in made.into_iter().zip(&changed) {
        rows[i] = Some(Weights::from_raw(row));
    }
}

/// `K + K M^-1 K` over the points to fill, with `K` the cotangent Laplacian
/// (its diagonal positive) and `M` the points' areas.
struct Energy<'a> {
    free: &'a [u32],
    /// Per point to fill, what the sure points pull it with.
    held: Vec<Row>,
    factor: Option<Cholesky>,
}

impl<'a> Energy<'a> {
    fn new(points: &[DVec3], triangles: &[[u32; 3]], sure: &[bool], free: &'a [u32]) -> Self {
        let mut pull: BTreeMap<[u32; 2], f64> = BTreeMap::new();
        let mut area = vec![0.0; points.len()];
        for t in triangles {
            if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
                continue;
            }
            let p = t.map(|i| points[i as usize]);
            let longest = [0, 1, 2]
                .map(|k| p[k].distance_squared(p[(k + 1) % 3]))
                .into_iter()
                .fold(0.0, f64::max);
            let double = (p[1] - p[0]).cross(p[2] - p[0]).length();
            let least = double.max(1e-6 * longest);
            for k in 0..3 {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                let cot = (p[i] - p[k]).dot(p[j] - p[k]) / least;
                *pull.entry([t[i].min(t[j]), t[i].max(t[j])]).or_default() +=
                    if cot.is_finite() { cot } else { 0.0 };
                area[t[k] as usize] += double / 6.0;
            }
        }
        let mean = area.iter().sum::<f64>() / area.len() as f64;
        for a in &mut area {
            *a = a.max(1e-3 * mean).max(1e-12);
        }
        let mut stiff = vec![Row::new(); points.len()];
        for (&[a, b], &w) in &pull {
            let w = w.clamp(PULL[0], PULL[1]);
            for (i, j) in [(a, b), (b, a)] {
                stiff[i as usize].insert(j, -w);
                *stiff[i as usize].entry(i).or_default() += w;
            }
        }
        let bends: Vec<bool> = stiff
            .iter()
            .map(|row| row.keys().filter(|&&j| !sure[j as usize]).count() <= FAN)
            .collect();
        let mut place = vec![0u32; points.len()];
        for (new, &old) in free.iter().enumerate() {
            place[old as usize] = new as u32;
        }
        let spots: Vec<DVec3> = free.iter().map(|&i| points[i as usize]).collect();
        // Stretching alone is always solvable; bending can lose every digit
        // on cloth of slivers.
        let mut best = (Vec::new(), None);
        for bending in [true, false] {
            let mut lower = vec![Row::new(); free.len()];
            let mut held = vec![Row::new(); free.len()];
            for (row, &i) in free.iter().enumerate() {
                let mut add = |j: u32, v: f64| {
                    if sure[j as usize] {
                        *held[row].entry(j).or_default() -= v;
                    } else if j <= i {
                        *lower[row].entry(place[j as usize]).or_default() += v;
                    }
                };
                for (&k, &v) in &stiff[i as usize] {
                    add(k, v);
                    if bending && bends[k as usize] {
                        for (&j, &w) in &stiff[k as usize] {
                            add(j, v * w / area[k as usize]);
                        }
                    }
                }
            }
            let factor = Cholesky::factor(&lower, &spots);
            let solved = factor.is_some();
            best = (held, factor);
            if solved {
                break;
            }
        }
        Energy {
            free,
            held: best.0,
            factor: best.1,
        }
    }

    /// Gives the points to fill their values. Solved as differences from a
    /// sure point's, so what is the same everywhere stays exactly so.
    fn fill(&self, values: &mut [f64], anchor: &[u32]) {
        let base: Vec<f64> = self
            .free
            .iter()
            .map(|&i| values[anchor[i as usize] as usize])
            .collect();
        let pulls: Vec<f64> = self
            .held
            .iter()
            .zip(&base)
            .map(|(row, b)| row.iter().map(|(&j, q)| q * (values[j as usize] - b)).sum())
            .collect();
        let off = match &self.factor {
            Some(f) => f.solve(&pulls),
            None => vec![0.0; base.len()],
        };
        for ((&i, b), x) in self.free.iter().zip(base).zip(off) {
            values[i as usize] = b + x;
        }
    }
}
