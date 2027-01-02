//! Cloth as every solver holds it: what a fabric's numbers are, and what they
//! hold between the points of a sheet. The solvers on the CPU and the GPU both
//! take their constraints from here, in N/m and N·m, so one fabric hangs alike
//! in both.
//!
//! Each triangle gives along the warp, along the weft and in shear (strain in
//! the directions of the weave, as Müller, Chentanez, Kim and Macklin, "Strain
//! Based Dynamics", SCA 2014). Each edge between two bends by its angle
//! (Grinspun, Hirani, Desbrun and Schröder, "Discrete Shells", SCA 2003). How
//! much an angle costs depends on how a sheet is divided, so a sheet measures
//! that on itself: bent round a cylinder it takes what its fabric would.
//!
//! Cloth pulled along holds; pressed together it folds. The load that buckles
//! a strip the length of a garment is under a hundredth of its weight, leather
//! too, so a triangle does not press back at all, and what holds cloth up is
//! its bending (Jin, Lu, Geng and Fedkiw, "Inequality Cloth", SCA 2017). Were
//! it as hard to press as to pull, its triangles would be plates: crumpled,
//! they lock and never fall open.

use crate::math::atan2;
use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// What a fabric does, as a laboratory measures it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fabric {
    /// kg/m².
    pub density: f32,
    /// Force over width for a strain of 1 (N/m), along the warp and the weft.
    pub warp: f32,
    pub weft: f32,
    /// The same for a shear of 1 radian.
    pub shear: f32,
    /// Moment over width for a curvature of 1/m (N·m), bent along the warp
    /// and along the weft.
    pub bend_warp: f32,
    pub bend_weft: f32,
    pub friction: f32,
    /// The strain it gives no further at.
    pub max_stretch: f32,
}

/// `fabric`: what its model is made of, or cotton.
pub const FABRIC_OWN: u32 = 0;
pub const FABRIC_COTTON: u32 = 1;
pub const FABRIC_DENIM: u32 = 2;
pub const FABRIC_JERSEY: u32 = 3;
pub const FABRIC_SILK: u32 = 4;
pub const FABRIC_LEATHER: u32 = 5;
pub const FABRIC_RUBBER: u32 = 6;

impl Fabric {
    /// The fabric a `FABRIC_*` names, [`FABRIC_OWN`] being cotton.
    ///
    /// Cotton, denim, jersey, silk and rubber: Physika 6f44e4c,
    /// cloth/python/physika_fabrics.py (MIT OR Apache-2.0, Copyright (c) 2026
    /// Nullframe, Inc., third_party/physika/LICENSE-MIT). Leather: the mean of
    /// nine cowhides of 1.05 to 1.30 mm on Kawabata's testers, Roh, Journal of
    /// Engineered Fibers and Fabrics 15, 2020, doi 10.1177/1558925020968825,
    /// table 3 (CC BY 4.0): its stretch is 490 N/m over 4.13 %. Estimates, not
    /// measurements: every `max_stretch`, leather's friction, all of rubber's.
    pub fn named(kind: u32) -> Option<Fabric> {
        let fabric =
            |density, [warp, weft]: [f32; 2], shear, bend: [f32; 2], friction, max| Fabric {
                density,
                warp,
                weft,
                shear,
                bend_warp: bend[0] * 1e-6,
                bend_weft: bend[1] * 1e-6,
                friction,
                max_stretch: max,
            };
        Some(match kind {
            FABRIC_OWN | FABRIC_COTTON => {
                fabric(0.081, [3726.0, 1557.0], 31.538, [5.492, 2.158], 0.45, 0.1)
            }
            FABRIC_DENIM => fabric(0.3536, [5810.0; 2], 197.2, [26.77; 2], 0.207, 0.1),
            FABRIC_JERSEY => fabric(0.1255, [2363.0; 2], 26.4, [0.6472; 2], 0.205, 0.3),
            FABRIC_SILK => fabric(0.088, [2582.0, 1762.0], 13.717, [3.432, 1.177], 0.22, 0.1),
            FABRIC_LEATHER => fabric(0.7065, [11873.0; 2], 703.6, [261.8; 2], 0.4, 0.05),
            FABRIC_RUBBER => fabric(1.1, [2000.0; 2], 667.0, [222.0; 2], 0.8, 1.0),
            _ => return None,
        })
    }
}

/// What part of a garment a point is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Piece {
    #[default]
    Cloth = 0,
    /// A collar, a cuff, a hem's or a waist's band: two layers made one.
    Band = 1,
    Belt = 2,
    /// Armour: it goes where its bone does.
    Plate = 3,
}

