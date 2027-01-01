//! What fell of a wall, lying at its foot: some stones whole, the rest
//! crushed to a bank of earth against both its faces. What lies there is
//! the share the game says is left of what the wall lost, less where more
//! fell from less, and never in a wall or in the way through an opening.

use glam::{DMat3, DVec2, DVec3};
use og_core::hash::mix64;
use og_core::math::double;

use super::{Block, Cut, End, Face, Laid, Masonry, Path, stone, tint, unit};

/// A stone the wall lost: how far along its face, how high it stood, and
/// its length, height and depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lost {
    pub s: f64,
    pub y: f64,
    pub size: [f64; 3],
}

impl Lost {
    fn volume(&self) -> f64 {
        self.size.iter().product()
    }
}

/// A stone lying in the heap.
struct Lying {
    at: DVec2,
    /// How far it reaches round its middle.
    round: f64,
    size: DVec3,
    /// Which of [`PIECES`] it is.
    piece: usize,
    seed: u64,
}

/// The pieces a stone breaks into, the largest first: the share of the heap
/// that is stone once they lie there, and their size to the stone's. The
/// rest is earth.
const PIECES: [(f64, f64); 4] = [(0.22, 1.0), (0.3, 0.62), (0.35, 0.38), (0.38, 0.24)];
/// The bank's width to its height at the wall.
const WIDE: f64 = 2.0;
/// How far its edge runs on under the ground.
const UNDER: f64 = 0.04;
/// The most a bank reaches out from the wall.
const MOST: f64 = 2.5;

/// `walls` as one face, end to end, and how far along it each begins.
fn joined(walls: &[(&Face, &[Lost])]) -> Result<(Face, Vec<f64>), String> {
    let mut out = Face {
        points: Vec::new(),
        closed: false,
        corners: [None; 2],
        cuts: Vec::new(),
        broken: Vec::new(),
    };
    let mut starts = Vec::with_capacity(walls.len());
    let mut along = 0.0;
    for (f, _) in walls {
        let first = *f
            .points
            .first()
            .ok_or("masonry: a face has two points or more")?;
        if f.closed && walls.len() > 1 {
            return Err("masonry: a closed face heaps by itself".into());
        }
        match out.points.last() {
            Some(p) if p.distance(first) > 1e-6 => {
                return Err("masonry: the faces of a heap follow one another end to end".into());
            }
            Some(_) => {}
            None => out.points.push(first),
        }
        starts.push(along);
        out.cuts.extend(f.cuts.iter().map(|c| Cut {
            s: c.s.map(|s| s + along),
            ..*c
        }));
        out.points.extend(&f.points[1..]);
        along += f
            .points
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .sum::<f64>();
        out.closed = f.closed;
    }
    if out.points.len() > 3 && out.points[0].distance(out.points[out.points.len() - 1]) < 1e-6 {
        out.points.pop();
        out.closed = true;
    }
    Ok((out, starts))
}

