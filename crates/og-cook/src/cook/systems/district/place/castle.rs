//! A castle (`use: "castle"`): a ring of towers with a curtain wall from each
//! to the next, a gatehouse in the middle of the wall at its front, flights
//! of steps up to the wall walk, and in the ward the keep and what else
//! stands there. [`plan`] decides where each lies, on the plane x and z with
//! the front to +z and the ward's middle at 0:
//!
//! - the ring is convex, so every wall is in sight of the towers at its ends
//!   and the walk goes round through them and over the gate;
//! - where the ward is too small, what else stands in it is left out, then
//!   the second flight; a castle has its keep, its well and a way up;
//! - the flights climb along the inner faces of two walls apart from one
//!   another, so the walk has two ways down;
//! - the keep stands behind the middle, its door to the gate; the others
//!   stand along the walls, their doors to the ward;
//! - a body passes between any two things in the ward ([`PASS`]), and the way
//!   in from the gate is clear.
use glam::DVec2;
use og_core::Rng;
use og_core::math::double;
use std::f64::consts::TAU;

/// The thickness of a curtain wall, its parapet with it, and how high its
/// walk lies over the ward.
pub(super) const WALL: f64 = 2.4;
pub(super) const WALK: f64 = 6.0;
/// A step up to the walk, how wide a flight is and the room before its first
/// step and by its last.
pub(super) const STEP: [f64; 2] = [0.2, 0.28];
pub(super) const FLIGHT: f64 = 1.4;
const LANDING: f64 = 1.5;
/// The gatehouse: its width along the wall and its depth, and how wide the
/// way through it is.
pub(super) const GATE: [f64; 2] = [10.0, 8.0];
pub(super) const WAY: f64 = 3.4;
/// Metres left between any two things in the ward.
const PASS: f64 = 1.8;
/// Metres kept clear before a door, and behind the gate.
const DOOR: f64 = 3.0;
const ENTRY: f64 = 8.0;
/// Layouts tried, a seed each, and places for a building in one.
const LAYOUTS: u32 = 64;
const PLACES: u32 = 128;
/// The least a wall turns at a tower, as the sine of the angle.
const TURN: f64 = 0.12;

/// What a castle is asked to be.
#[derive(Clone, Debug)]
pub(super) struct Asked {
    /// How many towers its ring has, the gatehouse aside.
    pub towers: usize,
    /// Metres across its ring along x and z, from tower to tower.
    pub ward: [f64; 2],
    /// The keep's width and depth, and those of what else stands in the ward.
    pub keep: [f64; 2],
    pub others: Vec<[f64; 2]>,
}

/// A rectangle on the plane: `size` along its own x and z, turned by `yaw`
/// about +y as an entity is, its front to its own +z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Block {
    pub at: DVec2,
    pub size: DVec2,
    pub yaw: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tower {
    pub at: DVec2,
    pub radius: f64,
}

/// Steps up to the walk along the inner face of wall `wall`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Flight {
    pub wall: usize,
    /// The middle of its first step's front edge, and its way up.
    pub foot: DVec2,
    pub way: DVec2,
}

/// A castle's plan.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    /// Counter-clockwise from above. Wall `i` runs from tower `i` to the
    /// next; the last one, back to the first, is the front with the gate.
    pub towers: Vec<Tower>,
    pub gate: Block,
    pub flights: Vec<Flight>,
    pub keep: Block,
    /// None: the ward has no room for it.
    pub others: Vec<Option<Block>>,
    pub well: DVec2,
}

/// The way `yaw` faces.
fn facing(yaw: f64) -> DVec2 {
    let (sin, cos) = double::sin_cos(yaw);
    DVec2::new(sin, cos)
}

/// The side of a wall running `way` that lies outside the ring.
pub(super) fn outwards(way: DVec2) -> DVec2 {
    DVec2::new(-way.y, way.x)
}

impl Block {
    /// The way its front faces, and its own +x.
    fn axes(&self) -> [DVec2; 2] {
        let z = facing(self.yaw);
        [DVec2::new(z.y, -z.x), z]
    }

    pub fn corners(&self) -> [DVec2; 4] {
        let [x, z] = self.axes();
        let (x, z) = (x * self.size.x / 2.0, z * self.size.y / 2.0);
        [-x - z, x - z, x + z, -x + z].map(|d| self.at + d)
    }

    /// It and `more` metres before its front.
    fn with_front(&self, more: f64) -> Block {
        Block {
            at: self.at + facing(self.yaw) * (more / 2.0),
            size: self.size + DVec2::Y * more,
            yaw: self.yaw,
        }
    }

    /// Metres from `p` to it; 0 inside.
    fn distance(&self, p: DVec2) -> f64 {
        let [x, z] = self.axes();
        let d = p - self.at;
        let out = DVec2::new(d.dot(x), d.dot(z)).abs() - self.size / 2.0;
        out.max(DVec2::ZERO).length()
    }

