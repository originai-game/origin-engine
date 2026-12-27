//! The 3D particle fluid (og.Fluid3D): its particles, the lattice they
//! start on, its emitter (new particles at `emitRate`, up to `maxCount`,
//! before the tick's step) and its sink (after it). The solver is
//! [`super::solve`], the 2D fluid's. The emitter's count and its carry are
//! part of the og.physics state block with the particles.

use super::solve::{self, Body, GROUP_SIZE, Rule, jitter};
use crate::schema::Fluid3D;
use og_core::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// The most particles one fluid holds.
pub(crate) const MAX_PARTICLES: u32 = 32768;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fluid3State {
    pub count: u32,
    pub seed: u32,
    pub size: Vec3,
    pub positions: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    #[serde(skip)]
    pub inverse: crate::xpbd::ScratchCell<Vec<f32>>,
    /// The fluid's lane in its group (`u32::MAX`: in none).
    pub slot: u32,
    /// In a group, each particle's mix over the group's lanes (summing to
    /// 1; its own lane alone until it mixes); empty in none.
    pub mix: Vec<[f32; GROUP_SIZE]>,
    /// Particles the emitter has made (the jitter's index).
    pub emitted: u32,
    /// The emitter's fraction of a particle carried to the next tick.
    pub carry: f32,
    #[serde(skip)]
    pub scratch: crate::xpbd::ScratchCell<solve::FluidScratch<Vec3>>,
}

impl Fluid3State {
    /// `count` particles on a jittered grid filling the spawn box from the
    /// bottom up, less the points `clear` refuses: those in or touching a
    /// solid, which the first step would push out all onto its surface, one
    /// on another, and the pressure between them throw metres up.
    pub fn new(fluid: &Fluid3D, centre: Vec3, clear: impl Fn(Vec3) -> bool) -> Fluid3State {
        let n = fluid
            .count
            .min(fluid.max_count.min(MAX_PARTICLES))
            .min(MAX_PARTICLES);
        let size = fluid.size.max(Vec3::splat(0.01));
        let mut positions = Vec::with_capacity(n as usize);
        if n > 0 {
            // A cubic lattice of the box's volume per particle, never closer
            // than the fluid at rest: more than the box holds at rest stand
            // on in rows over it.
            let cell = og_core::math::pow(size.x * size.y * size.z / n as f32, 1.0 / 3.0).max(
                if fluid.rest_density > 0.0 {
                    solve::rest_spacing(fluid.radius, fluid.rest_density, 3)
                } else {
                    0.0
                },
            );
            let cols = ((size.x / cell + 1e-3).floor() as u32).max(1);
            let deep = ((size.z / cell + 1e-3).floor() as u32).max(1);
            let layer = cols * deep;
            let rows = n.div_ceil(layer).max(1);
            let step = Vec3::new(
                size.x / cols as f32,
                (size.y / rows as f32).max(cell),
                size.z / deep as f32,
            );
            let origin = centre - size * 0.5 + step * 0.5;
            for i in 0..n {
                let (x, z, y) = (i % cols, (i / cols) % deep, i / layer);
                let j = Vec3::new(
                    jitter(fluid.seed, i, 0) - 0.5,
                    jitter(fluid.seed, i, 1) - 0.5,
                    jitter(fluid.seed, i, 2) - 0.5,
                ) * step
                    * 0.3;
                positions.push(
                    origin + Vec3::new(x as f32 * step.x, y as f32 * step.y, z as f32 * step.z) + j,
                );
            }
        }
        positions.retain(|&p| clear(p));
        Fluid3State {
            count: fluid.count,
            seed: fluid.seed,
            size: fluid.size,
            velocities: vec![Vec3::ZERO; positions.len()],
            inverse: Default::default(),
            positions,
            slot: u32::MAX,
            mix: Vec::new(),
            emitted: 0,
            carry: 0.0,
            scratch: crate::xpbd::ScratchCell::default(),
        }
    }

    /// Joins a group at lane `slot` ([`solve::join`]).
    pub fn join(&mut self, slot: u32) {
        solve::join(&mut self.slot, &mut self.mix, self.positions.len(), slot);
    }

    /// Leaves a group: the particles keep no mix.
    pub fn leave(&mut self) {
        solve::leave(&mut self.slot, &mut self.mix);
    }

