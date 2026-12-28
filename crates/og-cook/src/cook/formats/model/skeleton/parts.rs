//! Which limb each vertex belongs to: sure where a cross-section shows the
//! limb by itself, and from there over the surface, a change of colour
//! costing as much as a way round it.
use super::solid::Solid;
use super::{Limb, Rig, Surface, TRUNK};
use glam::DVec3;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// How far a full change of colour is, in the way over the surface it costs.
const COLOUR: f64 = 14.0;

/// Flesh is at least this deep over its limb's thickness; what is thinner, with
/// air under it, is cloth.
const SHEET: f64 = 0.5;

/// Cloth whose cross-section is centred further from an arm's line than this,
/// over the arm's thickness, is no sleeve.
const ASIDE: f64 = 2.0;
/// Nearer than this, it is one.
const SLEEVE: f64 = 0.8;

/// The place on a limb's line in the cross-section of `p` along `axis`.
fn on_line(limb: &Limb, axis: usize, p: DVec3) -> Option<(usize, DVec3)> {
    limb.line.windows(2).enumerate().find_map(|(k, s)| {
        let way = s[1] - s[0];
        if way.abs().max_element() > way[axis].abs() + 1e-12 {
            return None;
        }
        // The last bone goes on a little: fingers, toes, a tail's tip.
        let most = if k + 2 == limb.line.len() { 1.3 } else { 1.0 };
        let t = (p[axis] - s[0][axis]) / way[axis];
        (0.0..=most).contains(&t).then(|| (k, s[0] + way * t))
    })
}

pub(super) fn assign(solid: &Solid, s: &Surface, rig: &Rig) -> Vec<u8> {
    let n = s.points.len();
    let mut label = vec![u8::MAX; n];
    let near = 1.6 * solid.cell;
    for (i, &p) in s.points.iter().enumerate() {
        let within = p - s.normals[i] * 0.9 * solid.cell;
        let mut sure = None;
        for (l, limb) in rig.limbs.iter().enumerate() {
            // A hand on the thigh is the arm's first.
            if limb.root.is_none() && sure.is_some_and(|s| s != TRUNK) {
                break;
            }
            for axis in 0..3 {
                let Some((k, on)) = on_line(limb, axis, p) else {
                    continue;
                };
                let (Some(own), Some(b)) =
                    (solid.blob(axis, on, near), solid.blob(axis, within, near))
                else {
                    continue;
                };
                let blob = &solid.slices(axis)[solid.level(axis, p[axis])].blobs[own];
                let apart = (p - blob.centre).length();
                let merged = blob.radius > 2.1 * limb.thick || shared(solid, rig, l, axis, p, own);
                let reach = (1.8 * blob.radius).max(blob.radius + 2.0 * solid.cell);
                let last = k + 2 == limb.line.len();
                let sheet = !last && {
                    let most = SHEET * limb.thick;
                    solid.reach(within, -s.normals[i], most) < most
                };
                // A sleeve goes round its arm, a cape hangs beside it.
                let aside = (sheet && rig.person.is_some() && limb.root.is_some()).then(|| {
                    let worn = &solid.slices(axis)[solid.level(axis, within[axis])].blobs[b];
                    (worn.centre.distance(on) / limb.thick, worn.radius)
                });
                if let Some((off, radius)) = aside
                    && off < SLEEVE
                    && radius < 2.1 * limb.thick
                {
                    sure = Some(l as u8 + 1);
                } else if sure.is_none() && own != b && aside.is_some_and(|a| a.0 > ASIDE) {
                    sure = Some(TRUNK);
                    break;
                } else if sheet && limb.root.is_none() {
                    // Cloth over a leg, or a cape behind it: air is under it.
                    sure = sure.or(Some(TRUNK));
                } else if own == b && apart < reach && !merged {
                    if !sheet || apart < 1.3 * limb.thick {
                        sure = Some(l as u8 + 1);
                    }
                } else if limb.root.is_some() {
                    // Where the arm and the body are one piece, its outer half
                    // is still the arm's, and what is no further than its
                    // flesh is thick.
                    let most = match (last, outside(rig, limb, on, p)) {
                        (true, true) => 1.3,
                        (true, false) => 0.6,
                        (false, true) => 1.9,
                        (false, false) => 1.2,
                    };
                    if apart_from_line(limb, p) < most * limb.thick {
                        sure = Some(l as u8 + 1);
                    }
                }
            }
        }
        if sure.is_none() {
            for axis in 0..3 {
                let Some((_, on)) = on_line(&rig.trunk, axis, p) else {
                    continue;
                };
                let own = solid.blob(axis, on, near);
                if own.is_some() && own == solid.blob(axis, within, near) {
                    sure = Some(TRUNK);
                }
            }
        }
        // A limb's root is the trunk's up to its plane.
        if let Some(l) = sure
            && l != TRUNK
            && let Some(root) = rig.limbs[usize::from(l) - 1].root
            && root.past(p) <= 0.0
            && rig.limbs[usize::from(l) - 1].start(p) <= -rig.limbs[usize::from(l) - 1].deep
        {
            sure = Some(TRUNK);
        }
        if let Some(l) = sure {
            label[i] = l;
        }
    }
    spread(s, &mut label);
    absorb(s, &mut label);
    label
}

