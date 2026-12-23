//! The skin a coat grows from as a contact: its guides lie on it, whatever
//! contacts a game gives for the body under it.

use super::grow::Root;
use glam::Vec3;
use std::collections::HashMap;

/// How far a guide is kept off the skin (m): the hair under it, and as much as
/// the straight line between two of its nodes dips over a head.
const LIFT: f32 = 0.0015;

/// The most triangles a node crosses in one substep.
const REACH: usize = 12;

const NONE: u32 = u32::MAX;

/// Where a node lies over the skin in a substep.
#[derive(Clone, Copy, Debug, Default)]
struct Over {
    at: Vec3,
    /// Zero where it lies past the skin's edge.
    out: Vec3,
    /// How far the skin there went in the substep.
    carried: Vec3,
}

#[derive(Clone, Debug)]
pub(super) struct Skin {
    corners: Vec<[u32; 3]>,
    /// The triangle across each edge, from a corner to the next; [`NONE`] at
    /// the skin's own edge.
    beside: Vec<[u32; 3]>,
    /// The triangle each guide grows from.
    roots: Vec<u32>,
    /// The triangle nearest each node.
    under: Vec<u32>,
    over: Vec<Over>,
    /// Where the vertices are at the end of the substep and were at its start.
    now: Vec<Vec3>,
    before: Vec<Vec3>,
    normals: Vec<Vec3>,
}

impl Skin {
    pub fn new(indices: &[u32], surface: &[Vec3], roots: &[Root], stride: usize) -> Skin {
        let corners = indices.as_chunks().0.to_vec();
        // Vertices split by a seam are one.
        let mut first = HashMap::new();
        let whole: Vec<u32> = (surface.iter().enumerate())
            .map(|(i, p)| *first.entry(p.to_array().map(f32::to_bits)).or_insert(i as u32))
            .collect();
        let mut edges = HashMap::new();
        for (t, c) in corners.iter().enumerate() {
            for k in 0..3 {
                let [a, b] = [c[k], c[(k + 1) % 3]].map(|i: u32| whole[i as usize]);
                edges.insert((a, b), t as u32);
            }
        }
        let beside = (corners.iter())
            .map(|c: &[u32; 3]| {
                std::array::from_fn(|k| {
                    let [a, b] = [c[k], c[(k + 1) % 3]].map(|i| whole[i as usize]);
                    edges.get(&(b, a)).copied().unwrap_or(NONE)
                })
            })
            .collect();
        let at: HashMap<_, _> = (corners.iter().enumerate())
            .map(|(t, c)| (*c, t as u32))
            .collect();
        let roots: Vec<_> = roots.iter().map(|r| at[&r.corners]).collect();
        Skin {
            under: roots.iter().flat_map(|&t| vec![t; stride]).collect(),
            over: vec![Over::default(); roots.len() * stride],
            corners,
            beside,
            roots,
            now: surface.to_vec(),
            before: surface.to_vec(),
            normals: vec![Vec3::ZERO; surface.len()],
        }
    }

    /// Starts again on `surface`, from the roots.
    pub fn reset(&mut self, surface: &[Vec3]) {
        self.now.copy_from_slice(surface);
        let stride = self.under.len() / self.roots.len().max(1);
        for (under, root) in self.under.chunks_exact_mut(stride).zip(&self.roots) {
            under.fill(*root);
        }
    }

    /// Where the vertices were left, for what moves the coat's space.
    pub fn vertices(&mut self) -> &mut [Vec3] {
        &mut self.now
    }

