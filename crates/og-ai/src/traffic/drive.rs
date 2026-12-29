//! Driving: every car of a town a tick on. A car follows the one ahead
//! (the intelligent driver model), slows for bends, stops for what stands or
//! walks in its way, and waits at a junction until the way across is its
//! own: first come, first served, and never into one it could not leave.
//!
//! A [`Car`] is all a car's state, and a step reads nothing else but the
//! lanes and what is in the way, so a world that keeps its cars keeps its
//! traffic. Cars are stepped in the order given, by basic arithmetic and
//! square roots.

use super::network::{Along, Network};
use og_core::glam::{Vec2, Vec3};
use og_core::hash::StableHasher;

/// No lane.
pub const NONE: u32 = u32::MAX;
/// How a car gathers speed and how it likes to brake, m/s².
const GATHER: f32 = 1.8;
const BRAKE: f32 = 2.5;
/// The hardest it brakes.
const HARDEST: f32 = 8.0;
/// Seconds it keeps behind the car ahead, and metres when both stand.
const HEADWAY: f32 = 1.3;
const STAND: f32 = 2.0;
/// How far short of a junction it stops.
const LINE: f32 = 0.6;
/// It asks for its way this far before it would have to brake for it.
const ASK: f32 = 6.0;
/// Ticks it waits for room in one street before it takes another.
const PATIENCE: u32 = 480;
/// Cars on two ways out of one lane are in each other's way this far.
const FORK: f32 = 7.0;
/// Air it keeps beside what it passes, and how far ahead in time it
/// expects what walks to have got.
const BESIDE: f32 = 0.35;
const FORESEE: f32 = 1.2;

/// Why a car is not at its speed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Doing {
    #[default]
    Driving = 0,
    /// Behind another car.
    Following = 1,
    /// Before a junction, for the others.
    Yielding = 2,
    /// Something is in its way.
    Blocked = 3,
    /// It is where it was sent.
    Arrived = 4,
}

/// One car: what it is, where it is going and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub seed: u64,
    pub length: f32,
    pub width: f32,
    /// Its speed as a share of the street's.
    pub pace: f32,
    /// Where it was sent: a lane and how far along; else it wanders.
    pub goal: Option<(u32, f32)>,
    /// The lane its middle is on, the one before and the one after
    /// ([`NONE`]: not chosen).
    pub lane: u32,
    pub last: u32,
    pub next: u32,
    /// How far along its lane its middle is.
    pub at: f32,
    pub speed: f32,
    /// What it gathers this tick, m/s² (below 0 it brakes).
    pub gather: f32,
    /// The way across the junction ahead, or under it, is its own.
    pub go: bool,
    /// Ticks it has asked for it (0: it does not).
    pub waited: u32,
    /// How many ways it has chosen.
    pub chosen: u32,
    pub doing: Doing,
}

/// Something in the street that is no car of the traffic: a person, a
/// player's car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// A number from 0 to 1 of a car's seed and `n`.
fn unit(seed: u64, n: u32) -> f32 {
    let mut h = StableHasher::new();
    h.write_u64(seed);
    h.write_u32(n);
    og_core::hash::unit24_of64(h.finish())
}

impl Network {
    fn across(&self, lane: u32) -> bool {
        matches!(self.lanes[lane as usize].along, Along::Junction { .. })
    }

