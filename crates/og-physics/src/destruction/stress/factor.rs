//! Sparse block elimination of A Aᵀ. Adapted from Physika 6f44e4c,
//! engine/solvers/fracture/equilibrium.h (MIT OR Apache-2.0,
//! Copyright (c) 2026 Nullframe, Inc., third_party/physika/LICENSE-MIT).
//! Blocks are 3 angular then 3 linear coordinates. Ties in degree and
//! contributions to a block are ordered by node, never hash iteration.
use super::*;
use std::collections::BTreeMap;
type Row = [f64; 6];
type Mat = [Row; 6];
const ZERO: Mat = [[0.; 6]; 6];
fn tr(m: Mat) -> Mat {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}
fn add(dst: &mut Mat, a: &Mat, b: &Mat) {
    for i in 0..6 {
        for k in 0..6 {
            for j in 0..6 {
                dst[i][j] += a[i][k] * b[k][j];
            }
        }
    }
}
fn apply(m: &Mat, x: Row) -> Row {
    m.map(|r| r.iter().zip(x).map(|(a, b)| a * b).sum())
}
fn inverse(mut a: Mat) -> Option<Mat> {
    let mut b = ZERO;
    for (i, r) in b.iter_mut().enumerate() {
        r[i] = 1.;
    }
    for i in 0..6 {
        let d = a[i][i];
        if !d.is_finite() || d < 1e-12 {
            return None;
        }
        for k in 0..6 {
            a[i][k] /= d;
            b[i][k] /= d;
        }
        for j in 0..6 {
            if i == j {
                continue;
            }
            let v = a[j][i];
            for k in 0..6 {
                a[j][k] -= v * a[i][k];
                b[j][k] -= v * b[i][k];
            }
        }
    }
    Some(b)
}
type Pivot = (usize, Mat, Vec<(usize, Mat)>);

#[derive(Clone, Debug, Default)]
pub(super) struct Factor {
    assembled: usize,
    graph: Vec<BTreeMap<usize, Mat>>,
    rows: Vec<Pivot>,
    pub(super) cost: u64,
    pub(super) seed: Vec<AngLin6>,
    pub(super) norm: f32,
}

impl Factor {
    // Only the assembly and pivot counts are saved. Rebuild those rows
    // after a restore without charging the same work to a second tick.
    pub(super) fn advance(
        &mut self,
        sp: &StressProcessor,
        paid: &mut usize,
        budget: &mut u64,
    ) -> bool {
        let g = &mut self.graph;
        if g.is_empty() {
            g.resize_with(sp.scale.len(), BTreeMap::new);
        }
        for (index, c) in sp.couplings.iter().enumerate().skip(self.assembled) {
            if index >= *paid {
                if *budget == 0 {
                    return false;
                }
                *budget = budget.saturating_sub(24);
                *paid += 1;
            }
            self.assembled += 1;
            self.cost += 4;
            let ids = c.node.map(|n| n as usize);
            let side = [0, 1].map(|i| {
                let mut a = ZERO;
                let s = sp.scale[ids[i]];
                let sign = if i == 0 { 1. } else { -1. };
                for k in 0..3 {
                    let e = pack([Vec3::X, Vec3::Y, Vec3::Z][k]);
                    let arm = cross(c.offset[i], swizzles(e));
                    for (j, row) in a.iter_mut().take(3).enumerate() {
                        row[k] = sign * s[1] as f64 * c.twist[k].to_array()[j] as f64;
                        row[k + 3] = sign * s[1] as f64 * arm.to_array()[j] as f64 * c.lin as f64;
                    }
                    a[k + 3][k + 3] = sign * s[0] as f64 * c.lin as f64;
                }
                a
            });
            for i in 0..2 {
                for j in 0..2 {
                    if sp.scale[ids[i]][0] != 0. && sp.scale[ids[j]][0] != 0. {
                        add(
                            g[ids[i]].entry(ids[j]).or_insert(ZERO),
                            &side[i],
                            &tr(side[j]),
                        );
                    }
                }
            }
        }
        while let Some(i) = (0..g.len())
            .filter(|&i| !g[i].is_empty())
            .min_by_key(|&i| g[i].len())
        {
            if sp.couplings.len() + self.rows.len() >= *paid {
                if *budget == 0 {
                    return false;
                }
                let width = g[i].len() as u64;
                *budget = budget.saturating_sub(6 * width * width + 18);
                *paid += 1;
            }
            let mut star = std::mem::take(&mut g[i]);
            let diagonal = star.remove(&i).expect("a free node has a diagonal");
            // A missing constraint can leave a free rotation. Regularise
            // only a lost pivot; verify equilibrium on the original graph.
            let inv = inverse(diagonal).unwrap_or_else(|| {
                let mut shifted = diagonal;
                for (k, row) in shifted.iter_mut().enumerate() {
                    row[k] += 1e-8;
                }
                inverse(shifted).unwrap_or(ZERO)
            });
            let mut links = vec![];
            for (&j, a) in &star {
                let mut w = ZERO;
                add(&mut w, &inv, a);
                for r in &mut w {
                    for v in r {
                        *v = -*v;
                    }
                }
                g[j].remove(&i);
                let t = tr(w);
                for (&l, b) in &star {
                    add(g[j].entry(l).or_insert(ZERO), &t, b);
                }
                links.push((j, w));
            }
            self.cost += 1 + 2 * links.len() as u64;
            self.rows.push((i, inv, links));
        }
        true
    }
    pub(super) fn solve(&self, r: &mut [AngLin6], x: &mut [Row]) {
        for (v, a) in x.iter_mut().zip(&*r) {
            *v = [a.ang.x, a.ang.y, a.ang.z, a.lin.x, a.lin.y, a.lin.z].map(f64::from);
        }
        for &(i, ref inv, ref links) in &self.rows {
            let v = x[i];
            for &(j, ref w) in links {
                for (scale, row) in v.iter().zip(w) {
                    for (out, weight) in x[j].iter_mut().zip(row) {
                        *out += scale * weight;
                    }
                }
            }
            x[i] = apply(inv, v);
        }
        for &(i, _, ref links) in self.rows.iter().rev() {
            for &(j, ref w) in links {
                let v = apply(w, x[j]);
                for (out, delta) in x[i].iter_mut().zip(v) {
                    *out += delta;
                }
            }
            let [a, b, c, d, e, f] = x[i].map(|v| v as f32);
            r[i] = AngLin6 {
                ang: Vec3::new(a, b, c),
                lin: Vec3::new(d, e, f),
            };
        }
    }
}
