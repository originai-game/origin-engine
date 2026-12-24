//! A style made on one skin moved onto another of the same texture layout,
//! e.g. a hairdo onto another head: where the two skins differ, the style
//! moves as the skin near it does.

use super::grow::Root;
use glam::{Mat4, Vec2, Vec3};
use og_render_data::MeshData;

/// Buckets a side of the grid that finds the triangle a uv lies in.
const GRID: usize = 64;
/// How far past a triangle's edge, in shares of it, a uv still lies in it:
/// layouts are rounded where they are stored.
const EDGE: f32 = 0.02;
/// A point follows the skin this much further off than its nearest, so that
/// its way is smooth however far out it is.
const REACH: f32 = 1.5;

/// What both skins say: where points of the first are, and how far each
/// moves to be the same point of the second.
pub struct GroomFit {
    skin: Vec<Vec3>,
    moves: Vec<Vec3>,
    /// The first skin's points stand this far apart, more or less.
    spacing: f32,
}

impl GroomFit {
    /// `skin` and `uvs` are points of the skin the style was made on, in the
    /// style's space, which `place` puts in that of `onto`.
    pub fn new(skin: &[Vec3], uvs: &[Vec2], onto: &MeshData, place: Mat4) -> Result<Self, String> {
        if skin.len() != uvs.len() || skin.is_empty() {
            return Err("skin needs points, and uvs a u and v for each".into());
        }
        if !skin.iter().all(|p| p.is_finite()) || !uvs.iter().all(|p| p.is_finite()) {
            return Err("skin and uvs must be finite".into());
        }
        let back = place.inverse();
        if !place.is_finite() || !back.is_finite() {
            return Err("place must be a finite matrix that can be undone".into());
        }
        let layout = Layout::new(onto);
        let mut fit = GroomFit {
            skin: Vec::with_capacity(skin.len()),
            moves: Vec::with_capacity(skin.len()),
            spacing: 0.0,
        };
        for (&p, &uv) in skin.iter().zip(uvs) {
            if let Some(q) = layout.find(uv, |q| back.transform_point3(q), p) {
                fit.skin.push(p);
                fit.moves.push(q - p);
            }
        }
        if fit.skin.len() * 2 < skin.len() {
            return Err(format!(
                "onto holds {} of the {} uvs: it is not laid out as the skin the style was made on",
                fit.skin.len(),
                skin.len()
            ));
        }
        let apart = |(i, p): (usize, &Vec3)| {
            let others = fit.skin.iter().enumerate().filter(|(k, _)| *k != i);
            others.fold(f32::MAX, |d, (_, q)| d.min(p.distance_squared(*q)))
        };
        let mut apart: Vec<f32> = fit.skin.iter().enumerate().map(apart).collect();
        apart.sort_by(f32::total_cmp);
        fit.spacing = apart[apart.len() / 2].sqrt();
        Ok(fit)
    }

    /// Where `p` of the style goes. Points in one place go to one place.
    pub fn carry(&self, p: Vec3) -> Vec3 {
        let near = |q: &Vec3| p.distance_squared(*q);
        let least = self.skin.iter().map(near).fold(f32::MAX, f32::min);
        let reach = (least.sqrt() * REACH + self.spacing * 2.0).max(1e-6);
        let (mut sum, mut all) = (Vec3::ZERO, 0.0);
        for (q, by) in self.skin.iter().zip(&self.moves) {
            let w = (1.0 - near(q) / (reach * reach)).max(0.0);
            sum += *by * (w * w);
            all += w * w;
        }
        p + sum / all
    }

    /// The rest edges of guides on the moved scalp: `edges` as
    /// [`super::GroomStyle`] takes them, for the scalp as it was.
    pub fn edges(
        &self,
        scalp: [&[Vec3]; 2],
        indices: &[u32],
        roots: &[Vec3],
        edges: &[Vec3],
    ) -> Result<Vec<Vec3>, String> {
        if roots.is_empty() || !edges.len().is_multiple_of(roots.len()) {
            return Err("edges needs roots, and as many edges for each".into());
        }
        let segments = edges.len() / roots.len();
        let mut out = Vec::with_capacity(edges.len());
        for (&root, own) in roots.iter().zip(edges.chunks(segments.max(1))) {
            let root = Root::authored(indices, root)?;
            let [was, is] = scalp.map(|s| root.frame(s));
            let mut at = root.position(scalp[0]);
            let mut from = root.position(scalp[1]);
            for e in own {
                at += was[0] * e.x + was[1] * e.y + was[2] * e.z;
                let to = self.carry(at);
                out.push(Vec3::from_array(is.map(|axis| axis.dot(to - from))));
                from = to;
            }
        }
        Ok(out)
    }
}

/// The triangles of a mesh by where they lie in its texture.
struct Layout<'a> {
    mesh: &'a MeshData,
    low: Vec2,
    scale: Vec2,
    cells: Vec<Vec<u32>>,
}

impl<'a> Layout<'a> {
    fn new(mesh: &'a MeshData) -> Self {
        let uvs = || mesh.vertices.iter().map(|v| Vec2::from(v.uv));
        let low = uvs().fold(Vec2::MAX, Vec2::min);
        let size = (uvs().fold(Vec2::MIN, Vec2::max) - low).max(Vec2::splat(1e-9));
        let mut layout = Layout {
            mesh,
            low,
            scale: GRID as f32 / size,
            cells: vec![Vec::new(); GRID * GRID],
        };
        for t in 0..mesh.indices.len() / 3 {
            let uv = layout.corners(t).map(|v| Vec2::from(v.uv));
            let (a, b) = (uv[0].min(uv[1]).min(uv[2]), uv[0].max(uv[1]).max(uv[2]));
            let slack = (b - a) * EDGE;
            let ([x0, y0], [x1, y1]) = (layout.cell(a - slack), layout.cell(b + slack));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    layout.cells[y * GRID + x].push(t as u32);
                }
            }
        }
        layout
    }

    fn corners(&self, t: usize) -> [&og_render_data::Vertex; 3] {
        [0, 1, 2].map(|k| &self.mesh.vertices[self.mesh.indices[t * 3 + k] as usize])
    }

    fn cell(&self, uv: Vec2) -> [usize; 2] {
        ((uv - self.low) * self.scale)
            .to_array()
            .map(|x| (x.max(0.0) as usize).min(GRID - 1))
    }

    /// The point of the surface at `uv`, as `into` gives it: of several, on
    /// a layout two sides share, the nearest to `p`.
    fn find(&self, uv: Vec2, into: impl Fn(Vec3) -> Vec3, p: Vec3) -> Option<Vec3> {
        let [x, y] = self.cell(uv);
        let mut best: Option<(f32, Vec3)> = None;
        for &t in &self.cells[y * GRID + x] {
            let [a, b, c] = self.corners(t as usize);
            let (o, e, f) = (Vec2::from(a.uv), Vec2::from(b.uv), Vec2::from(c.uv));
            let (e, f, d) = (e - o, f - o, uv - o);
            let area = e.perp_dot(f);
            if area == 0.0 {
                continue;
            }
            let (u, v) = (d.perp_dot(f) / area, e.perp_dot(d) / area);
            if u.min(v).min(1.0 - u - v) < -EDGE {
                continue;
            }
            let at = |v: &og_render_data::Vertex| Vec3::from(v.position);
            let q = into(at(a) * (1.0 - u - v) + at(b) * u + at(c) * v);
            let far = q.distance_squared(p);
            if best.is_none_or(|(d, _)| far < d) {
                best = Some((far, q));
            }
        }
        best.map(|(_, q)| q)
    }
}
