//! The falls a water stage is asked for ([`Fall`]): for each, the ledge near
//! it, one watercourse from its head over that ledge to its end, and the
//! water that must rise at the head for the river to be as wide there as
//! asked.
//!
//! The ground is never shaped for a fall: it has the ledge, or the stage
//! fails and names the nearest. The course is the one the ground drains by
//! above the ledge. Where that is too short for a river, or runs along the
//! brink where the river would slip off, the nearest ground with room for one is
//! led to the lip instead, the channel cutting a groove no deeper than the river. All of a course's water keeps to it, so one
//! river comes to the lip and leaves the foot.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::water::{self, Reach, Water, is_fall};
use crate::hydrology::{Drainage, NEIGHBOURS, NONE, key};

/// A fall asked of the water stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    /// Where its lip is, within two of its widths (m from the terrain's centre).
    pub at: [f32; 2],
    /// How wide the water is at the lip (m).
    pub width: f32,
}

/// What a [`Fall`] was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fed {
    /// Its ledge's lip, and where the water it lacked rises (m from the
    /// terrain's centre).
    pub lip: [f32; 2],
    pub head: [f32; 2],
    /// Whether the head lies on the terrain's edge: a river from beyond it,
    /// else a spring.
    pub edge: bool,
    /// The water added there (m³/s); 0 where the ground gives enough.
    pub added: f32,
}

/// The least drop that is a fall's ledge (m).
pub(super) const LEDGE: f32 = 3.0;
/// How far from the width asked a fall may be, as a share of it.
const OFF: f32 = 0.1;

/// The lattice the falls are looked for on.
struct Grid<'a> {
    h: &'a [f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
}

impl Grid<'_> {
    fn position(&self, i: usize) -> [f32; 2] {
        water::position(i, self.cols, self.cell)
    }

    /// Lattice metres as metres from the terrain's centre.
    fn centred(&self, at: [f32; 2]) -> [f32; 2] {
        let half = [self.cols, self.rows].map(|n| 0.5 * (n - 1) as f32);
        [
            at[0] - half[0] * self.cell[0],
            at[1] - half[1] * self.cell[1],
        ]
    }

    fn apart(&self, a: usize, b: usize) -> f32 {
        water::dist(self.position(a), self.position(b))
    }

    fn length(&self, way: &[usize]) -> f32 {
        way.windows(2).map(|w| self.apart(w[0], w[1])).sum()
    }

    fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> {
        let (cols, rows) = (self.cols as i32, self.rows as i32);
        let (c, r) = (i as i32 % cols, i as i32 / cols);
        NEIGHBOURS
            .iter()
            .map(move |&(dc, dr)| (c + dc, r + dr))
            .filter(move |&(c, r)| c >= 0 && r >= 0 && c < cols && r < rows)
            .map(move |(c, r)| (r * cols + c) as usize)
    }

    /// Whether a river `width` wide through sample `i` lies clear of the brink
    /// `lip` is on: no ground under it is a [`LEDGE`] lower than the lip, but
    /// within a width of the lip itself.
    fn clear(&self, i: usize, lip: usize, width: f32) -> bool {
        if self.apart(i, lip) <= width {
            return true;
        }
        let reach = 0.5 * width + self.cell[0].min(self.cell[1]);
        let span = |at: usize, cell: f32, n: usize| {
            let k = (reach / cell) as usize;
            at.saturating_sub(k)..=(at + k).min(n - 1)
        };
        span(i / self.cols, self.cell[1], self.rows).all(|r| {
            span(i % self.cols, self.cell[0], self.cols).all(|c| {
                let q = r * self.cols + c;
                self.h[q] >= self.h[lip] - LEDGE || self.apart(i, q) > reach
            })
        })
    }

    /// Whether sample `i` is within two of the terrain's edge, where the
    /// ground no longer drains inward.
    fn on_edge(&self, i: usize) -> bool {
        let (c, r) = (i % self.cols, i / self.cols);
        c < 3 || r < 3 || c + 3 >= self.cols || r + 3 >= self.rows
    }
}

