//! The skin a coat grows from as a contact: its guides lie on it, whatever
//! contacts a game gives for the body under it.

use super::grow::Root;
use super::solve::LANE;
use glam::Vec3;
use std::collections::HashMap;
use std::mem::take;

/// How far a guide is kept off the skin (m): the hair under it, and as much as
/// the straight line between two of its nodes dips over a head.
const LIFT: f32 = 0.0015;

/// The most triangles a node crosses in one substep: more than a fast one
/// does, and what one that comes back from afar may need.
const REACH: usize = 64;

/// How far off the skin a node need not know where it lies (m): more than it
/// goes in a substep once it is found.
const AWAY: f32 = 0.01;

/// Where a node lies over the skin in a substep.
#[derive(Clone, Copy, Debug, Default)]
struct Over {
    /// [`LIFT`] off the skin.
    at: Vec3,
    /// Zero where it lies well off the skin.
    out: Vec3,
    /// Whether it lies past the skin's edge, over which it hangs free.
    past: bool,
    /// How far the skin there went in the substep.
    carried: Vec3,
}

/// Guides that pass through skin theirs is not joined to: how many, and of the
/// first its number, its root's triangle and how far that is from there (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Apart {
    pub guides: usize,
    pub guide: usize,
    pub triangle: u32,
    pub gap: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Skin {
    corners: Vec<[u32; 3]>,
    /// Its corners, with vertices that a seam splits as one.
    whole: Vec<[u32; 3]>,
    /// The triangles around each such vertex.
    around: Vec<Vec<u32>>,
    /// Which of them lie on the skin's own edge.
    rim: Vec<bool>,
    /// The triangle each guide grows from.
    roots: Vec<u32>,
    /// The triangle nearest each node.
    under: Vec<u32>,
    over: Vec<Over>,
    /// How far off the skin each node is at least, and where it was then.
    clear: Vec<f32>,
    seen: Vec<Vec3>,
    /// Where the vertices are at the end of the substep and were at its start.
    now: Vec<Vec3>,
    before: Vec<Vec3>,
    normals: Vec<Vec3>,
}

