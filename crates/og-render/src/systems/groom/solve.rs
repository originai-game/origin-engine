//! The guides' motion: Verlet steps at 120 Hz or finer with pinned roots,
//! then sweeps of length, shape, contact and self-contact constraints. The
//! same inputs give the same guides on every host; the solver never sees
//! the camera. Contacts are swept: a guide meets what crossed its nodes or
//! its edges within a substep, however thin or fast.

use super::grow::{GroomStyle, Root};
use super::strands::StrandCoat;
use glam::{DMat4, DVec3, IVec3, Vec3};
use og_core::capsule::Capsule;
use std::sync::Arc;

/// Constraint sweeps a substep; the last one only restores lengths.
const SWEEPS: usize = 6;

/// A coat rests once nothing about a step has changed for this many and no
/// node went further in any than this share of a strand's width: contacts
/// that push against each other never quite stop.
const REST_STEPS: u32 = 8;
const REST_SHARE: f32 = 0.02;

/// A coat: its guides, simulated by [`Groom::step`], and the strands
/// around them ([`Groom::coat`]).
#[derive(Clone, Debug)]
pub struct Groom {
    coat: Arc<StrandCoat>,
    roots: Vec<Root>,
    /// Rest edges in their guide's root frame, and as the scalp turns them.
    edges: Vec<Vec3>,
    rest: Vec<Vec3>,
    lengths: Vec<f32>,
    surface: Vec<Vec3>,
    guides: Vec<Vec3>,
    previous: Vec<Vec3>,
    stiffness: f32,
    drag: f32,
    separation: Option<Separation>,
    /// The contacts where the last step left them, in the scalp's space.
    capsules: Vec<Capsule>,
    /// The scalp's space in the world at the last step.
    frame: Option<DMat4>,
    last_dt: f32,
    /// What the last step was given, and how many it has lain still under it.
    given: Option<(f32, GroomForces)>,
    still: u32,
}

/// What moves a coat through one [`Groom::step`]: in the world where `frame`
/// places the scalp's space in it, else in the scalp's space.
#[derive(Clone, Debug, PartialEq)]
pub struct GroomForces {
    pub frame: Option<DMat4>,
    pub gravity: Vec3,
    pub wind: Vec3,
    pub capsules: Vec<Capsule>,
}

/// A contact's way through one substep, and the box around it.
struct Obstacle {
    start: Capsule,
    end: Capsule,
    /// How far it goes, and how far something may go past it from the front
    /// and still be nearer its front than its back.
    travel: f32,
    radius: f32,
    lo: Vec3,
    hi: Vec3,
}

impl Groom {
    pub(super) fn at_rest(
        coat: StrandCoat,
        roots: Vec<Root>,
        edges: Vec<Vec3>,
        surface: Vec<Vec3>,
        style: &GroomStyle,
    ) -> Result<Groom, String> {
        let nodes = roots.len() * (coat.segments as usize + 1);
        let mut groom = Groom {
            rest: edges.clone(),
            lengths: edges.iter().map(|e| e.length()).collect(),
            guides: vec![Vec3::ZERO; nodes],
            previous: vec![Vec3::ZERO; nodes],
            separation: (style.separation > 0.0)
                .then(|| Separation::new(nodes, coat.segments as usize + 1, style.separation)),
            coat: Arc::new(coat),
            roots,
            edges,
            surface,
            stiffness: style.stiffness,
            drag: style.drag,
            capsules: Vec::new(),
            frame: None,
            last_dt: 0.0,
            given: None,
            still: 0,
        };
        groom.reset(None)?;
        Ok(groom)
    }

    pub fn coat(&self) -> &Arc<StrandCoat> {
        &self.coat
    }

    /// The guides' points from root to tip, `segments + 1` a guide.
    pub fn guides(&self) -> &[Vec3] {
        &self.guides
    }

    /// The scalp's vertices as last given.
    pub fn surface(&self) -> &[Vec3] {
        &self.surface
    }

    pub fn capsules(&self) -> &[Capsule] {
        &self.capsules
    }

