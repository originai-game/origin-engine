//! The stairs from each storey up to the next: where a flight fits among a
//! storey's rooms and doors, its steps and rails, and the well it leaves in
//! the floor above.

use glam::{DVec2, DVec3};

use super::acc::{Acc, FLOOR, SOLID, Use, at, dir};
use super::furnish::{self, PATH};
use super::winding::{Spiral, Winding};
use super::{LANDING, positive, rooms, trim};
use crate::generators::grammar::face;

#[derive(Clone, Debug, PartialEq)]
pub struct Stairs {
    /// The room (by index in the interior's list) they climb in.
    pub room: usize,
    pub width: f64,
    /// The most a step rises.
    pub riser: f64,
    /// A tread's depth, at the middle of the width where they wind.
    pub tread: f64,
    /// Whether a straight flight is open beneath: treads and risers between
    /// two strings; else each step is a block down to the floor.
    pub open: bool,
    /// What they wind round; None: straight along a wall.
    pub spiral: Option<Spiral>,
}

/// The flight from one storey up to the next, where it stands.
#[derive(Clone)]
pub(super) enum Flight {
    Straight(Straight),
    Winding(Winding),
}

impl Flight {
    /// Offers `take` each place a flight climbing in `room` to the floor
    /// `above` fits, over `heights` (its floor, the floor above and the
    /// ceiling under that), clear of `avoid`, until it takes one; the
    /// room's partitions are `wall` thick.
    pub fn place(
        st: &Stairs,
        [room, above]: [&[DVec2]; 2],
        wall: f64,
        heights: [f64; 3],
        avoid: &[[DVec2; 4]],
        take: &mut dyn FnMut(Flight) -> bool,
    ) -> Result<(), String> {
        match &st.spiral {
            Some(sp) => {
                let take = &mut |w| take(Flight::Winding(w));
                Winding::place(st, sp, [room, above], wall, heights, avoid, take)
            }
            None => {
                let take = &mut |s| take(Flight::Straight(s));
                straight(
                    st,
                    [room, above],
                    wall,
                    [heights[0], heights[1]],
                    avoid,
                    take,
                )
            }
        }
    }

    /// The flight that goes on from where this one arrives, in the storey
    /// `inner`, clear of `keep` (this one's own well and landing excepted);
    /// None when it does not fit there.
    pub fn on(
        &self,
        st: &Stairs,
        [inner, above]: [&[DVec2]; 2],
        heights: [f64; 3],
        keep: &[[DVec2; 4]],
    ) -> Result<Option<Flight>, String> {
        match (self, &st.spiral) {
            (Flight::Winding(w), Some(sp)) => {
                let own = [w.open(), w.landing()].concat();
                let avoid: Vec<_> = thick(keep).filter(|q| !own.contains(q)).collect();
                Ok((w.on(st, sp, [inner, above], heights, &avoid)?).map(Flight::Winding))
            }
            (Flight::Straight(s), None) => {
                let on = straight_on(st, s, inner, above, heights[0], heights[1], keep)?;
                Ok(on.map(Flight::Straight))
            }
            _ => unreachable!("a building's flights are of one kind"),
        }
    }

    /// The plan of its steps, of the landings before and past them, and of
    /// its well in the floor above, as convex quadrilaterals.
    pub fn steps(&self) -> Vec<[DVec2; 4]> {
        match self {
            Flight::Straight(s) => vec![s.rect],
            Flight::Winding(w) => w.steps(),
        }
    }

    pub fn start(&self) -> Vec<[DVec2; 4]> {
        match self {
            Flight::Straight(s) => vec![s.start()],
            Flight::Winding(w) => w.start(),
        }
    }

    pub fn landing(&self) -> Vec<[DVec2; 4]> {
        match self {
            Flight::Straight(s) => vec![s.landing()],
            Flight::Winding(w) => w.landing(),
        }
    }