/// The watercourse above sample `i`, from `i` up: at each sample the donor
/// most of whose water it takes that brings the most, to one without any.
fn upstream(d: &Drainage, i: usize, stop: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut way = vec![i];
    let mut at = i;
    while let Some(up) = (d.donors(at).iter())
        .map(|&j| j as usize)
        .filter(|&j| d.main(j) as usize == at && !stop(j))
        .max_by(|&a, &b| d.gathered[a].total_cmp(&d.gathered[b]).then(b.cmp(&a)))
    {
        way.push(up);
        at = up;
    }
    way
}

/// A course to `lip` from ground with room above it for a river `least`
/// metres long, all of it `open`, from its head down, its channel's groove at most `deepest`:
/// or the shallowest groove that would have done (none: no such ground).
fn lead(
    g: &Grid,
    d: &Drainage,
    open: impl Fn(usize) -> bool,
    lip: usize,
    least: f32,
    deepest: f32,
) -> Result<Vec<usize>, Option<f32>> {
    let mut back = vec![NONE; g.h.len()];
    let mut cost = vec![f32::MAX; g.h.len()];
    let mut heap = BinaryHeap::from([(Reverse(key(0.0)), lip)]);
    let mut shallowest: Option<f32> = None;
    cost[lip] = 0.0;
    while let Some((Reverse(c), i)) = heap.pop() {
        if c > key(cost[i]) {
            continue;
        }
        // The way down from here, and the groove it takes: how far each
        // sample stands over the lowest before it.
        let mut way = vec![i];
        while back[way[way.len() - 1]] != NONE {
            way.push(back[way[way.len() - 1]] as usize);
        }
        let above = upstream(d, i, |j| way.contains(&j) || !open(j));
        if g.length(&way) + g.length(&above) >= least {
            let mut low = f32::MAX;
            let groove = way.iter().fold(0.0f32, |most, &j| {
                low = low.min(g.h[j]);
                most.max(g.h[j] - low)
            });
            if groove <= deepest {
                return Ok(above
                    .into_iter()
                    .rev()
                    .chain(way.into_iter().skip(1))
                    .collect());
            }
            shallowest = Some(shallowest.map_or(groove, |s| s.min(groove)));
            // Ground farther on through here needs no shallower a groove.
            continue;
        }
        for q in g.neighbours(i) {
            if d.to[q][0] == NONE || !open(q) {
                continue;
            }
            // Ground that falls away from the lip is dug: go round it.
            let next = cost[i] + g.apart(i, q) + 20.0 * (g.h[i] - g.h[q]).max(0.0);
            if next < cost[q] {
                cost[q] = next;
                back[q] = i as u32;
                heap.push((Reverse(key(next)), q));
            }
        }
    }
    Err(shallowest)
}

/// A fall's course while it is fed.
struct Course {
    /// From its head to its end, and where its lip is in it.
    cells: Vec<usize>,
    lip: usize,
}

