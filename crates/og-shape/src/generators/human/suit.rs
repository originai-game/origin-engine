//! The layer a person wears next to the skin: the body's own surface below
//! the neckline, smoothed as cloth lies over it and lifted clear.
use super::bend::Shape;
use super::{Cut, Model, Shaped};
use crate::generators::vertex_normals;
use glam::DVec3;
use og_core::math::double::{atan2, cos};
use std::collections::{BTreeMap, BTreeSet};

/// The cloth's outer face off the skin, and its turned edge's depth.
pub(super) const LIFT: f64 = 0.0022;
const HEM: f64 = 0.0012;
/// Skin this far under the neckline is never seen.
const TUCK: f64 = 0.012;
/// How far up from a limb's hem the cloth bends as the skin under it.
const HOLD: f64 = 0.06;

pub(super) struct Suit {
    pub positions: Vec<DVec3>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub faces: Vec<[u32; 3]>,
    /// Per vertex of the model: whether skin there is under the cloth.
    pub covered: Vec<bool>,
    /// Per vertex: whether it is a hand's or a limb's past its hem.
    pub bare: Vec<bool>,
    /// The vertices of the neckline's edge.
    pub neckline: Vec<usize>,
    /// The vertices of every edge. The last of the suit's are their copies
    /// in this order, once as the turned edge's outer side, once its inner.
    rim: Vec<usize>,
    /// The vertices by a limb's hem: the skin's vertex each slid towards,
    /// how far, and how much of the skin's own bend it takes.
    held: Vec<(usize, usize, f64, f64)>,
}

fn edges(t: &[u32; 3]) -> [(u32, u32); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}

fn sorted((a, b): (u32, u32)) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// The neckline's distance from the neck's root at `angle` from the front,
/// before it is scaled to the person: lowest at the throat.
fn curve(angle: f64) -> f64 {
    0.089 + 0.0285 * cos(angle)
}

/// How far past each vertex the cloth of a limb goes on, along the limb;
/// infinite where no hem is.
fn hems(m: &Model, s: &Shaped, cut: Cut) -> Vec<f64> {
    let mut out = vec![f64::INFINITY; s.positions.len()];
    for (share, joints) in [
        (cut.sleeves, ["arm", "elbow", "hand"]),
        (cut.legs, ["leg", "knee", "foot"]),
    ] {
        if share >= 1.0 {
            continue;
        }
        for side in ["left", "right"] {
            let [top, bend, end] = joints.map(|j| m.joint(&format!("{side}_{j}")));
            let [a, b, c] = [top, bend, end].map(|j| s.bones[j].head);
            let (upper, lower) = (b - a, c - b);
            let reach = share * (upper.length() + lower.length());
            for (i, d) in out.iter_mut().enumerate() {
                if !m.under(m.rig_controls[m.bones[i][0] as usize], top) {
                    continue;
                }
                let p = s.positions[i];
                let mut down = (p - a).dot(upper.normalize());
                if down > upper.length() {
                    down = upper.length() + (p - b).dot(lower.normalize()).max(0.0);
                }
                *d = reach - down;
            }
        }
    }
    out
}

