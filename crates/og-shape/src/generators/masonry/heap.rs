//! What fell of a wall, lying at its foot: some stones whole, the rest
//! crushed to a bank of earth against both its faces. What lies there is
//! the share the game says is left of what the wall lost, less where more
//! fell from less, and never in the way through an opening.

use glam::{DMat3, DVec2, DVec3};
use og_core::hash::mix64;
use og_core::math::double;

use super::{Block, End, Face, Laid, Masonry, Path, stone, tint, unit};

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
    size: DVec3,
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

/// The heap of `f`, `thickness` thick, that lost `lost` ([`Laid::lost`]), of
/// which the share `left` still lies there; `ground` is the height at a
/// place of the plan. Its core is the earth.
pub fn heap(
    f: &Face,
    thickness: f64,
    lost: &[Lost],
    left: f64,
    ground: &dyn Fn(DVec2) -> f64,
    m: &Masonry,
    seed: u64,
) -> Result<Laid, String> {
    m.check()?;
    if !(0.0..=1.0).contains(&left) {
        return Err(format!("masonry: a heap's left is 0 to 1, not {left}"));
    }
    let path = Path::new(f, [None, None])?;
    let length = path.length();
    let total = left * lost.iter().map(Lost::volume).sum::<f64>();
    let mut out = Laid::default();
    if total <= 1e-6 {
        return Ok(out);
    }
    // The room inside a ring.
    let room = if f.closed {
        1.2 * super::area(&f.points) / length - thickness
    } else {
        f64::INFINITY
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
        let round = 0.5 * size.x.max(size.z);
        let place = (0..8u64).find_map(|t| {
            let d = |k: u64| draw(16 + 4 * t + k);
            // Most lie near the wall, a few rolled far.
            let away = round + (0.25 + 0.4 * l.y) * d(0) * d(0).sqrt();
            let depth = if d(1) < 0.5 {
                away
            } else {
                -thickness - away.min(0.7 * room)
            };
            let s = l.s + 1.6 * (d(2) - 0.5);
            if !f.closed && (s < round || s > length - round) {
                return None;
            }
            let p = path.at(s, depth);
            let free = lying
                .iter()
                .all(|o| o.at.distance(p) > 0.85 * (round + 0.5 * o.size.x.max(o.size.z)));
            (free && clear(p) > round + 0.1).then_some(p)
        });
        if let Some(at) = place {
            whole += volume;
            lying.push(Lying { at, size, seed: h });
        }
    }

    // The bank: how much lies along the wall, spread from where it fell.
    let n = (length / (0.6 * m.course)).ceil().clamp(4.0, 4096.0) as usize;
    let step = length / n as f64;
    let share: Vec<f64> = (0..=n)
        .map(|i| {
            let s = i as f64 * step;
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
    // Heights on a grid along the wall and out from it.
    let side = |outer: bool, scale: f64| -> Vec<[DVec3; ACROSS]> {
        (0..=n)
            .map(|i| {
                let i = if f.closed && i == n { 0 } else { i };
                let s = i as f64 * step;
                // Lumps larger than its stations, the same all round a ring.
                let foot = path.at(s, 0.0);
                let lump = |k: u64, wide: f64, p: DVec2| {
                    let k = seed ^ k ^ u64::from(outer) << 8;
                    stone::noise(k, p.extend(0.0) / wide) - 0.5
                };
                let h = high(i, scale) * (1.0 + 0.7 * lump(1, 1.3, foot));
                let wide = WIDE * h * (1.0 + 0.6 * lump(2, 0.9, foot));
                let wide = wide.min(if outer { 2.5 } else { 0.7 * room });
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
    for (outer, g) in [(true, &sides[0]), (false, &sides[1])] {
        let first = out.core.positions.len() as u32;
        let at = |p: DVec3| {
            let plan = DVec2::new(p.x, p.z);
            let under = if p.y < 0.01 { UNDER } else { 0.0 };
            DVec3::new(p.x, ground(plan) + p.y - under, -p.z)
        };
        let g3: Vec<[DVec3; ACROSS]> = g.iter().map(|r| r.map(at)).collect();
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
                let u = i as f64 * step;
                let v = r[0].distance(*p);
                out.core.uvs.push([u as f32, v as f32]);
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

    // Each stone lies on the bank, sunk a little into it.
    let bank = |p: DVec2| -> f64 {
        sides
            .iter()
            .flatten()
            .flatten()
            .map(|q| (p.distance_squared(DVec2::new(q.x, q.z)), q.y))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|q| q.0 < m.course * m.course)
            .map_or(0.0, |q| q.1)
    };
    for l in &lying {
        let draw = |k: u64| unit(mix64(l.seed ^ k));
        // Flat on its largest face more or less, any way round.
        let turn = DMat3::from_cols(DVec3::X, DVec3::NEG_Z, DVec3::Y);
        let angle = |v: f64| double::sin_cos(v);
        let (sy, cy) = angle(double::TAU * draw(0x60));
        let (sx, cx) = angle(0.6 * (draw(0x61) - 0.5));
        let (sz, cz) = angle(0.6 * (draw(0x62) - 0.5));
        let yaw = DMat3::from_cols_array(&[cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy]);
        let tilt = DMat3::from_cols_array(&[1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx])
            * DMat3::from_cols_array(&[cz, sz, 0.0, -sz, cz, 0.0, 0.0, 0.0, 1.0]);
        let pose = yaw
            * tilt
            * if l.size.z < l.size.y {
                turn
            } else {
                DMat3::IDENTITY
            };
        let half = l.size / 2.0;
        // How far it reaches down from its middle.
        let down = (pose.transpose() * DVec3::Y).abs().dot(half);
        let base = ground(l.at) + bank(l.at);
        let middle = DVec3::new(l.at.x, base + down * (0.7 - 0.55 * draw(0x64)), -l.at.y);
        let place = |p: DVec2, d: f64| middle + pose * p.extend(d);
        let block = Block {
            outline: [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                .map(|c| DVec2::from_array(c) * half.truncate())
                .to_vec(),
            d: [-half.z, half.z],
            shown: [true; 2],
            ends: [End::Free; 2],
            torn: true,
            seed: l.seed,
        };
        stone::prism(&mut out.collision, &block.outline, block.d, &[], &place);
        stone::stone(&mut out.stones, &mut out.breaks, &block, m, &[], &place);
        tint(&mut out, l.seed, m);
    }
    Ok(out)
}