/// Leads the drainage `d` of `h` over the ledges `p` asks falls at, and
/// gives each river the water it lacks: with the samples their rivers start
/// at, however little gathers there. An error names the fall and what it
/// needs.
pub(super) fn feed(
    d: &mut Drainage,
    h: &[f32],
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    lake_map: &[u32],
    p: &Water,
) -> Result<(Vec<Fed>, Vec<usize>), String> {
    if p.falls.is_empty() {
        return Ok(Default::default());
    }
    let g = Grid {
        h,
        cols,
        rows,
        cell,
    };
    let area = cell[0] * cell[1];
    let small = cell[0].min(cell[1]);
    let lake = |i: usize| lake_map[i] != 0;
    let ledges: Vec<(usize, usize)> = (water::ledges(d, h, cols, cell).into_iter())
        .filter(|&(lip, foot)| h[lip] - h[foot] >= LEDGE)
        .collect();
    let named = |k: usize| {
        let [x, z] = p.falls[k].at;
        format!("falls[{k}] at x {x} z {z}")
    };
    let mut courses = Vec::with_capacity(p.falls.len());
    for (k, f) in p.falls.iter().enumerate() {
        let off = |i: usize| water::dist(g.centred(g.position(i)), f.at);
        let drop = |&(lip, foot): &(usize, usize)| h[lip] - h[foot];
        let reach = (2.0 * f.width).max(2.0 * small);
        let near: Vec<_> = (ledges.iter().copied())
            .filter(|&(lip, _)| off(lip) <= reach)
            .collect();
        let Some(tallest) = near.iter().map(drop).max_by(f32::total_cmp) else {
            let nearest = (ledges.iter()).min_by(|a, b| off(a.0).total_cmp(&off(b.0)));
            return Err(format!(
                "{}: the ground drops {LEDGE} m or more nowhere within {reach} m; {}. A fall needs a ledge: raise one there, or move the fall",
                named(k),
                match nearest {
                    Some(l) => {
                        let [x, z] = g.centred(g.position(l.0));
                        format!(
                            "the nearest drop is {:.1} m high, at x {x:.0} z {z:.0}",
                            drop(l)
                        )
                    }
                    None => "the terrain has no such drop".into(),
                }
            ));
        };
        // Of the ledges that are not mere steps of the tallest: the one a
        // river falls over already, else the nearest.
        let high = || {
            near.iter()
                .filter(|l| drop(l) >= 0.5 * tallest)
                .map(|l| l.0)
        };
        let lip = high()
            .filter(|&i| d.gathered[i] * area >= p.source)
            .max_by(|&a, &b| d.gathered[a].total_cmp(&d.gathered[b]))
            .or_else(|| high().min_by(|&a, &b| off(a).total_cmp(&off(b))))
            .expect("the tallest is one");

        let mut above = upstream(d, lip, |i| !g.clear(i, lip, f.width));
        above.reverse();
        if g.length(&above) < p.min_length {
            let ratio = (f.width / p.width) * (f.width / p.width);
            let deepest = p.depth_at(ratio);
            above = lead(&g, d, |i| !lake(i) && g.clear(i, lip, f.width), lip, p.min_length, deepest).map_err(|groove| {
                let lacks = match groove {
                    Some(m) => format!(
                        "without a groove {m:.1} m deep, and the river is {deepest:.1} m deep there"
                    ),
                    None => "over ground that stands about as high".into(),
                };
                format!(
                    "{}: no watercourse as long as `minLength` ({} m) comes to the lip {lacks}. Lower the ground behind the ledge towards it, or shorten `minLength`",
                    named(k),
                    p.min_length
                )
            })?;
        }
        // It rises where the course is a stream already, but at the edge
        // where it comes from beyond.
        if !g.on_edge(above[0]) {
            let stream = 0.25 * d.gathered[lip].min(p.source / area);
            let mut left = g.length(&above);
            let mut from = 0;
            while from + 1 < above.len() && d.gathered[above[from]] < stream {
                left -= g.apart(above[from], above[from + 1]);
                if left < p.min_length {
                    break;
                }
                from += 1;
            }
            above.drain(..from);
        }
        let at = above.len() - 1;
        let mut cells = above;
        loop {
            let to = d.main(cells[cells.len() - 1]);
            if to == NONE {
                break;
            }
            cells.push(to as usize);
            if lake(to as usize) {
                break;
            }
        }
        courses.push(Course { cells, lip: at });
    }
    if !d.keep_to(courses.iter().map(|c| &c.cells[..])) {
        return Err(
            "falls: two of them turn one river round on itself; ask for one of them".into(),
        );
    }

    // From the highest up the drainage down, so a fall counts the water one
    // above it was given.
    let mut rank = vec![0u32; h.len()];
    for (n, &i) in d.order.iter().enumerate() {
        rank[i as usize] = n as u32;
    }
    let mut turn: Vec<usize> = (0..courses.len()).collect();
    turn.sort_by_key(|&k| Reverse(rank[courses[k].cells[courses[k].lip]]));
    let mut inflow = vec![0.0f32; h.len()];
    let mut fed = vec![None; courses.len()];
    d.gather(None);
    for (n, &k) in turn.iter().enumerate() {
        let course = &courses[k];
        let (head, lip) = (course.cells[0], course.cells[course.lip]);
        let asked = p.falls[k].width;
        let needs = |w: f32| p.source * (w / p.width) * (w / p.width) / area;
        let has = d.gathered[lip];
        let width = p.width * (has * area / p.source).sqrt();
        let off = (width - asked).abs() > OFF * asked;
        let above = (turn[..n].iter()).find(|&&j| {
            let other = &courses[j];
            course.cells[..course.lip].contains(&other.cells[other.lip])
        });
        let mut added = 0.0;
        if let Some(&j) = above {
            if off {
                return Err(format!(
                    "falls[{j}] and falls[{k}] are on one river and cannot both be as wide as asked: {} m at falls[{j}] takes {:.1} m3/s, {asked} m at falls[{k}] takes {:.1}, and with the first's water {:.1} comes to the second, {width:.1} m wide. Ask for {width:.1} m there, or for one of the two",
                    p.falls[j].width,
                    p.flow(needs(p.falls[j].width) * area),
                    p.flow(needs(asked) * area),
                    p.flow(has * area),
                ));
            }
        } else if width > asked && off {
            return Err(format!(
                "{}: the river there is {width:.1} m wide already, with {:.1} m3/s from the ground above; {asked} m takes {:.1}. Ask for {width:.1} m, or make the stage's rivers narrower (`width`)",
                named(k),
                p.flow(has * area),
                p.flow(needs(asked) * area),
            ));
        } else if has < needs(asked) {
            added = needs(asked) - has;
            inflow[head] += added;
            d.gather(Some(&inflow));
        }
        fed[k] = Some(Fed {
            lip: g.centred(g.position(lip)),
            head: g.centred(g.position(head)),
            edge: g.on_edge(head),
            added: p.flow(added * area),
        });
    }
    // What comes to a lip in its last two widths has joined before them, so the
    // river goes over as wide as it is.
    for (course, f) in courses.iter().zip(&p.falls) {
        let lip = course.cells[course.lip];
        for &i in course.cells[..course.lip].iter().rev() {
            if g.apart(i, lip) > 2.0 * f.width {
                break;
            }
            d.gathered[i] = d.gathered[i].max(d.gathered[lip]);
        }
    }
    let heads = courses.iter().map(|c| c.cells[0]).collect();
    Ok((fed.into_iter().flatten().collect(), heads))
}