    pub fn open(&self) -> Vec<[DVec2; 4]> {
        match self {
            Flight::Straight(s) => vec![s.rect],
            Flight::Winding(w) => w.open(),
        }
    }

    /// The outline of its well.
    pub fn well(&self) -> Vec<DVec2> {
        match self {
            Flight::Straight(s) => s.rect.to_vec(),
            Flight::Winding(w) => w.well(),
        }
    }

    pub fn middle(&self) -> DVec2 {
        match self {
            Flight::Straight(s) => (s.rect[0] + s.rect[1] + s.rect[2] + s.rect[3]) / 4.0,
            Flight::Winding(w) => w.middle(),
        }
    }

    /// Lays it in `room`, with its well's rim from `ceiling` up to the
    /// floor above and the rails round it, `outer` that storey's walls and
    /// `next` the flight that goes on from there.
    pub fn lay(
        &self,
        acc: &mut Acc,
        room: Option<&[DVec2]>,
        [ceiling, up]: [f64; 2],
        outer: &[DVec2],
        next: Option<&Flight>,
    ) {
        match self {
            Flight::Straight(s) => {
                straight_steps(acc, s);
                if let Some(room) = room {
                    straight_trim(acc, s, room);
                }
                straight_rim(acc, s, ceiling, up, outer);
            }
            Flight::Winding(w) => {
                let next = next.and_then(|n| match n {
                    Flight::Winding(n) => w.leads_to(n).then_some(n),
                    Flight::Straight(_) => None,
                });
                w.lay(acc, room.unwrap_or(outer), next.is_some());
                w.rim(acc, up, outer, next);
            }
        }
    }
}

/// The rectangles of `keep` a body needs room in: a window's strip along
/// its wall is not one.
pub(super) fn thick(keep: &[[DVec2; 4]]) -> impl Iterator<Item = [DVec2; 4]> {
    keep.iter().copied().filter(|r| r[0].distance(r[3]) > 0.1)
}

/// Whether `x` lies along one of `outer`'s edges, within 10 cm.
pub(super) fn walled(outer: &[DVec2], x: DVec2) -> bool {
    let m = outer.len();
    (0..m).any(|j| {
        let (a, b) = (outer[j], outer[(j + 1) % m]);
        let t = b - a;
        (t.perp_dot(x - a) / t.length()).abs() <= 0.1
    })
}

/// A straight flight of stairs: its plan rectangle (the start's two
/// corners, then the end's), its direction up, its steps.
#[derive(Clone)]
pub(super) struct Straight {
    pub rect: [DVec2; 4],
    pub a: DVec2,
    pub e: DVec2,
    pub side: DVec2,
    pub width: f64,
    pub steps: usize,
    pub rise: f64,
    pub tread: f64,
    pub floor: f64,
    pub open: bool,
}

impl Straight {
    /// Where it ends, on the floor above.
    pub fn end(&self) -> DVec2 {
        self.a + self.e * ((self.steps - 1) as f64 * self.tread)
    }

    /// The landing before its first step, on its own floor.
    pub fn start(&self) -> [DVec2; 4] {
        let a = self.a - self.e * deep(self.width);
        [
            a,
            self.a,
            self.a + self.side * self.width,
            a + self.side * self.width,
        ]
    }

    /// The landing past its last step, on the floor above.
    pub fn landing(&self) -> [DVec2; 4] {
        let (e, on) = (self.end(), self.e * deep(self.width));
        [
            e,
            e + on,
            e + on + self.side * self.width,
            e + self.side * self.width,
        ]
    }
}

/// How deep a straight flight's landings are: who turns on one to the next
/// flight has the room the stairs have.
fn deep(width: f64) -> f64 {
    width.max(LANDING)
}

/// Whether two convex quadrilaterals overlap by more than a hair.
fn overlaps(p: &[DVec2; 4], q: &[DVec2; 4]) -> bool {
    furnish::overlap(p, q)
}

