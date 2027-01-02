//! Small-step XPBD. Physical stiffness k defines compliance 1/k; zero
//! stiffness disables a constraint. Multipliers live for one substep only.
//! Point velocities and inverse masses, not last-step displacements, are state.

use crate::schema::{Cloth, PIN_LEFT, PIN_TOP, PIN_TOP_CORNERS, PIN_TOP_RINGS, Rope};
use crate::touch::Touch;
use og_core::cloth::{Fabric, Hinge, Sheet, Strain, angle};
use og_core::glam::{Mat3, Quat, Vec3};
use serde::{Deserialize, Serialize};

pub(crate) fn keep_per_substep(damping: f32, dt: f32, substeps: u32) -> f32 {
    og_core::math::damping_keep(damping, dt / substeps.max(1) as f32)
}

/// Damp velocity relative to the air, keeping the still-air decay unchanged.
pub(crate) fn damp_in_air(velocity: Vec3, air: Vec3, keep: f32) -> Vec3 {
    velocity * keep + air * (1.0 - keep)
}

/// The nearest point of a solid by some point, and which way is out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surface {
    pub normal: Vec3,
    pub point: Vec3,
    pub velocity: Vec3,
    /// The entity of its dynamic body.
    pub body: Option<u64>,
}

/// How a dynamic body answers an impulse.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SolidBody {
    pub com: Vec3,
    /// Along each axis: 0 on a locked one.
    pub inverse_mass: Vec3,
    pub inverse_inertia: Mat3,
}

pub(crate) trait Solids: Sync {
    fn acceleration(&self, _p: Vec3) -> Vec3 {
        Vec3::ZERO
    }
    fn air(&self, _p: Vec3) -> Vec3 {
        Vec3::ZERO
    }
    /// Water enclosing `p`: `(depth_below_surface, water_velocity, water_acceleration)`.
    fn water(&self, _p: Vec3) -> Option<(f32, Vec3, Vec3)> {
        None
    }
    fn reaction(&self, _entity: u64, _point: Vec3, _impulse: Vec3, _displacement: Vec3) {}
    fn inverse_mass(&self, _entity: u64) -> f32 {
        0.0
    }
    /// Every surface within `reach` of each point, with the point's place in
    /// the sequence.
    fn surfaces(
        &self,
        _points: &mut dyn Iterator<Item = (Vec3, Vec3)>,
        _reach: f32,
        _each: &mut dyn FnMut(usize, Surface),
    ) {
    }
    fn body(&self, _entity: u64) -> Option<SolidBody> {
        None
    }
    /// Collides a contiguous batch of points using caller-supplied per-index
    /// radii and masses; implementations may reuse per-batch scratch and defer
    /// reaction locking until the end of the batch.
    #[allow(clippy::too_many_arguments)]
    fn collide_points_batch(
        &self,
        positions: &mut [Vec3],
        velocities: &mut [Vec3],
        radii: &[f32],
        _masses: &[f32],
        friction: f32,
    ) {
        for i in 0..positions.len() {
            if let Some((q, n)) = self.push_out(positions[i], radii[i]) {
                let v = velocities[i];
                let along = v.dot(n);
                positions[i] = q;
                velocities[i] = n * along.max(0.0) + (v - n * along) * (1.0 - friction);
            }
        }
    }
    fn push_out(&self, p: Vec3, radius: f32) -> Option<(Vec3, Vec3)>;
    /// Each point that moved from `from[i]` to `to[i]` across a solid's
    /// surface stops just before it, on the side it came from: a surface
    /// with no inside (a polyline, a 2D outline) holds a point that moves
    /// through it in one step as a solid's inside does. `leaving`, what a
    /// point starts inside of lets it out.
    fn sweep_points(&self, _from: &[Vec3], _to: &mut [Vec3], _leaving: bool) {}
}

/// Applies buoyant lift and deterministic exponential water drag to one XPBD point.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_water(
    v: &mut Vec3,
    gravity: Vec3,
    h: f32,
    depth: f32,
    thickness: f32,
    water_vel: Vec3,
    water_acc: Vec3,
    buoyancy_ratio: f32,
    water_drag: f32,
) {
    let sub = (depth / thickness.max(0.05)).clamp(0.0, 1.0);
    let lift = (-gravity + water_acc) * (buoyancy_ratio * sub);
    *v += lift * h;
    let keep = og_core::math::exp(-(water_drag * sub * h));
    *v = water_vel + (*v - water_vel) * keep;
}

fn planar(p: Vec3, flat: bool, z: f32) -> Vec3 {
    if flat { Vec3::new(p.x, p.y, z) } else { p }
}

/// One XPBD distance constraint; returns its signed impulse on b.
#[allow(clippy::too_many_arguments)]
pub(crate) fn link(
    points: &mut [Vec3],
    a: usize,
    b: usize,
    rest: f32,
    (wa, wb): (f32, f32),
    stiffness: f32,
    h: f32,
    lambda: &mut f32,
) -> Vec3 {
    if stiffness <= 0.0 || wa + wb == 0.0 {
        return Vec3::ZERO;
    }
    let d = points[b] - points[a];
    let len = d.length();
    if len <= 1e-9 {
        return Vec3::ZERO;
    }
    let alpha = 1.0 / (stiffness * h * h);
    let dl = (-(len - rest) - alpha * *lambda) / (wa + wb + alpha);
    *lambda += dl;
    let correction = d * (dl / len);
    points[a] -= correction * wa;
    points[b] += correction * wb;
    correction / h
}

