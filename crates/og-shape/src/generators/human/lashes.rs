//! Eyelashes: tapered hairs rooted along both lids' edges, fanned out from
//! the middle and curled up.
use super::Model;
use glam::DVec3;
use og_core::math::double::{atan2, cos, pow, sin};
use og_core::rng::Rng;
use std::f64::consts::{PI, TAU};

const JOINTS: u32 = 6;

/// Positions, normals, uvs and faces. A hair's uv is its radius there (m),
/// which a material's least width draws by, and how far along it is.
pub(super) type Strands = (Vec<DVec3>, Vec<DVec3>, Vec<[f64; 2]>, Vec<[u32; 3]>);

/// Adds a hair through `way`, places with the way it points there: three
/// sided and `thick` in radius at the root, running to a point.
pub(super) fn strand(out: &mut Strands, way: &[(DVec3, DVec3)], thick: f64) {
    let first = out.0.len() as u32;
    let last = way.len().saturating_sub(1) as u32;
    for (k, (p, d)) in (0u32..).zip(way) {
        let x = f64::from(k) / f64::from(last.max(1));
        let radius = thick * pow(1.0 - x, 0.7) + 4e-6;
        let a = d.cross(DVec3::Z).normalize_or_zero();
        let b = d.cross(a);
        for z in 0..3 {
            let turn = TAU * f64::from(z) / 3.0;
            let n = a * cos(turn) + b * sin(turn);
            out.0.push(*p + n * radius);
            out.1.push(n);
            out.2.push([radius, x]);
        }
    }
    for k in 0..last {
        for z in 0..3 {
            let a = first + k * 3 + z;
            let b = first + k * 3 + (z + 1) % 3;
            out.3.extend([[a, b, b + 3], [a, b + 3, a + 3]]);
        }
    }
}

pub(super) fn lids(m: &Model, rest: &[DVec3], side: f64) -> [Vec<usize>; 2] {
    let group = |n: &str| m.head_groups.mask(n);
    let bits = &m.head_groups.bits;
    // The outer skin and the socket's lining share the lids' edge.
    let mut ring: Vec<usize> = (0..rest.len())
        .filter(|&i| {
            bits[i] & group("skin_exterior") != 0
                && bits[i] & group("eye_sockets") != 0
                && rest[i].x * side > 0.0
        })
        .collect();
    if ring.len() < 4 {
        return Default::default();
    }
    let middle = ring.iter().map(|&i| rest[i]).sum::<DVec3>() / ring.len() as f64;
    let turn = |i: usize| atan2(rest[i].y - middle.y, rest[i].x - middle.x);
    ring.sort_by(|&a, &b| turn(a).total_cmp(&turn(b)).then(a.cmp(&b)));
    let across = |k: &usize| rest[ring[*k]].x * side;
    let ends = 0..ring.len();
    let inner = ends
        .clone()
        .min_by(|a, b| across(a).total_cmp(&across(b)))
        .unwrap_or(0);
    ring.rotate_left(inner);
    let across = |k: &usize| rest[ring[*k]].x * side;
    let outer = ends
        .max_by(|a, b| across(a).total_cmp(&across(b)))
        .unwrap_or(0);
    let mut upper = ring[..=outer].to_vec();
    let mut lower = ring[outer..].to_vec();
    lower.push(ring[0]);
    lower.reverse();
    let height = |l: &[usize]| l.iter().map(|&i| rest[i].y).sum::<f64>() / l.len() as f64;
    if height(&upper) < height(&lower) {
        core::mem::swap(&mut upper, &mut lower);
    }
    [upper, lower]
}

/// One eye's lashes on lids at `now`, rooted where `rest` puts them, so every
/// expression has the same hairs. `side`: 1 the left eye, -1 the right.
pub(super) fn lashes(m: &Model, rest: &[DVec3], now: &[DVec3], side: f64, size: f64) -> Strands {
    let group = |n: &str| m.head_groups.mask(n);
    let bits = &m.head_groups.bits;
    let mut out = Strands::default();
    let [upper, lower] = lids(m, rest, side);
    if upper.is_empty() {
        return out;
    }
    let ball = group(if side > 0.0 { "left_eye" } else { "right_eye" });
    let eye: Vec<DVec3> = (0..now.len())
        .filter(|&i| bits[i] & ball != 0 && bits[i] & group("eye_exteriors") != 0)
        .map(|i| rest[i])
        .collect();
    let centre = eye.iter().sum::<DVec3>() / eye.len().max(1) as f64;
    let mut rng = Rng::new(if side > 0.0 { 78 } else { 76 });
    for (line, top, count) in [(&upper, true, 150), (&lower, false, 96)] {
        let mut along = vec![0.0];
        for w in line.windows(2) {
            along.push(along[along.len() - 1] + rest[w[0]].distance(rest[w[1]]));
        }
        let length = along[along.len() - 1].max(1e-9);
        let root = |t: f64| {
            let s = t * length;
            let k = along.partition_point(|&a| a <= s).clamp(1, line.len() - 1);
            let f = (s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-12);
            now[line[k - 1]].lerp(now[line[k]], f.clamp(0.0, 1.0))
        };
        for h in 0..count {
            let h = f64::from(h);
            let t = (h + rng.range(-0.4, 0.4)) / f64::from(count) * 0.93 + 0.05;
            let t = t.clamp(0.03, 0.985);
            let mut p = root(t);
            // A spread like a bell's: the sum of three even draws.
            let stray: f64 = (0..3).map(|_| rng.range(-0.1, 0.1)).sum();
            let mut fan = (t - 0.42) * 1.15 + 0.10 * sin(h * 0.9) + stray;
            if !top {
                // The lower lid's hairs meet at their tips, in threes.
                fan = (t - 0.42) * 1.15 + 0.3 * stray + 0.09 * (1.0 - h % 3.0);
            }
            let away = (p - centre).normalize_or_zero();
            let full = sin(PI * (t * 0.86 + 0.07)).clamp(0.0, 1.0);
            let long = if top { 0.0074 } else { 0.0042 }
                * pow(full, 0.55)
                * (0.72 + 0.45 * t)
                * rng.range(0.68, 1.08)
                * size;
            let start = (away
                + DVec3::X * (side * fan)
                + DVec3::new(0.0, if top { -0.12 } else { -0.42 }, 0.12))
            .normalize_or_zero();
            let curl = DVec3::Y * if top { 1.25 } else { 0.6 };
            if top {
                p += away * 0.0002;
            }
            let thick = if top { 0.000085 } else { 0.00006 } * rng.range(0.8, 1.15);
            let way: Vec<(DVec3, DVec3)> = (0..=JOINTS)
                .map(|k| {
                    let x = f64::from(k) / f64::from(JOINTS);
                    let d = (start + curl * (x * 1.05)).normalize_or_zero();
                    let at = p;
                    p += d * (long / f64::from(JOINTS));
                    (at, d)
                })
                .collect();
            strand(&mut out, &way, thick * size);
        }
    }
    out
}
