//! Furnishing hooks: the game's rules stand groups of its pieces in the
//! rooms of the roles they name. A group is a main piece, back to a wall,
//! in a corner or in the open, and its satellites at its sides (chairs
//! round a table, side tables at a bed's head, a low table before a sofa,
//! a run of counters along a wall), placed whole or not at all. Every
//! piece of it keeps clear of every passage: a door's swing and
//! [`super::PASSAGE`] before it on both sides, a [`PATH`] wide way
//! between each two of a room's doors and stair landings, the stairs and
//! their landings, and the groups placed before it; it stands under a
//! window only below the sill. What needs room to open or be used keeps its
//! front free of the others and of the doors, and a group stands only where
//! it leaves a way from each door to every other and to every front (the
//! same floor in cells as [`super::reach`]). What hangs higher than the inner
//! doors is in nobody's way, and so is what has no height (a rug). Candidates are tried in a seeded order
//! along the walls (nearest the middle first in the open) and the first
//! that fits is taken. The engine finds the places; which pieces, their
//! sizes, where satellites stand and how many groups are the game's.

use glam::DVec2;
use og_core::hash::splitmix64;

use super::acc::at;
use super::reach::Floor;
use super::rooms::{self, Role};
use super::{Piece, yaw};

/// Metres a piece's footprint keeps off the wall it backs onto.
const GAP: f64 = 0.02;

/// Metres wide the way kept free between each two of a room's doors.
pub const PATH: f64 = 0.8;

/// Where a rule stands its group's main piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnishAt {
    /// Back to a wall, facing into the room.
    Wall,
    /// Back to a wall and one side to the next.
    Corner,
    /// In the open, square to the room's longest wall.
    Middle,
    /// Hung from the ceiling, evenly along the room's longest wall.
    Ceiling,
}

/// One piece of a group: kinds by weight and its footprint.
#[derive(Clone, Debug, PartialEq)]
pub struct Furniture {
    /// Kinds and their weights; empty: nothing stands there.
    pub pieces: Vec<(u32, f64)>,
    /// Its footprint across its facing and along it.
    pub width: f64,
    pub depth: f64,
    /// A piece no taller than a window's sill stands under it.
    pub height: f64,
    /// Its foot over the floor, or its top under the ceiling.
    pub up: f64,
    /// How far before it is kept free, where someone can walk to.
    pub front: f64,
}

/// Which side of the main piece a satellite stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The side it faces.
    Front,
    Back,
    /// Its own left, its frame's +x (+z its facing).
    Left,
    Right,
}

/// Which way a satellite faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// Toward the main piece.
    Toward,
    /// The way the main piece faces.
    Along,
}

/// A piece standing at a side of a group's main piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Satellite {
    pub piece: Furniture,
    pub side: Side,
    pub facing: Facing,
    /// Metres from the side's middle: toward the main piece's front at its
    /// left or right, toward its left at its front or back.
    pub offset: f64,
    /// Metres between the main piece's footprint and its own.
    pub gap: f64,
}

/// One furnishing rule: a group placed up to `count` times per room.
#[derive(Clone, Debug, PartialEq)]
pub struct Furnish {
    /// The roles of the rooms it furnishes; empty: every role.
    pub roles: Vec<Role>,
    /// The rooms it furnishes, by index on their storey; empty: every one.
    pub rooms: Vec<u32>,
    pub from: u32,
    pub to: u32,
    pub at: FurnishAt,
    pub main: Furniture,
    pub satellites: Vec<Satellite>,
    /// The most groups per room.
    pub count: u32,
    /// Metres every piece keeps from doorways, the stairs and other
    /// groups (in the open, from the walls too).
    pub clear: f64,
}

/// A stretch of a storey's walls a piece may not stand against: an
/// opening's span on the wall's inner face, `sill` above the floor (0: a
/// doorway, which also keeps its swing and `clear` free either side of it,
/// and whose middle is a room's way in).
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

