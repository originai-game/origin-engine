//! Position Based Fluids (Macklin & Müller, 2013). Every Jacobi pass reads
//! one immutable buffer; every particle gathers neighbours in index order.
//! Lane partitioning changes scheduling, never a floating-point reduction.

use super::pairs::{Neighbours, Pairs, PairsScratch};
use super::walls::{self, Backing, Wall};
use crate::xpbd::Solids;
use og_core::glam::{Vec2, Vec3};
use std::ops::{Add, AddAssign, Div, Index, IndexMut, Mul, MulAssign, Sub, SubAssign};

pub(crate) const GROUP_SIZE: usize = 4;
pub(crate) const MIN_RADIUS: f32 = 0.01;

/// How near a particle of a fluid of interaction `radius` comes to a solid:
/// the radius it is pushed out of colliders by, and the clearance its spawn
/// lattice keeps from them.
pub(crate) fn contact_radius(radius: f32) -> f32 {
    radius.max(MIN_RADIUS) * 0.25
}

/// The spacing of a square (`axes` 2) or cubic (3) lattice whose particles
/// each count `rest` by the solver's poly6 kernel of radius `radius`, self
/// included: a fluid at rest. Seeded closer, it starts compressed, and the
/// density projection throws it apart (5800 particles in a 1.6 by 2.4 by
/// 3 m box, 0.13 m apart against a rest of some 0.15, flew 60 m in a
/// second).
pub(crate) fn rest_spacing(radius: f32, rest: f32, axes: usize) -> f32 {
    let h = radius.max(MIN_RADIUS);
    let count = |s: f32| {
        let m = (h / s).ceil() as i32;
        let mut sum = 0.0;
        for x in -m..=m {
            for y in -m..=m {
                for z in if axes == 3 { -m..=m } else { 0..=0 } {
                    let r2 = (x * x + y * y + z * z) as f32 * s * s;
                    let q = (1.0 - r2 / (h * h)).max(0.0);
                    sum += q * q * q;
                }
            }
        }
        sum
    };
    // The count falls as the lattice opens; past `h` it is the particle alone.
    let (mut lo, mut hi) = (0.05 * h, h);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if count(mid) > rest {
            lo = mid
        } else {
            hi = mid
        }
    }
    hi
}

pub(crate) trait Point:
    Copy
    + Send
    + Sync
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<f32, Output = Self>
    + Div<f32, Output = Self>
    + AddAssign
    + SubAssign
    + MulAssign<f32>
    + Index<usize, Output = f32>
    + IndexMut<usize>
{
    const ZERO: Self;
    const AXES: usize;
    const ROWS: usize;
    fn length_squared(self) -> f32;
    fn cell(self, inv: f32) -> [i32; 3];
    fn world(self, depth: f32) -> Vec3;
    fn of_world(p: Vec3) -> Self;
    fn grain() -> usize;
}

fn cell(x: f32, inv: f32) -> i32 {
    // Leave a cell on either side for neighbour offsets, even at huge coordinates.
    (x * inv).floor().clamp(-1_000_000_000.0, 1_000_000_000.0) as i32
}

impl Point for Vec2 {
    const ZERO: Self = Self::ZERO;
    const AXES: usize = 2;
    const ROWS: usize = 2;
    fn length_squared(self) -> f32 {
        self.length_squared()
    }
    fn cell(self, inv: f32) -> [i32; 3] {
        [cell(self.x, inv), cell(self.y, inv), 0]
    }
    fn world(self, depth: f32) -> Vec3 {
        self.extend(depth)
    }
    fn of_world(p: Vec3) -> Self {
        p.truncate()
    }
    fn grain() -> usize {
        crate::lanes::now().particles_2d
    }
}

impl Point for Vec3 {
    const ZERO: Self = Self::ZERO;
    const AXES: usize = 3;
    const ROWS: usize = 5;
    fn length_squared(self) -> f32 {
        self.length_squared()
    }
    fn cell(self, inv: f32) -> [i32; 3] {
        [cell(self.x, inv), cell(self.y, inv), cell(self.z, inv)]
    }
    fn world(self, _: f32) -> Vec3 {
        self
    }
    fn of_world(p: Vec3) -> Self {
        p
    }
    fn grain() -> usize {
        crate::lanes::now().particles_3d
    }
}