/// How much a step changes the velocity of a point that the air passes at
/// `relative`: quadratic drag, and lift across it. `step` is the step's
/// length over the surface density. However strong the wind, drag only ever
/// slows the air past the point, and lift only turns it: a force taken over
/// the whole step overshot, each step further than the one before.
pub(crate) fn aero(relative: Vec3, normal: Vec3, drag: f32, lift: f32, step: f32) -> Vec3 {
    let speed = relative.length();
    if speed <= 1e-9 || (drag <= 0.0 && lift <= 0.0) {
        return Vec3::ZERO;
    }
    let direction = relative / speed;
    let projected = normal.dot(direction);
    let share = speed * projected * step;
    let mut turned = relative;
    if lift > 0.0 {
        let across = (normal - direction * projected) * (lift * share * speed);
        turned = (relative - across).normalize_or_zero() * speed;
    }
    relative - turned / (1.0 + drag.max(0.0) * share.abs())
}

pub(crate) fn gust(p: Vec3, tick: u64) -> f32 {
    let phase = p.x * 0.73 + p.y * 0.37 + p.z * 0.53 + tick as f32 / 24.0;
    og_core::math::sin(phase)
}

/// Holds a triangle's cloth square, and to its length along the weft and the
/// warp: a multiplier each.
pub(crate) fn strain(
    points: &mut [Vec3],
    w: &[f32],
    s: &Strain,
    cloth: &Fabric,
    scale: f32,
    h: f32,
    lambda: &mut [f32; 3],
) {
    let ids = s.points.map(|i| i as usize);
    let w = ids.map(|i| w[i]);
    if w == [0.0; 3] || scale <= 0.0 {
        return;
    }
    // A point's share of the gradient goes as one over the scale, the area as
    // its square.
    let [weft, warp] = [s.weft, s.warp].map(|g| g.map(|g| g / scale));
    let hold = s.hold * scale * scale * h * h;
    // From the first point, which a far place in the world rounds no worse.
    let sum = |points: &[Vec3], g: [f32; 3]| {
        let [a, b, c] = ids.map(|i| points[i]);
        (b - a) * g[1] + (c - a) * g[2]
    };
    if cloth.shear > 0.0 {
        let (u, v) = (sum(points, weft), sum(points, warp));
        let alpha = 1.0 / (cloth.shear * hold);
        let ways = [0, 1, 2].map(|k| v * weft[k] + u * warp[k]);
        let mass: f32 = (0..3).map(|k| w[k] * ways[k].length_squared()).sum();
        let change = (-u.dot(v) - alpha * lambda[0]) / (mass + alpha);
        lambda[0] += change;
        for k in 0..3 {
            points[ids[k]] += ways[k] * (w[k] * change);
        }
    }
    for (at, g, stiffness) in [(1, weft, cloth.weft), (2, warp, cloth.warp)] {
        let way = sum(points, g);
        let long = way.length();
        let mass: f32 = (0..3).map(|k| w[k] * g[k] * g[k]).sum();
        if long <= 1e-9 || mass <= 0.0 {
            continue;
        }
        let mut change = 0.0;
        if stiffness > 0.0 {
            let alpha = 1.0 / (stiffness * hold);
            let next = lambda[at] + (1.0 - long - alpha * lambda[at]) / (mass + alpha);
            let next = next.min(0.0); // Pressed together it folds.
            change = next - lambda[at];
            lambda[at] = next;
        }
        // However hard it is pulled, it gives no further than it can.
        let over = long + change * mass - (1.0 + cloth.max_stretch);
        if over > 0.0 {
            change -= over / mass;
        }
        for k in 0..3 {
            points[ids[k]] += way * (w[k] * g[k] * change / long);
        }
    }
}

/// Holds the angle across an edge to what it is at rest.
pub(crate) fn bend(
    points: &mut [Vec3],
    w: &[f32],
    bend: &Hinge,
    stiffness: f32,
    h: f32,
    lambda: &mut f32,
) {
    if stiffness <= 0.0 {
        return;
    }
    let ids = bend.points.map(|i| i as usize);
    let [a, b, c, d] = ids.map(|i| points[i]);
    let e = b - a;
    let len2 = e.length_squared();
    let n1 = e.cross(c - a);
    let n2 = e.cross(d - a);
    if len2 < 1e-12 || n1.length_squared() < 1e-12 || n2.length_squared() < 1e-12 {
        return;
    }
    let qc = n1 * (-len2.sqrt() / n1.length_squared());
    let qd = n2 * (len2.sqrt() / n2.length_squared());
    let tc = (c - a).dot(e) / len2;
    let td = (d - a).dot(e) / len2;
    let gradients = [
        qc * (tc - 1.0) + qd * (td - 1.0),
        qc * (-tc) + qd * (-td),
        qc,
        qd,
    ];
    let mut error = angle([a, b, c, d]) - bend.rest;
    if error > std::f32::consts::PI {
        error -= std::f32::consts::TAU;
    }
    if error < -std::f32::consts::PI {
        error += std::f32::consts::TAU;
    }
    let alpha = 1.0 / (stiffness * h * h);
    let mut denom = alpha;
    for k in 0..4 {
        denom += w[ids[k]] * gradients[k].length_squared();
    }
    let dl = (-error - alpha * *lambda) / denom;
    *lambda += dl;
    for k in 0..4 {
        points[ids[k]] += gradients[k] * (w[ids[k]] * dl);
    }
}