pub(super) fn suit(m: &Model, s: &Shaped, cut: Cut) -> Suit {
    let v = &s.positions;
    let mask = |n: &str| m.groups.mask(n);
    let all = |t: &[u32; 3], g: u64| t.iter().all(|&i| m.groups.bits[i as usize] & g != 0);
    let (skin, head) = (mask("skin"), mask("head"));
    let hands = mask("left_hand") | mask("right_hand");
    let hand = |t: &[u32; 3]| all(t, mask("left_hand")) || all(t, mask("right_hand"));
    let body: Vec<[u32; 3]> = m
        .triangles
        .iter()
        .filter(|t| all(t, skin) && !hand(t))
        .copied()
        .collect();
    // The neckline: one smooth curve round the neck, inside the border of the
    // model's head patch at its nearest.
    let middle = s.bones[m.joint("neck")].head + DVec3::Y * 0.05;
    // Up the neck only the way out counts, so the curve is a cylinder there.
    let polar = |p: DVec3| {
        let o = p - middle;
        (atan2(o.x, o.z), DVec3::new(o.x, o.y.min(0.0), o.z).length())
    };
    let (upper, lower): (Vec<_>, Vec<_>) = body.iter().partition(|t| all(t, head));
    let ring =
        |t: &[[u32; 3]]| -> BTreeSet<(u32, u32)> { t.iter().flat_map(edges).map(sorted).collect() };
    let scale = ring(&upper)
        .intersection(&ring(&lower))
        .flat_map(|e| [e.0, e.1])
        .map(|i| {
            let (a, r) = polar(v[i as usize]);
            r / curve(a)
        })
        .fold(f64::INFINITY, f64::min)
        * 0.97;
    let mut past: Vec<f64> = v
        .iter()
        .zip(&m.groups.bits)
        .map(|(p, g)| {
            let (a, r) = polar(*p);
            let d = r - scale * curve(a);
            if g & head == 0 { d.max(0.001) } else { d }
        })
        .collect();
    let limbs = hems(m, s, cut);
    for (d, limb) in past.iter_mut().zip(&limbs) {
        *d = d.min(*limb);
    }
    let links = ring(&body);
    // A chin or an ear is as far out as a shoulder: only what the body
    // reaches without crossing the curve is under the cloth.
    let mut reached: Vec<bool> = m.groups.bits.iter().map(|g| g & head == 0).collect();
    loop {
        let before = reached.iter().filter(|r| **r).count();
        for &(a, b) in &links {
            let (a, b) = (a as usize, b as usize);
            if (reached[a] && past[b] > 0.0) || (reached[b] && past[a] > 0.0) {
                (reached[a], reached[b]) = (true, true);
            }
        }
        if reached.iter().filter(|r| **r).count() == before {
            break;
        }
    }
    for (d, r) in past.iter_mut().zip(&reached) {
        if !r {
            *d = -d.abs();
        }
    }
    // Vertices beside the curve slide along an edge onto it, the nearest end
    // of each crossed edge, by the shortest way.
    let mut slid: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
    for (a, b) in links {
        let (da, db) = (past[a as usize], past[b as usize]);
        if (da > 0.0) == (db > 0.0) {
            continue;
        }
        let t = da / (da - db);
        let (near, far, t) = if t < 0.5 { (a, b, t) } else { (b, a, 1.0 - t) };
        let held = slid.entry(near).or_insert((far, t));
        if t < held.1 {
            *held = (far, t);
        }
    }
    let mut on_skin = v.clone();
    let mut signed = past.clone();
    let mut joints = s.joints.clone();
    let mut weights = s.weights.clone();
    for (&i, &(to, t)) in &slid {
        let (i, to) = (i as usize, to as usize);
        on_skin[i] = v[i] + (v[to] - v[i]) * t;
        signed[i] = 0.0;
        (joints[i], weights[i]) = blend(s, i, to, t);
    }
    let faces: Vec<[u32; 3]> = body
        .iter()
        .filter(|t| {
            let d = t.map(|i| signed[i as usize]);
            if d.iter().any(|d| *d < 0.0) {
                return false;
            }
            if t.iter().any(|&i| limbs[i as usize].is_finite()) {
                return d.iter().any(|d| *d > 0.0);
            }
            // A face with every corner on the curve may lie on either side.
            let (a, r) = polar(t.iter().map(|&i| on_skin[i as usize]).sum::<DVec3>() / 3.0);
            d.iter().any(|d| *d > 0.0) || r >= scale * curve(a)
        })
        .copied()
        .collect();
    let mut uses: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for e in faces.iter().flat_map(edges).map(sorted) {
        *uses.entry(e).or_default() += 1;
    }
    let mut near: Vec<Vec<u32>> = vec![Vec::new(); v.len()];
    let mut fixed = vec![false; v.len()];
    for (&(a, b), &n) in &uses {
        near[a as usize].push(b);
        near[b as usize].push(a);
        if n == 1 {
            fixed[a as usize] = true;
            fixed[b as usize] = true;
        }
    }
    let feet = ["left_foot", "right_foot"].map(|n| m.joint(n));
    let free: Vec<usize> = (0..v.len())
        .filter(|&i| {
            let joint = m.rig_controls[m.bones[i][0] as usize];
            !near[i].is_empty() && !fixed[i] && !feet.iter().any(|&f| m.under(joint, f))
        })
        .collect();
    // Taubin's two passes smooth without shrinking.
    let mut cloth = on_skin.clone();
    for _ in 0..30 {
        for pull in [0.5, -0.47] {
            let moved: Vec<DVec3> = free
                .iter()
                .map(|&i| {
                    let mean = near[i].iter().map(|&k| cloth[k as usize]).sum::<DVec3>()
                        / near[i].len() as f64;
                    (mean - cloth[i]) * pull
                })
                .collect();
            for (&i, d) in free.iter().zip(moved) {
                cloth[i] += d;
            }
        }
    }
    // By the neckline the cloth follows the skin it lies on; smoothed there
    // it would sink under it.
    for i in 0..v.len() {
        if signed[i].abs() < 0.5 {
            let w = (signed[i] / 0.03).clamp(0.0, 1.0);
            let w = w * w * (3.0 - 2.0 * w);
            cloth[i] = on_skin[i] + (cloth[i] - on_skin[i]) * w;
        }
    }
    let out = vertex_normals(&cloth, faces.as_flattened());
    for ((p, n), k) in cloth.iter_mut().zip(&out).zip(&near) {
        if !k.is_empty() {
            *p += *n * LIFT;
        }
    }
    let mut suit = Suit {
        positions: cloth,
        joints,
        weights,
        covered: past.iter().map(|d| *d > TUCK).collect(),
        bare: (limbs.iter().zip(&m.groups.bits))
            .map(|(d, g)| *d <= TUCK || g & hands != 0)
            .collect(),
        faces,
        neckline: Vec::new(),
        rim: Vec::new(),
        held: (0..v.len())
            .filter(|&i| limbs[i].is_finite() && (0.0..HOLD).contains(&signed[i]))
            .map(|i| {
                let (to, t) = slid.get(&(i as u32)).copied().unwrap_or((i as u32, 0.0));
                let w = 1.0 - signed[i] / HOLD;
                (i, to as usize, t, w * w * (3.0 - 2.0 * w))
            })
            .collect(),
    };
    suit.hem(&signed, &on_skin, &out);
    let round_neck = |i: &&usize| limbs[**i].is_infinite();
    suit.neckline = suit.rim.iter().filter(round_neck).copied().collect();
    suit
}