    /// Whether `gap` metres or more lie between the two.
    fn apart(&self, o: &Block, gap: f64) -> bool {
        let (p, q) = (self.corners(), o.corners());
        let most = |all: &[DVec2; 4], n: DVec2| {
            (all.iter().map(|c| c.dot(n))).fold(f64::NEG_INFINITY, f64::max)
        };
        ([self.axes(), o.axes()].as_flattened().iter())
            .flat_map(|n| [*n, -*n])
            .any(|n| most(&p, n) + gap <= -most(&q, -n))
    }
}

impl Plan {
    /// Wall `i`'s ends, at its towers' middles.
    pub fn wall(&self, i: usize) -> [DVec2; 2] {
        [i, (i + 1) % self.towers.len()].map(|k| self.towers[k].at)
    }

    /// The ground a flight takes, its landings with it.
    pub fn stands(f: &Flight) -> Block {
        let long = run() + 2.0 * LANDING;
        Block {
            at: f.foot + f.way * (long / 2.0 - LANDING),
            size: DVec2::new(FLIGHT, long),
            yaw: double::atan2(f.way.x, f.way.y),
        }
    }
}

/// How long a flight is on the plane.
pub(super) fn run() -> f64 {
    (WALK / STEP[0]).round() * STEP[1]
}

/// The castle `seed` draws: one that holds all that is asked, else the one
/// that holds most.
pub(super) fn plan(seed: u32, asked: &Asked) -> Result<Plan, String> {
    let mut nearest = (0, String::new());
    let held = |p: &Plan| p.others.iter().flatten().count();
    for (flights, whole) in [(2, true), (2, false), (1, false)] {
        let mut most: Option<Plan> = None;
        for n in 0..LAYOUTS {
            let mut rng = Rng::new(seed).fork(&format!("castle-{n}"));
            match lay_out(&mut rng, asked, flights, whole) {
                Ok(plan) if whole => return Ok(plan),
                Ok(plan) if most.as_ref().is_none_or(|m| held(m) < held(&plan)) => {
                    most = Some(plan);
                }
                Err(e) if e.0 >= nearest.0 => nearest = e,
                _ => {}
            }
        }
        if let Some(plan) = most {
            return Ok(plan);
        }
    }
    let [x, z] = asked.ward;
    Err(format!(
        "{} within {x} by {z} m and {} towers; give it a wider ward",
        nearest.1, asked.towers
    ))
}

/// The ring's towers, the front's second first.
fn ring(rng: &mut Rng, asked: &Asked) -> Vec<Tower> {
    let half = DVec2::from_array(asked.ward) / 2.0;
    // Room in the front for the gatehouse and a stretch of wall beside it.
    let front = DVec2::new(
        rng.range(12.0, 14.5).min(half.x),
        half.y * rng.range(0.9, 1.0),
    );
    let from = double::atan2(front.x / half.x, front.y / half.y);
    let n = asked.towers;
    let step = (TAU - 2.0 * from) / (n - 1) as f64;
    let mut at = vec![front];
    at.extend((1..n - 1).map(|i| {
        let way = facing(from + step * (i as f64 + rng.range(-0.18, 0.18)));
        // Between an ellipse and the rectangle about it.
        let fourth = |v: f64| v * v * v * v;
        let out = 1.0 / (fourth(way.x) + fourth(way.y)).sqrt().sqrt();
        way * out * rng.range(0.88, 1.0) * half
    }));
    at.push(DVec2::new(-front.x, front.y));
    (at.into_iter())
        .map(|at| Tower {
            at,
            radius: rng.range(3.2, 4.0),
        })
        .collect()
}

