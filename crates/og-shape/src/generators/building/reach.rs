//! Whether who comes into a storey can walk to all its rooms: its floor in
//! cells, less what stands nearer a body than half its width, filled from
//! where the stairs arrive or the entrance opens.

use glam::DVec2;

use super::furnish::PATH;
use super::rooms::{self, Plan};
use super::stairs::{Flight, RAIL_WIDTH};

const CELL: f64 = 0.1;

pub(super) struct Storey<'a> {
    pub inner: &'a [DVec2],
    pub plan: &'a Plan,
    /// A partition's thickness and its doors' width.
    pub wall: f64,
    pub door: f64,
    /// The width of the building's stairs.
    pub stairs: f64,
    /// Before the insides of its outer doors.
    pub entrances: &'a [DVec2],
    /// The flight that arrives here, and the one that climbs from here.
    pub below: Option<&'a Flight>,
    pub up: Option<&'a Flight>,
}

/// The distance from `p` to the segment `a`..`b`.
fn off(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let e = b - a;
    let t = ((p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + e * t)
}

fn near(p: DVec2, poly: &[DVec2], r: f64) -> bool {
    (0..poly.len()).any(|i| off(p, poly[i], poly[(i + 1) % poly.len()]) < r)
}

fn within(p: DVec2, q: &[DVec2; 4]) -> bool {
    // Either way round.
    let side = |i: usize| (q[(i + 1) % 4] - q[i]).perp_dot(p - q[i]);
    (0..4).all(|i| side(i) >= -1e-9) || (0..4).all(|i| side(i) <= 1e-9)
}

impl Storey<'_> {
    /// Refused for a room a body reaches no more than half the free floor
    /// of, or a flight up it does not reach.
    pub fn check(&self) -> Result<(), String> {
        let Err(what) = self.fill(true) else {
            return Ok(());
        };
        Err(match self.fill(false) {
            Ok(()) => format!(
                "the stairs leave no way to {what}: narrower stairs, or a larger room for them, leave one"
            ),
            Err(_) => format!(
                "its walls leave no way to {what}: fewer rooms or a larger storey leave one"
            ),
        })
    }

    /// What a body coming in does not reach, among the stairs or as though
    /// there were none.
    fn fill(&self, stairs: bool) -> Result<(), String> {
        // A way just as wide still holds a cell across.
        let half = PATH.min(self.door).min(self.stairs) / 2.0 - CELL;
        let half = half.max(CELL / 2.0);
        let (lo, hi) =
            (self.inner.iter()).fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let size = ((hi - lo) / CELL).ceil();
        let (w, h) = (size.x as usize + 1, size.y as usize + 1);
        let at = |i: usize| lo + DVec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5) * CELL;

        // The partitions between their doors.
        let mut walls = Vec::new();
        for (k, c) in self.plan.cuts.iter().enumerate() {
            let e = (c.b - c.a).normalize();
            let mut doors: Vec<f64> = (self.plan.doors.iter())
                .filter(|d| d.cut == k)
                .map(|d| d.at)
                .collect();
            doors.sort_by(f64::total_cmp);
            let mut s = 0.0;
            for d in doors {
                walls.push([c.a + e * s, c.a + e * (d - self.door / 2.0)]);
                s = d + self.door / 2.0;
            }
            walls.push([c.a + e * s, c.b]);
        }
        let (mut blocks, mut lands, mut start) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(f) = self.below {
            lands = f.landing();
            // With the rail round it.
            blocks.extend(f.open().into_iter().map(|q| (q, half + RAIL_WIDTH)));
        }
        if let Some(f) = self.up {
            start = f.start();
            blocks.extend(f.steps().into_iter().map(|q| (q, half)));
        }
        if !stairs {
            blocks.clear();
        }
        let on = |p: DVec2, quads: &[[DVec2; 4]]| quads.iter().any(|q| within(p, q));
        let free: Vec<bool> = (0..w * h)
            .map(|i| {
                let p = at(i);
                rooms::inside(self.inner, p)
                    && !near(p, self.inner, half)
                    && !(walls.iter()).any(|[a, b]| {
                        // Its end is flat: a jamb's corners are half a
                        // wall either side.
                        let n = (*b - *a).normalize_or_zero().perp() * (self.wall / 2.0);
                        [n, -n].iter().any(|n| off(p, *a + *n, *b + *n) < half)
                            || off(p, *a, *b) < half
                    })
                    // The landings lie open to their flights.
                    && (on(p, &lands)
                        || on(p, &start)
                        || !(blocks.iter())
                            .any(|(q, r)| within(p, q) || near(p, q, *r)))
            })
            .collect();

        let mut reached = vec![false; w * h];
        let mut next: Vec<usize> = if self.below.is_some() {
            (0..w * h)
                .filter(|&i| free[i] && on(at(i), &lands))
                .collect()
        } else {
            // The nearest floor to each entrance; none: the first room.
            let middle = [middle(&self.plan.rooms[0])];
            let from = match self.entrances {
                [] => &middle[..],
                e => e,
            };
            (from.iter())
                .filter_map(|e| {
                    (0..w * h)
                        .filter(|&i| free[i])
                        .min_by(|&i, &j| at(i).distance(*e).total_cmp(&at(j).distance(*e)))
                })
                .collect()
        };
        next.iter().for_each(|&i| reached[i] = true);
        while let Some(i) = next.pop() {
            let (x, y) = (i % w, i / w);
            let beside = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then_some(i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then_some(i + w),
            ];
            for j in beside.into_iter().flatten() {
                if free[j] && !reached[j] {
                    reached[j] = true;
                    next.push(j);
                }
            }
        }

        for (r, poly) in self.plan.rooms.iter().enumerate() {
            let (mut all, mut got) = (0, 0);
            for i in (0..w * h).filter(|&i| free[i] && rooms::inside(poly, at(i))) {
                all += 1;
                got += usize::from(reached[i]);
            }
            if 2 * got <= all {
                return Err(format!("room {r}"));
            }
        }
        if self.up.is_some() && !(0..w * h).any(|i| reached[i] && on(at(i), &start)) {
            return Err("the stairs up".into());
        }
        Ok(())
    }
}

fn middle(poly: &[DVec2]) -> DVec2 {
    poly.iter().copied().sum::<DVec2>() / poly.len() as f64
}
