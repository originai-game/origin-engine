//! A flight that winds round a middle: wedge steps between two radii, round
//! a newel post or an open well. Storey by storey the flights share one
//! middle, each going on from the landing the one below arrives on.
//!
//! Angles are counted from a flight's first step along its climb, so 0 is
//! where it starts and `end` where it arrives; `turn` is 1 where that runs
//! counter-clockwise seen from above.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use glam::{DVec2, DVec3};
use og_core::math::double;

use super::acc::{Acc, FLOOR, SOLID, at, dir};
use super::stairs::{RAIL, RAIL_WIDTH, Stairs, walled};
use super::{PATH, floor_uv, furnish, positive, rooms, trim};
use crate::generators::grammar::face;

/// Which way stairs wind as they climb, seen from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// Whichever fits, clockwise first.
    Either,
    Clockwise,
    Counterclockwise,
}

/// What stairs wind round.
#[derive(Clone, Debug, PartialEq)]
pub struct Spiral {
    /// Metres from the middle to the steps' inner ends.
    pub newel: f64,
    /// The middle is left open; else a post fills it.
    pub open: bool,
    pub turn: Turn,
    /// Metres a step reaches below the one before it.
    pub thickness: f64,
    /// The least height left over every step.
    pub headroom: f64,
}

/// Metres of walk, at the middle of the width, a landing leaves between two
/// flights, up to a quarter turn.
const REST: f64 = 0.9;
/// The most an arc turns between two of its points.
const ARC: f64 = PI / 24.0;
/// How far apart, along a room's edge, middles are tried.
const STRIDE: f64 = 0.25;
/// How many ways round a flight's start is tried.
const WAYS: i32 = 24;
const EPS: f64 = 1e-6;

#[derive(Clone)]
pub(super) struct Winding {
    middle: DVec2,
    /// The radii its steps lie between.
    r: [f64; 2],
    post: bool,
    /// The angle of its start, counter-clockwise from above.
    from: f64,
    turn: f64,
    steps: usize,
    /// The angle a tread takes, and a landing.
    wedge: f64,
    rest: f64,
    rise: f64,
    floor: f64,
    /// The ceiling under the floor it arrives on.
    ceiling: f64,
    thickness: f64,
    headroom: f64,
}

impl Winding {
    /// The flight from `floor` to `up`, whose slab's underside is
    /// `ceiling`, standing nowhere yet.
    fn of(st: &Stairs, sp: &Spiral, [floor, up, ceiling]: [f64; 3]) -> Result<Winding, String> {
        let width = positive(st.width, "the stairs' width")?;
        let riser = positive(st.riser, "the stairs' riser")?;
        let tread = positive(st.tread, "the stairs' tread")?;
        let newel = positive(sp.newel, "the stairs' newel")?;
        let steps = (((up - floor) / riser).ceil() as usize).max(2);
        let mid = newel + width / 2.0;
        let w = Winding {
            middle: DVec2::ZERO,
            r: [newel, newel + width],
            post: !sp.open,
            from: 0.0,
            turn: 1.0,
            steps,
            wedge: tread / mid,
            rest: (REST / mid).min(FRAC_PI_2),
            rise: (up - floor) / steps as f64,
            floor,
            ceiling,
            thickness: positive(sp.thickness, "the stairs' thickness")?,
            headroom: positive(sp.headroom, "the stairs' headroom")?,
        };
        // Under the landing it arrives on, and under itself a turn on.
        let under = w.end() + w.rest - TAU;
        let slab = if under > EPS {
            w.ceiling - w.top(under + w.reach())
        } else {
            f64::INFINITY
        };
        w.passes(slab.min(w.over(&w, 0.0)))?;
        Ok(w)
    }

    fn passes(&self, height: f64) -> Result<(), String> {
        if height >= self.headroom - EPS {
            return Ok(());
        }
        Err(format!(
            "stairs winding {:.0} degrees a storey leave {height:.2} m over their steps, under the headroom of {} m: a higher riser, a shorter tread or wider stairs climb more in a turn",
            self.end().to_degrees(),
            self.headroom
        ))
    }

    fn end(&self) -> f64 {
        (self.steps - 1) as f64 * self.wedge
    }