    /// The street lane nearest `p`, going `way` where that says something,
    /// and how far along it.
    pub fn place(&self, p: Vec3, way: Vec3) -> Option<(u32, f32)> {
        (0..self.lanes.len() as u32)
            .filter(|&l| !self.across(l))
            .map(|l| {
                let line = &self.lanes[l as usize].line;
                let (at, off) = line.nearest(p);
                let (on, along) = line.sample(at);
                // Against the traffic counts as a street away, another deck
                // as a town.
                let wrong = if flat(along).dot(flat(way)) < 0.0 {
                    20.0
                } else {
                    0.0
                };
                (
                    l,
                    at,
                    off + wrong + 10.0 * ((on.y - p.y).abs() - 2.0).max(0.0),
                )
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(l, at, _)| (l, at))
    }

    /// How far it is from the end of each lane to the start of `goal`:
    /// infinite where no way leads there.
    pub fn towards(&self, goal: u32) -> Vec<f32> {
        let mut left = vec![f32::INFINITY; self.lanes.len()];
        let mut before: Vec<Vec<u32>> = vec![Vec::new(); self.lanes.len()];
        for (i, l) in self.lanes.iter().enumerate() {
            for &n in &l.next {
                before[n as usize].push(i as u32);
            }
        }
        // Bellman's rule from a queue: a town has few lanes.
        let mut queue = std::collections::VecDeque::new();
        for &b in &before[goal as usize] {
            left[b as usize] = 0.0;
            queue.push_back(b);
        }
        while let Some(l) = queue.pop_front() {
            let far = left[l as usize] + self.lanes[l as usize].line.length();
            for &b in &before[l as usize] {
                if far < left[b as usize] - 1e-3 {
                    left[b as usize] = far;
                    queue.push_back(b);
                }
            }
        }
        left
    }

    /// Where a point `s` metres from the start of the car's lane is, over
    /// the lanes before and after it: its place and way.
    pub fn along(&self, car: &Car, s: f32) -> (Vec3, Vec3) {
        let line = |l: u32| &self.lanes[l as usize].line;
        if s < 0.0 && car.last != NONE {
            let before = line(car.last);
            return before.sample((before.length() + s).max(0.0));
        }
        let (mut s, mut lane) = (s, car.lane);
        let mut next = car.next;
        for _ in 0..3 {
            let long = line(lane).length();
            if s <= long || next == NONE {
                break;
            }
            s -= long;
            lane = next;
            next = if self.across(lane) {
                self.lanes[lane as usize].next[0]
            } else {
                NONE
            };
        }
        line(lane).sample(s)
    }

    /// The car's own ways ahead: each lane, and how far from the car's
    /// middle it starts.
    fn ahead(&self, car: &Car) -> [(u32, f32); 3] {
        let mut out = [(NONE, 0.0); 3];
        out[0] = (car.lane, -car.at);
        let mut start = self.lanes[car.lane as usize].line.length() - car.at;
        let mut next = car.next;
        for o in &mut out[1..] {
            if next == NONE {
                break;
            }
            *o = (next, start);
            start += self.lanes[next as usize].line.length();
            next = if self.across(next) {
                self.lanes[next as usize].next[0]
            } else {
                NONE
            };
        }
        out
    }
}

/// The way `car` takes out of its lane.
fn choose(net: &Network, car: &Car, towards: &mut impl FnMut(u32) -> std::sync::Arc<[f32]>) -> u32 {
    let ways = &net.lanes[car.lane as usize].next;
    if let Some((goal, _)) = car.goal {
        let left = towards(goal);
        let far = |w: u32| left[w as usize] + net.lanes[w as usize].line.length();
        let best = ways
            .iter()
            .copied()
            .min_by(|a, b| far(*a).total_cmp(&far(*b)));
        if let Some(w) = best.filter(|w| far(*w).is_finite()) {
            return w;
        }
    }
    // Straight on twice as likely as a full turn.
    let weight = |w: u32| 2.0 - net.lanes[w as usize].turn.min(1.0);
    let all: f32 = ways.iter().map(|&w| weight(w)).sum();
    let mut left = unit(car.seed, car.chosen) * all;
    for &w in ways {
        left -= weight(w);
        if left < 0.0 {
            return w;
        }
    }
    ways.last().copied().unwrap_or(NONE)
}

/// What is on the road, as a car looks for it.
struct Scene<'a> {
    net: &'a Network,
    /// Per lane, the cars on it: how far along, and which.
    on: Vec<Vec<(f32, u32)>>,
    /// The obstacles by the square they stand in.
    squares: Vec<((i32, i32), u32)>,
    obstacles: &'a [Obstacle],
}

const SQUARE: f32 = 24.0;

fn square(p: Vec2) -> (i32, i32) {
    ((p.x / SQUARE).floor() as i32, (p.y / SQUARE).floor() as i32)
}