/// Vertex `i`'s bones where it slid the share `t` of the way to `to`.
fn blend(s: &Shaped, i: usize, to: usize, t: f64) -> ([u16; 4], [f32; 4]) {
    let mut sum: BTreeMap<u16, f64> = BTreeMap::new();
    for (k, share) in [(i, 1.0 - t), (to, t)] {
        for (j, w) in s.joints[k].iter().zip(s.weights[k]) {
            *sum.entry(*j).or_default() += f64::from(w) * share;
        }
    }
    heaviest(&sum)
}

/// The four largest shares, heaviest first, summing to 1.
pub(super) fn heaviest(sum: &BTreeMap<u16, f64>) -> ([u16; 4], [f32; 4]) {
    let mut most: Vec<(u16, f64)> = sum.iter().map(|(j, w)| (*j, *w)).collect();
    most.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    most.resize(4, (0, 0.0));
    let all: f64 = most.iter().map(|m| m.1).sum();
    (
        core::array::from_fn(|k| most[k].0),
        core::array::from_fn(|k| (most[k].1 / all) as f32),
    )
}

impl Suit {
    /// Bends the hems of the limbs with the skin, whose same shape is
    /// `skin`: made over cloth that ends there, the shape would open them.
    pub fn hold(&self, shape: &mut Shape, skin: &Shape) {
        for &(i, to, t, w) in &self.held {
            for (own, under) in [
                (&mut shape.positions, &skin.positions),
                (&mut shape.normals, &skin.normals),
            ] {
                own[i] = own[i].lerp(under[i].lerp(under[to], t), w);
            }
        }
    }

    /// The model's vertex that the suit's `i` is, or turns the edge at.
    pub fn on(&self, i: usize) -> usize {
        let first = self.positions.len() - 2 * self.rim.len();
        i.checked_sub(first)
            .map_or(i, |k| self.rim[k % self.rim.len()])
    }

    /// Moves the turned edges as the cloth's own: no face joins the two, so
    /// a shape made over the faces would part them.
    pub fn carry(&self, shape: &mut Shape) {
        let first = self.positions.len() - 2 * self.rim.len();
        for (k, &i) in self.rim.iter().chain(&self.rim).enumerate() {
            shape.positions[first + k] = shape.positions[i];
            shape.normals[first + k] = DVec3::ZERO;
        }
    }

    /// Turns the neckline's edge in to the skin, so the cloth has a
    /// thickness.
    fn hem(&mut self, signed: &[f64], on_skin: &[DVec3], out: &[DVec3]) {
        let directed: BTreeSet<(u32, u32)> = self.faces.iter().flat_map(edges).collect();
        let open: Vec<(u32, u32)> = directed
            .iter()
            .filter(|(a, b)| {
                !directed.contains(&(*b, *a))
                    && signed[*a as usize] == 0.0
                    && signed[*b as usize] == 0.0
            })
            .copied()
            .collect();
        let rim: BTreeSet<u32> = open.iter().flat_map(|e| [e.0, e.1]).collect();
        self.rim = rim.iter().map(|&i| i as usize).collect();
        let first = self.positions.len() as u32;
        let n = rim.len() as u32;
        let at: BTreeMap<u32, u32> = rim.iter().zip(first..).map(|(&i, k)| (i, k)).collect();
        for inner in [false, true] {
            for &i in &rim {
                let i = i as usize;
                self.positions.push(if inner {
                    on_skin[i] - out[i] * HEM
                } else {
                    self.positions[i]
                });
                self.joints.push(self.joints[i]);
                self.weights.push(self.weights[i]);
            }
        }
        let turned: Vec<[u32; 3]> = open
            .iter()
            .flat_map(|(a, b)| {
                let (a, b) = (at[a], at[b]);
                [[b, a, a + n], [b, a + n, b + n]]
            })
            .collect();
        self.faces.extend(turned);
    }
}