    /// The angle a body on a step reaches back over the ones before it:
    /// half a way's width, at the middle of the steps'.
    fn reach(&self) -> f64 {
        PATH / (self.r[0] + self.r[1])
    }

    /// The top of the step at angle `u`.
    fn top(&self, u: f64) -> f64 {
        let j = (u / self.wedge + EPS).floor() + 1.0;
        self.floor + j.clamp(1.0, (self.steps - 1) as f64) * self.rise
    }

    /// The underside of step `j`, from 1.
    fn bottom(&self, j: usize) -> f64 {
        (self.floor + (j as f64 - 1.0) * self.rise - self.thickness).max(self.floor)
    }

    /// The least height from this flight's steps up to `upper`'s, which
    /// starts at this one's angle `ahead`, one turn or more round.
    fn over(&self, upper: &Winding, ahead: f64) -> f64 {
        let mut least = f64::INFINITY;
        for j in 1..upper.steps {
            let mut u = ahead + (j as f64 - 0.5) * upper.wedge - TAU;
            while u > 0.0 {
                if u < self.end() {
                    least = least.min(upper.bottom(j) - self.top(u));
                }
                u -= TAU;
            }
        }
        least
    }

    fn point(&self, u: f64, r: f64) -> DVec2 {
        let (s, c) = double::sin_cos(self.from + self.turn * u);
        self.middle + DVec2::new(c, s) * r
    }

    fn arc(&self, u: [f64; 2], r: f64, step: f64) -> Vec<DVec2> {
        let n = (((u[1] - u[0]) / step - EPS).ceil() as usize).max(1);
        (0..=n)
            .map(|i| self.point(u[0] + (u[1] - u[0]) * i as f64 / n as f64, r))
            .collect()
    }

    /// The plan between angles `u` as quadrilaterals, counter-clockwise,
    /// each its outer side first.
    fn plan(&self, u: [f64; 2]) -> Vec<[DVec2; 4]> {
        let [i, o] = self.r.map(|r| self.arc(u, r, PI / 12.0));
        (1..o.len())
            .map(|k| match self.turn > 0.0 {
                true => [o[k - 1], o[k], i[k], i[k - 1]],
                false => [o[k], o[k - 1], i[k - 1], i[k]],
            })
            .collect()
    }

    /// The outline between angles `u`, counter-clockwise: to the middle
    /// where a post fills it.
    fn outline(&self, u: [f64; 2]) -> Vec<DVec2> {
        let mut q = self.arc(u, self.r[1], ARC);
        if self.post {
            q.push(self.middle);
        } else {
            q.extend(self.arc(u, self.r[0], ARC).iter().rev());
        }
        if self.turn < 0.0 {
            q.reverse();
        }
        q
    }

    /// The angles the floor above is open over: from a body's reach
    /// before the first step a head would meet it on to where the flight
    /// arrives.
    fn gap(&self) -> [f64; 2] {
        let first = (1..self.steps)
            .find(|&j| {
                let top = self.floor + j as f64 * self.rise;
                self.ceiling - top < self.headroom - EPS
            })
            .unwrap_or(self.steps - 1);
        [
            ((first - 1) as f64 * self.wedge - self.reach()).max(0.0),
            self.end(),
        ]
    }

    /// The landing from angle `u` on, and the way onto it from the floor
    /// round the stairs, unless their middle is wide enough to walk in.
    fn rest(&self, u: f64) -> Vec<[DVec2; 4]> {
        let mut out = self.plan([u, u + self.rest]);
        if self.post || self.r[0] < PATH {
            let [a, b] = [u, u + self.rest].map(|u| self.point(u, self.r[1]));
            let (a, b) = if self.turn > 0.0 { (a, b) } else { (b, a) };
            let way = -(b - a).normalize().perp() * PATH;
            out.push([a + way, b + way, b, a]);
        }
        out
    }

    pub fn middle(&self) -> DVec2 {
        self.middle
    }

    /// The plan of the landing before its first step.
    pub fn start(&self) -> Vec<[DVec2; 4]> {
        self.rest(-self.rest)
    }

    /// The plan of the landing past its last step, on the floor above.
    pub fn landing(&self) -> Vec<[DVec2; 4]> {
        self.rest(self.end())
    }

    pub fn steps(&self) -> Vec<[DVec2; 4]> {
        self.plan([0.0, self.end()])
    }