impl Skin {
    pub fn new(indices: &[u32], surface: &[Vec3], roots: &[Root], stride: usize) -> Skin {
        let corners = indices.as_chunks().0.to_vec();
        let mut first = HashMap::new();
        let one: Vec<u32> = (surface.iter().enumerate())
            .map(|(i, p)| {
                *first
                    // Adding zero makes a negative one positive.
                    .entry(p.to_array().map(|x| (x + 0.0).to_bits()))
                    .or_insert(i as u32)
            })
            .collect();
        let whole: Vec<_> = (corners.iter())
            .map(|c: &[u32; 3]| c.map(|i| one[i as usize]))
            .collect();
        let mut around = vec![vec![]; surface.len()];
        let mut edges = HashMap::new();
        for (t, &[a, b, c]) in whole.iter().enumerate() {
            // A triangle at the pole of a sphere may have no area.
            if a == b || b == c || c == a {
                continue;
            }
            for (a, b) in [(a, b), (b, c), (c, a)] {
                around[a as usize].push(t as u32);
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let mut rim = vec![false; surface.len()];
        for ((a, b), _) in edges.into_iter().filter(|(_, sides)| *sides == 1) {
            (rim[a as usize], rim[b as usize]) = (true, true);
        }
        let at: HashMap<_, _> = (corners.iter().enumerate())
            .map(|(t, c)| (*c, t as u32))
            .collect();
        let roots: Vec<_> = roots.iter().map(|r| at[&r.corners]).collect();
        Skin {
            under: roots.iter().flat_map(|&t| vec![t; stride]).collect(),
            over: vec![Over::default(); roots.len() * stride],
            clear: vec![0.0; roots.len() * stride],
            seen: vec![Vec3::ZERO; roots.len() * stride],
            corners,
            whole,
            around,
            rim,
            roots,
            now: surface.to_vec(),
            before: surface.to_vec(),
            normals: vec![Vec3::ZERO; surface.len()],
        }
    }

    /// Starts again on `surface`, from the roots.
    pub fn reset(&mut self, surface: &[Vec3]) {
        self.now.copy_from_slice(surface);
        self.clear.fill(0.0);
        let stride = self.under.len() / self.roots.len().max(1);
        for (under, root) in self.under.chunks_exact_mut(stride).zip(&self.roots) {
            under.fill(*root);
        }
    }

    /// The guides that reach a larger piece of the skin than theirs, which no
    /// triangle joins to it: they never lie on it. `guide` tells where each is
    /// rooted and how long it is.
    pub fn apart(&self, guide: impl Fn(usize) -> (Vec3, f32)) -> Option<Apart> {
        const NONE: u32 = u32::MAX;
        let mut piece = vec![NONE; self.now.len()];
        let mut sizes: Vec<usize> = vec![];
        let mut next = vec![];
        for start in self.whole.iter().map(|c| c[0]) {
            if piece[start as usize] != NONE {
                continue;
            }
            piece[start as usize] = sizes.len() as u32;
            next.push(start);
            let mut size = 0;
            while let Some(v) = next.pop() {
                size += 1;
                for c in self.around[v as usize]
                    .iter()
                    .flat_map(|t| self.whole[*t as usize])
                {
                    if piece[c as usize] == NONE {
                        piece[c as usize] = sizes.len() as u32;
                        next.push(c);
                    }
                }
            }
            sizes.push(size);
        }
        let mut found: Option<Apart> = None;
        for (i, &triangle) in self.roots.iter().enumerate() {
            let own = sizes[piece[self.whole[triangle as usize][0] as usize] as usize];
            if sizes.iter().all(|size| *size <= own) {
                continue;
            }
            let (root, reach) = guide(i);
            let gap = (piece.iter().zip(&self.now))
                .filter(|(p, _)| **p != NONE && sizes[**p as usize] > own)
                .fold(f32::MAX, |gap, (_, at)| gap.min(at.distance_squared(root)))
                .sqrt();
            if gap < reach {
                let first = Apart {
                    guides: 0,
                    guide: i,
                    triangle,
                    gap,
                };
                found.get_or_insert(first).guides += 1;
            }
        }
        found
    }

    /// What it remembers of the coat's space, for what moves that.
    pub fn points(&mut self) -> impl Iterator<Item = &mut Vec3> {
        self.now.iter_mut().chain(&mut self.seen)
    }

    /// Goes on to `surface` at once, the guides' nodes with it by `moved`, as
    /// near the skin as they were.
    pub fn jump(&mut self, surface: &[Vec3], moved: impl Fn(usize, Vec3) -> Vec3) {
        self.now.copy_from_slice(surface);
        for (i, p) in self.seen.iter_mut().enumerate() {
            *p = moved(i, *p);
        }
    }

    /// Goes `share` of what is left of the way to `surface` and finds what each
    /// of the `guides`' nodes lies over there, in a coat of `size` metres a unit.
    pub fn follow(&mut self, surface: &[Vec3], share: f32, guides: &[Vec3], size: f32) {
        std::mem::swap(&mut self.now, &mut self.before);
        let mut went = 0f32;
        for ((now, was), to) in self.now.iter_mut().zip(&self.before).zip(surface) {
            *now = was.lerp(*to, share);
            went = went.max(now.distance_squared(*was));
        }
        let went = went.sqrt();
        self.normals.fill(Vec3::ZERO);
        for c in &self.corners {
            let [a, b, d] = c.map(|i| self.now[i as usize]);
            let normal = (b - a).cross(d - a);
            for i in c {
                self.normals[*i as usize] += normal;
            }
        }
        let stride = self.under.len() / self.roots.len().max(1);
        let (mut under, mut over) = (take(&mut self.under), take(&mut self.over));
        let (mut clear, mut seen) = (take(&mut self.clear), take(&mut self.seen));
        let nodes = LANE * stride;
        let kept = (under.chunks_mut(nodes).zip(over.chunks_mut(nodes)))
            .zip(clear.chunks_mut(nodes).zip(seen.chunks_mut(nodes)));
        let mut lanes: Vec<_> = kept.enumerate().collect();
        let skin = &*self;
        og_lanes::for_each_mut(
            og_lanes::Site::Groom,
            &mut lanes,
            1,
            |(lane, ((under, over), (clear, seen)))| {
                let first = *lane * LANE;
                let guides = guides[first * stride..].chunks_exact(stride);
                for (g, guide) in guides.take(LANE).enumerate() {
                    let mut last = skin.roots[first + g];
                    let mut passed = 0.0;
                    for (j, p) in guide.iter().enumerate().skip(1) {
                        let i = g * stride + j;
                        passed += p.distance(guide[j - 1]);
                        clear[i] -= went + p.distance(seen[i]);
                        seen[i] = *p;
                        if clear[i] > AWAY / size {
                            over[i].out = Vec3::ZERO;
                            last = under[i];
                            continue;
                        }
                        // From where it lay, or from under the node before it.
                        let lift = (LIFT / size).min(0.3 * passed);
                        let from = [under[i], last].map(|t| (t, skin.nearest(t, *p)));
                        let from = from[usize::from(from[1].1.1 < from[0].1.1)];
                        (last, clear[i], over[i]) = skin.find(from, *p, lift);
                        under[i] = last;
                    }
                }
            },
        );
        (self.under, self.over) = (under, over);
        (self.clear, self.seen) = (clear, seen);
    }

    /// The point of triangle `t` nearest `p`, by its corners' weights, and the
    /// square of how far it is.
    fn nearest(&self, t: u32, p: Vec3) -> (Vec3, f32) {
        let [a, b, c] = self.corners[t as usize].map(|i| self.now[i as usize]);
        let w = on_triangle(p, a, b, c);
        (w, p.distance_squared(a * w.x + b * w.y + c * w.z))
    }

    /// Walks from a triangle and [`Skin::nearest`] of it to the one nearest `p`:
    /// it, how far it is, and what lies `lift` over it.
    fn find(&self, from: (u32, (Vec3, f32)), p: Vec3, lift: f32) -> (u32, f32, Over) {
        let (mut t, (mut w, mut far)) = from;
        let mut past = false;
        for _ in 0..REACH {
            past = false;
            // It lies on the edge or the corner of these.
            let on = || (self.whole[t as usize].iter().zip(w.to_array())).filter(|(_, w)| *w > 0.0);
            let Some((&corner, _)) = on().next().filter(|_| on().count() < 3) else {
                break;
            };
            let beside = || {
                self.around[corner as usize]
                    .iter()
                    .filter(|&&n| n != t && on().all(|(v, _)| self.whole[n as usize].contains(v)))
            };
            past = if on().count() == 1 {
                self.rim[corner as usize]
            } else {
                beside().next().is_none()
            };
            let mut next = None;
            for &n in beside() {
                let (w, d) = self.nearest(n, p);
                if d < far * (1.0 - 1e-5) {
                    (next, far) = (Some((n, w)), d);
                }
            }
            match next {
                Some(found) => (t, w) = found,
                None => break,
            }
        }
        let mix = |of: &[Vec3]| {
            let [a, b, c] = self.corners[t as usize].map(|i| of[i as usize]);
            a * w.x + b * w.y + c * w.z
        };
        let at = mix(&self.now);
        let out = mix(&self.normals).normalize_or_zero();
        let over = Over {
            at: at + out * lift,
            out,
            past,
            carried: at - mix(&self.before),
        };
        (t, far.sqrt(), over)
    }

    /// The way out of the skin under node `i` (zero well off it), and how far
    /// `p` is past where hair lies on it: past the skin's edge, where nothing
    /// tells how the body goes on, no less than none.
    pub fn over(&self, i: usize, p: Vec3) -> (Vec3, f32) {
        let over = &self.over[i];
        let off = (p - over.at).dot(over.out);
        (over.out, if over.past { off.max(0.0) } else { off })
    }

    /// How far node `i` at `p` must go to lie on the skin, and how far the skin
    /// went under it.
    pub fn push(&self, i: usize, p: Vec3) -> Option<(Vec3, Vec3)> {
        let (out, off) = self.over(i, p);
        (off < 0.0).then(|| (out * -off, self.over[i].carried))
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

#[cfg(test)]
pub(super) mod tests {
    use super::Vec3;
    use crate::Scalp;

    /// The upper half of a sphere about the origin, `around` by `down`
    /// quads. Its two ends meet at a seam, whose vertices are double.
    pub fn dome(radius: f32, around: u32, down: u32) -> Scalp {
        let on = |i: u32, j: u32| {
            let turn = std::f32::consts::TAU * (i % around) as f32 / around as f32;
            let tilt = std::f32::consts::FRAC_PI_2 * j as f32 / down as f32;
            Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin()) * radius
        };
        let row = around + 1;
        Scalp {
            positions: (0..=down)
                .flat_map(|j| (0..row).map(move |i| (i, j)))
                .map(|(i, j)| on(i, j))
                .collect(),
            indices: (0..down)
                .flat_map(|j| (0..around).map(move |i| (j * row + i, (j + 1) * row + i)))
                .flat_map(|(a, b)| [a, a + 1, b + 1, a, b + 1, b])
                .collect(),
            colors: vec![],
        }
    }
}
