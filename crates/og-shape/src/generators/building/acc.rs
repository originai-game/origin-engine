//! What a building's surfaces accumulate into: a mesh per label, the
//! solid surfaces as one collision mesh and the walkable ones as another.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use og_core::form::Form;

use super::trim;
use crate::generators::Mesh;
use crate::generators::earcut::earcut;

/// Plan coordinates (x, -z), counter-clockwise seen from above, to the
/// world at height `y`.
pub(super) fn at(q: DVec2, y: f64) -> DVec3 {
    DVec3::new(q.x, y, -q.y)
}

/// A plan direction in the world.
pub(super) fn dir(d: DVec2) -> DVec3 {
    DVec3::new(d.x, 0.0, -d.y)
}

/// What a surface is besides its look.
#[derive(Clone, Copy)]
pub(super) struct Use {
    /// It stops bodies (the collision mesh).
    pub solid: bool,
    /// It can be walked on (the walkable mesh).
    pub walk: bool,
}

pub(super) const SOLID: Use = Use {
    solid: true,
    walk: false,
};
pub(super) const FLOOR: Use = Use {
    solid: true,
    walk: true,
};

#[derive(Default)]
pub(super) struct Acc {
    pub parts: BTreeMap<String, Mesh>,
    pub collision: Mesh,
    pub walkable: Mesh,
    /// The height a vertical surface's v counts up from: the lowest
    /// ground under the building, where its grime starts.
    pub datum: f64,
    /// The style's shape language, for what is drawn.
    pub form: Form,
}

impl Acc {
    /// A planar polygon facing `n` with holes, every triangle counter-
    /// clockwise from its front, its uvs `uv` of each point in metres (v
    /// up the surface; written negated, as og-render's v runs down).
    pub fn poly(
        &mut self,
        label: &str,
        outer: &[DVec3],
        holes: &[Vec<DVec3>],
        n: DVec3,
        uv: &dyn Fn(DVec3) -> DVec2,
        how: Use,
    ) {
        self.surface(Some(label), outer, holes, n, uv, how);
    }

    /// [`Acc::poly`], drawn only under a `label`.
    pub fn surface(
        &mut self,
        label: Option<&str>,
        outer: &[DVec3],
        holes: &[Vec<DVec3>],
        n: DVec3,
        uv: &dyn Fn(DVec3) -> DVec2,
        how: Use,
    ) {
        if outer.len() < 3 {
            return;
        }
        let pts: Vec<DVec3> = outer
            .iter()
            .chain(holes.iter().flatten())
            .copied()
            .collect();
        let (a, b) = if n.y.abs() >= n.x.abs().max(n.z.abs()) {
            (0, 2)
        } else if n.x.abs() >= n.z.abs() {
            (1, 2)
        } else {
            (0, 1)
        };
        let flat: Vec<f64> = pts.iter().flat_map(|p| [p[a], p[b]]).collect();
        let mut starts = Vec::with_capacity(holes.len());
        let mut at = outer.len();
        for h in holes {
            starts.push(at);
            at += h.len();
        }
        let tris = earcut(&flat, &starts);
        if tris.is_empty() {
            return;
        }
        let mut oriented = Vec::with_capacity(tris.len());
        for t in tris.as_chunks::<3>().0 {
            let [i, j, k] = *t;
            let face = (pts[j] - pts[i]).cross(pts[k] - pts[i]);
            oriented.push(if face.dot(n) >= 0.0 {
                [i, j, k]
            } else {
                [i, k, j]
            });
        }
        if let Some(label) = label {
            let m = self.parts.entry(label.to_string()).or_default();
            let first = m.positions.len() as u32;
            let nf = n.as_vec3().to_array();
            for p in &pts {
                m.positions.push(p.as_vec3().to_array());
                m.normals.push(nf);
                let t = uv(*p);
                m.uvs.push([t.x as f32, -t.y as f32]);
            }
            for t in &oriented {
                m.indices.extend(t.map(|i| first + i as u32));
            }
        }
        for (on, out) in [
            (how.solid, &mut self.collision),
            (how.walk, &mut self.walkable),
        ] {
            if !on {
                continue;
            }
            let first = out.positions.len() as u32;
            out.positions
                .extend(pts.iter().map(|p| p.as_vec3().to_array()));
            for t in &oriented {
                out.indices.extend(t.map(|i| first + i as u32));
            }
        }
    }