    /// The plan of its well in the floor above, and that well's outline.
    pub fn open(&self) -> Vec<[DVec2; 4]> {
        self.plan(self.gap())
    }

    pub fn well(&self) -> Vec<DVec2> {
        self.outline(self.gap())
    }

    /// Whether it starts within `room` and arrives within `above`, no step
    /// over a rectangle of `avoid`.
    fn fits(&self, room: &[DVec2], above: &[DVec2], avoid: &[[DVec2; 4]]) -> bool {
        let within = |poly: &[DVec2], quads: &[[DVec2; 4]]| {
            quads.iter().all(|q| {
                let mid = (q[0] + q[2]) / 2.0;
                q.iter()
                    .all(|c| rooms::inside(poly, *c + (mid - *c) * 1e-6))
            })
        };
        within(room, &self.start())
            && within(above, &self.landing())
            && !self
                .steps()
                .iter()
                .any(|s| avoid.iter().any(|q| furnish::overlap(s, q)))
    }

    /// The first place in `room` it fits: its middle by a corner, along an
    /// edge (the longest first) or in the room's own middle, its start as
    /// near facing the room as may be. The first from which flights go `on`
    /// round one middle for the most of `storeys` more: one that has to
    /// start elsewhere leaves two wells in a floor, which may cut it in two.
    pub fn place(
        st: &Stairs,
        sp: &Spiral,
        [room, above]: [&[DVec2]; 2],
        wall: f64,
        heights: [f64; 3],
        avoid: &[[DVec2; 4]],
        (on, storeys): (&dyn Fn(&Winding) -> usize, usize),
    ) -> Result<Winding, String> {
        let mut best: Option<(usize, Winding)> = None;
        let mut w = Winding::of(st, sp, heights)?;
        let room = face::offset(room, wall / 2.0).unwrap_or_else(|| room.to_vec());
        let (n, r) = (room.len(), w.r[1] + 0.01);
        let centre = room.iter().copied().sum::<DVec2>() / n as f64;
        let len = |k: usize| room[k].distance(room[(k + 1) % n]);
        let mut edges: Vec<usize> = (0..n).collect();
        edges.sort_by(|&i, &j| len(j).total_cmp(&len(i)).then(i.cmp(&j)));
        let mut middles = Vec::new();
        for i in edges {
            let e = (room[(i + 1) % n] - room[i]) / len(i);
            let line = room[i] + e.perp() * r;
            let spare = len(i) - 2.0 * r;
            if spare <= 0.0 {
                middles.push(line + e * (len(i) / 2.0));
                continue;
            }
            for k in 0..=(spare / STRIDE) as usize {
                let s = r + k as f64 * STRIDE;
                middles.extend([line + e * s, line + e * (len(i) - s)]);
            }
        }
        middles.push(centre);
        let turns: &[f64] = match sp.turn {
            Turn::Either => &[-1.0, 1.0],
            Turn::Clockwise => &[-1.0],
            Turn::Counterclockwise => &[1.0],
        };
        for m in middles {
            if !clear(&room, m, w.r[1]) || !clear(above, m, w.r[1]) {
                continue;
            }
            let to = centre - m;
            let first = double::atan2(to.y, to.x);
            for k in 0..WAYS {
                // The start's middle toward the room's, then either side.
                let k = (k + 1) / 2 * if k % 2 == 0 { 1 } else { -1 };
                for &turn in turns {
                    (w.middle, w.turn) = (m, turn);
                    w.from = first + f64::from(k) * TAU / f64::from(WAYS) + turn * w.rest / 2.0;
                    if !w.fits(&room, above, avoid) {
                        continue;
                    }
                    let n = on(&w);
                    if n >= storeys {
                        return Ok(w);
                    }
                    if best.as_ref().is_none_or(|(m, _)| n > *m) {
                        best = Some((n, w.clone()));
                    }
                }
            }
        }
        best.map(|(_, w)| w).ok_or_else(|| {
            format!(
                "stairs winding {:.2} m across fit nowhere in room {} clear of its doors",
                2.0 * w.r[1],
                st.room
            )
        })
    }

