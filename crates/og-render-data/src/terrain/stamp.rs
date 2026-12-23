//! Deterministic projection of a terrain stamp onto a ground's grid of
//! samples ([`super::edits`]); heights and depth are the terrain's metres.

use super::edits::Rect;
use glam::{DVec2, DVec3};

/// The most points a stamp may cover: a terrain's most samples.
const MOST: u64 = 4097 * 4097;

/// The lowest triangle over each grid sample (or cell centre), x and z in
/// samples of the grid; of `within` alone, when given. Uncovered points are
/// infinite. Barycentrics use f64, including shared edges.
fn underside(
    triangles: &[[DVec3; 3]],
    cells: bool,
    within: Option<Rect>,
) -> Result<Option<(Rect, Vec<f32>)>, String> {
    let shift = if cells { 0.5 } else { 0.0 };
    // Per triangle, the points its box holds.
    let held = |t: &[DVec3; 3]| {
        let p = t.map(|v| DVec2::new(v.x, v.z) - shift);
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.is_nan() || area.abs() <= 1e-12 {
            return None;
        }
        let (mut lo, mut hi) = (
            p[0].min(p[1]).min(p[2]).ceil(),
            p[0].max(p[1]).max(p[2]).floor(),
        );
        if let Some(r) = within {
            let from = DVec2::new(f64::from(r.start[0]), f64::from(r.start[1]));
            let cut = if cells { 2.0 } else { 1.0 };
            lo = lo.max(from);
            hi = hi.min(from + DVec2::new(f64::from(r.size[0]), f64::from(r.size[1])) - cut);
        }
        (lo.x <= hi.x && lo.y <= hi.y).then_some((p, area, lo, hi))
    };
    let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
    for (_, _, a, b) in triangles.iter().filter_map(held) {
        (lo, hi) = (lo.min(a), hi.max(b));
    }
    if lo.x > hi.x {
        return Ok(None);
    }
    let size = hi - lo + 1.0;
    if size.x * size.y > MOST as f64 {
        return Err(format!(
            "the stamp's mesh lies over {} × {} of the ground's points; at most {MOST}: stamp it in parts",
            size.x, size.y
        ));
    }
    let (w, h) = (size.x as usize, size.y as usize);
    let mut lowest = vec![f32::INFINITY; w * h];
    // The rectangle of the points covered.
    let (mut first, mut last) = ([usize::MAX; 2], [0usize; 2]);
    for (t, (p, area, a, b)) in triangles.iter().filter_map(|t| Some((t, held(t)?))) {
        let eps = -1e-9 * area.abs();
        for r in (a.y - lo.y) as usize..=(b.y - lo.y) as usize {
            for c in (a.x - lo.x) as usize..=(b.x - lo.x) as usize {
                let q = lo + DVec2::new(c as f64, r as f64);
                let w0 = (p[2] - p[1]).perp_dot(q - p[1]) * area.signum();
                let w1 = (p[0] - p[2]).perp_dot(q - p[2]) * area.signum();
                let w2 = (p[1] - p[0]).perp_dot(q - p[0]) * area.signum();
                if w0 < eps || w1 < eps || w2 < eps {
                    continue;
                }
                let y = (w0 * t[0].y + w1 * t[1].y + w2 * t[2].y) / area.abs();
                lowest[r * w + c] = lowest[r * w + c].min(y as f32);
                first = [first[0].min(c), first[1].min(r)];
                last = [last[0].max(c), last[1].max(r)];
            }
        }
    }
    if first[0] > last[0] {
        return Ok(None);
    }
    let out = (first[1]..=last[1])
        .flat_map(|r| &lowest[r * w + first[0]..=r * w + last[0]])
        .copied()
        .collect();
    let rect = Rect {
        start: [lo.x as i32 + first[0] as i32, lo.y as i32 + first[1] as i32],
        size: [0, 1].map(|k| (last[k] - first[k] + 1) as u32),
    };
    Ok(Some((rect, out)))
}

/// Carve heights (`NaN`: uncovered), or covered cells as 0/1 for a hole.
/// Only interior samples go below the underside by `depth`; the footprint
/// edge meets the mesh itself, rather than exposing a trench beside it.
pub fn patch(
    triangles: &[[DVec3; 3]],
    hole: bool,
    depth: f32,
    within: Option<Rect>,
) -> Result<Option<(Rect, Vec<f32>)>, String> {
    let Some((rect, lowest)) = underside(triangles, hole, within)? else {
        return Ok(None);
    };
    let [w, h] = rect.size;
    let covered = |c: i64, r: i64| {
        c >= 0
            && r >= 0
            && c < w as i64
            && r < h as i64
            && lowest[(r * w as i64 + c) as usize].is_finite()
    };
    let values = lowest
        .iter()
        .enumerate()
        .map(|(k, y)| {
            let (c, r) = ((k as u32 % w) as i64, (k as u32 / w) as i64);
            let inner =
                covered(c - 1, r) && covered(c + 1, r) && covered(c, r - 1) && covered(c, r + 1);
            match (y.is_finite(), hole) {
                (false, true) => 0.0,
                (true, true) => 1.0,
                (true, false) if inner => y - depth,
                (true, false) => *y,
                (false, false) => f32::NAN,
            }
        })
        .collect();
    Ok(Some((rect, values)))
}

/// Lays a patch on terrain data and its halo; answers the field's own
/// samples or cells it covers.
pub(super) fn apply(d: &mut super::TerrainData, hole: bool, rect: &Rect, values: &[f32]) -> u32 {
    if hole {
        return super::edit::cut_where(d, rect, |i| values[i] == 1.0);
    }
    let past = i64::from(d.halo_samples());
    let (cols, rows) = (i64::from(d.columns), i64::from(d.rows));
    let first = [0, 1].map(|k| i64::from(rect.start[k]) - i64::from(d.start[k]));
    let over = [(0, cols), (1, rows)]
        .map(|(k, n)| first[k].max(-past)..(first[k] + i64::from(rect.size[k])).min(n + past));
    let heights = std::sync::Arc::make_mut(&mut d.heights);
    let mut halo = d
        .halo
        .as_mut()
        .map(|h| std::sync::Arc::make_mut(&mut h.heights));
    let mut covered = 0;
    let [columns, down] = over;
    for r in down {
        for c in columns.clone() {
            let v = values[((r - first[1]) * i64::from(rect.size[0]) + c - first[0]) as usize];
            if v.is_nan() {
                continue;
            }
            if (0..cols).contains(&c) && (0..rows).contains(&r) {
                let h = &mut heights[(r * cols + c) as usize];
                *h = h.min(v);
                covered += 1;
            } else if let Some(halo) = &mut halo {
                let h = &mut halo[((r + past) * (cols + 2 * past) + c + past) as usize];
                *h = h.min(v);
            }
        }
    }
    covered
}