/// Offers `take` flights in `room` from `floor` to `up`, until it takes one:
/// along one of the room's edges (the longest first), from either end, with
/// a landing ([`deep`]) before its first step inside the room and one past
/// its last inside the floor `above`; neither it nor its landings overlap
/// `avoid` (the doors' passages, the halls, the well and landing of the
/// flight below).
pub(super) fn straight(
    st: &Stairs,
    [room, above]: [&[DVec2]; 2],
    wall: f64,
    [floor, up]: [f64; 2],
    avoid: &[[DVec2; 4]],
    take: &mut dyn FnMut(Straight) -> bool,
) -> Result<(), String> {
    let mut fitted = false;
    let width = positive(st.width, "the stairs' width")?;
    let riser = positive(st.riser, "the stairs' riser")?;
    let tread = positive(st.tread, "the stairs' tread")?;
    let height = up - floor;
    let steps = (height / riser).ceil() as usize;
    let run = (steps - 1) as f64 * tread;
    let landing = deep(width);
    let room = face::offset(room, wall / 2.0).unwrap_or_else(|| room.to_vec());
    let n = room.len();
    let mut edges: Vec<usize> = (0..n).collect();
    edges.sort_by(|&i, &j| {
        let l = |k: usize| room[k].distance(room[(k + 1) % n]);
        l(j).total_cmp(&l(i)).then(i.cmp(&j))
    });
    let within = |poly: &[DVec2], r: &[DVec2; 4]| {
        let mid = (r[0] + r[2]) / 2.0;
        r.iter()
            .all(|c| rooms::inside(poly, *c + (mid - *c) * 1e-6))
    };
    for i in edges {
        let (p, q) = (room[i], room[(i + 1) % n]);
        let len = p.distance(q);
        if len < run + landing {
            continue;
        }
        let e = (q - p) / len;
        let side = e.perp();
        // Starts along the edge in 10 cm steps, from either end.
        let k = ((len - run - landing) / 0.1).floor() as usize;
        for j in 0..=k {
            for (corner, d) in [(p, e), (q, -e)] {
                let a = corner + d * (landing + j as f64 * 0.1);
                let fl = Straight {
                    rect: [a, a + d * run, a + d * run + side * width, a + side * width],
                    a,
                    e: d,
                    side,
                    width,
                    steps,
                    rise: height / steps as f64,
                    tread,
                    floor,
                    open: st.open,
                };
                let start = [
                    a - d * landing,
                    a,
                    a + side * width,
                    a - d * landing + side * width,
                ];
                let fix = |r: [DVec2; 4]| {
                    if face::area2(&r) < 0.0 {
                        [r[3], r[2], r[1], r[0]]
                    } else {
                        r
                    }
                };
                let (body, start, top) = (fix(fl.rect), fix(start), fix(fl.landing()));
                if within(&room, &body)
                    && within(&room, &start)
                    && within(above, &body)
                    && within(above, &top)
                    && !avoid
                        .iter()
                        .map(|r| fix(*r))
                        .any(|r| [body, start, top].iter().any(|x| overlaps(x, &r)))
                {
                    fitted = true;
                    if take(Straight { rect: body, ..fl }) {
                        return Ok(());
                    }
                }
            }
        }
    }
    if fitted {
        return Ok(());
    }
    Err(format!(
        "stairs {width} m wide and {run:.2} m long with {landing} m landings fit along no wall of room {} clear of its doors and the stairs below",
        st.room
    ))
}