    /// A vertical rectangle of a wall with rectangular holes: corner `a`
    /// at height 0, `e` along it and facing `n`, over `s` along it and `y`
    /// up, each hole `[s0, s1, y0, y1]`; cut into the quads between the
    /// holes. Its uvs: `u0 + s` along, height above `v0` up.
    #[allow(clippy::too_many_arguments)]
    pub fn panel(
        &mut self,
        label: &str,
        a: DVec3,
        e: DVec3,
        n: DVec3,
        s: [f64; 2],
        y: [f64; 2],
        holes: &[[f64; 4]],
        uv: [f64; 2],
        how: Use,
    ) {
        for piece in Acc::between(s, y, holes) {
            let (quad, map) = Acc::quad(a, e, piece, uv);
            self.poly(label, &quad, &[], n, &map, how);
        }
    }

    /// The corners of the piece `[s0, s1, y0, y1]` of a [`Acc::panel`], and
    /// its uvs.
    pub fn quad(
        a: DVec3,
        e: DVec3,
        [s0, s1, y0, y1]: [f64; 4],
        uv: [f64; 2],
    ) -> ([DVec3; 4], impl Fn(DVec3) -> DVec2) {
        let point = |s: f64, h: f64| a + e * s + DVec3::Y * h;
        (
            [point(s0, y0), point(s1, y0), point(s1, y1), point(s0, y1)],
            move |p: DVec3| DVec2::new(uv[0] + (p - a).dot(e), p.y - uv[1]),
        )
    }

    /// What `holes` leave of `s` by `y`, in pieces `[s0, s1, y0, y1]`.
    pub fn between(s: [f64; 2], y: [f64; 2], holes: &[[f64; 4]]) -> Vec<[f64; 4]> {
        let mut out = Vec::new();
        if s[1] - s[0] <= 1e-9 || y[1] - y[0] <= 1e-9 {
            return out;
        }
        let mut cuts = vec![s[0], s[1]];
        for h in holes {
            for x in [h[0], h[1]] {
                if x > s[0] && x < s[1] {
                    cuts.push(x);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|x, y| (*x - *y).abs() <= 1e-9);
        for w in cuts.windows(2) {
            let (x0, x1) = (w[0], w[1]);
            let mid = (x0 + x1) / 2.0;
            let mut cover: Vec<(f64, f64)> = holes
                .iter()
                .filter(|h| h[0] <= mid && mid <= h[1])
                .map(|h| (h[2].max(y[0]), h[3].min(y[1])))
                .filter(|(a, b)| b > a)
                .collect();
            cover.sort_by(|p, q| p.0.total_cmp(&q.0));
            let mut from = y[0];
            for (h0, h1) in cover {
                if h0 > from + 1e-9 {
                    out.push([x0, x1, from, h0]);
                }
                from = from.max(h1);
            }
            if y[1] > from + 1e-9 {
                out.push([x0, x1, from, y[1]]);
            }
        }
        out
    }

    /// Appends `m` to what is drawn under `label`.
    pub fn add(&mut self, label: &str, m: &Mesh) {
        let to = self.parts.entry(label.to_string()).or_default();
        let first = to.positions.len() as u32;
        to.positions.extend(&m.positions);
        to.normals.extend(&m.normals);
        to.uvs.extend(&m.uvs);
        to.indices.extend(m.indices.iter().map(|i| first + i));
    }

    /// A block over a plan rectangle (counter-clockwise) from `bottom` to
    /// `top`: its top and its four sides. A style rounds its edges.
    pub fn block(&mut self, label: &str, q: [DVec2; 4], top: f64, bottom: f64, walk: bool) {
        let sharp = self.form.is_life().then_some(label);
        self.solid(sharp, q, top, bottom, walk);
        let (e, out) = (q[1] - q[0], q[3] - q[0]);
        if sharp.is_none() {
            let span = [[0.0, e.length()], [0.0, out.length()], [bottom, top]];
            let frame = [q[0], e.normalize_or_zero(), out.normalize_or_zero()];
            trim::soft_block(self, label, frame, span, 0.0);
        }
    }

    /// [`Acc::block`] with sharp edges, drawn only under a `label`.
    pub fn solid(&mut self, label: Option<&str>, q: [DVec2; 4], top: f64, bottom: f64, walk: bool) {
        let up: Vec<DVec3> = q.iter().map(|p| at(*p, top)).collect();
        self.surface(
            label,
            &up,
            &[],
            DVec3::Y,
            &|p| DVec2::new(p.x, p.z),
            if walk { FLOOR } else { SOLID },
        );
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let e = b - a;
            let len = e.length();
            if len <= 1e-9 {
                continue;
            }
            let e = e / len;
            if top - bottom > 1e-9 {
                let side = [0.0, len, bottom, top];
                let (quad, uv) = Acc::quad(at(a, 0.0), dir(e), side, [0.0, self.datum]);
                self.surface(label, &quad, &[], dir(-e.perp()), &uv, SOLID);
            }
        }
    }
}