    /// The flight that goes on from the landing this one arrives on; None
    /// when it does not fit there.
    pub fn on(
        &self,
        st: &Stairs,
        sp: &Spiral,
        [inner, above]: [&[DVec2]; 2],
        heights: [f64; 3],
        avoid: &[[DVec2; 4]],
    ) -> Result<Option<Winding>, String> {
        let ahead = self.end() + self.rest;
        let w = Winding {
            middle: self.middle,
            turn: self.turn,
            from: self.from + self.turn * ahead,
            ..Winding::of(st, sp, heights)?
        };
        w.passes(self.over(&w, ahead))?;
        let fits = clear(inner, w.middle, w.r[1])
            && clear(above, w.middle, w.r[1])
            && w.fits(inner, above, avoid);
        Ok(fits.then_some(w))
    }

    /// Whether `next` goes on from this one's landing.
    pub fn leads_to(&self, next: &Winding) -> bool {
        next.middle == self.middle && next.r == self.r
    }

    /// Its steps, a rail along each side `room` is open beside them, and
    /// its post, a rail's height over the floor above where no flight goes
    /// on.
    pub fn lay(&self, acc: &mut Acc, room: &[DVec2], goes_on: bool) {
        for j in 1..self.steps {
            let u = [(j - 1) as f64 * self.wedge, j as f64 * self.wedge];
            let (bottom, top) = (self.bottom(j), self.floor + j as f64 * self.rise);
            let ring = self.outline(u);
            let level = |y: f64| -> Vec<DVec3> { ring.iter().map(|q| at(*q, y)).collect() };
            acc.poly("stairs", &level(top), &[], DVec3::Y, &floor_uv, FLOOR);
            if bottom > self.floor {
                acc.poly("stairs", &level(bottom), &[], -DVec3::Y, &floor_uv, SOLID);
            }
            self.side(acc, "stairs", u, self.r[1], [bottom, top], 1.0);
            if !self.post {
                self.side(acc, "stairs", u, self.r[0], [bottom, top], -1.0);
            }
            // Its riser, and under the next step the back of its own slab.
            self.across(acc, "stairs", u[0], [top - self.rise, top], -1.0);
            let back = if j + 1 < self.steps {
                self.bottom(j + 1)
            } else {
                // The last riser, up to the slab's rim.
                self.across(acc, "stairs", u[1], [top, self.ceiling], -1.0);
                self.ceiling.min(top)
            };
            self.across(acc, "stairs", u[1], [bottom, back], 1.0);
            self.rails(acc, u, top, room);
        }
        if self.post {
            let up = self.floor + self.steps as f64 * self.rise;
            let y = [self.floor, if goes_on { up } else { up + RAIL }];
            self.side(acc, "stairs", [0.0, TAU], self.r[0], y, 1.0);
            let cap: Vec<DVec3> = self.arc([0.0, TAU], self.r[0], ARC)[1..]
                .iter()
                .map(|q| at(*q, y[1]))
                .collect();
            acc.poly("stairs", &cap, &[], DVec3::Y, &floor_uv, SOLID);
        }
    }

    /// An upright face along the arc at `r`, facing out (`way` 1) or to the
    /// middle (-1).
    fn side(&self, acc: &mut Acc, label: &str, u: [f64; 2], r: f64, y: [f64; 2], way: f64) {
        let mut s = 0.0;
        for w in self.arc(u, r, ARC).windows(2) {
            let out = ((w[0] + w[1]) / 2.0 - self.middle).normalize() * way;
            upright(acc, label, [w[0], w[1]], out, y, s);
            s += w[0].distance(w[1]);
        }
    }

    /// An upright face across the steps at angle `u`, facing on along the
    /// climb (`way` 1) or back (-1).
    fn across(&self, acc: &mut Acc, label: &str, u: f64, y: [f64; 2], way: f64) {
        let inner = if self.post { 0.0 } else { self.r[0] };
        let [a, b] = [inner, self.r[1]].map(|r| self.point(u, r));
        let on = (b - a).normalize().perp() * self.turn * way;
        upright(acc, label, [a, b], on, y, 0.0);
    }