impl Piece {
    pub fn of(word: u8) -> Option<Piece> {
        [Piece::Cloth, Piece::Band, Piece::Belt, Piece::Plate]
            .into_iter()
            .find(|p| *p as u8 == word)
    }

    /// How many times as firm as its cloth it stretches and bends. Layers made
    /// one stretch as their number and bend as its cube.
    fn firm(self) -> [f32; 2] {
        match self {
            Piece::Cloth => [1.0, 1.0],
            Piece::Band => [2.0, 8.0],
            Piece::Belt | Piece::Plate => [3.0, 27.0],
        }
    }
}

/// What a triangle holds: how far its cloth gives along each way of the weave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strain {
    pub points: [u32; 3],
    /// How each point moves the cloth's gradient along the weft and the warp:
    /// the sum of the points by these is 1 long at rest, whatever way it lies.
    pub weft: [f32; 3],
    pub warp: [f32; 3],
    /// Its area at rest times how firm its piece is: a fabric's stiffness by
    /// this is the constraint's, in N·m.
    pub hold: f32,
}

/// What an edge between two triangles holds: the angle across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hinge {
    /// The edge's ends, then the points across it.
    pub points: [u32; 4],
    pub rest: f32,
    /// Its stiffness is the fabric's `bend_warp` and `bend_weft` by these.
    pub warp: f32,
    pub weft: f32,
}

/// A sheet's constraints.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// Every edge once: its ends, and its length at rest.
    pub edges: Vec<(u32, u32, f32)>,
    pub strains: Vec<Strain>,
    pub hinges: Vec<Hinge>,
}

/// The angle across the edge from the first point to the second, between the
/// triangles it makes with the third and the fourth: 0 where they lie folded
/// onto each other, as `n1` and `n2` turn the same way about it.
pub fn angle([a, b, c, d]: [Vec3; 4]) -> f32 {
    let e = b - a;
    let n1 = e.cross(c - a).normalize_or_zero();
    let n2 = e.cross(d - a).normalize_or_zero();
    atan2(e.normalize_or_zero().dot(n1.cross(n2)), n1.dot(n2))
}