impl Scene<'_> {
    /// The gap to the nearest car ahead and that car.
    fn leader(&self, cars: &[Car], me: usize) -> Option<(f32, u32)> {
        let car = &cars[me];
        let mut best: Option<(f32, u32)> = None;
        let mut near = |gap: f32, who: u32| {
            if best.is_none_or(|b| gap < b.0) {
                best = Some((gap, who));
            }
        };
        let nose = car.length / 2.0;
        for (lane, start) in self.net.ahead(car) {
            if lane == NONE || start > 80.0 {
                break;
            }
            for &(at, who) in &self.on[lane as usize] {
                if who as usize != me && start + at > 0.0 {
                    near(start + at - cars[who as usize].length / 2.0 - nose, who);
                }
            }
            // Out of one lane the ways lie on each other at first.
            if self.net.across(lane) {
                let from = self.net.lanes[lane as usize].from;
                for &way in &self.net.lanes[from as usize].next {
                    for &(at, who) in &self.on[way as usize] {
                        let rear = at - cars[who as usize].length / 2.0;
                        if way != lane && who as usize != me && rear < FORK && start + at > 0.0 {
                            near(start + rear - nose, who);
                        }
                    }
                }
            }
        }
        best
    }

    /// The gap to the nearest thing in the car's way within `reach`, and
    /// how fast that goes the car's way.
    fn blocked(&self, car: &Car, reach: f32) -> Option<(f32, f32)> {
        let nose = car.length / 2.0;
        let (middle, _) = self.net.along(car, car.at);
        let (lo, hi) = (
            square(flat(middle) - Vec2::splat(reach)),
            square(flat(middle) + Vec2::splat(reach)),
        );
        let mut near: Vec<&Obstacle> = Vec::new();
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                let first = self.squares.partition_point(|s| s.0 < (x, y));
                near.extend(
                    (self.squares[first..].iter())
                        .take_while(|s| s.0 == (x, y))
                        .map(|s| &self.obstacles[s.1 as usize]),
                );
            }
        }
        let near: Vec<&Obstacle> = (near.into_iter())
            .filter(|o| {
                let d = o.position - middle;
                d.y.abs() < 2.5 && flat(d).length() < reach + o.radius
            })
            .collect();
        if near.is_empty() {
            return None;
        }
        // Along the car's path in steps of its own half width.
        let step = 0.8;
        let mut s = nose;
        while s < reach {
            let (p, way) = self.net.along(car, car.at + s);
            let (p, way) = (flat(p), flat(way).normalize_or_zero());
            let mut met: Option<f32> = None;
            for o in &near {
                let beside = car.width / 2.0 + BESIDE + o.radius;
                let velocity = flat(o.velocity);
                let gone = velocity * FORESEE;
                let d = flat(o.position) - p;
                // Where it is and where it walks to, a capsule.
                let t = (-d.dot(gone) / gone.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let d = d + gone * t;
                if d.dot(way).abs() < step / 2.0 + o.radius
                    && (d - way * d.dot(way)).length() < beside
                {
                    let v = velocity.dot(way);
                    met = Some(met.map_or(v, |m| m.min(v)));
                }
            }
            if let Some(v) = met {
                return Some((s - nose - step / 2.0, v.max(0.0)));
            }
            s += step;
        }
        None
    }
}

/// How hard a car at `v` that would drive `free` gathers behind something
/// `gap` metres ahead going `other`: the intelligent driver model.
fn follow(v: f32, free: f32, gap: f32, other: f32, stand: f32) -> f32 {
    let open = {
        let r = v / free.max(0.1);
        1.0 - r * r * r * r
    };
    if gap.is_infinite() {
        return GATHER * open;
    }
    let want = stand + (v * HEADWAY + v * (v - other) / (2.0 * (GATHER * BRAKE).sqrt())).max(0.0);
    let near = want / gap.max(0.05);
    GATHER * (open - near * near)
}