/// The flight from `floor` to `up` stacked on `below` (which arrives on
/// `floor`): turned back beside it, either side, its first step where the
/// one below ends so both share one landing; None when neither side fits
/// inside `inner` and the floor `above`, clear of `keep` (the well below
/// and its landing excepted).
pub(super) fn straight_on(
    st: &Stairs,
    below: &Straight,
    inner: &[DVec2],
    above: &[DVec2],
    floor: f64,
    up: f64,
    keep: &[[DVec2; 4]],
) -> Result<Option<Straight>, String> {
    let width = positive(st.width, "the stairs' width")?;
    let riser = positive(st.riser, "the stairs' riser")?;
    let tread = positive(st.tread, "the stairs' tread")?;
    let height = up - floor;
    let steps = (height / riser).ceil() as usize;
    let run = (steps - 1) as f64 * tread;
    let e = -below.e;
    let fix = |r: [DVec2; 4]| {
        if face::area2(&r) < 0.0 {
            [r[3], r[2], r[1], r[0]]
        } else {
            r
        }
    };
    let within = |poly: &[DVec2], r: &[DVec2; 4]| {
        let mid = (r[0] + r[2]) / 2.0;
        r.iter()
            .all(|c| rooms::inside(poly, *c + (mid - *c) * 1e-6))
    };
    let own = [fix(below.rect), fix(below.landing())];
    for s in [below.side, -below.side] {
        // Its first step's edge in line with the end of the one below,
        // the well's rail between the two.
        let gap = RAIL_WIDTH + 0.01;
        let off = if s.dot(below.side) > 0.0 {
            below.width + gap
        } else {
            gap
        };
        let a = below.end() + s * off;
        let side = if s.dot(e.perp()) > 0.0 {
            e.perp()
        } else {
            -e.perp()
        };
        let a = if side.dot(s) > 0.0 { a } else { a + s * width };
        let fl = Straight {
            rect: [a, a + e * run, a + e * run + side * width, a + side * width],
            a,
            e,
            side,
            width,
            steps,
            rise: height / steps as f64,
            tread,
            floor,
            open: st.open,
        };
        let (body, start, top) = (fix(fl.rect), fix(fl.start()), fix(fl.landing()));
        if within(inner, &body)
            && within(inner, &start)
            && within(above, &body)
            && within(above, &top)
            && !keep
                .iter()
                .map(|r| fix(*r))
                .filter(|r| !own.contains(r))
                .any(|r| [body, start, top].iter().any(|x| overlaps(x, &r)))
        {
            return Ok(Some(Straight { rect: body, ..fl }));
        }
    }
    Ok(None)
}

/// The slab's rim round a stair well (from the ceiling below up to the
/// floor), and a rail [`RAIL`] high along each side of it a fall opens
/// onto (all but the end the flight arrives at, and any along `outer`,
/// the storey's outer walls).
pub(super) fn straight_rim(
    acc: &mut Acc,
    fl: &Straight,
    ceiling: f64,
    floor: f64,
    outer: &[DVec2],
) {
    let r = fl.rect;
    let end = fl.end();
    let mid = (r[0] + r[2]) / 2.0;
    for i in 0..4 {
        let (p, q) = (r[i], r[(i + 1) % 4]);
        let len = p.distance(q);
        if len <= 1e-9 {
            continue;
        }
        let e = (q - p) / len;
        // Facing into the well.
        let inward = if (mid - p).dot(e.perp()) > 0.0 {
            e.perp()
        } else {
            -e.perp()
        };
        if floor - ceiling > 1e-6 {
            acc.panel(
                "interior",
                at(p, 0.0),
                dir(e),
                dir(inward),
                [0.0, len],
                [ceiling, floor],
                &[],
                [0.0, acc.datum],
                SOLID,
            );
        }
        let arrives = (((p + q) / 2.0) - end).dot(fl.e).abs() < 1e-6;
        if arrives || (walled(outer, p) && walled(outer, q)) {
            continue;
        }
        let half = RAIL_WIDTH / 2.0;
        let o = -inward * half;
        let q4 = [
            p + o - inward * half,
            q + o - inward * half,
            q + o + inward * half,
            p + o + inward * half,
        ];
        let q4 = if face::area2(&q4) < 0.0 {
            [q4[3], q4[2], q4[1], q4[0]]
        } else {
            q4
        };
        acc.block("rail", q4, floor + RAIL, floor, false);
    }
}