    /// Goes `share` of what is left of the way to `surface` and finds what each
    /// of the `guides`' nodes lies over there.
    pub fn follow(&mut self, surface: &[Vec3], share: f32, guides: &[Vec3]) {
        std::mem::swap(&mut self.now, &mut self.before);
        for ((now, was), to) in self.now.iter_mut().zip(&self.before).zip(surface) {
            *now = was.lerp(*to, share);
        }
        self.normals.fill(Vec3::ZERO);
        for c in &self.corners {
            let [a, b, d] = c.map(|i| self.now[i as usize]);
            let normal = (b - a).cross(d - a);
            for i in c {
                self.normals[*i as usize] += normal;
            }
        }
        let stride = self.under.len() / self.roots.len().max(1);
        for (g, guide) in guides.chunks_exact(stride).enumerate() {
            let mut last = self.roots[g];
            for (j, p) in guide.iter().enumerate().skip(1) {
                let i = g * stride + j;
                // From where it lay, or from under the node before it.
                let own = self.nearest(self.under[i], *p);
                let start = if self.nearest(last, *p).1 < own.1 {
                    last
                } else {
                    self.under[i]
                };
                (last, self.over[i]) = self.find(start, *p);
                self.under[i] = last;
            }
        }
    }

    /// The point of triangle `t` nearest `p`, by its corners' weights, and the
    /// square of how far it is.
    fn nearest(&self, t: u32, p: Vec3) -> (Vec3, f32) {
        let [a, b, c] = self.corners[t as usize].map(|i| self.now[i as usize]);
        let w = on_triangle(p, a, b, c);
        (w, p.distance_squared(a * w.x + b * w.y + c * w.z))
    }

    /// Walks from triangle `t` to the one nearest `p`.
    fn find(&self, mut t: u32, p: Vec3) -> (u32, Over) {
        let (mut w, mut far) = self.nearest(t, p);
        let mut past = false;
        for _ in 0..REACH {
            past = false;
            let mut next = None;
            for k in 0..3 {
                // It lies on the edge across from a corner of no weight.
                if w[(k + 2) % 3] > 0.0 {
                    continue;
                }
                let beside = self.beside[t as usize][k];
                if beside == NONE {
                    past = true;
                    continue;
                }
                let (w, d) = self.nearest(beside, p);
                if d < far * (1.0 - 1e-5) {
                    (next, far) = (Some((beside, w)), d);
                }
            }
            match next {
                Some(found) => (t, w) = found,
                None => break,
            }
        }
        if past {
            return (t, Over::default());
        }
        let mix = |of: &[Vec3]| {
            let [a, b, c] = self.corners[t as usize].map(|i| of[i as usize]);
            a * w.x + b * w.y + c * w.z
        };
        let at = mix(&self.now);
        let over = Over {
            at,
            out: mix(&self.normals).normalize_or_zero(),
            carried: at - mix(&self.before),
        };
        (t, over)
    }

    /// How far node `i` at `p`, `passed` along its guide in a coat of `size`
    /// metres a unit, must go to lie on the skin, and how far the skin went
    /// under it.
    pub fn push(&self, i: usize, p: Vec3, passed: f32, size: f32) -> Option<(Vec3, Vec3)> {
        let over = &self.over[i];
        let lift = (LIFT / size).min(0.3 * passed);
        let deep = lift - (p - over.at).dot(over.out);
        (over.out != Vec3::ZERO && deep > 0.0).then(|| (over.out * deep, over.carried))
    }
}

/// The weights of a triangle's corners at its point nearest `p` (Ericson,
/// "Real-Time Collision Detection", 5.1.5).
fn on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac) = (b - a, c - a);
    let (d1, d2) = (ab.dot(p - a), ac.dot(p - a));
    if d1 <= 0.0 && d2 <= 0.0 {
        return Vec3::X;
    }
    let (d3, d4) = (ab.dot(p - b), ac.dot(p - b));
    if d3 >= 0.0 && d4 <= d3 {
        return Vec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Vec3::new(1.0 - v, v, 0.0);
    }
    let (d5, d6) = (ab.dot(p - c), ac.dot(p - c));
    if d6 >= 0.0 && d5 <= d6 {
        return Vec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Vec3::new(1.0 - w, 0.0, w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Vec3::new(0.0, 1.0 - w, w);
    }
    let whole = va + vb + vc;
    Vec3::new(va / whole, vb / whole, vc / whole)
}