    /// A handrail on a post along each open side of the step over `u`.
    fn rails(&self, acc: &mut Acc, u: [f64; 2], top: f64, room: &[DVec2]) {
        if self.r[1] - self.r[0] < PATH + RAIL_WIDTH {
            return;
        }
        let half = RAIL_WIDTH / 2.0;
        let mut sides = Vec::new();
        // Treat a side within 10 cm of a wall as closed, as a straight
        // flight's.
        if rooms::inside(room, self.point((u[0] + u[1]) / 2.0, self.r[1] + 0.1)) {
            sides.push(self.r[1] - half);
        }
        if !self.post && self.r[0] > 2.0 * RAIL_WIDTH {
            sides.push(self.r[0] + half);
        }
        for r in sides {
            let [a, b] = u.map(|u| self.point(u, r));
            let (run, e) = (a.distance(b), (b - a).normalize());
            let y = top + RAIL;
            // Run on past the chord's ends, so two meet at the bend.
            let lap = half * self.wedge / 2.0;
            let pitch = self.rise / run;
            trim::pitched_block(
                acc,
                "rail",
                a,
                e,
                e.perp(),
                [-lap, run + lap],
                [-half, half],
                [y - RAIL_WIDTH, y],
                pitch,
                trim::DRAWN,
            );
            trim::block(
                acc,
                "rail",
                a + e * (run / 2.0),
                e,
                e.perp(),
                [-0.016, 0.016],
                [-0.016, 0.016],
                [top, y + self.rise / 2.0 - half],
                trim::DRAWN,
            );
        }
    }

    /// The slab's rim round its well, up to `floor`, and a rail along each
    /// side a fall opens onto (none along `outer`, the storey's walls);
    /// `next` is the flight that goes on from there.
    pub fn rim(&self, acc: &mut Acc, floor: f64, outer: &[DVec2], next: Option<&Winding>) {
        let gap = self.gap();
        let y = [self.ceiling, floor];
        self.side(acc, "interior", gap, self.r[1], y, -1.0);
        self.across(acc, "interior", gap[0], y, 1.0);
        self.across(acc, "interior", gap[1], y, -1.0);
        let rail = |acc: &mut Acc, a: DVec2, b: DVec2, off: DVec2| {
            let off = off * RAIL_WIDTH;
            let q = [a, b, b + off, a + off];
            let q = if face::area2(&q) < 0.0 {
                [q[3], q[2], q[1], q[0]]
            } else {
                q
            };
            acc.block("rail", q, floor + RAIL, floor, false);
        };
        for w in self.arc(gap, self.r[1], ARC).windows(2) {
            if !(walled(outer, w[0]) && walled(outer, w[1])) {
                let out = ((w[0] + w[1]) / 2.0 - self.middle).normalize();
                rail(acc, w[0], w[1], out);
            }
        }
        if !self.post {
            self.side(acc, "interior", gap, self.r[0], y, 1.0);
            for w in self.arc(gap, self.r[0], ARC).windows(2) {
                let out = ((w[0] + w[1]) / 2.0 - self.middle).normalize();
                rail(acc, w[0], w[1], -out);
            }
        }
        // Where the floor starts to open, unless the next flight's low
        // steps stand there.
        let stands = next.is_some_and(|n| {
            let u = (gap[0] - self.end() - self.rest + EPS).rem_euclid(TAU);
            let j = (u / n.wedge) as usize + 1;
            j < n.steps && n.bottom(j) - floor < RAIL
        });
        if !stands {
            let [a, b] = self.r.map(|r| self.point(gap[0], r));
            rail(acc, a, b, -(b - a).normalize().perp() * self.turn);
        }
    }
}

/// An upright rectangle between two plan points facing `n`, its u from `s`.
fn upright(acc: &mut Acc, label: &str, [a, b]: [DVec2; 2], n: DVec2, y: [f64; 2], s: f64) {
    let len = a.distance(b);
    if len > 1e-9 {
        let uv = [s, acc.datum];
        acc.panel(
            label,
            at(a, 0.0),
            dir((b - a) / len),
            dir(n),
            [0.0, len],
            y,
            &[],
            uv,
            SOLID,
        );
    }
}

/// Whether a disc of `r` round `c` lies in `poly`.
fn clear(poly: &[DVec2], c: DVec2, r: f64) -> bool {
    let n = poly.len();
    rooms::inside(poly, c)
        && (0..n).all(|i| {
            let (a, e) = (poly[i], poly[(i + 1) % n] - poly[i]);
            let t = ((c - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
            c.distance(a + e * t) >= r - EPS
        })
}