/// The room `front` deep before `r`, which faces `f`.
fn before(r: &Rect, f: DVec2, front: f64) -> Rect {
    Rect {
        c: r.c + f * (r.half.y + front / 2.0),
        half: DVec2::new(r.half.x, front / 2.0),
        ..*r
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

fn check(f: &Furniture, what: &str) -> Result<(), String> {
    for (name, v) in [("width", f.width), ("depth", f.depth)] {
        if !(v > 0.0 && v.is_finite()) {
            return Err(format!("{what}: its {name} is above 0, not {v}"));
        }
    }
    for (name, v) in [("height", f.height), ("up", f.up), ("front", f.front)] {
        if v.is_nan() || v < 0.0 {
            return Err(format!("{what}: its {name} is 0 or more"));
        }
    }
    let total: f64 = f.pieces.iter().map(|p| p.1.max(0.0)).sum();
    if !f.pieces.is_empty() && !(total > 0.0 && total.is_finite()) {
        return Err(format!("{what}: its pieces' weights sum to {total}"));
    }
    Ok(())
}

/// A group's pieces, the main first: each its footprint, its facing and
/// the furniture standing there, for the main piece at `main` facing `f`.
fn group(rule: &Furnish, main: Rect, f: DVec2) -> Vec<(Rect, DVec2, &Furniture)> {
    let mut out = vec![(main, f, &rule.main)];
    let (hw, hd) = (rule.main.width / 2.0, rule.main.depth / 2.0);
    let left = f.perp();
    for s in &rule.satellites {
        if s.piece.pieces.is_empty() {
            continue;
        }
        let (d, reach, tan) = match s.side {
            Side::Front => (f, hd, left),
            Side::Back => (-f, hd, left),
            Side::Left => (left, hw, f),
            Side::Right => (-left, hw, f),
        };
        let sf = match s.facing {
            Facing::Toward => -d,
            Facing::Along => f,
        };
        let own = if sf.dot(d).abs() > 0.5 {
            s.piece.depth / 2.0
        } else {
            s.piece.width / 2.0
        };
        out.push((
            Rect {
                c: main.c + d * (reach + s.gap + own) + tan * s.offset,
                t: -sf.perp(),
                half: DVec2::new(s.piece.width / 2.0, s.piece.depth / 2.0),
            },
            sf,
            &s.piece,
        ));
    }
    out
}

/// What keeps a group from a place, in the order it is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unfit {
    /// The room is too small or too low.
    Size,
    /// A window whose sill is lower than the piece's top.
    Window,
    /// A doorway or the way between two.
    Door,
    /// The stairs or their landings.
    Stairs,
    /// Another group, or what it keeps free before it.
    Group,
    /// Nothing leaves its own front free.
    Front,
    /// It would shut a door or a front off.
    Way,
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Unfit::Size => "the room is too small or too low",
            Unfit::Window => "a window is in the way",
            Unfit::Door => "a doorway or the way between two is in the way",
            Unfit::Stairs => "the stairs are in the way",
            Unfit::Group => "another group is in the way",
            Unfit::Front => "its front has no room",
            Unfit::Way => "it would shut off a door or another's front",
        })
    }
}

/// The groups a rule found no place for in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unplaced {
    pub rule: u32,
    pub storey: u32,
    pub room: u32,
    /// How many fewer than its count stand.
    pub groups: u32,
    /// What kept them from the place that came nearest to fitting.
    pub why: Unfit,
}

/// Whether two spans of height overlap; a rug's still fills its place.
fn level(a: [f64; 2], b: [f64; 2]) -> bool {
    let top = |s: [f64; 2]| s[1].max(s[0] + 1e-3) - 1e-6;
    a[0] < top(b) && b[0] < top(a)
}

/// What stands in a room.
#[derive(Default)]
struct Placed {
    /// Footprints and from how high to how high they fill them.
    bodies: Vec<([DVec2; 4], [f64; 2])>,
    fronts: Vec<[DVec2; 4]>,
    /// Its floor among them, once a group stands on it.
    walk: Option<Floor>,
}