/// Which of an author's own rows of bones each vertex is the least way inside
/// the body from.
pub(super) fn by_way(solid: &Solid, s: &Surface, rig: &Rig) -> Vec<u8> {
    let mut label = vec![u8::MAX; s.points.len()];
    let mut least = vec![f64::INFINITY; s.points.len()];
    let within: Vec<DVec3> = (s.points.iter().zip(&s.normals))
        .map(|(p, n)| p - n * 0.9 * solid.cell)
        .collect();
    for (l, limb) in std::iter::once(&rig.trunk).chain(&rig.limbs).enumerate() {
        for (i, far) in solid.far(&limb.line, &within).into_iter().enumerate() {
            if far < least[i] {
                (least[i], label[i]) = (far, l as u8);
            }
        }
    }
    spread(s, &mut label);
    absorb(s, &mut label);
    label
}

/// A patch cut off from the rest of its limb by another's surface is a
/// cross-section misread: it is that one's.
fn absorb(s: &Surface, label: &mut [u8]) {
    for _ in 0..4 {
        let mut seen = vec![false; label.len()];
        let mut patches: Vec<Vec<u32>> = Vec::new();
        for i in 0..label.len() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let mut patch = vec![i as u32];
            let mut k = 0;
            while k < patch.len() {
                for &j in &s.around[patch[k] as usize] {
                    if label[j as usize] == label[i]
                        && !std::mem::replace(&mut seen[j as usize], true)
                    {
                        patch.push(j);
                    }
                }
                k += 1;
            }
            patches.push(patch);
        }
        let mut most: BTreeMap<u8, usize> = BTreeMap::new();
        for p in &patches {
            let l = label[p[0] as usize];
            let m = most.entry(l).or_default();
            *m = p.len().max(*m);
        }
        patches.sort_by_key(|p| (p.len(), p[0]));
        let mut changed = false;
        for p in patches {
            let own = label[p[0] as usize];
            if p.len() * 8 > most[&own] {
                continue;
            }
            let mut beside: BTreeMap<u8, usize> = BTreeMap::new();
            for &v in &p {
                for &j in &s.around[v as usize] {
                    if label[j as usize] != own {
                        *beside.entry(label[j as usize]).or_default() += 1;
                    }
                }
            }
            if let Some((&l, _)) = beside.iter().max_by_key(|(l, n)| (**n, Reverse(**l))) {
                p.iter().for_each(|&v| label[v as usize] = l);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Whether a place lies on the side of a limb's line away from the trunk.
fn outside(rig: &Rig, limb: &Limb, on: DVec3, p: DVec3) -> bool {
    let out = (on - nearest(&rig.trunk, on)).normalize_or_zero();
    (p - on).dot(out) > -0.25 * limb.thick
}

/// The place on a limb's line nearest to `p`.
fn nearest(limb: &Limb, p: DVec3) -> DVec3 {
    limb.line
        .windows(2)
        .map(|s| {
            let way = s[1] - s[0];
            let t = ((p - s[0]).dot(way) / way.length_squared().max(1e-18)).clamp(0.0, 1.0);
            s[0] + way * t
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        .expect("a line has two ends")
}

fn apart_from_line(limb: &Limb, p: DVec3) -> f64 {
    nearest(limb, p).distance(p)
}

/// Whether another limb's line, or the trunk's, runs through the same blob.
fn shared(solid: &Solid, rig: &Rig, limb: usize, axis: usize, p: DVec3, own: usize) -> bool {
    let through = |other: &Limb| {
        on_line(other, axis, p)
            .and_then(|(_, on)| solid.blob(axis, on, 0.0))
            .is_some_and(|b| b == own)
    };
    through(&rig.trunk)
        || rig
            .limbs
            .iter()
            .enumerate()
            .any(|(k, other)| k != limb && through(other))
}

/// Gives every other vertex the label it is the least way from.
fn spread(s: &Surface, label: &mut [u8]) {
    #[derive(PartialEq)]
    struct Cost(f64);
    impl Eq for Cost {}
    impl PartialOrd for Cost {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Cost {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            self.0.total_cmp(&o.0)
        }
    }
    let mut cost = vec![f64::INFINITY; label.len()];
    let mut heap = BinaryHeap::new();
    for (i, &l) in label.iter().enumerate() {
        if l != u8::MAX {
            cost[i] = 0.0;
            heap.push(Reverse((Cost(0.0), i as u32, l)));
        }
    }
    while let Some(Reverse((Cost(c), i, l))) = heap.pop() {
        let at = i as usize;
        if c > cost[at] || (label[at] != u8::MAX && label[at] != l) {
            continue;
        }
        label[at] = l;
        for &j in &s.around[at] {
            let j = j as usize;
            let hue = s.colours[at].distance(s.colours[j]);
            let next = c + s.points[at].distance(s.points[j]) * (1.0 + COLOUR * hue);
            if next < cost[j] {
                cost[j] = next;
                heap.push(Reverse((Cost(next), j as u32, l)));
            }
        }
    }
    // A piece of its own with nothing sure on it goes with what is nearest.
    let sure: Vec<usize> = (0..label.len()).filter(|&i| label[i] != u8::MAX).collect();
    let mut seen = vec![false; label.len()];
    for i in 0..label.len() {
        if label[i] != u8::MAX || seen[i] {
            continue;
        }
        let mut piece = vec![i];
        seen[i] = true;
        let mut k = 0;
        while k < piece.len() {
            for &j in &s.around[piece[k]] {
                if !std::mem::replace(&mut seen[j as usize], true) {
                    piece.push(j as usize);
                }
            }
            k += 1;
        }
        let stride = (piece.len() / 64).max(1);
        let mut votes: BTreeMap<u8, (usize, f64)> = BTreeMap::new();
        for &v in piece.iter().step_by(stride) {
            let Some(&j) = sure.iter().min_by(|&&a, &&b| {
                s.points[a]
                    .distance_squared(s.points[v])
                    .total_cmp(&s.points[b].distance_squared(s.points[v]))
            }) else {
                break;
            };
            let vote = votes.entry(label[j]).or_insert((0, 0.0));
            vote.0 += 1;
        }
        let own = votes
            .iter()
            .max_by(|a, b| (a.1.0).cmp(&b.1.0).then(b.0.cmp(a.0)))
            .map_or(TRUNK, |v| *v.0);
        for v in piece {
            label[v] = own;
        }
    }
}