    /// Moves the scalp and turns the rest edges with it. Changes nothing
    /// where it refuses.
    fn bind(&mut self, surface: &[Vec3]) -> Result<(), String> {
        if surface.len() != self.surface.len() || !surface.iter().all(|p| p.is_finite()) {
            return Err(format!(
                "positions needs the scalp's {} vertices, all finite",
                self.surface.len()
            ));
        }
        let frames: Vec<_> = self.roots.iter().map(|r| r.frame(surface)).collect();
        if frames.iter().any(|f| f[2] == Vec3::ZERO) {
            return Err("a guide's root triangle has collapsed".into());
        }
        self.surface.copy_from_slice(surface);
        let segments = self.coat.segments as usize;
        for (i, (rest, e)) in self.rest.iter_mut().zip(&self.edges).enumerate() {
            let [x, y, z] = frames[i / segments];
            *rest = x * e.x + y * e.y + z * e.z;
        }
        Ok(())
    }

    /// Returns to the rest pose on `surface` (`None`: where it is), at rest.
    pub fn reset(&mut self, surface: Option<&[Vec3]>) -> Result<(), String> {
        let here = self.surface.clone();
        self.bind(surface.unwrap_or(&here))?;
        let segments = self.coat.segments as usize;
        for (g, root) in self.roots.iter().enumerate() {
            let guide = &mut self.guides[g * (segments + 1)..][..segments + 1];
            guide[0] = root.position(&self.surface);
            for j in 0..segments {
                guide[j + 1] = guide[j] + self.rest[g * segments + j];
            }
        }
        self.previous.copy_from_slice(&self.guides);
        self.last_dt = 0.0;
        self.given = None;
        self.still = 0;
        self.capsules.clear();
        self.frame = None;
        Ok(())
    }

    /// Moves what the coat remembers of the world by `d`: its zero moved.
    pub fn shift(&mut self, d: DVec3) {
        if let Some(frame) = &mut self.frame {
            frame.w_axis += d.extend(0.0);
        }
    }

    /// Goes on from where the guides and contacts were in the world: seen
    /// from the scalp's space at `frame`, they stay behind as it moves.
    fn carry(&mut self, frame: Option<DMat4>) {
        if let (Some(old), Some(new)) = (self.frame, frame)
            && old != new
        {
            let back = new.inverse() * old;
            let moved = |p: &mut Vec3| *p = back.transform_point3(p.as_dvec3()).as_vec3();
            self.guides.iter_mut().for_each(moved);
            self.previous.iter_mut().for_each(moved);
            for c in &mut self.capsules {
                moved(&mut c.a);
                moved(&mut c.b);
            }
        }
        self.frame = frame;
    }