    /// The emitter's particles for a tick of `dt`: `emitRate · dt` (the
    /// fraction carried), each at a jittered point of the emitter's cube
    /// with the emitter's velocity, while fewer than `maxCount` live.
    pub fn emit(&mut self, fluid: &Fluid3D, centre: Vec3, rotation: Quat, dt: f32) {
        let cap = fluid.max_count.min(MAX_PARTICLES) as usize;
        self.positions.truncate(cap);
        self.velocities.truncate(cap);
        self.mix.truncate(cap);
        if fluid.emit_rate.is_nan() || fluid.emit_rate <= 0.0 {
            self.carry = 0.0;
            return;
        }
        self.carry += fluid.emit_rate.min(20000.0) * dt;
        let whole = self.carry.floor();
        self.carry -= whole;
        let room = cap.saturating_sub(self.positions.len());
        let new = (whole as usize).min(room);
        if new == 0 {
            return;
        }
        let at = centre + rotation * fluid.emit_offset;
        let r = fluid.emit_radius.max(0.0);
        let separation = fluid.radius.max(solve::MIN_RADIUS) * 0.05;
        let sep2 = separation * separation;
        // Pre-filter existing particles to the emitter's world-space AABB so
        // overlap checks are O(new * local) instead of O(new * total).
        let bound = Vec3::splat(r * 1.732_050_9 + separation);
        let mut nearby: Vec<Vec3> = self
            .positions
            .iter()
            .copied()
            .filter(|p| (*p - at).abs().cmple(bound).all())
            .collect();
        let velocity = if fluid.emit_velocity.is_finite() {
            rotation * fluid.emit_velocity
        } else {
            Vec3::ZERO
        };
        for _ in 0..new {
            let i = self.emitted;
            let k = Vec3::new(
                jitter(fluid.seed ^ 0x5bd1_e995, i, 0) - 0.5,
                jitter(fluid.seed ^ 0x5bd1_e995, i, 1) - 0.5,
                jitter(fluid.seed ^ 0x5bd1_e995, i, 2) - 0.5,
            ) * (2.0 * r);
            let candidate = at + rotation * k;
            self.emitted = self.emitted.wrapping_add(1);
            if nearby
                .iter()
                .any(|p| (*p - candidate).length_squared() < sep2)
            {
                continue;
            }
            nearby.push(candidate);
            self.positions.push(candidate);
            self.velocities.push(velocity);
            if self.slot != u32::MAX {
                self.mix.push(solve::own(self.slot));
            }
        }
    }

    /// Removes the particles inside the sink box, keeping the others in
    /// order.
    pub fn sink(&mut self, fluid: &Fluid3D, centre: Vec3, rotation: Quat) {
        let half = fluid.sink_size * 0.5;
        if !(half.x > 0.0 && half.y > 0.0 && half.z > 0.0) {
            return;
        }
        let inside = |p: &Vec3| {
            (rotation.conjugate() * (*p - centre) - fluid.sink_offset)
                .abs()
                .cmple(half)
                .all()
        };
        if !self.positions.iter().any(inside) {
            return;
        }
        let mixed = self.mix.len() == self.positions.len();
        let weighted = self.inverse.0.len() == self.positions.len();
        let mut keep = 0;
        for i in 0..self.positions.len() {
            if inside(&self.positions[i]) {
                continue;
            }
            self.positions[keep] = self.positions[i];
            self.velocities[keep] = self.velocities[i];
            if weighted {
                self.inverse.0[keep] = self.inverse.0[i];
            }
            if mixed {
                self.mix[keep] = self.mix[i];
            }
            keep += 1;
        }
        self.positions.truncate(keep);
        self.velocities.truncate(keep);
        self.inverse.0.truncate(keep);
        if mixed {
            self.mix.truncate(keep);
        }
    }

    /// The fluid as the solver steps it, its container about `centre`.
    pub fn body(&mut self, fluid: &Fluid3D, centre: Vec3) -> Body<'_, Vec3> {
        Body {
            rule: Rule {
                substeps: fluid.substeps,
                solver_iterations: fluid.solver_iterations,
                vorticity: fluid.vorticity,
                radius: fluid.radius,
                gravity_scale: fluid.gravity_scale,
                viscosity: fluid.viscosity,
                stiffness: fluid.stiffness,
                near_stiffness: fluid.near_stiffness,
                rest_density: fluid.rest_density,
                density: fluid.density,
                mixing: fluid.mixing,
                bounds: fluid.bounds,
            },
            positions: &mut self.positions,
            velocities: &mut self.velocities,
            inverse: &mut self.inverse.0,
            mix: &mut self.mix,
            centre,
        }
    }
}

#[test]
fn restored_sink_removes_only_inside_particles_without_a_time_step() {
    struct Empty;
    impl crate::xpbd::Solids for Empty {
        fn push_out(&self, _: Vec3, _: f32) -> Option<(Vec3, Vec3)> {
            None
        }
    }
    let fluid = Fluid3D {
        count: 2,
        sink_size: Vec3::ONE,
        ..Default::default()
    };
    let mut s = Fluid3State::new(&fluid, Vec3::ZERO, |_| true);
    s.positions = vec![Vec3::ZERO, Vec3::X];
    s.velocities = vec![Vec3::Y, Vec3::Z];
    s.inverse.0 = vec![1., 2.];
    let mut restored: Fluid3State = bincode::deserialize(&bincode::serialize(&s).unwrap()).unwrap();
    solve::step(
        &mut [restored.body(&fluid, Vec3::ZERO)],
        0.,
        Vec3::ZERO,
        0.,
        &[Empty],
        &mut Default::default(),
    );
    restored.sink(&fluid, Vec3::ZERO, Quat::IDENTITY);
    assert_eq!(restored.positions, [Vec3::X]);
    assert_eq!(restored.velocities, [Vec3::Z]);
    assert!(restored.inverse.0.is_empty());
}