/// Fails unless each fall `p` asks for stands in `rivers`, by its ledge and
/// as wide as asked.
pub(super) fn check(
    fed: &[Fed],
    rivers: &[Reach],
    half: [f32; 2],
    small: f32,
    p: &Water,
) -> Result<(), String> {
    for (k, (fed, f)) in fed.iter().zip(&p.falls).enumerate() {
        let near = (2.0 * f.width).max(4.0 * small);
        let made = (rivers.iter().flat_map(|r| r.stations.windows(2)))
            .filter_map(|w| {
                let at = |i: usize| [w[i].x - half[0], w[i].z - half[1]];
                let (drop, run) = (w[0].level - w[1].level, water::dist(at(0), at(1)));
                (is_fall(drop, run) && water::dist(at(0), fed.lip) <= near)
                    .then_some((drop, w[0].width))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let [x, z] = f.at;
        let why = match made {
            Some((drop, width)) if drop >= LEDGE => {
                if (width - f.width).abs() <= OFF * f.width {
                    continue;
                }
                format!(
                    "the river is {width:.1} m wide at the lip, not {} m; its samples {small} m apart carve none narrower than {:.1} m",
                    f.width,
                    1.5 * small
                )
            }
            Some((drop, _)) => format!(
                "the water falls only {drop:.1} m there: the ledge is too worn or too gentle for the river's channel"
            ),
            None => "the river runs down the ledge without leaving it: it is too gentle, or another river's water lies at its lip".into(),
        };
        return Err(format!("falls[{k}] at x {x} z {z}: {why}"));
    }
    Ok(())
}