    /// Advances the guides by `dt` seconds, on `surface` where it moved. A
    /// coat at rest stays exactly where it is until something changes, so
    /// nothing is solved, uploaded or expanded for it.
    pub fn step(
        &mut self,
        dt: f32,
        surface: Option<&[Vec3]>,
        forces: GroomForces,
    ) -> Result<(), String> {
        let given = Some((dt, forces.clone()));
        if self.given != given || surface.is_some_and(|s| s != self.surface) {
            self.still = 0;
        } else if self.still >= REST_STEPS {
            return Ok(());
        }
        let GroomForces {
            frame,
            mut gravity,
            mut wind,
            mut capsules,
        } = forces;
        if !(dt > 0.0 && dt <= 0.1) || !gravity.is_finite() || !wind.is_finite() {
            return Err("dt must lie in (0, 0.1], gravity and wind be finite".into());
        }
        if capsules.iter().any(|c| {
            !(c.a.is_finite() && c.b.is_finite())
                || [c.radius_a, c.radius_b]
                    .iter()
                    .any(|r| !(*r >= 0.0 && r.is_finite()))
        }) {
            return Err("a capsule needs finite ends and a radius of at least 0".into());
        }
        if let Some(frame) = frame {
            let inverse = frame.inverse();
            if !frame.is_finite() || !inverse.is_finite() {
                return Err("the entity's world matrix is not finite or has no size".into());
            }
            let scale = frame.to_scale_rotation_translation().0.abs().max_element() as f32;
            let vector = |v: Vec3| inverse.transform_vector3(v.as_dvec3()).as_vec3();
            let point = |p: Vec3| inverse.transform_point3(p.as_dvec3()).as_vec3();
            (gravity, wind) = (vector(gravity), vector(wind));
            for c in &mut capsules {
                *c = Capsule {
                    a: point(c.a),
                    b: point(c.b),
                    radius_a: c.radius_a / scale,
                    radius_b: c.radius_b / scale,
                };
            }
        }
        if let Some(surface) = surface {
            self.bind(surface)?;
        }
        self.given = given;
        self.carry(frame);
        let start = self.guides.clone();
        let before = std::mem::replace(&mut self.capsules, capsules);
        let before = if before.len() == self.capsules.len() {
            before
        } else {
            self.capsules.clone()
        };
        let steps = (dt * 120.0).ceil();
        let h = dt / steps;
        let damping = 1.0 / (1.0 + self.drag * h);
        let push = (gravity + wind * self.drag) * (h * h * damping);
        for tick in 0..steps as u32 {
            let keep = damping
                * if self.last_dt > 0.0 {
                    h / self.last_dt
                } else {
                    1.0
                };
            self.last_dt = h;
            let obstacles = self.obstacles(&before, tick as f32 / steps, (tick + 1) as f32 / steps);
            self.advance(keep, push, 1.0 / (steps - tick as f32));
            if let Some(s) = &mut self.separation {
                s.gather(&self.guides);
            }
            for sweep in 0..SWEEPS {
                let last = sweep + 1 == SWEEPS;
                // Alternate with length projection: a push along the strand
                // would otherwise be undone before it could part the locks.
                if !last && let Some(s) = &self.separation {
                    s.apply(&mut self.guides);
                }
                // Every other sweep, the last too, keeps the edges out as well.
                self.sweep(last, sweep % 2 == 1, &obstacles);
            }
        }
        let near = (REST_SHARE * self.coat.width).powi(2);
        let mut moves = self.guides.iter().zip(&start);
        let lies = moves.all(|(a, b)| a.distance_squared(*b) <= near);
        self.still = if lies { self.still + 1 } else { 0 };
        Ok(())
    }

    /// One Verlet step; the roots go `share` of the way to the scalp.
    fn advance(&mut self, keep: f32, push: Vec3, share: f32) {
        let stride = self.coat.segments as usize + 1;
        let guides = self.guides.chunks_exact_mut(stride);
        let previous = self.previous.chunks_exact_mut(stride);
        for ((guide, before), root) in guides.zip(previous).zip(&self.roots) {
            before[0] = guide[0];
            guide[0] = guide[0].lerp(root.position(&self.surface), share);
            for (p, q) in guide.iter_mut().zip(before).skip(1) {
                let now = *p;
                *p = now + (now - *q) * keep + push;
                *q = now;
            }
        }
    }

    /// The contacts from `t0` to `t1` of the way from `before` to where they
    /// are.
    fn obstacles(&self, before: &[Capsule], t0: f32, t1: f32) -> Vec<Obstacle> {
        let clearance = 0.5 * self.coat.width;
        before
            .iter()
            .zip(&self.capsules)
            .map(|(&a, &b)| {
                let (start, end) = (a.interpolate(b, t0), a.interpolate(b, t1));
                let reach = [start.radius_a, start.radius_b, end.radius_a, end.radius_b]
                    .into_iter()
                    .fold(0.0, f32::max)
                    + clearance;
                let far = |a: Vec3, b: Vec3, ra: f32, rb: f32| a.distance(b) + (ra - rb).abs();
                Obstacle {
                    start,
                    end,
                    travel: far(start.a, end.a, start.radius_a, end.radius_a).max(far(
                        start.b,
                        end.b,
                        start.radius_b,
                        end.radius_b,
                    )),
                    radius: end.radius_a.min(end.radius_b),
                    lo: start.a.min(start.b).min(end.a).min(end.b) - reach,
                    hi: start.a.max(start.b).max(end.a).max(end.b) + reach,
                }
            })
            .collect()
    }