pub(crate) fn jitter(seed: u32, i: u32, k: u32) -> f32 {
    let mut h = seed
        .wrapping_mul(0x27d4_eb2d)
        .wrapping_add(i.wrapping_mul(0x9e37_79b1))
        .wrapping_add(k.wrapping_mul(0x85eb_ca77))
        .wrapping_add(0x3c6e_f372);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

pub(crate) fn own(slot: u32) -> [f32; GROUP_SIZE] {
    let mut w = [0.0; GROUP_SIZE];
    w[slot as usize] = 1.0;
    w
}
pub(crate) fn join(slot: &mut u32, mix: &mut Vec<[f32; GROUP_SIZE]>, n: usize, to: u32) {
    if *slot != to || mix.len() != n {
        *mix = vec![own(to); n];
        *slot = to;
    }
}
pub(crate) fn leave(slot: &mut u32, mix: &mut Vec<[f32; GROUP_SIZE]>) {
    *slot = u32::MAX;
    mix.clear();
}

pub(crate) struct Rule<V> {
    pub substeps: u32,
    pub solver_iterations: u32,
    pub radius: f32,
    pub gravity_scale: f32,
    pub viscosity: f32,
    pub stiffness: f32,
    pub near_stiffness: f32,
    pub vorticity: f32,
    pub rest_density: f32,
    pub density: f32,
    pub mixing: f32,
    pub bounds: V,
}
pub(crate) struct Body<'a, V> {
    pub rule: Rule<V>,
    pub positions: &'a mut Vec<V>,
    pub velocities: &'a mut Vec<V>,
    pub inverse: &'a mut Vec<f32>,
    pub mix: &'a mut Vec<[f32; GROUP_SIZE]>,
    pub centre: V,
}

// Poly6 density and spiky gradient, as in PBF §3. Unnormalised kernels:
// restDensity is a particle count at unit material density, including self. The spiky
// gradient does not vanish as neighbours coincide. Its tie direction is
// antisymmetric, so even coincident particles exchange equal momentum.
fn kernel<V: Point>(d: V, h: f32, i: usize, j: usize) -> (f32, V) {
    let r = d.length_squared().sqrt();
    let q = (1.0 - r * r / (h * h)).max(0.0);
    let mut direction = V::ZERO;
    if r > h * 1e-6 {
        direction = d / r;
    } else {
        direction[(i.min(j) + i.max(j)) % V::AXES] = if i < j { 1.0 } else { -1.0 };
    }
    let near = (1.0 - r / h).max(0.0);
    (q * q * q, direction * (-3.0 * near * near / h))
}

/// Reusable working buffers for [`step`], retaining capacity across ticks and substeps.
#[derive(Debug)]
pub(crate) struct FluidScratch<V> {
    owner: Vec<usize>,
    positions: Vec<V>,
    velocities: Vec<V>,
    mix: Vec<[f32; GROUP_SIZE]>,
    mass: Vec<f32>,
    rest: Vec<f32>,
    previous: Vec<V>,
    lambda: Vec<f32>,
    delta: Vec<V>,
    before: Vec<V>,
    viscosity_weight: Vec<f32>,
    omega: Vec<Vec3>,
    next_mix: Vec<[f32; GROUP_SIZE]>,
    verlet_positions: Vec<V>,
    pairs_scratch: PairsScratch<V>,
    neighbours: Neighbours,
    weight: Vec<f32>,
    walls: Vec<Wall>,
    walls_at: Vec<usize>,
    backing: [Backing; GROUP_SIZE],
    sought: Vec<V>,
}

