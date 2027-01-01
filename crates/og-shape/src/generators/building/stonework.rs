//! Outer walls laid stone by stone ([`masonry`]) where a building has
//! [`Stonework`], in place of flat panels: the storeys that stand on one
//! outline are one wall from the foundation up, its openings cut through
//! it, and what a break took lies at its foot.

use glam::DVec2;

use super::acc::Acc;
use super::{Ground, Hole, Laid, perimeter, rooms};
use crate::generators::Mesh;
use crate::generators::masonry::{self, Cut, Face, Lost, Masonry};

/// Corners that turn less than this lie within one wall: a tower's ring is
/// one wall all round.
const SHARP: f64 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct Stonework {
    pub laid: Masonry,
    /// How deep the stones over an opening are: an arch's wedges, a lintel.
    pub ring: f64,
    pub ruin: Option<Ruin>,
}

/// A building broken down to a line. What a storey's floor, its rooms or
/// the roof lay on is gone with any of the wall under it, and so are they.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruin {
    /// How high the walls still stand: points of metres along the outer
    /// walls (from the front's first corner, counter-clockwise from above)
    /// and metres over the ground floor.
    pub broken: Vec<DVec2>,
    /// The share of what fell that still lies at the walls' foot.
    pub left: f64,
}

/// One wall of a storey: an edge of its outline, or a stretch without a
/// corner; its points and how far round the outline it begins.
pub(super) struct Wall {
    pub points: Vec<DVec2>,
    pub closed: bool,
    pub start: f64,
    /// The outline's edge its front is judged by.
    pub edge: usize,
}

impl Wall {
    pub fn length(&self) -> f64 {
        let n = self.points.len();
        (0..if self.closed { n } else { n - 1 })
            .map(|i| self.points[i].distance(self.points[(i + 1) % n]))
            .sum()
    }

    /// The line an opening over `s` of the wall lies along: where its `s` of
    /// 0 is, and its way, from the one side of the opening to the other.
    pub fn line(&self, s: [f64; 2]) -> (DVec2, DVec2) {
        let e = (self.at(s[1]) - self.at(s[0])).normalize();
        let mid = (s[0] + s[1]) / 2.0;
        (self.at(mid) - e * mid, e)
    }

    fn at(&self, s: f64) -> DVec2 {
        let n = self.points.len();
        let edges = if self.closed { n } else { n - 1 };
        let mut along = 0.0;
        for i in 0..edges {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            let len = a.distance(b);
            if s <= along + len || i + 1 == edges {
                return a + (b - a) * ((s - along) / len);
            }
            along += len;
        }
        unreachable!("a wall has an edge")
    }
}

/// The walls of `outer`: with `stone`, a stretch that turns no corner is one.
pub(super) fn walls(outer: &[DVec2], stone: bool) -> Vec<Wall> {
    let n = outer.len();
    let from = perimeter(outer);
    if !stone {
        return (0..n)
            .map(|i| Wall {
                points: vec![outer[i], outer[(i + 1) % n]],
                closed: false,
                start: from[i],
                edge: i,
            })
            .collect();
    }
    let all = masonry::faces(outer, SHARP);
    if let [(_, f)] = &all[..]
        && f.closed
    {
        // Its seam opposite the front's middle, so a facade's middle is the
        // front's.
        let length = from[n - 1] + outer[n - 1].distance(outer[0]);
        let seam = outer[0].distance(outer[1]) / 2.0 + length / 2.0;
        let i = from.partition_point(|s| *s <= seam) - 1;
        let e = (outer[(i + 1) % n] - outer[i]).normalize();
        let first = outer[i] + e * (seam - from[i]);
        let mut points = vec![first];
        points.extend((1..=n).map(|k| outer[(i + k) % n]));
        points.dedup_by(|a, b| a.distance(*b) < 1e-6);
        if points[points.len() - 1].distance(first) < 1e-6 {
            points.pop();
        }
        return vec![Wall {
            points,
            closed: true,
            start: seam,
            edge: 0,
        }];
    }
    all.into_iter()
        .map(|(edge, f)| {
            let edges = f.points.len() - 1;
            Wall {
                points: f.points,
                closed: false,
                start: from[edge],
                // The wall that holds the front's edge is the front.
                edge: if (n - edge) % n < edges { 0 } else { edge },
            }
        })
        .collect()
}