    /// One pass from every root to its tip.
    fn sweep(&mut self, last: bool, edges: bool, obstacles: &[Obstacle]) {
        let segments = self.coat.segments as usize;
        let clearance = 0.5 * self.coat.width;
        let guides = self.guides.chunks_exact_mut(segments + 1);
        let previous = self.previous.chunks_exact_mut(segments + 1);
        let rest = self.rest.chunks_exact(segments);
        let lengths = self.lengths.chunks_exact(segments);
        for (((guide, before), rest), lengths) in guides.zip(previous).zip(rest).zip(lengths) {
            let mut from = before[0];
            for j in 1..=segments {
                let (a, b) = (guide[j - 1], guide[j]);
                let rest = rest[j - 1];
                // Groom attraction falls off toward the free end. The last
                // sweep propagates exact lengths outward from the pinned root.
                let bend = if last {
                    0.0
                } else {
                    self.stiffness * if j == 1 { 1.0 } else { 0.16 / j as f32 }
                };
                let edge = (b - a).lerp(rest, bend);
                let length = edge.length();
                let edge = if length > 0.0 {
                    edge * (lengths[j - 1] / length)
                } else {
                    rest
                };
                let alone = j == 1 || last;
                let shift = (a + edge - b) * if alone { 1.0 } else { 0.5 };
                if !alone {
                    guide[j - 1] = a - shift;
                }
                let start = before[j];
                // Final length cleanup moves only the child. Transport its
                // history too, or this one-sided correction pumps energy
                // into the free end of a long chain even in still air.
                if last {
                    before[j] += shift;
                }
                let mut ends = [guide[j - 1], b + shift];
                let mut reach = span([from, start], ends);
                for o in obstacles {
                    if reach[0].cmpgt(o.hi).any() || reach[1].cmplt(o.lo).any() {
                        continue;
                    }
                    clear(o, [from, start], &mut ends, alone, edges, clearance);
                    reach = span([from, start], ends);
                }
                [guide[j - 1], guide[j]] = ends;
                from = start;
            }
        }
    }
}

/// The box around an edge that went from `from` to `to`.
fn span(from: [Vec3; 2], to: [Vec3; 2]) -> [Vec3; 2] {
    [
        from[0].min(from[1]).min(to[0]).min(to[1]),
        from[0].max(from[1]).max(to[0]).max(to[1]),
    ]
}

/// Moves an edge that went from `from` to `to` in a substep out of what it
/// met on the way: its far end, and its near one too unless it is `held`.
/// Only what goes further than a contact's radius can pass through it, so
/// the rest looks at where it ends alone.
/// Without `edge` only its far end is looked at.
fn clear(
    o: &Obstacle,
    from: [Vec3; 2],
    to: &mut [Vec3; 2],
    held: bool,
    edge: bool,
    clearance: f32,
) {
    let travel = (to[0].distance_squared(from[0])).max(to[1].distance_squared(from[1]));
    let fast = o.travel + travel.sqrt() > o.radius;
    let swept = if fast {
        o.start.sweep(o.end, from[1], to[1], clearance)
    } else {
        None
    };
    if let Some((p, _)) = swept {
        to[1] = p;
    } else {
        let (gap, normal, _) = o.end.surface(to[1], clearance);
        if gap < 0.0 {
            to[1] -= normal * gap;
        } else if !fast && gap * gap > to[0].distance_squared(to[1]) {
            return;
        }
    }
    if !edge {
        return;
    }
    let inside = |to: [Vec3; 2]| o.end.sweep_edge(o.end, to, to, clearance);
    let mut hit = if fast {
        o.start.sweep_edge(o.end, from, *to, clearance)
    } else {
        None
    }
    .or_else(|| inside(*to));
    // A turned edge meets the capsule elsewhere along itself: look again.
    for _ in 0..3 {
        let Some((s, normal, depth)) = hit else {
            break;
        };
        if held {
            // Turn the edge about its near end, as far as it reaches. How
            // deep that end lies (a root on the scalp) no turn can change.
            let depth = depth + o.end.surface(to[0], clearance).0.min(0.0);
            if depth <= 1e-6 {
                break;
            }
            let length = to[0].distance(to[1]);
            let goal = to[0].lerp(to[1], s).dot(normal) + depth;
            for _ in 0..4 {
                let short = goal - to[0].lerp(to[1], s).dot(normal);
                if short < 1e-6 {
                    break;
                }
                let far = to[1] + normal * (short / s.max(0.25));
                to[1] = to[0] + (far - to[0]).normalize_or_zero() * length;
            }
        } else {
            let push = normal * (depth / ((1.0 - s) * (1.0 - s) + s * s));
            to[0] += push * (1.0 - s);
            to[1] += push * s;
        }
        hit = inside(*to);
    }
}