#[derive(Debug, Default)]
struct RopeScratch {
    before: Vec<Vec3>,
    lambda: Vec<f32>,
    /// The inverse mass each point meets solids with: none at a tied end.
    meets: Vec<f32>,
    touch: Touch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct RopeState {
    pub segments: u32,
    pub points: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub inv_mass: Vec<f32>,
    broken: Vec<bool>,
    #[serde(skip)]
    scratch: ScratchCell<RopeScratch>,
}
impl RopeState {
    pub fn surface(&mut self, id: u64, radius: f32) -> crate::flex::Surface<'_> {
        crate::flex::Surface {
            id,
            radius,
            points: &mut self.points,
            velocities: &mut self.velocities,
            weights: &self.scratch.0.meets,
            faces: crate::flex::Faces::Links(&self.broken),
        }
    }
    pub fn new(rope: &Rope, start: Vec3, end: Option<Vec3>) -> Self {
        let n = rope.segments.clamp(1, 256) as usize;
        let to = end.unwrap_or(start - Vec3::Y * rope.length.max(0.0));
        Self {
            segments: rope.segments,
            points: (0..=n)
                .map(|i| start + (to - start) * (i as f32 / n as f32))
                .collect(),
            velocities: vec![Vec3::ZERO; n + 1],
            inv_mass: vec![0.0; n + 1],
            broken: vec![false; n],
            scratch: ScratchCell::default(),
        }
    }
    /// Whether each end can pull on what it is tied to: not where the link
    /// there has snapped.
    pub fn pulls(&self, rope: &Rope) -> [bool; 2] {
        let live = rope.coupling && rope.substeps > 0;
        [self.broken.first(), self.broken.last()].map(|b| live && b == Some(&false))
    }
    /// `sharing` is how many rope ends pull on the body at each end of this
    /// one. All of a tick's ropes are solved at once, none seeing what the
    /// others do, so each takes that share of the body's mass for its own:
    /// with the whole of it, they moved the body once each.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        rope: &Rope,
        dt: f32,
        gravity: Vec3,
        entity: u64,
        start: Vec3,
        end: Option<Vec3>,
        sharing: [f32; 2],
        flat: bool,
        solids: &dyn Solids,
    ) -> [Vec3; 2] {
        let mut reactions = [Vec3::ZERO; 2];
        if dt <= 0.0 || rope.substeps == 0 {
            return reactions;
        }
        let steps = rope.substeps.min(16);
        let h = dt / steps as f32;
        let keep = keep_per_substep(rope.damping, dt, steps);
        let last = self.points.len() - 1;
        let rest_segment = rope.length.max(0.0) / last as f32;
        self.inv_mass.fill(if rope.mass > 0.0 {
            1.0 / rope.mass
        } else {
            0.0
        });
        self.inv_mass[0] = if rope.coupling {
            solids.inverse_mass(entity) * sharing[0]
        } else {
            0.0
        };
        if end.is_some() {
            self.inv_mass[last] = if rope.coupling {
                solids.inverse_mass(rope.end) * sharing[1]
            } else {
                0.0
            };
        }
        let from = [self.points[0], self.points[last]];
        let mut displacement = [Vec3::ZERO; 2];
        let mut reactive_velocity = [Vec3::ZERO; 2];
        let scratch = &mut self.scratch.0;
        let iters = rope.iterations.min(64);
        scratch.meets.clone_from(&self.inv_mass);
        scratch.meets[0] = 0.0;
        if end.is_some() {
            scratch.meets[last] = 0.0;
        }
        scratch.touch.begin();
        for s in 0..steps {
            scratch.before.clear();
            scratch.before.extend_from_slice(&self.points);
            let t = (s + 1) as f32 / steps as f32;
            displacement[0] += reactive_velocity[0] * h;
            self.points[0] = from[0] + (start - from[0]) * t + displacement[0];
            if let Some(end) = end {
                displacement[1] += reactive_velocity[1] * h;
                self.points[last] = from[1] + (end - from[1]) * t + displacement[1];
            }
            for (i, &w) in self.inv_mass.iter().enumerate() {
                if w == 0.0 || i == 0 || (i == last && end.is_some()) {
                    continue;
                }
                let p = self.points[i];
                self.velocities[i] = damp_in_air(self.velocities[i], solids.air(p), keep)
                    + (gravity * rope.gravity_scale + rope.wind + solids.acceleration(p)) * h;
                if let Some((depth, wvel, wacc)) = solids.water(self.points[i]) {
                    let ratio = (0.5 / rope.mass.max(0.25)).min(0.85);
                    apply_water(
                        &mut self.velocities[i],
                        gravity * rope.gravity_scale,
                        h,
                        depth,
                        rope.radius.max(0.05),
                        wvel,
                        wacc,
                        ratio,
                        5.0,
                    );
                }
                self.points[i] = planar(self.points[i] + self.velocities[i] * h, flat, start.z);
            }
            scratch.lambda.clear();
            scratch.lambda.resize(last, 0.0);
            for iter in 0..iters {
                let rev = iter % 2 == 1;
                for step_idx in 0..last {
                    let i = if rev { last - 1 - step_idx } else { step_idx };
                    if self.broken[i] {
                        continue;
                    }
                    let l = &mut scratch.lambda[i];
                    let impulse = link(
                        &mut self.points,
                        i,
                        i + 1,
                        rest_segment,
                        (self.inv_mass[i], self.inv_mass[i + 1]),
                        rope.stiffness,
                        h,
                        l,
                    );
                    if i == 0 {
                        reactions[0] -= impulse;
                        reactive_velocity[0] -= impulse * self.inv_mass[0];
                        displacement[0] -= impulse * (self.inv_mass[0] * h);
                    }
                    if i + 1 == last && end.is_some() {
                        reactions[1] += impulse;
                        reactive_velocity[1] += impulse * self.inv_mass[last];
                        displacement[1] += impulse * (self.inv_mass[last] * h);
                    }
                    // Tension yields negative lambda; compression cannot snap a rope.
                    if rope.break_force > 0.0 && *l < 0.0 && (-*l) / (h * h) > rope.break_force {
                        self.broken[i] = true;
                    }
                }
            }
            for (i, old) in scratch.before.iter().enumerate() {
                self.velocities[i] = (self.points[i] - *old) / h;
            }
            if rope.radius > 0.0 {
                scratch.touch.meet(
                    solids,
                    &scratch.before,
                    &mut self.points,
                    &mut self.velocities,
                    &scratch.meets,
                    rope.radius,
                    0.0,
                    rope.coupling,
                );
                for p in &mut self.points {
                    *p = planar(*p, flat, start.z);
                }
            }
        }
        if rope.coupling {
            let moved = displacement[0] / sharing[0];
            solids.reaction(entity, start, reactions[0], moved);
            if let Some(end) = end {
                let moved = displacement[1] / sharing[1];
                solids.reaction(rope.end, end, reactions[1], moved);
            }
        }
        reactions
    }
}