/// Every car a tick of `dt` seconds on, in the order given. `towards` answers
/// [`Network::towards`] for a lane; `held` says which cars something else
/// moves (their `at` and `speed` are what it made of the last tick): they
/// decide but do not move here.
pub fn step(
    net: &Network,
    cars: &mut [Car],
    obstacles: &[Obstacle],
    held: impl Fn(usize) -> bool,
    mut towards: impl FnMut(u32) -> std::sync::Arc<[f32]>,
    dt: f32,
) {
    // Onto the next lane, and the way out of it chosen.
    for car in cars.iter_mut() {
        while car.next != NONE && car.at >= net.lanes[car.lane as usize].line.length() {
            car.at -= net.lanes[car.lane as usize].line.length();
            car.last = car.lane;
            car.lane = car.next;
            car.next = NONE;
        }
        // Off the junction, tail and all, it is the next one's.
        if car.go && !net.across(car.lane) && car.last != NONE && car.at > car.length / 2.0 {
            (car.go, car.last) = (false, NONE);
        }
        if car.next == NONE {
            car.next = if net.across(car.lane) {
                net.lanes[car.lane as usize].next[0]
            } else {
                let way = choose(net, car, &mut towards);
                car.chosen += 1;
                way
            };
        }
    }

    let mut on: Vec<Vec<(f32, u32)>> = vec![Vec::new(); net.lanes.len()];
    for (i, car) in cars.iter().enumerate() {
        on[car.lane as usize].push((car.at, i as u32));
    }
    let mut squares: Vec<((i32, i32), u32)> = (0..)
        .zip(obstacles)
        .map(|(i, o)| (square(flat(o.position)), i))
        .collect();
    squares.sort_unstable();
    let scene = Scene {
        net,
        on,
        squares,
        obstacles,
    };

    // Whose the junctions are.
    let ends = |car: &Car| net.lanes[car.lane as usize].line.length() - car.at - car.length / 2.0;
    let arrives = |car: &Car| {
        (car.goal.filter(|g| g.0 == car.lane && g.1 >= car.at - 1.0)).map(|g| g.1 - car.at)
    };
    // The way each car has or is still on.
    let way = |car: &Car| match (net.across(car.lane), car.last) {
        (true, _) => car.lane,
        (false, last) if last != NONE => last,
        _ => car.next,
    };
    let mut held_ways: Vec<u32> = cars.iter().filter(|c| c.go).map(way).collect();
    let mut asking: Vec<usize> = Vec::new();
    for (i, car) in cars.iter_mut().enumerate() {
        let before = !net.across(car.lane) && car.next != NONE;
        let brake = car.speed * car.speed / (2.0 * BRAKE) + ASK;
        if before && car.last == NONE && !car.go && arrives(car).is_none() && ends(car) < brake {
            car.waited += 1;
            asking.push(i);
        } else {
            car.waited = 0;
        }
    }
    asking.sort_by_key(|&i| (std::cmp::Reverse(cars[i].waited), i));
    let mut waiting: Vec<u32> = Vec::new();
    for i in asking {
        let (mine, exit) = (cars[i].next, net.lanes[cars[i].next as usize].next[0]);
        let cross = &net.lanes[mine as usize].conflicts;
        // Not behind another that is still before the junction.
        let first = !(scene.on[cars[i].lane as usize].iter())
            .any(|&(at, who)| at > cars[i].at && who as usize != i && !cars[who as usize].go);
        // Room for the car beyond it, past those already on their way.
        let coming: f32 = (cars.iter().filter(|c| c.go))
            .filter(|c| net.lanes[way(c) as usize].next[0] == exit)
            .map(|c| c.length + STAND)
            .sum();
        let room = (scene.on[exit as usize].iter())
            .filter(|(_, who)| cars[*who as usize].speed < 2.0)
            .map(|&(at, who)| at - cars[who as usize].length / 2.0)
            .fold(f32::INFINITY, f32::min);
        let fits = room > coming + cars[i].length + STAND;
        if first && !fits && cars[i].goal.is_none() && cars[i].waited > PATIENCE {
            // Another way, chosen as the next tick starts.
            (cars[i].next, cars[i].waited) = (NONE, 0);
        }
        if !first || !fits {
            continue;
        }
        if held_ways.iter().chain(&waiting).any(|w| cross.contains(w)) {
            // Those that came later do not cut in before it.
            waiting.push(mine);
            continue;
        }
        cars[i].go = true;
        cars[i].waited = 0;
        held_ways.push(mine);
    }

    // How each gathers or brakes, from where all of them stood.
    let was: Vec<Car> = cars.to_vec();
    for (i, car) in cars.iter_mut().enumerate() {
        let v = car.speed;
        let reach = v * v / (2.0 * BRAKE) + v * HEADWAY + 6.0;
        // Its speed here, and what the bends ahead leave of it.
        let mut free = f32::INFINITY;
        for (lane, start) in net.ahead(car) {
            if lane == NONE || start > reach {
                break;
            }
            let l = &net.lanes[lane as usize];
            for (s, speed) in l.line.at.iter().zip(&l.speed) {
                let far = start + s;
                if far > -4.0 && far < reach {
                    free = free.min((speed * speed + 2.0 * BRAKE * 0.6 * far.max(0.0)).sqrt());
                }
            }
            if start <= 0.0 {
                free = free.min(l.speed[0].max(l.speed[l.speed.len() - 1]));
            }
        }
        let free = free * car.pace;
        let mut doing = Doing::Driving;
        let mut gather = follow(v, free, f32::INFINITY, 0.0, STAND);
        let mut least = f32::INFINITY;
        let mut heed = |gap: f32, other: f32, stand: f32, why: Doing| {
            let a = follow(v, free, gap, other, stand);
            if a < gather {
                gather = a;
                // Held back, or standing behind it with no room to go.
                if a < 0.3 * GATHER || v < 1.0 && gap < stand + 1.5 {
                    doing = why;
                }
            }
            least = least.min((gap - 0.3).max(0.0) + other * dt);
        };
        if let Some((gap, who)) = scene.leader(&was, i) {
            heed(gap, was[who as usize].speed, STAND, Doing::Following);
        }
        if !car.go && !net.across(car.lane) && car.last == NONE {
            heed(ends(car), 0.0, LINE, Doing::Yielding);
        }
        if let Some(left) = arrives(car) {
            heed(left.max(0.0), 0.0, 0.2, Doing::Driving);
        }
        if let Some((gap, other)) = scene.blocked(car, reach + car.length / 2.0) {
            heed(gap, other, STAND, Doing::Blocked);
        }
        if arrives(car).is_some_and(|left| left < 0.8) {
            (gather, doing) = (gather.min(0.0), Doing::Arrived);
        }
        car.gather = gather.clamp(-HARDEST, GATHER);
        car.doing = doing;
        if held(i) {
            continue;
        }
        let speed = (v + car.gather * dt).max(0.0);
        let mut far = (v + speed) / 2.0 * dt;
        if far > least {
            far = least;
        }
        car.speed = if far <= 0.0 { 0.0 } else { speed };
        car.at += far;
    }
}