impl Sheet {
    /// What holds `triangles` between points at `rest`. `warp` is each point's
    /// way along the warp (empty: down the sheet, as cloth is cut), `pieces`
    /// what each is of (empty: cloth).
    pub fn new(rest: &[Vec3], triangles: &[[u32; 3]], warp: &[Vec3], pieces: &[Piece]) -> Sheet {
        let at = |i: u32| rest[i as usize];
        let firm = |ids: &[u32]| {
            let of = |i: &u32| pieces.get(*i as usize).copied().unwrap_or_default().firm();
            // A triangle is of the softest piece it touches: a band ends at
            // its own edge.
            (ids.iter().map(of)).fold([f32::MAX; 2], |m, f| [m[0].min(f[0]), m[1].min(f[1])])
        };
        // Each triangle's way along the warp, in its plane.
        let along = |ids: [u32; 3], normal: Vec3| {
            let own = (ids.iter().filter_map(|&i| warp.get(i as usize)))
                .fold(Vec3::ZERO, |sum, w| sum + *w * 1f32.copysign(sum.dot(*w)));
            [own, Vec3::Y, Vec3::X, Vec3::Z]
                .into_iter()
                .map(|w| w.reject_from_normalized(normal))
                .find(|w| w.length_squared() > 0.01)
                .unwrap_or(Vec3::X)
                .normalize()
        };
        /// What an edge has on one side: a triangle's third point, its warp and its area.
        type Side = (u32, Vec3, f32);
        let mut sheet = Sheet::default();
        let mut edges: BTreeMap<(u32, u32), Vec<Side>> = BTreeMap::new();
        for &ids in triangles {
            let [a, b, c] = ids.map(at);
            let normal = (b - a).cross(c - a);
            let twice = normal.length();
            if twice < 1e-12 {
                continue;
            }
            let normal = normal / twice;
            let v = along(ids, normal);
            let u = v.cross(normal);
            // A point's share of the gradient is the far edge turned a quarter.
            let far = [c - b, a - c, b - a].map(|e| normal.cross(e) / twice);
            sheet.strains.push(Strain {
                points: ids,
                weft: far.map(|g| g.dot(u)),
                warp: far.map(|g| g.dot(v)),
                hold: twice * 0.5 * firm(&ids)[0],
            });
            let [a, b, c] = ids;
            for (p, q, far) in [(a, b, c), (b, c, a), (c, a, b)] {
                let edge = edges.entry((p.min(q), p.max(q))).or_default();
                edge.push((far, v, twice * 0.5));
            }
        }
        // What the sheet takes bent along the warp, and along the weft: by the
        // hinges' shares of each, and what it should.
        let mut takes = [[0.0f64; 2]; 2];
        let mut should = 0.0f64;
        for (&(a, b), sides) in &edges {
            sheet.edges.push((a, b, at(a).distance(at(b))));
            let &[(c, v1, area1), (d, v2, area2)] = &sides[..] else {
                continue;
            };
            let points = [a, b, c, d];
            let [pa, pb, pc, pd] = points.map(at);
            let length = (pb - pa).length();
            let e = (pb - pa) / length;
            // Both triangles laid flat, the edge along x and `c` above it.
            let flat = |p: Vec3| {
                let x = (p - pa).dot(e);
                (x, (p - pa - e * x).length())
            };
            let ((xc, yc), (xd, yd)) = (flat(pc), flat(pd));
            let up = (pc - pa - e * xc) / yc;
            let down = (pd - pa - e * xd) / yd;
            let w1 = Vec2::new(v1.dot(e), v1.dot(up));
            let w2 = Vec2::new(v2.dot(e), -v2.dot(down));
            let way = (w1 + w2 * 1f32.copysign(w1.dot(w2))).normalize_or(Vec2::X);
            let share = way.y * way.y;
            let weight = length * length / (area1 + area2);
            // Its angle on a cylinder of curvature 1 about what is across `n`.
            let turn = |n: Vec2| {
                let height = |x: f32, y: f32| 0.5 * (n.x * x + n.y * y) * (n.x * x + n.y * y);
                let level = |x: f32| height(length, 0.0) * x / length;
                let t = (height(xc, yc) - level(xc)) / yc + (height(xd, -yd) - level(xd)) / yd;
                f64::from(t) * f64::from(t)
            };
            for (k, n) in [way, way.perp()].into_iter().enumerate() {
                takes[k][0] += f64::from(weight * share) * turn(n);
                takes[k][1] += f64::from(weight * (1.0 - share)) * turn(n);
            }
            should += f64::from(area1 + area2) / 3.0;
            let firm = firm(&points)[1];
            sheet.hinges.push(Hinge {
                points,
                rest: angle([pa, pb, pc, pd]),
                warp: weight * share * firm,
                weft: weight * (1.0 - share) * firm,
            });
        }
        let [[ww, wf], [fw, ff]] = takes;
        let det = ww * ff - wf * fw;
        let (mut by_warp, mut by_weft) = (should * (ff - wf) / det, should * (ww - fw) / det);
        if !(by_warp > 0.0 && by_weft > 0.0 && by_warp.is_finite() && by_weft.is_finite()) {
            // The sheet bends one way only, or every edge runs the same.
            let both = 2.0 * should / (ww + wf + fw + ff).max(1e-12);
            (by_warp, by_weft) = (both, both);
        }
        for h in &mut sheet.hinges {
            h.warp *= by_warp as f32;
            h.weft *= by_weft as f32;
        }
        sheet
    }
}

/// Each free point's nearest held one by way of the cloth, and how far it is.
pub fn tethers(reach: &[f32], edges: &[(u32, u32, f32)]) -> Vec<Option<(u32, f32)>> {
    let mut beside = vec![Vec::new(); reach.len()];
    for &(a, b, length) in edges {
        beside[a as usize].push((b, length));
        beside[b as usize].push((a, length));
    }
    let mut out: Vec<Option<(u32, f32)>> = (reach.iter().enumerate())
        .map(|(i, &r)| (r <= 0.0).then_some((i as u32, 0.0)))
        .collect();
    let mut open: Vec<u32> = (0..reach.len() as u32)
        .filter(|&i| reach[i as usize] <= 0.0)
        .collect();
    while !open.is_empty() {
        let mut next = BTreeSet::new();
        for i in open {
            let (pin, far) = out[i as usize].expect("reached");
            for &(j, length) in &beside[i as usize] {
                if out[j as usize].is_none_or(|(_, was)| far + length < was) {
                    out[j as usize] = Some((pin, far + length));
                    next.insert(j);
                }
            }
        }
        open = next.into_iter().collect();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread has no front end: points that name it from either end are of
    /// one weave, and do not cancel to the way cloth is cut by default.
    #[test]
    fn a_warp_named_from_either_end_is_the_same_warp() {
        let rest = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let of = |warp: [Vec3; 3]| Sheet::new(&rest, &[[0, 1, 2]], &warp, &[]).strains;
        let same = of([Vec3::X; 3]);
        assert_eq!(same, of([Vec3::X, Vec3::NEG_X, Vec3::ZERO]));
        assert_eq!(same, of([Vec3::X, Vec3::NEG_X, Vec3::NEG_X]));
        assert_ne!(same, of([Vec3::Y; 3]));
    }
}