/// `p` moved out of the capsules it is in.
pub(super) fn outside(mut p: Vec3, capsules: &[Capsule], clearance: f32) -> Vec3 {
    for c in capsules {
        let (gap, normal, _) = c.surface(p, clearance);
        if gap < 0.0 {
            p -= normal * gap;
        }
    }
    p
}

/// Keeps the moving nodes of different guides `gap` apart. `gather` lists
/// the pairs within twice that once a substep, through a hashed grid;
/// `apply` then relaxes the list between the length sweeps, whose
/// corrections are smaller than the spare gap. Adjacent segments of the same
/// guide belong together; only different locks repel one another.
#[derive(Clone, Debug)]
struct Separation {
    stride: usize,
    gap: f32,
    /// The last node entered in each bucket, the one entered before each
    /// node, and each node's cell.
    head: Vec<u32>,
    next: Vec<u32>,
    cell: Vec<IVec3>,
    pairs: Vec<[u32; 2]>,
}

const NONE: u32 = u32::MAX;

impl Separation {
    fn new(nodes: usize, stride: usize, gap: f32) -> Self {
        Separation {
            stride,
            gap,
            head: vec![NONE; (2 * nodes).next_power_of_two()],
            next: vec![NONE; nodes],
            cell: vec![IVec3::ZERO; nodes],
            pairs: Vec::new(),
        }
    }

    fn bucket(&self, c: IVec3) -> usize {
        let h = c.x.wrapping_mul(73_856_093)
            ^ c.y.wrapping_mul(19_349_663)
            ^ c.z.wrapping_mul(83_492_791);
        let h = h as u32;
        (h ^ (h >> 15)) as usize & (self.head.len() - 1)
    }