/// The pieces `rules` stand in storey `k`'s `rooms` (plan polygons, inside
/// `inner`, the outer walls' inner face; any other edge is a partition
/// `partition` thick, its doors `door` wide and high) of `roles`, from
/// `floor` to `ceiling`, kept off `blockers`, the `stairs` and their
/// `landings`; and the groups that find no place.
#[allow(clippy::too_many_arguments)]
pub(super) fn furnish(
    rules: &[Furnish],
    k: usize,
    rooms: &[Vec<DVec2>],
    roles: &[Role],
    inner: &[DVec2],
    partition: f64,
    door: [f64; 2],
    blockers: &[Blocker],
    stairs: &[[DVec2; 4]],
    landings: &[[DVec2; 4]],
    [floor, ceiling]: [f64; 2],
    seed: u64,
) -> Result<(Vec<Piece>, Vec<Unplaced>), String> {
    let (mut out, mut unplaced) = (Vec::new(), Vec::new());
    let mut placed: Vec<Placed> = rooms.iter().map(|_| Placed::default()).collect();
    let kept: Vec<[DVec2; 4]> = stairs.iter().chain(landings).copied().collect();
    for (ri, rule) in rules.iter().enumerate() {
        if !(rule.from as usize..=rule.to as usize).contains(&k) {
            continue;
        }
        let whose = format!("furnishing rule {ri}");
        check(&rule.main, &whose)?;
        for (si, s) in rule.satellites.iter().enumerate() {
            check(&s.piece, &format!("{whose} satellite {si}"))?;
            if !(s.gap >= 0.0 && s.offset.is_finite()) {
                return Err(format!(
                    "{whose} satellite {si}: its gap is 0 or more and its offset finite"
                ));
            }
        }
        if rule.clear.is_nan() || rule.clear < 0.0 {
            return Err(format!("{whose}: its clear is 0 or more"));
        }
        if rule.main.pieces.is_empty() || rule.count == 0 {
            continue;
        }
        for r in (0..rooms.len()).filter(|&r| {
            (rule.roles.is_empty() || rule.roles.contains(&roles[r]))
                && (rule.rooms.is_empty() || rule.rooms.contains(&(r as u32)))
        }) {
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
            // The passages: each doorway's swing (as deep as the door is
            // wide) and its passage either side, `clear` past its jambs;
            // the way between each two of the room's doors and landings.
            let mut passages: Vec<[DVec2; 4]> = Vec::new();
            let mut ways: Vec<DVec2> = Vec::new();
            for bl in blockers.iter().filter(|b| b.sill <= 0.0) {
                let len = bl.a.distance(bl.b);
                if len <= 1e-9 {
                    continue;
                }
                let mid = (bl.a + bl.b) / 2.0;
                passages.push(
                    Rect {
                        c: mid,
                        t: (bl.b - bl.a) / len,
                        half: DVec2::new(
                            len / 2.0 + rule.clear,
                            partition / 2.0 + rule.clear.max(super::PASSAGE).max(len),
                        ),
                    }
                    .corners(),
                );
                if rooms::inside(poly, mid) {
                    ways.push(mid);
                }
            }
            let doors = passages.len();
            for l in landings {
                let mid = (l[0] + l[1] + l[2] + l[3]) / 4.0;
                if rooms::inside(poly, mid) {
                    ways.push(mid);
                }
            }
            for (i, &p) in ways.iter().enumerate() {
                for &q in &ways[i + 1..] {
                    let len = p.distance(q);
                    if len > 1e-9 {
                        passages.push(
                            Rect {
                                c: (p + q) / 2.0,
                                t: (q - p) / len,
                                half: DVec2::new(len / 2.0, PATH / 2.0),
                            }
                            .corners(),
                        );
                    }
                }
            }
            // Candidates for the main piece: along each wall every 10 cm,
            // each wall's two ends for corners, or the room's middle and
            // steps either side along its longest wall.
            let (hw, hd) = (rule.main.width / 2.0, rule.main.depth / 2.0);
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
                            let steps = ((len - rule.main.width) / 0.1).floor();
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
                FurnishAt::Middle | FurnishAt::Ceiling => {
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
                        let nrm = inward[long];
                        if rule.at == FurnishAt::Ceiling {
                            let (lo, hi) = (floor_poly.iter().map(|p| (*p - centre).dot(t)))
                                .fold((f64::MAX, f64::MIN), |(a, b), s| (a.min(s), b.max(s)));
                            // No more than hang side by side.
                            let most = ((hi - lo) / rule.main.width) as u32;
                            let places = rule.count.min(most);
                            cands.extend((0..places).map(|j| {
                                let s = (f64::from(j) + 0.5) / f64::from(places);
                                let c = centre + t * (lo + (hi - lo) * s);
                                let half = DVec2::new(hw, hd);
                                (Rect { c, t, half }, nrm)
                            }));
                        }
                        // Over the whole room, from its middle out.
                        let step = 0.25;
                        let reach = |along: DVec2| {
                            (floor_poly
                                .iter()
                                .map(|p| (*p - centre).dot(along).abs() / step))
                            .fold(0.0, f64::max) as i32
                        };
                        let (far, deep) = match rule.at {
                            FurnishAt::Middle => (reach(t), reach(nrm)),
                            _ => (-1, -1),
                        };
                        let out = |n: i32| (0..=n).flat_map(|j| [-j, j]).skip(1).map(f64::from);
                        for j in out(far) {
                            for d in out(deep) {
                                cands.push((
                                    Rect {
                                        c: centre + t * (j * step) + nrm * (d * step),
                                        t,
                                        half: DVec2::new(hw, hd),
                                    },
                                    nrm,
                                ));
                            }
                        }
                    }
                }
            }
            // A seeded order over the wall candidates; in the open,
            // nearest the middle first.
            let room_seed = splitmix64(seed ^ splitmix64(((ri as u64) << 32) | r as u64));
            let mut order: Vec<usize> = (0..cands.len()).collect();
            if let Some(&(first, _)) = cands.first().filter(|_| rule.at == FurnishAt::Middle) {
                let d: Vec<f64> = cands.iter().map(|c| c.0.c.distance(first.c)).collect();
                order.sort_by(|&a, &b| d[a].total_cmp(&d[b]));
            } else if rule.at != FurnishAt::Ceiling {
                let keys: Vec<u64> = (0..cands.len())
                    .map(|i| splitmix64(room_seed ^ i as u64))
                    .collect();
                order.sort_by_key(|&i| keys[i]);
            }
            let mut drawn = 0u32;
            let mut why = Unfit::Size;
            for i in order {
                if drawn >= rule.count {
                    break;
                }
                let (main, facing) = cands[i];
                let pieces = group(rule, main, facing);
                let hung = rule.at == FurnishAt::Ceiling;
                let tall = |f: &Furniture| match hung {
                    true => [ceiling - floor - f.up - f.height, ceiling - floor - f.up],
                    false => [f.up, f.up + f.height],
                };
                let unfit = |(rect, facing, f): &(Rect, DVec2, &Furniture)| {
                    let z = tall(f);
                    let low = z[0] < door[1];
                    let body = rect.grown(-1e-4).corners();
                    let roomy = if hung || rule.at == FurnishAt::Middle {
                        rect.grown(rule.clear).corners()
                    } else {
                        body
                    };
                    let spaced = rect.grown(rule.clear).corners();
                    // Windows keep only their own span of wall, from
                    // pieces taller than their sill.
                    let under_window = blockers
                        .iter()
                        .filter(|b| b.sill > 0.0 && b.sill < z[1])
                        .any(|b| {
                            let len = b.a.distance(b.b);
                            len > 1e-9
                                && overlap(
                                    &body,
                                    &Rect {
                                        c: (b.a + b.b) / 2.0,
                                        t: (b.b - b.a) / len,
                                        half: DVec2::new(len / 2.0, 0.05),
                                    }
                                    .corners(),
                                )
                        });
                    if z[0] < -1e-6
                        || z[1] > ceiling - floor + 1e-6
                        || !roomy.iter().all(|q| rooms::inside(&floor_poly, *q))
                    {
                        Some(Unfit::Size)
                    } else if under_window {
                        Some(Unfit::Window)
                    } else if low && passages.iter().any(|q| overlap(&body, q)) {
                        Some(Unfit::Door)
                    } else if kept.iter().any(|q| overlap(&spaced, q)) {
                        Some(Unfit::Stairs)
                    } else if (placed[r].bodies.iter())
                        .any(|(q, o)| level(z, *o) && overlap(&spaced, q))
                        || low && placed[r].fronts.iter().any(|q| overlap(&body, q))
                    {
                        Some(Unfit::Group)
                    } else if low && f.front > 0.0 && {
                        let front = before(rect, *facing, f.front).grown(-1e-4).corners();
                        !front.iter().all(|q| rooms::inside(&floor_poly, *q))
                            || (passages[..doors].iter().chain(&kept)).any(|q| overlap(&front, q))
                            || (placed[r].bodies.iter())
                                .any(|(q, o)| o[0] < door[1] && overlap(&front, q))
                    } {
                        Some(Unfit::Front)
                    } else {
                        None
                    }
                };
                if let Some(x) = pieces.iter().filter_map(unfit).min() {
                    why = why.max(x);
                    continue;
                }
                // What stands on the floor leaves a way to all that had one.
                let low =
                    || (pieces.iter()).filter(|(_, _, f)| tall(f)[0] < door[1] && f.height > 0.0);
                if low().next().is_some() {
                    let walk = placed[r]
                        .walk
                        .get_or_insert_with(|| Floor::of(&floor_poly, door[0], &kept, &ways));
                    let bodies: Vec<_> = low().map(|(rect, ..)| rect.corners()).collect();
                    // Room for who stands there, however little opens.
                    let fronts: Vec<_> = (low().filter(|(_, _, f)| f.front > 0.0))
                        .map(|(rect, facing, f)| {
                            before(rect, *facing, f.front.max(walk.body())).corners()
                        })
                        .collect();
                    if !walk.take(&bodies, &fronts) {
                        why = Unfit::Way;
                        continue;
                    }
                }
                for (j, (rect, f, piece)) in pieces.iter().enumerate() {
                    let z = tall(piece);
                    placed[r].bodies.push((rect.corners(), z));
                    if piece.front > 0.0 && z[0] < door[1] {
                        (placed[r].fronts).push(before(rect, *f, piece.front).corners());
                    }
                    let sum: f64 = piece.pieces.iter().map(|p| p.1.max(0.0)).sum();
                    let mut at_w =
                        unit(room_seed ^ 0x5eed ^ (u64::from(drawn) << 16 | j as u64)) * sum;
                    let kind = piece
                        .pieces
                        .iter()
                        .find(|p| {
                            at_w -= p.1.max(0.0);
                            at_w < 0.0
                        })
                        .unwrap_or(piece.pieces.last().expect("pieces"))
                        .0;
                    out.push(Piece {
                        kind,
                        position: at(rect.c, floor + z[usize::from(hung)]),
                        yaw: yaw(*f),
                        width: piece.width,
                        height: piece.height,
                        storey: k as u32,
                    });
                }
                drawn += 1;
            }
            if drawn < rule.count {
                unplaced.push(Unplaced {
                    rule: ri as u32,
                    storey: k as u32,
                    room: r as u32,
                    groups: rule.count - drawn,
                    why,
                });
            }
        }
    }
    Ok((out, unplaced))
}
