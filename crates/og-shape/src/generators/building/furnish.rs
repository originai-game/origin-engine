//! Furnishing hooks: the game's rules stand its pieces in a storey's
//! rooms, back to a wall, in a corner or in the open, each a footprint
//! that keeps clear of doorways, the stairs and the pieces placed before
//! it, and stands under a window only below the sill. A doorway keeps at
//! least [`super::PASSAGE`] clear before it on both sides, and the stairs
//! their landings. The engine finds
//! the places; which pieces, their sizes and how many are the game's.

use glam::DVec2;
use og_core::hash::splitmix64;

use super::acc::at;
use super::{Piece, rooms, yaw};

/// Metres a piece's footprint keeps off the wall it backs onto.
const GAP: f64 = 0.02;

/// Where a rule stands its pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnishAt {
    /// Back to a wall, facing into the room.
    Wall,
    /// Back to a wall and one side to the next.
    Corner,
    /// In the open, square to the room's longest wall.
    Middle,
}

/// One furnishing rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Furnish {
    /// The rooms it furnishes (indices in the interior's list); empty: all.
    pub rooms: Vec<usize>,
    pub from: u32,
    pub to: u32,
    pub at: FurnishAt,
    /// Kinds and their weights.
    pub pieces: Vec<(u32, f64)>,
    /// The footprint along the wall and out from it.
    pub width: f64,
    pub depth: f64,
    /// A piece no taller than a window's sill stands under it.
    pub height: f64,
    /// The most per room.
    pub count: u32,
    /// Metres kept from doorways, the stairs and the other pieces.
    pub clear: f64,
}

/// A stretch of a storey's walls a piece may not stand against: an
/// opening's span on the wall's inner face, `sill` above the floor (0: a
/// doorway, which also keeps `clear` free either side of it).
pub(super) struct Blocker {
    pub a: DVec2,
    pub b: DVec2,
    pub sill: f64,
}

/// A rectangle in plan: its middle, its unit axis along and half sizes
/// along it and across it.
#[derive(Clone, Copy)]
struct Rect {
    c: DVec2,
    t: DVec2,
    half: DVec2,
}

impl Rect {
    fn corners(&self) -> [DVec2; 4] {
        let (u, v) = (self.t * self.half.x, self.t.perp() * self.half.y);
        [
            self.c - u - v,
            self.c + u - v,
            self.c + u + v,
            self.c - u + v,
        ]
    }

    fn grown(&self, by: f64) -> Rect {
        Rect {
            half: self.half + DVec2::splat(by),
            ..*self
        }
    }
}

/// Whether two convex polygons overlap by more than a hair (separating
/// axes).
pub(super) fn overlap(p: &[DVec2], q: &[DVec2]) -> bool {
    for poly in [p, q] {
        let n = poly.len();
        for i in 0..n {
            let g = (poly[(i + 1) % n] - poly[i]).perp();
            let span = |s: &[DVec2]| {
                s.iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(x.dot(g)), hi.max(x.dot(g)))
                    })
            };
            let ((a0, a1), (b0, b1)) = (span(p), span(q));
            let eps = 1e-6 * g.length();
            if a1 <= b0 + eps || b1 <= a0 + eps {
                return false;
            }
        }
    }
    true
}

/// `poly` with each edge `i` moved `by[i]` toward the inside and met with
/// its neighbours.
fn inset(poly: &[DVec2], by: &[f64], inward: &[DVec2]) -> Vec<DVec2> {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let j = (i + n - 1) % n;
            let (p0, e0) = (poly[j] + inward[j] * by[j], poly[i] - poly[j]);
            let (p1, e1) = (poly[i] + inward[i] * by[i], poly[(i + 1) % n] - poly[i]);
            let den = e0.perp_dot(e1);
            if den.abs() < 1e-12 {
                p1
            } else {
                p0 + e0 * ((p1 - p0).perp_dot(e1) / den)
            }
        })
        .collect()
}

fn on_segment(q: DVec2, a: DVec2, b: DVec2) -> bool {
    let e = b - a;
    let len = e.length();
    len > 1e-9
        && (e.perp_dot(q - a) / len).abs() <= 1e-6
        && (q - a).dot(e) >= -1e-9
        && (q - b).dot(-e) >= -1e-9
}