/// A well's rail: its height above the floor and its width.
pub const RAIL: f64 = 0.95;
pub(super) const RAIL_WIDTH: f64 = 0.05;

/// How thick an open flight's treads, risers and strings are.
const BOARD: [f64; 3] = [0.045, 0.02, RAIL_WIDTH];

/// How far an open flight's strings stand over the line of its nosings.
const OVER: f64 = 0.05;

/// One board of a flight: a box `s` along its rise, `d` across it and `y` up,
/// rising `pitch` metres a metre, its grain (v) along its length. A style
/// draws it as `drawn`, its edges round.
fn board(
    acc: &mut Acc,
    fl: &Straight,
    [s, d, y]: trim::Span,
    drawn: trim::Span,
    pitch: f64,
    [top, rest]: [Use; 2],
) {
    let label = if acc.form.is_life() {
        Some("stairs")
    } else {
        trim::soft_block(acc, "stairs", [fl.a, fl.e, fl.side], drawn, pitch);
        None
    };
    if label.is_none() && !top.solid && !rest.solid {
        return;
    }
    let (e, side) = (dir(fl.e), dir(fl.side));
    let p =
        |i: usize, j: usize, k: usize| at(fl.a + fl.e * s[i] + fl.side * d[j], y[k] + pitch * s[i]);
    let rise = (e + DVec3::Y * pitch).normalize();
    let long = if d[1] - d[0] > s[1] - s[0] {
        side
    } else {
        rise
    };
    let up = (DVec3::Y - e * pitch).normalize();
    let faces = [
        (up, [(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]),
        (-up, [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]),
        (e, [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)]),
        (-e, [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)]),
        (side, [(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)]),
        (-side, [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]),
    ];
    for (n, (out, corners)) in faces.into_iter().enumerate() {
        // The ends of the grain show it end on.
        let (v, u) = match out.dot(long).abs() > 0.7 {
            true => (up, out.cross(up)),
            false => (long, out.cross(long)),
        };
        let q = corners.map(|(i, j, k)| p(i, j, k));
        let how = if n == 0 { top } else { rest };
        acc.surface(
            label,
            &q,
            &[],
            out,
            &|x| DVec2::new(x.dot(u), x.dot(v)),
            how,
        );
    }
}

/// A flight's steps, each a block down to the floor or, open beneath, a
/// tread and a riser of one board each let into two strings, and the riser up
/// to the floor above at its end.
pub(super) fn straight_steps(acc: &mut Acc, fl: &Straight) {
    let [tread, riser, string] = BOARD;
    let (tread, riser) = (tread.min(fl.rise / 2.0), riser.min(fl.tread / 2.0));
    for j in 1..fl.steps {
        let (d0, d1) = ((j - 1) as f64 * fl.tread, j as f64 * fl.tread);
        let top = fl.floor + j as f64 * fl.rise;
        if fl.open {
            let across = [0.0, fl.width];
            let (under, solid) = (top - tread, [SOLID; 2]);
            // A style lets each into the next: where their edges are round,
            // light would come through between two that only meet.
            board(
                acc,
                fl,
                [[d0, d1], across, [under, top]],
                [[d0, d1 + riser], across, [under, top]],
                0.0,
                [FLOOR, SOLID],
            );
            let up = [top - fl.rise, under];
            board(
                acc,
                fl,
                [[d0, d0 + riser], across, up],
                [
                    [d0 + 0.2 * riser, d0 + 1.2 * riser],
                    across,
                    [up[0] - tread / 2.0, up[1] + tread / 2.0],
                ],
                0.0,
                solid,
            );
            continue;
        }
        let q = [
            fl.a + fl.e * d0,
            fl.a + fl.e * d1,
            fl.a + fl.e * d1 + fl.side * fl.width,
            fl.a + fl.e * d0 + fl.side * fl.width,
        ];
        let q = if face::area2(&q) < 0.0 {
            [q[3], q[2], q[1], q[0]]
        } else {
            q
        };
        acc.block("stairs", q, top, fl.floor, true);
    }
    if fl.open {
        // From under the treads' backs up past the line of their fronts, and
        // a hair out of their ends.
        let run = [0.0, (fl.steps - 1) as f64 * fl.tread];
        let up = [fl.floor - tread - 0.02, fl.floor + fl.rise + OVER];
        for d in [[-0.003, string], [fl.width - string, fl.width + 0.003]] {
            let span = [run, d, up];
            board(acc, fl, span, span, fl.rise / fl.tread, [trim::DRAWN; 2]);
        }
    }
    // The last riser, from the top tread to the floor above.
    let end = fl.a + fl.e * ((fl.steps - 1) as f64 * fl.tread);
    let top = fl.floor + fl.steps as f64 * fl.rise;
    let y0 = fl.floor + (fl.steps - 1) as f64 * fl.rise;
    if fl.open {
        let run = (fl.steps - 1) as f64 * fl.tread;
        let last = [[run, run + riser], [0.0, fl.width], [y0, top - 0.002]];
        return board(acc, fl, last, last, 0.0, [SOLID; 2]);
    }
    let (p, q) = (end, end + fl.side * fl.width);
    let n = -fl.e;
    let along = (q - p).normalize();
    let a3 = at(p, 0.0);
    acc.panel(
        "stairs",
        a3,
        dir(along),
        dir(n),
        [0.0, fl.width],
        [y0, top],
        &[],
        [0.0, acc.datum],
        SOLID,
    );
}