impl<V> Default for FluidScratch<V> {
    fn default() -> Self {
        Self {
            owner: Vec::new(),
            positions: Vec::new(),
            velocities: Vec::new(),
            mix: Vec::new(),
            mass: Vec::new(),
            rest: Vec::new(),
            previous: Vec::new(),
            lambda: Vec::new(),
            delta: Vec::new(),
            before: Vec::new(),
            viscosity_weight: Vec::new(),
            omega: Vec::new(),
            next_mix: Vec::new(),
            verlet_positions: Vec::new(),
            pairs_scratch: PairsScratch::default(),
            neighbours: Neighbours::default(),
            weight: Vec::new(),
            walls: Vec::new(),
            walls_at: Vec::new(),
            backing: Default::default(),
            sought: Vec::new(),
        }
    }
}

pub(crate) fn step<V: Point>(
    bodies: &mut [Body<'_, V>],
    dt: f32,
    gravity: V,
    depth: f32,
    colliders: &[impl Solids],
    scratch: &mut FluidScratch<V>,
) {
    if dt <= 0.0 || bodies.is_empty() {
        return;
    }
    let solids = &colliders[0];
    let substeps = bodies
        .iter()
        .map(|b| b.rule.substeps.clamp(1, 8))
        .max()
        .unwrap_or(1);
    let iterations = bodies
        .iter()
        .map(|b| b.rule.solver_iterations.min(64))
        .max()
        .unwrap_or(0);
    let ds = dt / substeps as f32;
    let h = bodies
        .iter()
        .map(|b| b.rule.radius.max(MIN_RADIUS))
        .fold(0.0f32, f32::max);
    let grouped = bodies.len() > 1;
    let total_n: usize = bodies.iter().map(|b| b.positions.len()).sum();
    if total_n == 0 {
        return;
    }
    let FluidScratch {
        owner,
        positions,
        velocities,
        mix,
        mass,
        rest,
        previous,
        lambda,
        delta,
        before,
        viscosity_weight,
        omega,
        next_mix,
        verlet_positions,
        pairs_scratch,
        neighbours,
        weight,
        walls,
        walls_at,
        backing,
        sought,
    } = scratch;
    owner.clear();
    owner.reserve(total_n.saturating_sub(owner.capacity()));
    positions.clear();
    positions.reserve(total_n.saturating_sub(positions.capacity()));
    velocities.clear();
    velocities.reserve(total_n.saturating_sub(velocities.capacity()));
    mix.clear();
    if grouped {
        mix.reserve(total_n.saturating_sub(mix.capacity()));
    }
    for (k, b) in bodies.iter().enumerate() {
        owner.extend(std::iter::repeat_n(k, b.positions.len()));
        positions.extend_from_slice(b.positions);
        velocities.extend_from_slice(b.velocities);
        if grouped {
            mix.extend_from_slice(b.mix);
        }
    }
    let n = positions.len();
    mass.resize(n, 0.0);
    rest.resize(n, 0.0);
    weight.resize(n, 0.0);
    lambda.resize(n, 0.0);
    delta.resize(n, V::ZERO);
    viscosity_weight.resize(n, 0.0);
    omega.resize(n, Vec3::ZERO);
    if grouped {
        next_mix.resize(n, [0.0f32; GROUP_SIZE]);
    } else {
        next_mix.clear();
    }
    let h2 = h * h;
    // The volume (area in 2D) a particle of each fluid holds at rest: what it
    // weighs on a body is that times its density, in the unit of
    // og.Collider.density. Without pressure it is alone in its radius.
    let mut volume = [0.0f32; GROUP_SIZE];
    for ((volume, backing), b) in volume.iter_mut().zip(backing.iter_mut()).zip(bodies.iter()) {
        let spacing = rest_spacing(1.0, b.rule.rest_density, V::AXES);
        *volume = (0..V::AXES).map(|_| spacing * h).product();
        backing.build(V::AXES, spacing);
    }
    let mut movers = Vec::new();
    // Exact Verlet neighbour list: built with skin radius `h_skin` and rebuilt
    // whenever any particle moves further than half the skin margin, so every
    // pair within `< h` is guaranteed present in exact index order.
    let h_skin = h * 1.15;
    let margin = 0.5 * (h_skin - h);
    let margin2 = margin * margin;
    for _ in 0..substeps {
        // Material interpolation follows mix, not the particle's original owner.
        let prop = |i: usize, f: fn(&Rule<V>) -> f32| {
            if !grouped {
                f(&bodies[0].rule)
            } else {
                let w = &mix[i];
                let mut value = 0.0;
                for (k, b) in bodies.iter().enumerate() {
                    value += w[k] * f(&b.rule);
                }
                value
            }
        };
        for i in 0..n {
            let m = prop(i, |r| r.density).max(0.05);
            mass[i] = m;
            // Material density scales BOTH mass and target density. Otherwise
            // a density-2 particle with restDensity 2 already fills its entire
            // target alone: every neighbour is expelled to the kernel edge,
            // eliminating the overlap needed for a liquid interface to mix.
            rest[i] = prop(i, |r| r.rest_density) * m;
            let held = if grouped {
                mix[i].iter().zip(&volume).map(|(w, v)| w * v).sum()
            } else {
                volume[0]
            };
            weight[i] = m * held;
        }
        previous.clear();
        previous.extend_from_slice(positions);
        for i in 0..n {
            let at = positions[i].world(depth);
            let field = V::of_world(solids.acceleration(at));
            velocities[i] += (gravity * prop(i, |r| r.gravity_scale) + field) * ds;
            positions[i] += velocities[i] * ds;
        }
        let sides = |i: usize| {
            let b = &bodies[owner[i]];
            (b.centre, b.rule.bounds * 0.5)
        };
        walls::find(
            previous,
            positions,
            depth,
            h_skin,
            ds,
            sides,
            colliders,
            owner,
            &mut movers,
            walls,
        );
        walls_at.clear();
        walls_at.resize(n + 1, 0);
        for w in walls.iter() {
            walls_at[w.particle + 1] += 1;
        }
        for i in 0..n {
            walls_at[i + 1] += walls_at[i];
        }
        sought.clear();
        sought.extend_from_slice(positions);
        let find_neighbours = |positions: &[V],
                               scratch: &mut PairsScratch<V>,
                               neighbours: &mut Neighbours,
                               walls: &[Wall]| {
            Pairs::find_neighbours(positions, h_skin, scratch, neighbours);
            if walls.iter().any(|w| w.solid) {
                let by = |i: usize| &walls[walls_at[i]..walls_at[i + 1]];
                let at = |i: usize| sought[i].world(depth);
                neighbours.part::<V>(|i, j| walls::between(at(i), by(i), at(j), by(j)));
            }
        };
        let mut verlet_valid = false;
        for iteration in 0..iterations {
            let need_rebuild = !verlet_valid
                || positions
                    .iter()
                    .zip(verlet_positions.iter())
                    .any(|(p, vp)| (*p - *vp).length_squared() > margin2);
            if need_rebuild {
                find_neighbours(positions, pairs_scratch, neighbours, walls);
                verlet_positions.clear();
                verlet_positions.extend_from_slice(positions);
                verlet_valid = true;
            }
            crate::lanes::for_each_chunk_one(lambda, V::grain(), |at, ls| {
                for (k, l) in ls.iter_mut().enumerate() {
                    let i = at + k;
                    let strength = prop(i, |r| r.stiffness).clamp(0.0, 1.0);
                    if rest[i] <= 0.0
                        || strength == 0.0
                        || iteration >= bodies[owner[i]].rule.solver_iterations
                    {
                        *l = 0.0;
                        continue;
                    }
                    let mut rho = mass[i];
                    let mut grad_i = V::ZERO;
                    let mut slope_i = V::ZERO;
                    // How far a step by the pull changes the count: by the
                    // count's own slope, and by the pull's, which bounds the
                    // step where particles all but coincide.
                    let (mut by_slope, mut by_pull) = (0.0, 0.0);
                    for &j_u32 in neighbours.of(i) {
                        let j = j_u32 as usize;
                        let d = positions[i] - positions[j];
                        if d.length_squared() >= h2 {
                            continue;
                        }
                        let (w, g) = kernel(d, h, i, j);
                        rho += mass[j] * w;
                        let g = g * (mass[j] / rest[i]);
                        let q = 1.0 - d.length_squared() / h2;
                        let slope = d * (-6.0 * q * q / h2 * mass[j] / rest[i]);
                        grad_i += g;
                        slope_i += slope;
                        by_slope += g.world(0.0).dot(slope.world(0.0)) / mass[j];
                        by_pull += g.length_squared() / mass[j];
                    }
                    for w in &walls[walls_at[i]..walls_at[i + 1]] {
                        let gap = w.gap(positions[i].world(depth), &movers, ds);
                        let b = backing[owner[i]].at(gap / h, w.share);
                        rho += mass[i] * b.count;
                        let share = mass[i] / rest[i] / h;
                        let out = V::of_world(w.normal);
                        grad_i += out * (-b.pull * share);
                        slope_i += out * (-b.fall * share);
                        if let Some(m) = w.mover {
                            let give = w.give * movers[m].sharing.max(1.0) * weight[i] / mass[i];
                            by_slope += b.pull * b.fall * share * share * give;
                            by_pull += b.pull * b.pull * share * share * give;
                        }
                    }
                    by_slope += grad_i.world(0.0).dot(slope_i.world(0.0)) / mass[i];
                    by_pull += grad_i.length_squared() / mass[i];
                    let denom = by_slope.max(by_pull);
                    // A free liquid surface has missing neighbours, not
                    // negative pressure that pulls isolated drops together.
                    // Every particle steps at once, each also moved by its
                    // neighbours' steps: half of its own keeps them from
                    // overshooting together. The largest eigenvalue of all
                    // the steps taken whole is 2 to 3.6 on lattices and in
                    // pools; halved it is under 2, where they converge.
                    *l = -0.5 * strength * (rho / rest[i] - 1.0).max(0.0) / (denom + 1e-6 / h2);
                }
            });
            crate::lanes::for_each_chunk_one(delta, V::grain(), |at, dx| {
                for (k, out) in dx.iter_mut().enumerate() {
                    let i = at + k;
                    *out = V::ZERO;
                    if rest[i] <= 0.0 {
                        continue;
                    }
                    for &j_u32 in neighbours.of(i) {
                        let j = j_u32 as usize;
                        if rest[j] <= 0.0 {
                            continue;
                        }
                        let d = positions[i] - positions[j];
                        if d.length_squared() >= h2 {
                            continue;
                        }
                        let (w, grad) = kernel(d, h, i, j);
                        let ratio = w / (0.91 * 0.91 * 0.91);
                        let ratio2 = ratio * ratio;
                        let artificial = |p: usize| {
                            if iteration < bodies[owner[p]].rule.solver_iterations {
                                prop(p, |r| r.near_stiffness)
                            } else {
                                0.0
                            }
                        };
                        let corr = -0.5 * h2 * (artificial(i) + artificial(j)) * ratio2 * ratio2;
                        let symmetric =
                            lambda[i] * mass[j] / rest[i] + lambda[j] * mass[i] / rest[j];
                        *out += grad * ((symmetric + corr) / mass[i]);
                    }
                }
            });
            for w in walls.iter_mut() {
                let i = w.particle;
                w.step = 0.0;
                if lambda[i] != 0.0 {
                    let gap = w.gap(positions[i].world(depth), &movers, ds);
                    let pull = backing[owner[i]].at(gap / h, w.share).pull;
                    // Twice: the fluid it stands for is pressed as hard.
                    w.step = -2.0 * lambda[i] * pull / (h * rest[i]);
                    delta[i] += V::of_world(w.normal * w.step);
                }
            }
            for w in walls.iter_mut().filter(|w| w.step != 0.0) {
                w.push += w.step;
                if let Some(m) = w.mover {
                    movers[m].push(w.point, w.normal * (-w.step * weight[w.particle] / ds));
                }
            }
            for i in 0..n {
                positions[i] += delta[i];
            }
        }
        for i in 0..n {
            velocities[i] = (positions[i] - previous[i]) / ds;
        }
        for w in walls.iter().filter(|w| w.push != 0.0) {
            if let Some(m) = w.mover {
                let impulse = w.normal * (-w.push * weight[w.particle] / ds);
                solids.reaction(movers[m].entity, w.point, impulse, Vec3::ZERO);
            }
        }
        let need_rebuild = !verlet_valid
            || positions
                .iter()
                .zip(verlet_positions.iter())
                .any(|(p, vp)| (*p - *vp).length_squared() > margin2);
        if need_rebuild {
            find_neighbours(positions, pairs_scratch, neighbours, walls);
            verlet_positions.clear();
            verlet_positions.extend_from_slice(positions);
        }
        // Symmetric, mass-weighted XSPH: one pair coefficient has a common
        // normalization on both ends. Each row is convex (stable at any
        // viscosity), and m_i dv_i + m_j dv_j = 0 even for mixed masses.
        before.clear();
        before.extend_from_slice(velocities);
        crate::lanes::for_each_chunk(viscosity_weight, omega, V::grain(), |at, vw, om| {
            for k in 0..vw.len() {
                let i = at + k;
                let mut sum = 0.0;
                let mut curl = Vec3::ZERO;
                let visc_i = prop(i, |r| r.viscosity);
                for &j_u32 in neighbours.of(i) {
                    let j = j_u32 as usize;
                    let d = positions[i] - positions[j];
                    if d.length_squared() >= h2 {
                        continue;
                    }
                    let (w, g) = kernel(d, h, i, j);
                    let s = 0.5 * (visc_i + prop(j, |r| r.viscosity)).max(0.0) * ds;
                    sum += s * w * mass[j];
                    curl += (before[j] - before[i]).world(0.0).cross(g.world(0.0));
                }
                vw[k] = sum;
                om[k] = curl;
            }
        });
        if grouped {
            crate::lanes::for_each_chunk(velocities, next_mix, V::grain(), |at, vs, ws| {
                for (k, v) in vs.iter_mut().enumerate() {
                    let i = at + k;
                    let mut sum = V::ZERO;
                    let mut eta = Vec3::ZERO;
                    let mut mixed = [0.0; GROUP_SIZE];
                    let mut mix_weight = 0.0;
                    let visc_i = prop(i, |r| r.viscosity);
                    let mix_i = prop(i, |r| r.mixing);
                    for &j_u32 in neighbours.of(i) {
                        let j = j_u32 as usize;
                        let d = positions[i] - positions[j];
                        if d.length_squared() >= h2 {
                            continue;
                        }
                        let (w, grad) = kernel(d, h, i, j);
                        let s = 0.5 * (visc_i + prop(j, |r| r.viscosity)).max(0.0) * ds;
                        sum += (before[j] - before[i])
                            * (s * w * mass[j]
                                / (1.0 + viscosity_weight[i].max(viscosity_weight[j])));
                        eta += grad.world(0.0) * omega[j].length();
                        let rate = 0.5 * (mix_i + prop(j, |r| r.mixing)).clamp(0.0, 1.0) * ds * w;
                        mix_weight += rate;
                        for (l, m) in mixed.iter_mut().enumerate() {
                            *m += rate * mix[j][l];
                        }
                    }
                    *v = before[i] + sum;
                    let len = eta.length();
                    if len > 1e-9 {
                        *v += V::of_world((eta / len).cross(omega[i]))
                            * (ds * prop(i, |r| r.vorticity).max(0.0));
                    }
                    for (l, m) in ws[k].iter_mut().enumerate() {
                        *m = (mix[i][l] + mixed[l]) / (1.0 + mix_weight);
                    }
                }
            });
            std::mem::swap(mix, next_mix);
        } else {
            let visc = bodies[0].rule.viscosity.max(0.0) * ds;
            let vort = bodies[0].rule.vorticity.max(0.0) * ds;
            crate::lanes::for_each_chunk_one(velocities, V::grain(), |at, vs| {
                for (k, v) in vs.iter_mut().enumerate() {
                    let i = at + k;
                    let mut sum = V::ZERO;
                    let mut eta = Vec3::ZERO;
                    for &j_u32 in neighbours.of(i) {
                        let j = j_u32 as usize;
                        let d = positions[i] - positions[j];
                        if d.length_squared() >= h2 {
                            continue;
                        }
                        let (w, grad) = kernel(d, h, i, j);
                        sum += (before[j] - before[i])
                            * (visc * w * mass[j]
                                / (1.0 + viscosity_weight[i].max(viscosity_weight[j])));
                        eta += grad.world(0.0) * omega[j].length();
                    }
                    *v = before[i] + sum;
                    let len = eta.length();
                    if len > 1e-9 {
                        *v += V::of_world((eta / len).cross(omega[i])) * vort;
                    }
                }
            });
        }
        crate::lanes::for_each_chunk(positions, velocities, V::grain(), |at, ps, vs| {
            // Only a particle that saw a solid, or has gone further than it
            // looked, can meet one.
            let near: Vec<usize> = (0..ps.len())
                .filter(|&k| {
                    let i = at + k;
                    let saw = |w: &Wall| w.solid;
                    let safe = h_skin - contact_radius(h) - walls::SLACK;
                    walls[walls_at[i]..walls_at[i + 1]].iter().any(saw)
                        || (ps[k] - sought[i]).length_squared() >= safe * safe
                        || (previous[i] - sought[i]).length_squared() >= safe * safe
                })
                .collect();
            for near in near.chunk_by(|&a, &b| owner[at + a] == owner[at + b]) {
                let solids = &colliders[owner[at + near[0]]];
                let mut world_p: Vec<Vec3> = near.iter().map(|&k| ps[k].world(depth)).collect();
                let mut world_v: Vec<Vec3> = near.iter().map(|&k| vs[k].world(0.0)).collect();
                let of = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
                    near.iter().map(|&k| f(at + k)).collect()
                };
                let radii = of(&|i| contact_radius(bodies[owner[i]].rule.radius));
                // What a particle strikes a body with, less the lighter the
                // body is against all that share it.
                let weights = of(&|i| {
                    let give = walls[walls_at[i]..walls_at[i + 1]]
                        .iter()
                        .filter_map(|w| Some(w.give * movers[w.mover?].sharing.max(1.0)))
                        .fold(0.0, f32::max);
                    weight[i] / (1.0 + weight[i] * give)
                });
                let from: Vec<Vec3> = near
                    .iter()
                    .map(|&k| previous[at + k].world(depth))
                    .collect();
                solids.sweep_points(&from, &mut world_p, false);
                let swept = world_p.clone();
                solids.collide_points_batch(&mut world_p, &mut world_v, &radii, &weights, 0.04);
                // Pushed out of one solid, it does not pass through another.
                solids.sweep_points(&swept, &mut world_p, true);
                for ((&k, p), v) in near.iter().zip(&world_p).zip(&world_v) {
                    ps[k] = V::of_world(*p);
                    vs[k] = V::of_world(*v);
                }
            }
            for k in 0..ps.len() {
                let b = &bodies[owner[at + k]];
                let mut p = ps[k];
                let mut v = vs[k];
                let half = b.rule.bounds * 0.5;
                for axis in 0..V::AXES {
                    if half[axis] <= 0.0 {
                        continue;
                    }
                    let lo = b.centre[axis] - half[axis];
                    let hi = b.centre[axis] + half[axis];
                    if p[axis] < lo {
                        p[axis] = lo;
                        v[axis] = v[axis].max(0.0);
                    }
                    if p[axis] > hi {
                        p[axis] = hi;
                        v[axis] = v[axis].min(0.0);
                    }
                }
                ps[k] = p;
                vs[k] = v;
            }
        });
    }
    let mut at = 0;
    for b in bodies.iter_mut() {
        let end = at + b.positions.len();
        b.positions.copy_from_slice(&positions[at..end]);
        b.velocities.copy_from_slice(&velocities[at..end]);
        b.inverse.clear();
        b.inverse.extend(weight[at..end].iter().map(|m| 1.0 / m));
        if grouped {
            b.mix.copy_from_slice(&mix[at..end]);
        }
        at = end;
    }
}