/// The heap of `walls`, `thickness` thick: the faces of one wall in order
/// ([`super::faces`]), each with what it lost ([`Laid::lost`]), of which the
/// share `left` still lies there; `ground` is the height at a place of the
/// plan. Its core is the earth.
pub fn heap(
    walls: &[(&Face, &[Lost])],
    thickness: f64,
    left: f64,
    ground: &dyn Fn(DVec2) -> f64,
    m: &Masonry,
    seed: u64,
) -> Result<Laid, String> {
    m.check()?;
    if !(0.0..=1.0).contains(&left) {
        return Err(format!("masonry: a heap's left is 0 to 1, not {left}"));
    }
    let shown = m.drawn(thickness);
    let mut out = Laid::default();
    let (f, starts) = joined(walls)?;
    let lost: Vec<Lost> = (walls.iter().zip(starts))
        .flat_map(|((_, lost), at)| lost.iter().map(move |l| Lost { s: l.s + at, ..*l }))
        .collect();
    let total = left * lost.iter().map(Lost::volume).sum::<f64>();
    if total <= 1e-6 {
        return Ok(out);
    }
    let path = Path::new(&f, [None, None])?;
    let length = path.length();
    // How far a place of the plan is from the wall's outer face. A place
    // `d` straight out of a face is nearer than `d` once another part of
    // the wall is nearer: across a small ring, or round a corner.
    let edges = path.points.len() - 1;
    let far = |p: DVec2| {
        (0..edges)
            .map(|i| {
                let (a, b) = (path.points[i], path.points[i + 1]);
                let e = b - a;
                p.distance_squared(a + e * ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0))
            })
            .fold(f64::INFINITY, f64::min)
            .sqrt()
    };
    // The place `d` clear of the wall on one side of it, if it is that.
    let beside = |s: f64, outer: bool, d: f64| {
        let depth = if outer { d } else { -thickness - d };
        let p = path.at(s, depth);
        (far(p) >= depth.abs() - 1e-6).then_some(p)
    };
    // The room beside the wall there, up to `MOST`.
    let reach = |s: f64, outer: bool| {
        if beside(s, outer, MOST).is_some() {
            return MOST;
        }
        let (mut a, mut b) = (0.0, MOST);
        for _ in 0..10 {
            let mid = (a + b) / 2.0;
            *(if beside(s, outer, mid).is_some() {
                &mut a
            } else {
                &mut b
            }) = mid;
        }
        a
    };
    // How clear of every way through the wall a place is, in metres; a way
    // runs straight out of its opening to both sides.
    let ways: Vec<(DVec2, DVec2, f64)> = f
        .cuts
        .iter()
        .filter(|c| c.y[0] < ground(path.at((c.s[0] + c.s[1]) / 2.0, 0.0)) + 0.6)
        .map(|c| {
            let (a, b) = (path.at(c.s[0], 0.0), path.at(c.s[1], 0.0));
            ((a + b) / 2.0, (b - a).normalize(), a.distance(b) / 2.0)
        })
        .collect();
    let clear = |p: DVec2| {
        ways.iter()
            .filter(|(mid, e, _)| (p - *mid).perp_dot(*e).abs() < thickness + 2.5)
            .map(|(mid, e, half)| (p - *mid).dot(*e).abs() - half)
            .fold(f64::INFINITY, f64::min)
    };

    // Whole stones first, in no order, while they are few enough.
    let mut order: Vec<(u64, &Lost)> = lost
        .iter()
        .enumerate()
        .map(|(i, l)| {
            (
                mix64(seed ^ (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)),
                l,
            )
        })
        .collect();
    order.sort_by_key(|(h, _)| *h);
    let mut lying: Vec<Lying> = Vec::new();
    let mut whole = 0.0;
    // The large pieces of every stone come before the small, which find room
    // between them.
    let pieces = (0..PIECES.len()).flat_map(|k| order.iter().map(move |(h, l)| (k, *h, *l)));
    for (piece, h, l) in pieces {
        let h = mix64(h ^ (piece as u64) << 32);
        let draw = |k: u64| unit(mix64(h ^ k));
        // Many broke when they hit.
        let (share, scale) = PIECES[piece];
        let part = |k: u64| scale * (0.55 + 0.45 * draw(k));
        let size = DVec3::new(
            l.size[0].min(1.6 * m.length) * part(1),
            l.size[1] * part(2).max(0.8 * scale),
            l.size[2].min(m.bed) * part(3).max(0.7 * scale),
        );
        let volume = size.element_product();
        if draw(4) > 0.8 || size.min_element() < 0.12 * m.course || whole + volume > share * total {
            continue;
        }
        // Any way round it lies on its largest face, a little tilted.
        let thin = size.min_element();
        let round = 0.5 * (size.length_squared() - thin * thin).sqrt() + 0.25 * thin;
        let place = (0..8u64).find_map(|t| {
            let d = |k: u64| draw(16 + 4 * t + k);
            // Most lie near the wall, a few rolled far.
            let away = round + (0.25 + 0.4 * l.y) * d(0) * d(0).sqrt();
            let s = l.s + 1.6 * (d(2) - 0.5);
            if !f.closed && (s < round || s > length - round) {
                return None;
            }
            let p = beside(s, d(1) < 0.5, away)?;
            let free = lying
                .iter()
                .all(|o| o.at.distance(p) > 0.75 * (round + o.round));
            (free && clear(p) > round + 0.1).then_some(p)
        });
        if let Some(at) = place {
            whole += volume;
            lying.push(Lying {
                at,
                round,
                size,
                piece,
                seed: h,
            });
        }
    }

    // The bank: how much lies along the wall, spread from where it fell.
    // It has a station at each of the wall's bends.
    let mut stations = Vec::new();
    for w in path.s.windows(2) {
        let k = ((w[1] - w[0]) / (0.6 * m.course)).ceil().clamp(1.0, 4096.0) as usize;
        stations.extend((0..k).map(|i| w[0] + (w[1] - w[0]) * i as f64 / k as f64));
    }
    let n = stations.len();
    stations.push(length);
    let share: Vec<f64> = stations
        .iter()
        .map(|&s| {
            let near: f64 = lost
                .iter()
                .map(|l| {
                    let apart = (s - l.s).abs();
                    let apart = if f.closed {
                        apart.min((length - apart).abs())
                    } else {
                        apart
                    };
                    l.volume() * (1.0 - apart / 1.5).max(0.0)
                })
                .sum();
            let end = if f.closed {
                1.0
            } else {
                (s.min(length - s) / 0.6).min(1.0)
            };
            near * end
        })
        .collect();
    let most = share.iter().copied().fold(0.0, f64::max);
    if most <= 0.0 {
        return Ok(out);
    }
    // Its height at the wall for a scale, and over a place beside it.
    let high = |i: usize, scale: f64| scale * (share[i] / most).sqrt();
    const ACROSS: usize = 7;
    let room = [false, true]
        .map(|outer| -> Vec<f64> { stations.iter().map(|&s| 0.95 * reach(s, outer)).collect() });
    // Heights on a grid along the wall and out from it.
    let side = |outer: bool, scale: f64| -> Vec<[DVec3; ACROSS]> {
        (0..=n)
            .map(|i| {
                let i = if f.closed && i == n { 0 } else { i };
                let s = stations[i];
                // Lumps larger than its stations, the same all round a ring.
                let foot = path.at(s, 0.0);
                let lump = |k: u64, wide: f64, p: DVec2| {
                    let k = seed ^ k ^ u64::from(outer) << 8;
                    stone::noise(k, p.extend(0.0) / wide) - 0.5
                };
                let h = high(i, scale) * (1.0 + 0.7 * lump(1, 1.3, foot));
                let wide = WIDE * h * (1.0 + 0.6 * lump(2, 0.9, foot));
                let wide = wide.min(room[usize::from(outer)][i]);
                // No steeper than earth lies, where there is little room.
                let h = if wide < 0.1 { 0.0 } else { h.min(wide / 1.2) };
                std::array::from_fn(|k| {
                    let t = k as f64 / (ACROSS - 1) as f64;
                    let d = t * wide - if k == 0 { 0.05 } else { 0.0 };
                    let p = path.at(s, if outer { d } else { -thickness - d });
                    let fall = (1.0 - t) * (1.0 - t).sqrt();
                    let open = (clear(p) / 0.8).clamp(0.0, 1.0);
                    let lump = 1.0 + 0.5 * lump(3, 0.35, p);
                    DVec3::new(p.x, h * fall * lump * open, p.y)
                })
            })
            .collect()
    };
    let volume = |g: &[[DVec3; ACROSS]]| -> f64 {
        let mut v = 0.0;
        for w in g.windows(2) {
            for k in 0..ACROSS - 1 {
                let q = [w[0][k], w[1][k], w[1][k + 1], w[0][k + 1]];
                let plan = q.map(|p| DVec2::new(p.x, p.z));
                v += super::area(&plan).abs() * q.iter().map(|p| p.y).sum::<f64>() / 4.0;
            }
        }
        v
    };
    let mut scale = 0.5;
    let mut sides = [Vec::new(), Vec::new()];
    for _ in 0..8 {
        sides = [side(true, scale), side(false, scale)];
        let now = volume(&sides[0]) + volume(&sides[1]);
        if now <= 0.0 {
            break;
        }
        scale *= ((total - whole) / now).sqrt();
    }
    let drawn = |y: f64| if y < 0.01 { y - UNDER } else { y };
    for (outer, g) in [(true, &sides[0]), (false, &sides[1])] {
        let first = out.core.positions.len() as u32;
        let at = |p: DVec3| {
            let plan = DVec2::new(p.x, p.z);
            DVec3::new(p.x, ground(plan) + drawn(p.y), -p.z)
        };
        let g3: Vec<[DVec3; ACROSS]> = (g.iter().zip(&stations))
            .map(|(r, &s)| {
                let mut on = r.map(at);
                // Its edge in the wall is as high as at the wall's face: the
                // ground within may be the other side's.
                let face = path.at(s, if outer { UNDER } else { -thickness - UNDER });
                on[0].y = ground(face) + drawn(r[0].y);
                on
            })
            .collect();
        for (i, r) in g3.iter().enumerate() {
            for (k, p) in r.iter().enumerate() {
                let round = |j: usize| if f.closed { j % n } else { j };
                let before = g3[round(if i == 0 && f.closed {
                    n - 1
                } else {
                    i.saturating_sub(1)
                })][k];
                let after = g3[if f.closed {
                    round(i % n + 1)
                } else {
                    (i + 1).min(n)
                }][k];
                let out_way = r[(k + 1).min(ACROSS - 1)] - r[k.saturating_sub(1)];
                let nn = (after - before).cross(out_way).normalize_or_zero();
                let nn = if nn.y < 0.0 { -nn } else { nn };
                out.core.positions.push(p.as_vec3().to_array());
                out.core.normals.push(nn.as_vec3().to_array());
                // As the ground it lies on: no seam at a corner or round a
                // ring, and it is never steep.
                out.core.uvs.push([p.x as f32, p.z as f32]);
            }
        }
        for i in 0..n {
            for k in 0..ACROSS - 1 {
                if g[i][k].y.max(g[i + 1][k].y) < 0.01 {
                    continue;
                }
                let v = |i: usize, k: usize| first + (i * ACROSS + k) as u32;
                let q = [v(i, k), v(i, k + 1), v(i + 1, k + 1), v(i + 1, k)];
                let q = if outer { q } else { [q[0], q[3], q[2], q[1]] };
                out.core
                    .indices
                    .extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
            }
        }
    }
    out.collision.positions = out.core.positions.clone();
    out.collision.indices = out.core.indices.clone();

    // Each stone lies on the bank or the ground: the height there.
    let mut quads: Vec<[DVec3; 4]> = Vec::new();
    for g in &sides {
        for w in g.windows(2) {
            for k in 0..ACROSS - 1 {
                let q = [w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]];
                if q[0].y.max(q[3].y) >= 0.01 {
                    // As it is drawn: its edge runs on under the ground.
                    quads.push(q.map(|v| DVec3::new(v.x, drawn(v.y), v.z)));
                }
            }
        }
    }
    let surface = |p: DVec2| -> f64 {
        let mut over = 0.0f64;
        for q in &quads {
            let at = q.map(|v| DVec2::new(v.x, v.z) - p);
            let side = |v: fn(&DVec2) -> f64| {
                at.iter().all(|a| v(a) > 0.0) || at.iter().all(|a| v(a) < 0.0)
            };
            if side(|a| a.x) || side(|a| a.y) {
                continue;
            }
            for [i, j, k] in [[0, 1, 2], [0, 2, 3]] {
                let w = [
                    at[j].perp_dot(at[k]),
                    at[k].perp_dot(at[i]),
                    at[i].perp_dot(at[j]),
                ];
                let sum: f64 = w.iter().sum();
                if sum.abs() > 1e-12 && w.iter().all(|v| v / sum >= -1e-9) {
                    let y = (w[0] * q[i].y + w[1] * q[j].y + w[2] * q[k].y) / sum;
                    over = over.max(y);
                }
            }
        }
        ground(p) + over
    };
    for l in &lying {
        let draw = |k: u64| unit(mix64(l.seed ^ k));
        let half = l.size / 2.0;
        // Its thinnest way up, along the slope it lies on, any way round.
        let turn = if l.size.z < l.size.y {
            DMat3::from_cols(DVec3::X, DVec3::NEG_Z, DVec3::Y)
        } else {
            DMat3::IDENTITY
        };
        let step = 0.7 * l.round;
        let rise = |e: DVec2| (surface(l.at + e * step) - surface(l.at - e * step)) / (2.0 * step);
        // Plan y is -z.
        let up = DVec3::new(-rise(DVec2::X), 1.0, rise(DVec2::Y)).normalize();
        let (sn, cs) = double::sin_cos(double::TAU * draw(0x60));
        let x = DVec3::new(cs, 0.0, sn);
        let x = (x - up * x.dot(up)).normalize();
        let (sx, cx) = double::sin_cos(0.2 * (draw(0x61) - 0.5));
        let tilt = DMat3::from_cols_array(&[1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx]);
        let stand = DMat3::from_cols(x, up, x.cross(up)) * tilt;
        let pose = stand * turn;
        // Down until its underside's corners and middle all touch, and a
        // little farther.
        let flat = (turn.transpose() * half).abs();
        let under = [
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
            [0.0, 0.0],
        ]
        .map(|[a, b]| stand * DVec3::new(a * flat.x, -flat.y, b * flat.z));
        let rest = under
            .iter()
            .map(|o| surface(l.at + DVec2::new(o.x, -o.z)) - o.y)
            .fold(f64::INFINITY, f64::min);
        let sunk = 0.3 * flat.y * draw(0x64);
        let middle = DVec3::new(l.at.x, rest - sunk, -l.at.y);
        let place = |p: DVec2, d: f64| middle + pose * p.extend(d);
        let block = Block {
            outline: [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                .map(|c| DVec2::from_array(c) * half.truncate())
                .to_vec(),
            d: [-half.z, half.z],
            shown: [true; 2],
            ends: [End::Free; 2],
            torn: true,
            // A piece shows where it broke from its stone.
            snapped: [l.piece > 0, l.piece > 1],
            seed: l.seed,
        };
        stone::prism(&mut out.collision, &block.outline, block.d, &[], &place);
        stone::stone(
            &mut out.stones,
            &mut out.breaks,
            &block,
            &shown,
            &[],
            &place,
        );
        tint(&mut out, l.seed, &shown);
    }
    Ok(out)
}