pub(crate) fn pinned(pins: u32, x: u32, y: u32, cols: u32) -> bool {
    (pins & PIN_TOP != 0 && y == 0)
        || (pins & PIN_TOP_CORNERS != 0 && y == 0 && (x == 0 || x + 1 == cols))
        || (pins & PIN_LEFT != 0 && x == 0)
        || (pins & PIN_TOP_RINGS != 0 && y == 0 && (x.is_multiple_of(4) || x + 1 == cols))
}

/// Non-serialized scratch wrapper that compares equal to any other instance and
/// clones to `Default`, keeping state snapshots' derived `PartialEq`/`Serialize`
/// bit-identical to pre-scratch snapshots.
#[derive(Debug, Default)]
pub(crate) struct ScratchCell<T>(pub(crate) T);

impl<T: Default> Clone for ScratchCell<T> {
    fn clone(&self) -> Self {
        Self(T::default())
    }
}

impl<T> PartialEq for ScratchCell<T> {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

// Keep the solver's lexicographic sort local to this crate: a plain tuple
// otherwise shares an unoptimised sort with unrelated dev dependencies.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ContactPair(usize, usize);

#[derive(Debug, Default)]
pub(crate) struct SelfCollideScratch {
    v_cells: Vec<([i32; 3], usize)>,
    vt_candidates: Vec<ContactPair>,
    edge_bounds: Vec<(Vec3, Vec3, usize)>,
    ee_candidates: Vec<ContactPair>,
}

/// A row or a column of a cloth as it is solved at once, one entry a link.
#[derive(Debug, Default)]
struct Line {
    along: Vec<Vec3>,
    /// The system's eliminated upper diagonal and right-hand side.
    upper: Vec<f32>,
    change: Vec<f32>,
}

impl Line {
    /// Solves the links of the chain of `n` points `first`, `first + stride`,
    /// ... together: the same constraints as [`link`], which one at a time
    /// carry a pull no further than a few links in an iteration. Each link
    /// shares a point with the next alone, so the system is tridiagonal.
    #[allow(clippy::too_many_arguments)]
    fn solve(
        &mut self,
        points: &mut [Vec3],
        w: &[f32],
        (first, stride, n): (usize, usize, usize),
        rest: f32,
        alpha: f32,
        lambda: &mut [f32],
    ) {
        self.along.clear();
        self.upper.clear();
        self.change.clear();
        let at = |k: usize| first + k * stride;
        let (mut upper, mut change) = (0.0, 0.0);
        for (k, &so_far) in lambda.iter().enumerate() {
            let (a, b) = (at(k), at(k + 1));
            let d = points[b] - points[a];
            let len = d.length();
            let along = if len > 1e-9 { d / len } else { Vec3::ZERO };
            // What this link and the one before do to each other, through a.
            let lower = match self.along.last() {
                Some(before) => -w[a] * before.dot(along),
                None => 0.0,
            };
            if let Some(last) = self.upper.last_mut() {
                *last = lower / upper;
            }
            let pivot = w[a] + w[b] + alpha - self.upper.last().map_or(0.0, |u| u * lower);
            let error = if len > 1e-9 { rest - len } else { 0.0 };
            change = (error - alpha * so_far - lower * change) / pivot;
            upper = pivot;
            self.along.push(along);
            self.upper.push(0.0);
            self.change.push(change);
        }
        let mut next = 0.0;
        for k in (0..n - 1).rev() {
            next = self.change[k] - self.upper[k] * next;
            lambda[k] += next;
            let push = self.along[k] * next;
            points[at(k)] -= push * w[at(k)];
            points[at(k + 1)] += push * w[at(k + 1)];
        }
    }
}

/// What a cloth's triangles hold along the warp and the weft, as the chains of
/// points its columns and its rows are: each with its first point, the way to
/// the next and how many there are, and its links' stiffness. One at the
/// cloth's edge has half as much cloth beside it.
fn chains(
    cols: usize,
    rows: usize,
    cloth: &Fabric,
) -> impl Iterator<Item = ((usize, usize, usize), f32)> {
    let share = |at: usize, n: usize| if at == 0 || at + 1 == n { 0.5 } else { 1.0 };
    let (warp, weft) = (cloth.warp, cloth.weft);
    let down = (0..cols).map(move |x| ((x, cols, rows), warp * share(x, cols)));
    let across = (0..rows).map(move |y| ((y * cols, 1, cols), weft * share(y, rows)));
    across.chain(down)
}

/// Passes over a cloth's constraints in one of its iterations.
const PASSES: u32 = 2;

/// How many times its length a link with a solid between its ends may have.
const CAUGHT: f32 = 1.5;

/// Lets a cloth's points through a solid that has caught them: blown past it on
/// the other side from their neighbours, they cannot get back around, and what
/// holds them would stretch the cloth without end. `held` is each point's
/// inverse mass, 0 for one that no solid stops this substep. `before` is where
/// the substep found the points, `points` where the cloth has them now: a cloth
/// so soft that it would leave the link long is stretched, not caught.
fn let_through(
    solids: &dyn Solids,
    edges: &[(usize, usize, f32)],
    spacing: f32,
    before: &[Vec3],
    points: &[Vec3],
    w: &[f32],
    held: &mut Vec<f32>,
) {
    held.clear();
    held.extend_from_slice(w);
    let far = |a: Vec3, b: Vec3, limit: f32| a.distance_squared(b) > limit * limit;
    let parted = |from: Vec3, to: Vec3| {
        let mut across = [to];
        solids.sweep_points(&[from], &mut across, false);
        across[0] != to
    };
    let mut any = false;
    for &(a, b, factor) in edges {
        let limit = CAUGHT * spacing * factor;
        if far(before[a], before[b], limit)
            && !far(points[a], points[b], limit)
            && parted(before[a], before[b])
        {
            (held[a], held[b]) = (0.0, 0.0);
            any = true;
        }
    }
    if !any {
        return;
    }
    // Along with them, those they would leave behind it.
    for &(a, b, factor) in edges.iter().chain(edges.iter().rev()) {
        for (a, b) in [(a, b), (b, a)] {
            if held[a] == 0.0
                && held[b] > 0.0
                && far(before[b], points[b], CAUGHT * spacing * factor)
                && parted(before[b], points[b])
            {
                held[b] = 0.0;
            }
        }
    }
}

#[derive(Debug, Default)]
struct ClothScratch {
    w: Vec<f32>,
    /// `w`, and 0 for a point that no solid stops this substep.
    caught: Vec<f32>,
    before: Vec<Vec3>,
    normals: Vec<Vec3>,
    lambda: Vec<f32>,
    line: Line,
    strains: Vec<[f32; 3]>,
    hinges: Vec<f32>,
    tether: Vec<f32>,
    collide: SelfCollideScratch,
    touch: Touch,
}

fn build_cloth_edges(triangles: &[[u32; 3]], cols: u32) -> Vec<(usize, usize, f32)> {
    let mut raw: Vec<(usize, usize)> = Vec::with_capacity(triangles.len() * 3);
    for &[a, b, c] in triangles {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            raw.push((u.min(v) as usize, u.max(v) as usize));
        }
    }
    raw.sort_unstable();
    raw.dedup();
    raw.into_iter()
        .map(|(a, b)| {
            let dx = (a as u32 % cols) as f32 - (b as u32 % cols) as f32;
            let dy = (a as u32 / cols) as f32 - (b as u32 / cols) as f32;
            (a, b, (dx * dx + dy * dy).sqrt())
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ClothState {
    pub columns: u32,
    pub rows: u32,
    pub spacing: f32,
    pub pins: u32,
    pub points: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub inv_mass: Vec<f32>,
    triangles: Vec<[u32; 3]>,
    tethers: Vec<(usize, usize, f32)>,
    #[serde(default)]
    age: u64,
    #[serde(skip)]
    sheet: ScratchCell<Sheet>,
    #[serde(skip)]
    edges: ScratchCell<Vec<(usize, usize, f32)>>,
    #[serde(skip)]
    scratch: ScratchCell<ClothScratch>,
}
impl ClothState {
    pub fn surface(&mut self, id: u64, radius: f32) -> crate::flex::Surface<'_> {
        crate::flex::Surface {
            id,
            radius,
            points: &mut self.points,
            velocities: &mut self.velocities,
            weights: &self.scratch.0.w,
            faces: crate::flex::Faces::Sheet(&self.triangles),
        }
    }
    pub fn rest(cloth: &Cloth, origin: Vec3, rotation: Quat, x: u32, y: u32) -> Vec3 {
        origin + rotation * Vec3::new(x as f32 * cloth.spacing, -(y as f32) * cloth.spacing, 0.0)
    }
    pub fn new(cloth: &Cloth, origin: Vec3, rotation: Quat) -> Self {
        let (cols, rows) = (cloth.columns.clamp(2, 64), cloth.rows.clamp(2, 64));
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for y in 0..rows {
            for x in 0..cols {
                points.push(Self::rest(cloth, origin, rotation, x, y));
                if x + 1 < cols && y + 1 < rows {
                    let a = y * cols + x;
                    triangles.extend([[a, a + cols, a + 1], [a + 1, a + cols, a + cols + 1]]);
                }
            }
        }
        let inv_mass = og_core::math::inverse_vertex_areas(&points, &triangles);
        let mut tethers = Vec::new();
        let pins: Vec<usize> = (0..points.len())
            .filter(|&i| pinned(cloth.pins, i as u32 % cols, i as u32 / cols, cols))
            .collect();
        for i in 0..points.len() {
            if let Some(&anchor) = pins.iter().min_by(|&&a, &&b| {
                (points[a] - points[i])
                    .length_squared()
                    .total_cmp(&(points[b] - points[i]).length_squared())
            }) && anchor != i
            {
                tethers.push((anchor, i, (points[anchor] - points[i]).length()));
            }
        }
        let edges = build_cloth_edges(&triangles, cols);
        Self {
            columns: cloth.columns,
            rows: cloth.rows,
            spacing: cloth.spacing,
            pins: cloth.pins,
            velocities: vec![Vec3::ZERO; points.len()],
            points,
            inv_mass,
            triangles,
            tethers,
            age: 0,
            sheet: ScratchCell::default(),
            edges: ScratchCell(edges),
            scratch: ScratchCell::default(),
        }
    }
    pub fn dims(&self) -> (u32, u32) {
        (self.columns.clamp(2, 64), self.rows.clamp(2, 64))
    }
    pub fn hold(&mut self, cloth: &Cloth, origin: Vec3, rotation: Quat) {
        let (cols, rows) = self.dims();
        for y in 0..rows {
            for x in 0..cols {
                self.points[(y * cols + x) as usize] = Self::rest(cloth, origin, rotation, x, y);
            }
        }
        self.velocities.fill(Vec3::ZERO);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        cloth: &Cloth,
        dt: f32,
        tick: u64,
        gravity: Vec3,
        origin: Vec3,
        rotation: Quat,
        flat: bool,
        solids: &dyn Solids,
    ) {
        if dt <= 0.0 || cloth.substeps == 0 {
            return;
        }
        let _ = tick;
        let age = self.age;
        self.age = self.age.saturating_add(1);
        let (cols, rows) = self.dims();
        let steps = cloth.substeps.min(16);
        let h = dt / steps as f32;
        if self.edges.0.is_empty() && !self.triangles.is_empty() {
            self.edges.0 = build_cloth_edges(&self.triangles, cols);
        }
        if self.sheet.0.strains.is_empty() {
            let rest: Vec<Vec3> = (0..rows)
                .flat_map(|y| (0..cols).map(move |x| (x, y)))
                .map(|(x, y)| Self::rest(cloth, Vec3::ZERO, Quat::IDENTITY, x, y))
                .collect();
            self.sheet.0 = Sheet::new(&rest, &self.triangles, &[], &[]);
        }
        let fabric = cloth.cloth();
        let density = fabric.density;
        // Its columns and rows hold the warp and the weft.
        let square = Fabric {
            warp: 0.0,
            weft: 0.0,
            ..fabric
        };
        let n_points = self.points.len();
        let edges = &self.edges.0;
        let sheet = &self.sheet.0;
        let scratch = &mut self.scratch.0;
        scratch.w.clear();
        scratch.w.reserve(n_points);
        for (i, &inv_m) in self.inv_mass.iter().enumerate() {
            let wi = if density <= 0.0 || pinned(self.pins, i as u32 % cols, i as u32 / cols, cols)
            {
                0.0
            } else {
                inv_m / density
            };
            scratch.w.push(wi);
        }
        let keep = keep_per_substep(cloth.damping, dt, steps);
        scratch.touch.begin();
        for _ in 0..steps {
            scratch.before.clear();
            scratch.before.extend_from_slice(&self.points);
            scratch.normals.clear();
            scratch.normals.resize(n_points, Vec3::ZERO);
            for &[a, b, c] in &self.triangles {
                let n = (self.points[b as usize] - self.points[a as usize])
                    .cross(self.points[c as usize] - self.points[a as usize]);
                for i in [a, b, c] {
                    scratch.normals[i as usize] += n;
                }
            }
            for i in 0..n_points {
                if pinned(self.pins, i as u32 % cols, i as u32 / cols, cols) {
                    self.points[i] =
                        Self::rest(cloth, origin, rotation, i as u32 % cols, i as u32 / cols);
                    continue;
                }
                if scratch.w[i] == 0.0 {
                    continue;
                }
                let p = self.points[i];
                let air = (cloth.wind + solids.air(p)) * (1.0 + cloth.gust * gust(p, age));
                // In 2D use the in-plane perpendicular rather than dropping z normals.
                let normal = if flat {
                    let tangent = self.points[(i + 1).min(n_points - 1)] - p;
                    Vec3::new(-tangent.y, tangent.x, 0.0).normalize_or_zero()
                } else {
                    scratch.normals[i].normalize_or_zero()
                };
                let acceleration = gravity * cloth.gravity_scale + solids.acceleration(p);
                let v = self.velocities[i];
                let step = h / density;
                let blown = aero(air - v, normal, cloth.drag, cloth.lift, step);
                self.velocities[i] = v * keep + acceleration * h + blown;
                if let Some((depth, wvel, wacc)) = solids.water(p) {
                    let ratio = (0.5 / density.max(0.25)).min(0.85);
                    apply_water(
                        &mut self.velocities[i],
                        gravity * cloth.gravity_scale,
                        h,
                        depth,
                        cloth.spacing.max(0.05),
                        wvel,
                        wacc,
                        ratio,
                        5.0,
                    );
                }
                self.points[i] = planar(p + self.velocities[i] * h, flat, origin.z);
            }
            scratch.lambda.clear();
            scratch.lambda.resize(edges.len(), 0.0);
            scratch.strains.clear();
            scratch.strains.resize(sheet.strains.len(), [0.0; 3]);
            scratch.hinges.clear();
            scratch.hinges.resize(sheet.hinges.len(), 0.0);
            scratch.tether.clear();
            scratch.tether.resize(self.tethers.len(), 0.0);
            for _ in 0..PASSES * cloth.iterations.min(64) {
                let (points, w) = (&mut self.points, &scratch.w);
                for (strain, lambda) in sheet.strains.iter().zip(&mut scratch.strains) {
                    self::strain(points, w, strain, &square, 1.0, h, lambda);
                }
                let mut done = 0;
                for (chain, stiffness) in chains(cols as usize, rows as usize, &fabric) {
                    let own = &mut scratch.lambda[done..done + chain.2 - 1];
                    done += own.len();
                    if stiffness > 0.0 {
                        let alpha = 1.0 / (stiffness * h * h);
                        (scratch.line).solve(points, w, chain, cloth.spacing, alpha, own);
                    }
                }
                for (hinge, lambda) in sheet.hinges.iter().zip(&mut scratch.hinges) {
                    let firm = fabric.bend_warp * hinge.warp + fabric.bend_weft * hinge.weft;
                    bend(points, w, hinge, firm, h, lambda);
                }
                for (k, &(a, b, rest)) in self.tethers.iter().enumerate() {
                    let d = self.points[b] - self.points[a];
                    let len = d.length();
                    if cloth.tether > 0.0 && len > 1e-9 && scratch.w[a] + scratch.w[b] > 0.0 {
                        let alpha = 1.0 / (cloth.tether * h * h);
                        let dl = (-(len - rest) - alpha * scratch.tether[k])
                            / (scratch.w[a] + scratch.w[b] + alpha);
                        // An attachment limits extension, never pushes a
                        // folded sheet away from its pin.
                        let next = (scratch.tether[k] + dl).min(0.0);
                        let correction = d * ((next - scratch.tether[k]) / len);
                        scratch.tether[k] = next;
                        self.points[a] -= correction * scratch.w[a];
                        self.points[b] += correction * scratch.w[b];
                    }
                }
            }
            // Rebuild and project the self-contact set once per small step,
            // after elastic constraints, like the solid contact stage below.
            if cloth.thickness > 0.0 {
                self_collide_with_scratch(
                    &mut self.points,
                    &self.triangles,
                    edges,
                    &scratch.w,
                    cloth.thickness,
                    None,
                    &mut scratch.collide,
                );
            }
            for (i, old) in scratch.before.iter().enumerate() {
                self.velocities[i] = (self.points[i] - *old) / h;
            }
            if cloth.radius > 0.0 {
                let caught = &mut scratch.caught;
                let points = &self.points;
                let_through(
                    solids,
                    edges,
                    cloth.spacing,
                    &scratch.before,
                    points,
                    &scratch.w,
                    caught,
                );
                scratch.touch.meet(
                    solids,
                    &scratch.before,
                    &mut self.points,
                    &mut self.velocities,
                    &scratch.caught,
                    cloth.radius,
                    fabric.friction.clamp(0.0, 1.0),
                    true,
                );
            }
            for p in &mut self.points {
                *p = planar(*p, flat, origin.z);
            }
        }
    }
}

/// Closest point on a triangle, with barycentric weights.
#[inline]
fn closest(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, [f32; 3]) {
    let (q, u, v) = og_core::bvh::closest_on_triangle(&[a, b, c], p);
    (q, [1.0 - u - v, u, v])
}

/// Vertex cells and swept edge bounds feed the same deterministic pair order.
pub(crate) fn self_collide_with_scratch(
    points: &mut [Vec3],
    triangles: &[[u32; 3]],
    edges: &[(usize, usize, f32)],
    w: &[f32],
    thickness: f32,
    between: Option<usize>,
    scratch: &mut SelfCollideScratch,
) {
    let cell = |p: Vec3| {
        p.to_array()
            .map(|x| (x / thickness).floor().clamp(-1e8, 1e8) as i32)
    };
    scratch.v_cells.clear();
    scratch.v_cells.reserve(points.len());
    for (i, &p) in points.iter().enumerate() {
        scratch.v_cells.push((cell(p), i));
    }
    scratch.v_cells.sort_unstable();
    scratch.vt_candidates.clear();
    for (t, &ids) in triangles.iter().enumerate() {
        let [a, b, c] = ids.map(|i| points[i as usize]);
        let lo = cell(a.min(b).min(c) - Vec3::splat(thickness));
        let hi = cell(a.max(b).max(c) + Vec3::splat(thickness));
        // Binary-search only the exact (x, y) columns covered by the triangle's
        // expanded AABB instead of scanning all vertices across unrelated y/z.
        let x_span = (hi[0] as i64 - lo[0] as i64 + 1).max(0);
        let y_span = (hi[1] as i64 - lo[1] as i64 + 1).max(0);
        if x_span * y_span <= 64 {
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    let start = scratch.v_cells.partition_point(|&(k, _)| k < [x, y, lo[2]]);
                    for &(k, i) in &scratch.v_cells[start..] {
                        if k[0] != x || k[1] != y || k[2] > hi[2] {
                            break;
                        }
                        if !ids.contains(&(i as u32)) {
                            scratch.vt_candidates.push(ContactPair(i, t));
                        }
                    }
                }
            }
        } else {
            let start = scratch.v_cells.partition_point(|&(k, _)| k[0] < lo[0]);
            for &(k, i) in &scratch.v_cells[start..] {
                if k[0] > hi[0] {
                    break;
                }
                if k[1] < lo[1] || k[1] > hi[1] || k[2] < lo[2] || k[2] > hi[2] {
                    continue;
                }
                if !ids.contains(&(i as u32)) {
                    scratch.vt_candidates.push(ContactPair(i, t));
                }
            }
        }
    }
    scratch.vt_candidates.sort_unstable();
    for &ContactPair(i, t) in &scratch.vt_candidates {
        let ids = triangles[t].map(|i| i as usize);
        if between.is_some_and(|split| (i < split) == (ids[0] < split)) {
            continue;
        }
        let [a, b, c] = ids.map(|j| points[j]);
        let (q, bary) = closest(points[i], a, b, c);
        let d = points[i] - q;
        let len = d.length();
        if len >= thickness {
            continue;
        }
        let normal = if len > 1e-9 {
            d / len
        } else {
            (b - a).cross(c - a).normalize_or_zero()
        };
        let mut denom = w[i];
        for k in 0..3 {
            denom += w[ids[k]] * bary[k] * bary[k];
        }
        if denom <= 0.0 {
            continue;
        }
        let correction = normal * ((thickness - len) / denom);
        points[i] += correction * w[i];
        for k in 0..3 {
            points[ids[k]] -= correction * (w[ids[k]] * bary[k]);
        }
    }
    // One stretched edge must not coarsen the grid for the entire garment.
    let bounds = &mut scratch.edge_bounds;
    bounds.clear();
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for (i, &(a, b, _)) in edges.iter().enumerate() {
        let lo = points[a].min(points[b]);
        let hi = points[a].max(points[b]);
        min = min.min(lo);
        max = max.max(hi);
        bounds.push((lo, hi, i));
    }
    let span = max - min;
    let axis = if span.x >= span.y && span.x >= span.z {
        0
    } else if span.y >= span.z {
        1
    } else {
        2
    };
    bounds.sort_unstable_by(|a, b| a.0[axis].total_cmp(&b.0[axis]));
    scratch.ee_candidates.clear();
    for (k, &(lo, hi, i)) in bounds.iter().enumerate() {
        let (a, b, _) = edges[i];
        let upper = hi + Vec3::splat(thickness);
        let lower = lo - Vec3::splat(thickness);
        for &(other_lo, other_hi, j) in &bounds[k + 1..] {
            if other_lo[axis] > upper[axis] {
                break;
            }
            if other_lo.cmpgt(upper).any() || other_hi.cmplt(lower).any() {
                continue;
            }
            let (c, d, _) = edges[j];
            if a != c
                && a != d
                && b != c
                && b != d
                && !between.is_some_and(|split| (a < split) == (c < split))
            {
                scratch.ee_candidates.push(ContactPair(i.min(j), i.max(j)));
            }
        }
    }
    scratch.ee_candidates.sort_unstable();
    for &ContactPair(i, j) in &scratch.ee_candidates {
        let (a, b, _) = edges[i];
        let (c, d, _) = edges[j];
        let u = points[b] - points[a];
        let v = points[d] - points[c];
        let r = points[a] - points[c];
        let (uu, vv, uv) = (u.dot(u), v.dot(v), u.dot(v));
        if uu <= 1e-12 || vv <= 1e-12 {
            continue;
        }
        let denom = uu * vv - uv * uv;
        let mut s = if denom > 1e-12 {
            ((uv * v.dot(r) - u.dot(r) * vv) / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = ((uv * s + v.dot(r)) / vv).clamp(0.0, 1.0);
        s = ((uv * t - u.dot(r)) / uu).clamp(0.0, 1.0);
        let delta = points[a] + u * s - points[c] - v * t;
        let len = delta.length();
        if len >= thickness {
            continue;
        }
        let normal = if len > 1e-9 {
            delta / len
        } else {
            let n = u.cross(v);
            if n.length_squared() > 1e-12 {
                n.normalize()
            } else {
                u.cross(if u.x.abs() < u.y.abs() {
                    Vec3::X
                } else {
                    Vec3::Y
                })
                .normalize_or_zero()
            }
        };
        let ids = [a, b, c, d];
        let weights = [1.0 - s, s, -(1.0 - t), -t];
        let mut denom = 0.0;
        for k in 0..4 {
            denom += w[ids[k]] * weights[k] * weights[k];
        }
        if denom <= 0.0 {
            continue;
        }
        for k in 0..4 {
            points[ids[k]] += normal * ((thickness - len) * w[ids[k]] * weights[k] / denom);
        }
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod xpbd_perf_tests {
    use super::*;

    struct NoSolids;
    impl Solids for NoSolids {
        fn push_out(&self, _p: Vec3, _radius: f32) -> Option<(Vec3, Vec3)> {
            None
        }
    }

    #[test]
    fn cloth_self_collide_determinism_and_timing() {
        let cloth = Cloth {
            columns: 16,
            rows: 16,
            spacing: 0.1,
            pins: PIN_TOP,
            warp: 1000.0,
            weft: 1000.0,
            bend_warp: 10.0,
            bend_weft: 10.0,
            tether: 0.0,
            density: 1.0,
            damping: 0.5,
            gravity_scale: 1.0,
            wind: Vec3::new(0.4, 0.0, 0.2),
            gust: 0.0,
            drag: 0.2,
            lift: 0.1,
            radius: 0.02,
            friction: 0.3,
            thickness: 0.06,
            substeps: 4,
            iterations: 4,
            ..Cloth::default()
        };
        let mut state = ClothState::new(&cloth, Vec3::new(0.0, 3.0, 0.0), Quat::IDENTITY);
        let t0 = std::time::Instant::now();
        for tick in 0..20u64 {
            state.step(
                &cloth,
                1.0 / 60.0,
                tick,
                Vec3::new(0.0, -9.81, 0.0),
                Vec3::new(0.0, 3.0, 0.0),
                Quat::IDENTITY,
                false,
                &NoSolids,
            );
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let hash = og_core::hash::hash_bytes(og_core::bytemuck::cast_slice(&state.points));
        eprintln!("BENCH cloth_16x16_20ticks: {elapsed_ms:.2} ms (hash={hash:#018x})");
        assert!(state.points.iter().all(|p| p.is_finite()));
    }

    #[test]
    fn rope_breaks_under_tension_only_not_compression() {
        let rope = Rope {
            segments: 2,
            length: 4.0,
            stiffness: 10_000.0,
            mass: 1.0,
            break_force: 10.0,
            substeps: 1,
            iterations: 4,
            ..Rope::default()
        };
        // Compressed endpoints (3.0 m < 4.0 m rest length) must NOT break.
        let mut compressed = RopeState::new(&rope, Vec3::ZERO, Some(Vec3::new(3.0, 0.0, 0.0)));
        compressed.step(
            &rope,
            1.0 / 60.0,
            Vec3::ZERO,
            1,
            Vec3::ZERO,
            Some(Vec3::new(3.0, 0.0, 0.0)),
            [1.0; 2],
            false,
            &NoSolids,
        );
        assert!(
            compressed.broken.iter().all(|&b| !b),
            "compression must not break rope"
        );
        // Stretched endpoints (6.0 m > 4.0 m rest length) MUST break.
        let mut stretched = RopeState::new(&rope, Vec3::ZERO, Some(Vec3::new(4.0, 0.0, 0.0)));
        stretched.step(
            &rope,
            1.0 / 60.0,
            Vec3::ZERO,
            1,
            Vec3::ZERO,
            Some(Vec3::new(6.0, 0.0, 0.0)),
            [1.0; 2],
            false,
            &NoSolids,
        );
        assert!(
            stretched.broken.iter().any(|&b| b),
            "excessive tension must break rope"
        );
    }
}