/// Draw only within the reserved flight, never over either landing. `side`
/// points away from the backing wall (or previous well on a return), even
/// when the flight climbs in the reverse direction along the wall.
pub(super) fn straight_trim(acc: &mut Acc, fl: &Straight, room: &[DVec2]) {
    let run = (fl.steps - 1) as f64 * fl.tread;
    let pitch = fl.rise / fl.tread;
    // Treat a side within 10 cm of a wall as closed, as for a well.
    let edge = fl.a + fl.side * (fl.width + 0.1);
    let rail = fl.width >= PATH + RAIL_WIDTH
        && fl.steps >= 3
        && (1..fl.steps).all(|j| rooms::inside(room, edge + fl.e * ((j as f64 - 0.5) * fl.tread)));
    for j in 1..fl.steps {
        let s = (j - 1) as f64 * fl.tread;
        let y = fl.floor + j as f64 * fl.rise;
        // A slightly proud nosing, lipped over the preceding tread only.
        let lip = 0.022_f64.min(fl.tread * 0.1);
        let nosing = [
            [if j == 1 { 0.002 } else { s - lip }, s + 2.0 * lip],
            [0.002, fl.width - 0.002],
            [
                y - 0.03_f64.min(fl.rise * 0.2),
                y + 0.004_f64.min(fl.rise * 0.1),
            ],
        ];
        board(acc, fl, nosing, nosing, 0.0, [trim::DRAWN; 2]);
        if rail {
            let mid = s + fl.tread / 2.0;
            let axis = fl.width - RAIL_WIDTH / 2.0;
            // Seat each post inside the sloping handrail, even on steep runs.
            let half = 0.016_f64
                .min(fl.tread / 4.0)
                .min(RAIL_WIDTH / (2.0 * pitch));
            let seat = y + fl.rise / 2.0 + RAIL - RAIL_WIDTH / 2.0;
            trim::block(
                acc,
                "rail",
                fl.a,
                fl.e,
                fl.side,
                [mid - half, mid + half],
                [axis - half, axis + half],
                [y, seat],
                trim::DRAWN,
            );
        }
    }
    if rail {
        let high = fl.floor + fl.rise + RAIL;
        trim::pitched_block(
            acc,
            Some("rail"),
            fl.a,
            fl.e,
            fl.side,
            [0.0, run],
            [fl.width - RAIL_WIDTH, fl.width],
            [high - RAIL_WIDTH, high],
            pitch,
            trim::DRAWN,
        );
    }
}