impl Ruin {
    fn check(&self, round: f64) -> Result<(), String> {
        let on = |p: &DVec2| p.is_finite() && (0.0..=round + 1e-6).contains(&p.x);
        if self.broken.is_empty() || !self.broken.iter().all(on) {
            return Err(format!(
                "the ruin's line has points 0 to {round:.3} m along the walls, one or more"
            ));
        }
        if self.broken.windows(2).any(|w| w[1].x <= w[0].x) {
            return Err("the ruin's line goes on along the walls, point by point".into());
        }
        Ok(())
    }

    /// Its line from `s` on for `length`, along outlines `round` long.
    fn along(&self, s: f64, length: f64, round: f64) -> Vec<DVec2> {
        let last = self.broken[self.broken.len() - 1] - DVec2::X * round;
        let turns = [0.0, 1.0, 2.0].map(|k| DVec2::X * (k * round));
        let line: Vec<DVec2> = std::iter::once(last)
            .chain(
                turns
                    .iter()
                    .flat_map(|t| self.broken.iter().map(move |p| *p + *t)),
            )
            .collect();
        let high = |s: f64| {
            let i = line.partition_point(|p| p.x <= s).clamp(1, line.len() - 1);
            let (a, b) = (line[i - 1], line[i]);
            a.y + (b.y - a.y) * ((s - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
        };
        let s = s.rem_euclid(round);
        let mut out = vec![DVec2::new(0.0, high(s))];
        out.extend(
            line.iter()
                .map(|p| *p - DVec2::X * s)
                .filter(|p| p.x > 1e-6 && p.x < length - 1e-6),
        );
        out.push(DVec2::new(length, high(s + length)));
        out
    }

    /// The lowest the walls are left anywhere.
    fn least(&self) -> f64 {
        self.broken
            .iter()
            .map(|p| p.y)
            .fold(f64::INFINITY, f64::min)
    }
}

impl Stonework {
    /// How high over the ground floor the walls stand unbroken all round.
    pub(super) fn whole(&self) -> f64 {
        self.ruin
            .as_ref()
            .map_or(f64::INFINITY, |r| r.least() - self.laid.bite)
    }

    /// Whether the wall round `hole` of a wall on an outline `round` long
    /// stands, its head with it; `front` is the ground floor's outline's
    /// length and `base` the ground floor.
    pub(super) fn holds(&self, w: &Wall, hole: &Hole, round: [f64; 2], base: f64) -> bool {
        let Some(r) = &self.ruin else { return true };
        let [front, own] = round;
        let k = front / own;
        let from = (w.start + hole.h[0] - self.ring) * k;
        let line = r.along(from, (hole.h[1] - hole.h[0] + 2.0 * self.ring) * k, front);
        let least = line.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        least - self.laid.bite >= hole.h[3] + self.ring - base
    }
}

/// How far round `outer` is.
pub(super) fn round(outer: &[DVec2]) -> f64 {
    let n = outer.len();
    (0..n).map(|i| outer[i].distance(outer[(i + 1) % n])).sum()
}

/// What the walls stand on and up to.
pub(super) struct Site<'a> {
    /// The foundation's bottom, the ground floor, and the walls' top.
    pub found: f64,
    pub base: f64,
    pub top: f64,
    pub wall: f64,
    pub ground: Option<&'a Ground>,
    /// The ground's height without one.
    pub level: f64,
    pub seed: u64,
}

/// Lays the outer walls of the storeys `laid`, of which `stepped` stand on
/// an outline of their own, into `acc`: `stone` and `break` (what a chip or
/// a break lays bare), `mortar`, and `rubble`, the earth at a ruin's foot.
pub(super) fn lay(
    acc: &mut Acc,
    st: &Stonework,
    laid: &[Laid],
    stepped: &[bool],
    facades: &[Vec<Vec<Hole>>],
    rises: &[f64],
    site: &Site,
) -> Result<(), String> {
    let m = &Masonry {
        form: acc.form,
        ..st.laid
    };
    let front = round(&laid[0].outer);
    if let Some(r) = &st.ruin {
        r.check(front)?;
    }
    let mut all = masonry::Laid::default();
    // The ground floor's faces, and what fell of every wall, by its place
    // round the ground floor's outline.
    let mut foot: Vec<(Wall, Face)> = Vec::new();
    let mut fell: Vec<Lost> = Vec::new();
    let mut from = 0;
    while from < laid.len() {
        let to = (from + 1..laid.len())
            .find(|&k| stepped[k])
            .unwrap_or(laid.len());
        let outer = &laid[from].outer;
        let own = round(outer);
        let y0 = if from == 0 {
            site.found
        } else {
            laid[from].floor
        };
        let y1 = if to == laid.len() {
            site.top
        } else {
            laid[to].floor
        };
        let seed = site.seed ^ (from as u64) << 32;
        let on = walls(outer, true);
        let mut faces: Vec<Face> = masonry::faces(outer, SHARP)
            .into_iter()
            .map(|(_, f)| f)
            .collect();
        for (i, (f, w)) in faces.iter_mut().zip(&on).enumerate() {
            f.points.clone_from(&w.points);
            f.cuts = (from..to)
                .flat_map(|k| &facades[k][i])
                .map(|h| Cut {
                    s: [h.h[0], h.h[1]],
                    y: [h.h[2], h.h[3]],
                    rise: rises[h.opening],
                    ring: st.ring,
                })
                .collect();
            f.cuts.sort_by(|a, b| a.s[0].total_cmp(&b.s[0]));
            if let Some(r) = &st.ruin {
                let k = front / own;
                f.broken = (r.along(w.start * k, w.length() * k, front).into_iter())
                    .map(|p| DVec2::new(p.x / k, p.y + site.base))
                    .collect();
            }
        }
        let levels = masonry::courses(&faces, [y0, y1], m, seed)?;
        for (i, (f, w)) in faces.iter().zip(&on).enumerate() {
            let l = masonry::lay(f, site.wall, &levels, m, seed ^ i as u64)?;
            fell.extend(l.lost.iter().map(|p| Lost {
                s: ((w.start + p.s) * front / own).rem_euclid(front),
                y: p.y + y0 - site.found,
                ..*p
            }));
            all.append(&l);
        }
        if from == 0 {
            foot = on.into_iter().zip(faces).collect();
        }
        from = to;
    }

    if let Some(r) = &st.ruin {
        let lost: Vec<Vec<Lost>> = foot
            .iter()
            .map(|(w, _)| {
                let length = w.length();
                fell.iter()
                    .map(|p| Lost {
                        s: (p.s - w.start).rem_euclid(front),
                        ..*p
                    })
                    .filter(|p| p.s < length)
                    .collect()
            })
            .collect();
        let walls: Vec<(&Face, &[Lost])> = (foot.iter().zip(&lost))
            .map(|((_, f), l)| (f, &l[..]))
            .collect();
        let inner = &laid[0].inner;
        let ground = |p: DVec2| {
            if rooms::inside(inner, p) {
                site.base
            } else {
                site.ground.map_or(site.level, |g| g.sample(p.x, -p.y))
            }
        };
        let mut heap = masonry::heap(&walls, site.wall, r.left, &ground, m, site.seed)?;
        let bank = std::mem::take(&mut heap.core);
        all.append(&heap);
        add(&mut acc.walkable, &bank);
        acc.parts.insert("rubble".into(), bank);
    }
    add(&mut acc.collision, &all.collision);
    for (label, mesh) in [
        ("stone", all.stones),
        ("break", all.breaks),
        ("mortar", all.core),
    ] {
        acc.parts.insert(label.into(), mesh);
    }
    acc.parts.retain(|_, m| !m.indices.is_empty());
    Ok(())
}

/// The shape of `m`, without its look, after what `out` holds.
fn add(out: &mut Mesh, m: &Mesh) {
    let first = out.positions.len() as u32;
    out.positions.extend(&m.positions);
    out.indices.extend(m.indices.iter().map(|i| first + i));
}
