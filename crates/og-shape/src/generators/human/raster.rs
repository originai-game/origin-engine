//! A small depth buffer: which face of a mesh is in front, for rules that
//! ask what a viewer sees.
use glam::DVec3;

/// Per pixel, row by row: the nearest depth and its face, `u32::MAX` for none.
pub(super) struct Depth {
    pub depth: Vec<f64>,
    pub face: Vec<u32>,
}

/// Draws `faces` with their corners at `place`: pixels across and down, and
/// a depth that grows away.
pub(super) fn draw(
    faces: &[[u32; 3]],
    width: usize,
    height: usize,
    place: impl Fn(u32) -> DVec3,
) -> Depth {
    let mut out = Depth {
        depth: vec![f64::INFINITY; width * height],
        face: vec![u32::MAX; width * height],
    };
    for (k, f) in faces.iter().enumerate() {
        let [a, b, c] = f.map(&place);
        let area = (b - a).truncate().perp_dot((c - a).truncate());
        if area.abs() < 1e-12 {
            continue;
        }
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let span = |lo: f64, hi: f64, n: usize| {
            let from = lo.floor().max(0.0) as usize;
            from..((hi.ceil() + 1.0).max(0.0) as usize).min(n)
        };
        for y in span(lo.y, hi.y, height) {
            for x in span(lo.x, hi.x, width) {
                let p = DVec3::new(x as f64 + 0.5, y as f64 + 0.5, 0.0);
                let side =
                    |a: DVec3, b: DVec3| (a - p).truncate().perp_dot((b - p).truncate()) / area;
                let (u, v) = (side(b, c), side(c, a));
                let w = 1.0 - u - v;
                if u < -1e-5 || v < -1e-5 || w < -1e-5 {
                    continue;
                }
                let z = u * a.z + v * b.z + w * c.z;
                let i = y * width + x;
                if z < out.depth[i] {
                    out.depth[i] = z;
                    out.face[i] = k as u32;
                }
            }
        }
    }
    out
}
