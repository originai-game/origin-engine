//! Skinned XPBD garments, in world space. A host supplies targets, normals
//! and tapered body capsules from its skeleton before the physics tick.
use crate::schema::Garment;
use crate::xpbd::{self, Bend, Solids};
use og_core::glam::Vec3;
use og_core::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GarmentRig {
    pub rest: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub freedom: Vec<f32>,
}

/// World-space, tapered skeleton capsule: radius interpolates from a to b.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GarmentCapsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius_a: f32,
    pub radius_b: f32,
}

impl GarmentCapsule {
    /// Nearest sphere in a tapered capsule's swept-sphere envelope.
    fn contact(&self, p: Vec3, padding: f32) -> Option<(Vec3, Vec3)> {
        let axis = self.b - self.a;
        let length = axis.length();
        let (ra, rb) = (self.radius_a.max(0.0), self.radius_b.max(0.0));
        if ra.max(rb) == 0.0 {
            return None;
        }
        let along = if length > 1e-9 {
            axis / length
        } else {
            Vec3::Y
        };
        let d = p - self.a;
        let u = d.dot(along);
        let radial = (d - along * u).length();
        let dr = rb - ra;
        let t = if length <= dr.abs() {
            if rb > ra { 1.0 } else { 0.0 }
        } else {
            ((u + dr * radial / (length * length - dr * dr).sqrt()) / length).clamp(0.0, 1.0)
        };
        let center = self.a + axis * t;
        let radius = ra + dr * t + padding;
        let delta = p - center;
        let len = delta.length();
        if len >= radius {
            return None;
        }
        let normal = if len > 1e-9 {
            delta / len
        } else {
            along
                .cross(if along.x.abs() < along.y.abs() {
                    Vec3::X
                } else {
                    Vec3::Y
                })
                .normalize_or_zero()
        };
        Some((center + normal * radius, normal))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GarmentPose {
    pub targets: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub scale: f32,
    pub capsules: Vec<GarmentCapsule>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GarmentPoints {
    pub points: Vec<Vec3>,
    pub targets: Vec<Vec3>,
}
#[derive(Debug, Default)]
struct GarmentScratch {
    w: Vec<f32>,
    from: Vec<Vec3>,
    target: Vec<Vec3>,
    before: Vec<Vec3>,
    lambda: Vec<f32>,
    bending: Vec<f32>,
    contact_offsets: Vec<u32>,
    contacts: Vec<Vec3>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct GarmentState {
    pub key: (u64, u32),
    pub points: Vec<Vec3>,
    pub velocities: Vec<Vec3>,
    pub inv_mass: Vec<f32>,
    pub targets: Vec<Vec3>,
    reach: Vec<f32>,
    edges: Vec<(u32, u32, f32)>,
    bends: Vec<Bend>,
    #[serde(default)]
    age: u64,
    #[serde(skip)]
    scratch: xpbd::ScratchCell<GarmentScratch>,
}
impl GarmentRig {
    pub fn check(&self) -> Result<()> {
        let n = self.rest.len();
        if n == 0
            || self.freedom.len() != n
            || self.rest.iter().any(|p| !p.is_finite())
            || self.freedom.iter().any(|f| !f.is_finite())
            || self.triangles.iter().flatten().any(|&i| i as usize >= n)
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                "garment rig: finite points, one freedom per point and valid triangle indices required",
            ));
        }
        Ok(())
    }
}
impl GarmentState {
    pub fn new(garment: &Garment, key: u64, rig: &GarmentRig, pose: &GarmentPose) -> Self {
        let mut edges = BTreeSet::new();
        for &[a, b, c] in &rig.triangles {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                if a != b {
                    edges.insert((a.min(b), a.max(b)));
                }
            }
        }
        let top = rig.rest.iter().fold(f32::MIN, |m, p| m.max(p.y));
        let reach = rig
            .rest
            .iter()
            .zip(&rig.freedom)
            .map(|(p, &f)| {
                if garment.pin_top > 0.0 && p.y >= top - garment.pin_top {
                    0.0
                } else {
                    f.clamp(0.0, 1.0)
                }
            })
            .collect();
        Self {
            key: (key, garment.pin_top.to_bits()),
            points: pose.targets.clone(),
            velocities: vec![Vec3::ZERO; rig.rest.len()],
            inv_mass: xpbd::masses(&rig.rest, &rig.triangles),
            targets: pose.targets.clone(),
            reach,
            edges: edges
                .into_iter()
                .map(|(a, b)| (a, b, (rig.rest[b as usize] - rig.rest[a as usize]).length()))
                .collect(),
            bends: xpbd::bends(&rig.rest, &rig.triangles),
            age: 0,
            scratch: xpbd::ScratchCell::default(),
        }
    }
    pub fn hold(&mut self, pose: &GarmentPose) {
        self.points.clone_from(&pose.targets);
        self.velocities.fill(Vec3::ZERO);
        self.targets.clone_from(&pose.targets);
    }
    pub fn step(
        &mut self,
        g: &Garment,
        pose: &GarmentPose,
        dt: f32,
        tick: u64,
        gravity: Vec3,
        solids: &dyn Solids,
    ) {
        if dt <= 0.0 || g.substeps == 0 {
            return;
        }
        let _ = tick;
        let age = self.age;
        self.age = self.age.saturating_add(1);
        let n = self.points.len();
        let scale = pose.scale.abs();
        if g.teleport_distance > 0.0
            && self
                .targets
                .iter()
                .zip(&pose.targets)
                .any(|(a, b)| (*a - *b).length() > g.teleport_distance * scale)
        {
            self.hold(pose);
            return;
        }
        let steps = g.substeps.min(16);
        let h = dt / steps as f32;
        let keep = xpbd::keep_per_substep(g.damping, dt, steps);
        let iters = g.iterations.min(64);
        let scratch = &mut self.scratch.0;
        scratch.from.clear();
        scratch.from.extend_from_slice(&self.targets);
        self.targets.clone_from(&pose.targets);
        scratch.w.clear();
        scratch.w.reserve(n);
        for (i, &inv_m) in self.inv_mass.iter().enumerate() {
            scratch.w.push(
                if self.reach[i] * g.max_distance <= 0.0 || g.density <= 0.0 || scale == 0.0 {
                    0.0
                } else {
                    inv_m / (g.density * scale * scale)
                },
            );
        }
        for s in 0..steps {
            let t = (s + 1) as f32 / steps as f32;
            scratch.target.clear();
            scratch.target.reserve(n);
            for i in 0..n {
                scratch
                    .target
                    .push(scratch.from[i] + (pose.targets[i] - scratch.from[i]) * t);
            }
            scratch.before.clear();
            scratch.before.extend_from_slice(&self.points);
            scratch.contacts.clear();
            scratch.contact_offsets.clear();
            scratch.contact_offsets.resize(n + 1, 0);
            for i in 0..n {
                if scratch.w[i] == 0.0 {
                    self.points[i] = scratch.target[i];
                    continue;
                }
                let p = self.points[i];
                let air = (g.wind + solids.air(p)) * (1.0 + g.gust * xpbd::gust(p, age));
                let acceleration = gravity * g.gravity_scale
                    + solids.acceleration(p)
                    + xpbd::aero(
                        air - self.velocities[i],
                        pose.normals[i].normalize_or_zero(),
                        g.drag,
                        g.lift,
                    ) / g.density;
                self.velocities[i] = self.velocities[i] * keep + acceleration * h;
                if let Some((depth, wvel, wacc)) = solids.water(p) {
                    let ratio = (0.5 / g.density.max(0.25)).min(0.85);
                    xpbd::apply_water(
                        &mut self.velocities[i],
                        gravity * g.gravity_scale,
                        h,
                        depth,
                        0.08,
                        wvel,
                        wacc,
                        ratio,
                        5.0,
                    );
                }
                self.points[i] += self.velocities[i] * h;
            }
            scratch.lambda.clear();
            scratch.lambda.resize(self.edges.len(), 0.0);
            scratch.bending.clear();
            scratch.bending.resize(self.bends.len(), 0.0);
            for iter in 0..iters {
                let record_contacts = iter + 1 == iters;
                for (k, &(a, b, rest)) in self.edges.iter().enumerate() {
                    let (a, b) = (a as usize, b as usize);
                    xpbd::link(
                        &mut self.points,
                        a,
                        b,
                        rest * scale,
                        (scratch.w[a], scratch.w[b]),
                        g.stiffness,
                        h,
                        &mut scratch.lambda[k],
                    );
                }
                for (k, b) in self.bends.iter().enumerate() {
                    xpbd::bend(
                        &mut self.points,
                        &scratch.w,
                        b,
                        g.bending,
                        h,
                        &mut scratch.bending[k],
                    );
                }
                for i in 0..n {
                    if record_contacts {
                        scratch.contact_offsets[i] = scratch.contacts.len() as u32;
                    }
                    if scratch.w[i] == 0.0 {
                        continue;
                    }
                    let reach = self.reach[i] * g.max_distance.max(0.0) * scale;
                    let off = self.points[i] - scratch.target[i];
                    let len = off.length();
                    if len > reach {
                        self.points[i] = scratch.target[i] + off * (reach / len);
                        if record_contacts {
                            scratch.contacts.push(-off / len);
                        }
                    }
                    let r = g.backstop_radius.max(0.0) * scale;
                    if r > 0.0 {
                        let center = scratch.target[i]
                            - pose.normals[i].normalize_or_zero()
                                * (r + g.backstop.max(0.0) * scale);
                        let d = self.points[i] - center;
                        let len = d.length();
                        if len < r {
                            let normal = if len > 1e-9 {
                                d / len
                            } else {
                                pose.normals[i].normalize_or_zero()
                            };
                            self.points[i] = center + normal * r;
                            if record_contacts {
                                scratch.contacts.push(normal);
                            }
                        }
                    }
                    for capsule in &pose.capsules {
                        if let Some((p, normal)) =
                            capsule.contact(self.points[i], g.radius.max(0.0) * scale)
                        {
                            self.points[i] = p;
                            if record_contacts {
                                scratch.contacts.push(normal);
                            }
                        }
                    }
                }
                if record_contacts {
                    scratch.contact_offsets[n] = scratch.contacts.len() as u32;
                }
            }
            for i in 0..n {
                self.velocities[i] = (self.points[i] - scratch.before[i]) / h;
                let skin_velocity = (pose.targets[i] - scratch.from[i]) / dt;
                let c0 = scratch.contact_offsets[i] as usize;
                let c1 = scratch.contact_offsets[i + 1] as usize;
                for &normal in &scratch.contacts[c0..c1] {
                    let into = (self.velocities[i] - skin_velocity).dot(normal).min(0.0);
                    self.velocities[i] -= normal * into;
                }
                if scratch.w[i] > 0.0 && g.radius > 0.0 {
                    solids.collide_point(
                        &mut self.points[i],
                        &mut self.velocities[i],
                        g.radius * scale,
                        g.friction.clamp(0.0, 1.0),
                        1.0 / scratch.w[i],
                        h,
                    );
                }
            }
        }
    }
}