/// A unit draw from `seed`.
fn unit(seed: u64) -> f64 {
    (splitmix64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

/// The pieces `rules` stand in storey `k`'s `rooms` (plan polygons, inside
/// `inner`, the outer walls' inner face; any other edge is a partition
/// `partition` thick), at `floor`, kept off `blockers` and `stairs`.
#[allow(clippy::too_many_arguments)]
pub(super) fn furnish(
    rules: &[Furnish],
    k: usize,
    rooms: &[Vec<DVec2>],
    inner: &[DVec2],
    partition: f64,
    blockers: &[Blocker],
    stairs: &[[DVec2; 4]],
    floor: f64,
    seed: u64,
) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut placed: Vec<Vec<[DVec2; 4]>> = vec![Vec::new(); rooms.len()];
    for (ri, rule) in rules.iter().enumerate() {
        if !(rule.from as usize..=rule.to as usize).contains(&k) {
            continue;
        }
        let whose = || format!("furnishing rule {ri}");
        for (what, v) in [("width", rule.width), ("depth", rule.depth)] {
            if !(v > 0.0 && v.is_finite()) {
                return Err(format!("{}: its {what} is above 0, not {v}", whose()));
            }
        }
        if !(rule.height >= 0.0 && rule.clear >= 0.0) {
            return Err(format!("{}: its height and clear are 0 or more", whose()));
        }
        let total: f64 = rule.pieces.iter().map(|p| p.1.max(0.0)).sum();
        if rule.pieces.is_empty() || rule.count == 0 {
            continue;
        }
        if !(total > 0.0 && total.is_finite()) {
            return Err(format!("{}: its pieces' weights sum to {total}", whose()));
        }
        if let Some(r) = rule.rooms.iter().find(|r| **r >= rooms.len()) {
            return Err(format!("{}: room {r} is none of {}", whose(), rooms.len()));
        }
        let which: Vec<usize> = if rule.rooms.is_empty() {
            (0..rooms.len()).collect()
        } else {
            rule.rooms.clone()
        };
        for r in which {
            let poly = &rooms[r];
            let n = poly.len();
            let edges: Vec<(DVec2, DVec2, f64)> = (0..n)
                .map(|i| {
                    let (a, b) = (poly[i], poly[(i + 1) % n]);
                    (a, b, a.distance(b))
                })
                .collect();
            let inward: Vec<DVec2> = edges
                .iter()
                .map(|&(a, b, len)| {
                    let t = (b - a) / len.max(1e-12);
                    let m = (a + b) / 2.0;
                    if rooms::inside(poly, m + t.perp() * 1e-4) {
                        t.perp()
                    } else {
                        -t.perp()
                    }
                })
                .collect();
            // How far each edge's face stands into the room: 0 on the
            // outer walls' inner face, half a partition on a cut.
            let off: Vec<f64> = edges
                .iter()
                .map(|&(a, b, _)| {
                    let m = inner.len();
                    let outer = (0..m).any(|j| {
                        let (p, q) = (inner[j], inner[(j + 1) % m]);
                        on_segment(a, p, q) && on_segment(b, p, q)
                    });
                    if outer { 0.0 } else { partition / 2.0 }
                })
                .collect();
            let floor_poly = inset(poly, &off, &inward);
            // Doorways keep `clear` free either side; windows only their
            // own span of wall, for pieces taller than their sill.
            let mut keep_off: Vec<[DVec2; 4]> = Vec::new();
            for bl in blockers.iter().filter(|b| b.sill < rule.height) {
                let len = bl.a.distance(bl.b);
                if len <= 1e-9 {
                    continue;
                }
                let t = (bl.b - bl.a) / len;
                let (along, across) = if bl.sill <= 0.0 {
                    (
                        len / 2.0 + rule.clear,
                        partition / 2.0 + rule.clear.max(super::PASSAGE),
                    )
                } else {
                    (len / 2.0, 0.05)
                };
                keep_off.push(
                    Rect {
                        c: (bl.a + bl.b) / 2.0,
                        t,
                        half: DVec2::new(along, across),
                    }
                    .corners(),
                );
            }
            // Candidates: along each wall every 10 cm, each wall's two
            // ends for corners, or the room's middle and steps either
            // side along its longest wall.
            let (hw, hd) = (rule.width / 2.0, rule.depth / 2.0);
            let mut cands: Vec<(Rect, DVec2)> = Vec::new();
            match rule.at {
                FurnishAt::Wall | FurnishAt::Corner => {
                    for i in 0..n {
                        let (a, b, len) = edges[i];
                        let t = (b - a) / len.max(1e-12);
                        let nrm = inward[i];
                        // A hair off the wall's face, so no piece stands in it.
                        let base = a + nrm * (off[i] + GAP + hd);
                        let at_s = |s: f64| Rect {
                            c: base + t * s,
                            t,
                            half: DVec2::new(hw, hd),
                        };
                        if rule.at == FurnishAt::Wall {
                            let steps = ((len - rule.width) / 0.1).floor();
                            if steps < 0.0 {
                                continue;
                            }
                            for j in 0..=steps as usize {
                                cands.push((at_s(hw + j as f64 * 0.1), nrm));
                            }
                        } else {
                            let (prev, next) = ((i + n - 1) % n, (i + 1) % n);
                            if (poly[prev] - a).dot(nrm) > 1e-6
                                && (edges[prev].1 - edges[prev].0).normalize().dot(t).abs() < 0.2
                            {
                                cands.push((at_s(off[prev] + GAP + hw), nrm));
                            }
                            if (edges[next].1 - b).dot(nrm) > 1e-6
                                && (edges[next].1 - edges[next].0).normalize().dot(t).abs() < 0.2
                            {
                                cands.push((at_s(len - off[next] - GAP - hw), nrm));
                            }
                        }
                    }
                }
                FurnishAt::Middle => {
                    let (mut cx, mut cy, mut a2) = (0.0, 0.0, 0.0);
                    for i in 0..n {
                        let (p, q) = (poly[i], poly[(i + 1) % n]);
                        let c = p.perp_dot(q);
                        a2 += c;
                        cx += (p.x + q.x) * c;
                        cy += (p.y + q.y) * c;
                    }
                    if a2.abs() > 1e-12 {
                        let centre = DVec2::new(cx, cy) / (3.0 * a2);
                        let long = (0..n)
                            .max_by(|&x, &y| edges[x].2.total_cmp(&edges[y].2))
                            .expect("a room has edges");
                        let t = (edges[long].1 - edges[long].0) / edges[long].2.max(1e-12);
                        let step = rule.width + rule.clear;
                        for j in [0.0, -1.0, 1.0, -2.0, 2.0] {
                            cands.push((
                                Rect {
                                    c: centre + t * (j * step),
                                    t,
                                    half: DVec2::new(hw, hd),
                                },
                                inward[long],
                            ));
                        }
                    }
                }
            }
            // A seeded order over the candidates; middle candidates keep
            // theirs, nearest the middle first.
            let room_seed = splitmix64(seed ^ splitmix64(((ri as u64) << 32) | r as u64));
            let mut order: Vec<usize> = (0..cands.len()).collect();
            if rule.at != FurnishAt::Middle {
                let keys: Vec<u64> = (0..cands.len())
                    .map(|i| splitmix64(room_seed ^ i as u64))
                    .collect();
                order.sort_by_key(|&i| keys[i]);
            }
            let mut drawn = 0u32;
            for i in order {
                if drawn >= rule.count {
                    break;
                }
                let (rect, facing) = cands[i];
                let body = rect.grown(-1e-4).corners();
                let roomy = if rule.at == FurnishAt::Middle {
                    rect.grown(rule.clear).corners()
                } else {
                    body
                };
                if !roomy.iter().all(|q| rooms::inside(&floor_poly, *q)) {
                    continue;
                }
                let spaced = rect.grown(rule.clear).corners();
                if keep_off.iter().any(|q| overlap(&body, q))
                    || stairs.iter().any(|q| overlap(&spaced, q))
                    || placed[r].iter().any(|q| overlap(&spaced, q))
                {
                    continue;
                }
                placed[r].push(rect.corners());
                let mut at_w = unit(room_seed ^ 0x5eed ^ u64::from(drawn)) * total;
                let kind = rule
                    .pieces
                    .iter()
                    .find(|p| {
                        at_w -= p.1.max(0.0);
                        at_w < 0.0
                    })
                    .unwrap_or(rule.pieces.last().expect("pieces"))
                    .0;
                out.push(Piece {
                    kind,
                    position: at(rect.c, floor),
                    yaw: yaw(facing),
                    width: rule.width,
                    height: rule.height,
                    storey: k as u32,
                });
                drawn += 1;
            }
        }
    }
    Ok(out)
}