/// `count` places for cars to start, spread over the streets by `seed`, no
/// two nearer than `apart`: the lane and how far along. Fewer when the
/// streets are full.
pub fn starts(net: &Network, count: usize, seed: u64, apart: f32) -> Vec<(u32, f32)> {
    let mut places: Vec<(u32, f32)> = Vec::new();
    for (l, lane) in (0..).zip(&net.lanes) {
        let n = (lane.line.length() / apart.max(1.0)).floor() as u32;
        if !net.across(l) {
            let each = lane.line.length() / n.max(1) as f32;
            places.extend((0..n).map(|i| (l, (i as f32 + 0.5) * each)));
        }
    }
    let mut order: Vec<(f32, usize)> = (0..places.len())
        .map(|i| (unit(seed, i as u32), i))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    order.iter().take(count).map(|(_, i)| places[*i]).collect()
}

#[cfg(test)]
mod tests {
    use super::super::network::Street;
    use super::*;
    use std::sync::Arc;

    const DT: f32 = 1.0 / 60.0;

    /// Blocks of 80 by 60 m, `n` streets each way.
    fn town(n: i32) -> Network {
        let street = |a: [f32; 3], b: [f32; 3]| Street {
            points: vec![Vec3::from_array(a), Vec3::from_array(b)],
            width: 7.0,
            speed: 11.0,
        };
        let (w, d) = (80.0 * (n - 1) as f32, 60.0 * (n - 1) as f32);
        let mut all: Vec<Street> = (0..n)
            .map(|i| street([0.0, 0.0, 60.0 * i as f32], [w, 0.0, 60.0 * i as f32]))
            .collect();
        all.extend((0..n).map(|i| street([80.0 * i as f32, 0.0, 0.0], [80.0 * i as f32, 0.0, d])));
        Network::new(&all, false)
    }

    fn car(seed: u64, (lane, at): (u32, f32)) -> Car {
        Car {
            seed,
            length: 4.4,
            width: 1.8,
            pace: 0.9 + 0.2 * unit(seed, 99),
            goal: None,
            lane,
            last: NONE,
            next: NONE,
            at,
            speed: 0.0,
            gather: 0.0,
            go: false,
            waited: 0,
            chosen: 0,
            doing: Doing::Driving,
        }
    }