/// A layout with so many `flights`, all that is asked for in it if `whole`;
/// else how far it came and what found no place.
fn lay_out(
    rng: &mut Rng,
    asked: &Asked,
    flights: usize,
    whole: bool,
) -> Result<Plan, (usize, String)> {
    let towers = ring(rng, asked);
    let n = towers.len();
    let way = |i: usize| (towers[(i + 1) % n].at - towers[i].at).normalize();
    let long = |i: usize| towers[i].at.distance(towers[(i + 1) % n].at);
    // Counter-clockwise from above turns from x to -z.
    let turns = |i: usize| -way((i + n - 1) % n).perp_dot(way(i)) > TURN;
    if !(0..n).all(turns) {
        return Err((0, "its walls make no convex ring".into()));
    }
    let front = n - 1;
    let gate = Block {
        at: (towers[front].at + towers[0].at) / 2.0,
        size: DVec2::from_array(GATE),
        yaw: 0.0,
    };
    let beside = long(front) / 2.0 - GATE[0] / 2.0;
    if beside < towers[0].radius.max(towers[front].radius) + 1.0 {
        return Err((1, "the gatehouse finds no room in the front wall".into()));
    }

    // The least distance of `p` inwards from any wall's middle line.
    let within = |p: DVec2| {
        (0..n)
            .map(|i| (towers[i].at - p).dot(outwards(way(i))))
            .fold(f64::INFINITY, f64::min)
    };
    let mut taken = vec![
        gate,
        Block {
            at: gate.at - DVec2::Y * ((GATE[1] + ENTRY) / 2.0),
            size: DVec2::new(WAY + 1.0, ENTRY),
            yaw: 0.0,
        },
    ];

    // The walls a flight fits along; two as far apart round the ring as may be.
    let room = |i: usize| {
        let ends = towers[i].radius + towers[(i + 1) % n].radius + 1.0;
        long(i) - ends - run() - 2.0 * LANDING
    };
    let fit: Vec<usize> = (0..front).filter(|i| room(*i) >= 0.0).collect();
    let mut pairs: Vec<(usize, u32, [usize; 2])> = Vec::new();
    for (k, &a) in fit.iter().enumerate() {
        for &b in &fit[k + 1..] {
            let apart = (b - a).min(n - (b - a));
            pairs.push((apart, rng.next_u32(), [a, b]));
        }
    }
    let on = match flights {
        2 => pairs.into_iter().max().map(|(.., pair)| pair.to_vec()),
        _ => fit.first().map(|i| vec![*i]),
    };
    let on = on.ok_or((2, "no wall is long enough for the steps up".to_string()))?;
    let flights: Vec<Flight> = (on.into_iter())
        .map(|i| {
            let (e, out) = (way(i), outwards(way(i)));
            let first = towers[i].radius + 0.5 + LANDING + rng.range(0.0, 1.0) * room(i);
            let last = first + run();
            let on = towers[i].at - out * (WALL / 2.0 + FLIGHT / 2.0);
            let (foot, way) = match rng.integer(0, 1) {
                0 => (on + e * first, e),
                _ => (on + e * last, -e),
            };
            Flight { wall: i, foot, way }
        })
        .collect();
    taken.extend(flights.iter().map(Plan::stands));

    // Whether `b` stands clear in the ward, `back` metres off the walls.
    let clear = |b: &Block, taken: &[Block], back: f64| {
        let all = b.with_front(DOOR);
        b.corners()
            .iter()
            .all(|c| within(*c) >= WALL / 2.0 + back - 1e-6)
            && all.corners().iter().all(|c| within(*c) >= WALL / 2.0)
            && towers.iter().all(|t| all.distance(t.at) >= t.radius + PASS)
            && taken.iter().all(|t| all.apart(t, PASS))
    };
    let half = DVec2::from_array(asked.ward) / 2.0;
    let keep = (0..PLACES)
        .map(|_| Block {
            at: half * DVec2::new(rng.range(-0.35, 0.35), rng.range(-0.6, -0.05)),
            size: DVec2::from_array(asked.keep),
            yaw: rng.range(-0.3, 0.3),
        })
        .find(|b| clear(b, &taken, PASS))
        .ok_or((3, "the keep finds no place".to_string()))?;
    taken.push(keep.with_front(DOOR));
    let mut others = Vec::new();
    for size in &asked.others {
        let b = (0..PLACES)
            .map(|_| {
                let i = rng.integer(0, front as i64 - 1) as usize;
                let inwards = -outwards(way(i));
                let back = WALL / 2.0 + PASS + size[1] / 2.0;
                Block {
                    at: towers[i].at + way(i) * rng.range(0.0, long(i)) + inwards * back,
                    size: DVec2::from_array(*size),
                    yaw: double::atan2(inwards.x, inwards.y),
                }
            })
            .find(|b| clear(b, &taken, PASS));
        if whole && b.is_none() {
            let what = format!("a building of {} by {} m finds no place", size[0], size[1]);
            return Err((4 + others.len(), what));
        }
        taken.extend(b.map(|b| b.with_front(DOOR)));
        others.push(b);
    }
    let well = (0..PLACES)
        .map(|_| half * DVec2::new(rng.range(-0.6, 0.6), rng.range(-0.3, 0.7)))
        .find(|p| {
            let b = Block {
                at: *p,
                size: DVec2::splat(2.0),
                yaw: 0.0,
            };
            within(*p) >= WALL / 2.0 + PASS + 1.0
                && towers.iter().all(|t| b.distance(t.at) >= t.radius + PASS)
                && taken.iter().all(|t| b.apart(t, PASS))
        })
        .ok_or((4 + asked.others.len(), "the well finds no place".into()))?;
    Ok(Plan {
        towers,
        gate,
        flights,
        keep,
        others,
        well,
    })
}