    fn gather(&mut self, p: &[Vec3]) {
        let reach = 2.0 * self.gap;
        self.head.fill(NONE);
        self.pairs.clear();
        for base in (0..p.len()).step_by(self.stride) {
            // A guide's nodes enter the grid after all of them have looked.
            for i in base + 1..base + self.stride {
                let c = (p[i] / reach).floor().as_ivec3();
                self.cell[i] = c;
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            let near = c.wrapping_add(IVec3::new(x, y, z));
                            let mut j = self.head[self.bucket(near)];
                            while j != NONE {
                                if self.cell[j as usize] == near
                                    && p[i].distance_squared(p[j as usize]) < reach * reach
                                {
                                    self.pairs.push([i as u32, j]);
                                }
                                j = self.next[j as usize];
                            }
                        }
                    }
                }
            }
            for i in base + 1..base + self.stride {
                let bucket = self.bucket(self.cell[i]);
                self.next[i] = std::mem::replace(&mut self.head[bucket], i as u32);
            }
        }
    }

    fn apply(&self, p: &mut [Vec3]) {
        for &[i, j] in &self.pairs {
            let delta = p[i as usize] - p[j as usize];
            let square = delta.length_squared();
            if square >= self.gap * self.gap {
                continue;
            }
            let d = square.sqrt();
            let away = if d > 0.0 { delta / d } else { Vec3::Y };
            let push = away * (0.5 * (self.gap - d));
            p[i as usize] += push;
            p[j as usize] -= push;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scalp;
    use glam::DQuat;

    /// One guide hanging 0.4 m down from the origin in `segments` edges.
    fn lock(segments: u32, drag: f32) -> Groom {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        let style = GroomStyle {
            seed: 1,
            guides: 1,
            strands: 1,
            segments,
            length: 0.4,
            width: 0.001,
            clump: 0.0,
            curl: 0.0,
            turns: 0.0,
            comb: Vec3::ZERO,
            flow: vec![],
            lengths: vec![],
            density: vec![],
            roots: vec![Vec3::new(0.0, 0.0, 0.0)],
            edges: vec![Vec3::new(0.0, 0.0, 0.4 / segments as f32); segments as usize],
            stiffness: 0.0,
            drag,
            separation: 0.0,
        };
        Groom::new(&scalp, &style).unwrap()
    }

    fn forces(frame: Option<DMat4>, capsules: Vec<Capsule>) -> GroomForces {
        GroomForces {
            frame,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            wind: Vec3::ZERO,
            capsules,
        }
    }

    /// A finger along z, across the lock at height `y`.
    fn finger(x: f32, y: f32) -> Capsule {
        Capsule {
            a: Vec3::new(x, y, -0.2),
            b: Vec3::new(x, y, 0.2),
            radius_a: 0.005,
            radius_b: 0.005,
        }
    }

    /// The finger starts clear of the hair and is 12 times its own radius
    /// further a substep later, so it is never inside the hair at rest.
    #[test]
    fn a_finger_sweeping_through_a_lock_carries_it_along() {
        // Level with a node, and halfway between two.
        for y in [-0.3, -0.25] {
            let mut groom = lock(4, 5.0);
            let mut x = -0.09;
            groom
                .step(1.0 / 60.0, None, forces(None, vec![finger(x, y)]))
                .unwrap();
            for _ in 0..2 {
                x += 0.12;
                groom
                    .step(1.0 / 60.0, None, forces(None, vec![finger(x, y)]))
                    .unwrap();
            }
            let guide = groom.guides();
            let axis = Vec3::new(x, y, 0.0);
            for e in guide.windows(2) {
                let near = og_core::math::closest_on_segment(axis, e[0], e[1]);
                assert!(near.distance(axis) > 0.005, "y {y}: {guide:?}");
                // Where the lock is level with the finger, it is ahead of it.
                if (e[1].y..e[0].y).contains(&y) {
                    assert!(near.x > x, "y {y}: {guide:?}");
                }
            }
            assert!(guide[4].x > 0.02, "y {y}: {guide:?}");
        }
    }

    /// A root lies on the head it grows from: its hair hangs over the head,
    /// it does not stand on it.
    #[test]
    fn hair_lies_on_the_head_it_grows_from() {
        let mut groom = lock(8, 5.0);
        let head = Capsule {
            a: Vec3::new(-0.1, 0.0, 0.0),
            b: Vec3::new(-0.1, 0.0, 0.0),
            radius_a: 0.1,
            radius_b: 0.1,
        };
        for _ in 0..240 {
            let mut f = forces(None, vec![head]);
            f.gravity = Vec3::new(-9.81, -0.5, 0.0);
            groom.step(1.0 / 60.0, None, f).unwrap();
        }
        let off = groom.guides()[1].distance(head.a) - head.radius_a;
        // An edge of 5 cm that leaves the head along it ends 1.2 cm off it.
        assert!((0.0..0.014).contains(&off), "{off}");
    }

    /// A lock on a head that starts to move stays behind, and one on a head
    /// that keeps still or whose world's zero moves does not.
    #[test]
    fn a_lock_swings_with_the_head_it_hangs_from() {
        let tip = |path: &dyn Fn(u32) -> DMat4, shift: DVec3| {
            let mut groom = lock(8, 2.0);
            let far = DVec3::new(4096.0, 0.0, 0.0);
            for i in 0..12 {
                let zero = if i >= 6 { shift } else { DVec3::ZERO };
                if i == 6 {
                    groom.shift(shift);
                }
                let frame = DMat4::from_translation(far + zero) * path(i);
                groom
                    .step(1.0 / 60.0, None, forces(Some(frame), vec![]))
                    .unwrap();
            }
            groom.guides()[8]
        };
        let still = tip(&|_| DMat4::IDENTITY, DVec3::ZERO);
        assert!(still.x.abs() < 1e-5);
        let walk = |i: u32| DMat4::from_translation(DVec3::X * 0.02 * i as f64);
        let walking = tip(&walk, DVec3::ZERO);
        assert!(walking.x < -0.05, "{walking}");
        let shifted = tip(&walk, DVec3::new(-4096.0, 0.0, 2048.0));
        assert!(walking.distance(shifted) < 1e-4, "{walking} {shifted}");
        // The scalp looks along the hair: a turn about it moves nothing, a
        // nod leaves the tip where it was in the world.
        let nod = |i: u32| DMat4::from_quat(DQuat::from_rotation_z(0.05 * i as f64));
        let nodding = tip(&nod, DVec3::ZERO);
        assert!(nodding.x < -0.05, "{nodding}");
    }

    /// A lock that hangs still stops being solved; a breath of wind, a contact
    /// or a turn of the head moves it again at once.
    #[test]
    fn a_lock_at_rest_stays_until_something_changes() {
        let rested = || {
            let mut groom = lock(8, 5.0);
            let mut last = Vec::new();
            for _ in 0..1200 {
                last = groom.guides().to_vec();
                let ball = finger(0.3, -0.3);
                let frame = Some(DMat4::IDENTITY);
                groom
                    .step(1.0 / 60.0, None, forces(frame, vec![ball]))
                    .unwrap();
            }
            assert_eq!(groom.guides(), last, "still moving");
            groom
        };
        let changes: [&dyn Fn(&mut GroomForces); 3] = [
            &|f| f.wind = Vec3::X * 0.5,
            &|f| f.capsules = vec![finger(0.0, -0.3)],
            &|f| f.frame = Some(DMat4::from_rotation_z(0.1)),
        ];
        for change in changes {
            let mut groom = rested();
            let before = groom.guides().to_vec();
            let mut f = forces(Some(DMat4::IDENTITY), vec![finger(0.3, -0.3)]);
            change(&mut f);
            groom.step(1.0 / 60.0, None, f).unwrap();
            assert_ne!(groom.guides(), before);
        }
    }

    /// Gravity, wind and contacts given in the world pull a coat on a turned
    /// and scaled entity as they pull one on an entity that is not.
    #[test]
    fn forces_with_an_entity_are_in_the_world() {
        let run = |frame: DMat4, scale: f32| {
            let mut groom = lock(8, 5.0);
            let ball = Capsule {
                a: Vec3::new(0.06, -0.3, 0.0) * scale,
                b: Vec3::new(0.06, -0.3, 0.0) * scale,
                radius_a: 0.04 * scale,
                radius_b: 0.04 * scale,
            };
            for _ in 0..240 {
                let mut f = forces(Some(frame), vec![ball]);
                f.gravity *= scale;
                f.wind = Vec3::X * 0.5 * scale;
                groom.step(1.0 / 60.0, None, f).unwrap();
            }
            frame
                .transform_point3(groom.guides()[8].as_dvec3())
                .as_vec3()
                / scale
        };
        let plain = run(DMat4::IDENTITY, 1.0);
        let turned = run(
            DMat4::from_scale(DVec3::splat(2.0)) * DMat4::from_rotation_y(0.7),
            2.0,
        );
        assert!(plain.x.abs() > 1e-3, "{plain}");
        assert!(plain.distance(turned) < 2e-3, "{plain} {turned}");
    }
}