    fn cars(net: &Network, n: usize) -> Vec<Car> {
        let at = starts(net, n, 7, 9.0);
        assert_eq!(at.len(), n);
        (0..).zip(at).map(|(i, p)| car(i, p)).collect()
    }

    fn run(net: &Network, cars: &mut [Car], obstacles: &[Obstacle], ticks: u32) {
        for _ in 0..ticks {
            step(
                net,
                cars,
                obstacles,
                |_| false,
                |g| Arc::from(net.towards(g)),
                DT,
            );
        }
    }

    /// Where a car's nose, middle and tail are.
    fn body(net: &Network, c: &Car) -> [Vec2; 3] {
        [1.3, 0.0, -1.3].map(|s| flat(net.along(c, c.at + s).0))
    }

    /// The nearest two cars come, by discs of a car's width along each.
    fn nearest(net: &Network, cars: &[Car]) -> f32 {
        let all: Vec<_> = cars.iter().map(|c| body(net, c)).collect();
        let mut least = f32::INFINITY;
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                for (p, q) in a.iter().flat_map(|p| b.iter().map(move |q| (p, q))) {
                    least = least.min(p.distance(*q));
                }
            }
        }
        least
    }

    #[test]
    fn a_busy_town_flows_and_no_two_cars_touch() {
        let net = town(4);
        let mut all = cars(&net, 50);
        let mut gone = [0.0f32; 50];
        let mut least = f32::INFINITY;
        for t in 0..60 * 240 {
            run(&net, &mut all, &[], 1);
            for (g, c) in gone.iter_mut().zip(&all) {
                *g += c.speed * DT;
            }
            if t % 5 == 0 {
                least = least.min(nearest(&net, &all));
            }
        }
        // Discs 1.8 m wide.
        assert!(least > 1.8, "two cars came within {least} m");
        let slow = gone.iter().fold(f32::INFINITY, |a, b| a.min(*b));
        assert!(slow > 400.0, "a car went only {slow} m in four minutes");
    }

    #[test]
    fn a_town_taken_up_again_goes_on_the_same() {
        let net = town(3);
        let mut a = cars(&net, 30);
        run(&net, &mut a, &[], 2000);
        let mut b = a.clone();
        run(&net, &mut a, &[], 2000);
        run(&net, &mut b, &[], 2000);
        assert_eq!(a, b);
    }

    #[test]
    fn a_car_stops_for_someone_crossing_and_goes_on_after() {
        let net = town(2);
        let mut one = [car(1, (0, 5.0))];
        let (at, way) = net.lanes[0].line.sample(45.0);
        let side = Vec3::new(-way.z, 0.0, way.x);
        let person = Obstacle {
            position: at,
            velocity: Vec3::ZERO,
            radius: 0.35,
        };
        run(&net, &mut one, &[person], 900);
        let gap = 45.0 - one[0].at - 2.2 - 0.35;
        assert_eq!(
            (one[0].doing, one[0].speed < 0.05),
            (Doing::Blocked, true),
            "{one:?}"
        );
        assert!((0.8..3.5).contains(&gap), "it stopped {gap} m short");
        // On the pavement, walking along the street, it lets the car by; from
        // there into the street it does not.
        let beside = Obstacle {
            position: at + side * 3.0,
            velocity: way * 1.4,
            ..person
        };
        let mut by = one;
        run(&net, &mut by, &[beside], 120);
        assert!(by[0].speed > 1.0, "{by:?}");
        let into = Obstacle {
            velocity: side * -1.4,
            ..beside
        };
        run(&net, &mut one, &[into], 120);
        assert!(one[0].speed < 0.05, "{one:?}");
    }

    #[test]
    fn a_car_sent_somewhere_gets_there_and_stops() {
        let net = town(4);
        let mut one = [car(3, (0, 5.0))];
        let goal = net.place(Vec3::new(238.0, 0.0, 150.0), Vec3::ZERO).unwrap();
        one[0].goal = Some(goal);
        run(&net, &mut one, &[], 60 * 120);
        assert_eq!(one[0].doing, Doing::Arrived, "{one:?} {goal:?}");
        assert!(
            one[0].lane == goal.0 && (one[0].at - goal.1).abs() < 1.0,
            "{one:?} {goal:?}"
        );
    }
}
