//! Which curtain segments a view ray may meet, by its azimuth.
//!
//! A view ray's ground track, in the azimuthal equidistant map about the
//! viewer, is the half-line out from the viewer at the ray's azimuth. A
//! quadratic segment lies in the triangle of its control points, so it can
//! meet only the half-lines whose azimuth is within the triangle's: each
//! of [`BINS`] equal sectors round the viewer lists the segments whose
//! triangle reaches into it, and the sky's shader (`sky_aurora.wgsl`)
//! meets the segments of its ray's sector exactly.

use super::curtains::Curtain;

/// The sectors round the viewer.
pub(super) const BINS: usize = 2048;

/// The sectors' lists: per sector the first entry and the count, and the
/// entries, each a curtain and the index of its segment's first control
/// point (segment s is the B-spline's between points s, s + 1, s + 2).
pub(super) struct Bins {
    pub first: Vec<u32>,
    pub count: Vec<u32>,
    pub entries: Vec<[u16; 2]>,
}

/// The sectors' lists of `curtains`' segments, at most `capacity` entries
/// (a list past it is cut short; the map holds several times what the
/// densest display needs).
pub(super) fn bins(curtains: &[Curtain], capacity: usize) -> Bins {
    let mut lists: Vec<Vec<[u16; 2]>> = vec![Vec::new(); BINS];
    let sector = std::f32::consts::TAU / BINS as f32;
    for (c, curtain) in curtains.iter().enumerate() {
        let p = &curtain.points;
        for s in 0..p.len().saturating_sub(2) {
            // Faded out at the arc's ends: nothing to meet.
            if p[s][2].max(p[s + 1][2]).max(p[s + 2][2]) <= 0.0 {
                continue;
            }
            let at = |i: usize| glam::Vec2::new(p[i][0], p[i][1]);
            let b = [
                (at(s) + at(s + 1)) * 0.5,
                at(s + 1),
                (at(s + 1) + at(s + 2)) * 0.5,
            ];
            let (lo, hi) = if around_viewer(&b) {
                (0, BINS - 1)
            } else {
                let middle = b[1].y.atan2(b[1].x);
                let turn = |v: glam::Vec2| {
                    let d = v.y.atan2(v.x) - middle;
                    middle + (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI
                };
                let (a0, a2) = (turn(b[0]), turn(b[2]));
                let (lo, hi) = (a0.min(a2).min(middle), a0.max(a2).max(middle));
                let index = |a: f32| ((a + std::f32::consts::PI) / sector).floor() as i64;
                // A sector either side: the shader's azimuth is a float of
                // its own.
                let (lo, hi) = (index(lo) - 1, index(hi) + 1);
                if hi - lo + 1 >= BINS as i64 {
                    (0, BINS - 1)
                } else {
                    (
                        lo.rem_euclid(BINS as i64) as usize,
                        hi.rem_euclid(BINS as i64) as usize,
                    )
                }
            };
            let entry = [c as u16, s as u16];
            let mut k = lo;
            loop {
                lists[k].push(entry);
                if k == hi {
                    break;
                }
                k = (k + 1) % BINS;
            }
        }
    }
    let mut out = Bins {
        first: Vec::with_capacity(BINS),
        count: Vec::with_capacity(BINS),
        entries: Vec::new(),
    };
    for list in lists {
        let room = capacity.saturating_sub(out.entries.len());
        let n = list.len().min(room);
        out.first.push(out.entries.len() as u32);
        out.count.push(n as u32);
        out.entries.extend_from_slice(&list[..n]);
    }
    out
}

/// Whether the triangle `b` holds the viewer (or nearly touches it): a
/// segment passing overhead reaches every azimuth.
fn around_viewer(b: &[glam::Vec2; 3]) -> bool {
    if b.iter().any(|p| p.length() < 1e-3) {
        return true;
    }
    let side = |p: glam::Vec2, q: glam::Vec2| p.perp_dot(q);
    let (s0, s1, s2) = (side(b[0], b[1]), side(b[1], b[2]), side(b[2], b[0]));
    (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0)
}
