//! Sparse, mesh-local overrides. Neither the clip pose nor the component is mutated.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphDriver {
    pub mesh: u32,
    pub target: u32,
    pub node: u32,
    pub(super) axis: Vec3,
    pub(super) direction: Vec3,
    pub(super) start: f32,
    pub(super) full: f32,
}

impl MorphDriver {
    pub fn bind(d: &PoseMorph, asset: &SkeletonAsset) -> Result<Self> {
        let node = asset.resolve_bone(0, &d.bone, d.joint, true, "og.PoseMorph.joint")?;
        let driver = Self {
            mesh: d.mesh,
            target: d.target,
            node,
            axis: d.axis,
            direction: d.direction,
            start: d.start,
            full: d.full,
        };
        driver.check(asset.nodes.len())?;
        Ok(driver)
    }

    pub(super) fn check(self, nodes: usize) -> Result<()> {
        if self.node as usize >= nodes
            || self.mesh >= ALL_MESHES
            || self.target as usize >= BLENDSHAPES
        {
            return Err(invalid(format!(
                "og.PoseMorph: invalid node {}, mesh {} or target {}",
                self.node, self.mesh, self.target
            )));
        }
        if !self.axis.is_normalized()
            || (self.direction != Vec3::ZERO && !self.direction.is_normalized())
        {
            return Err(invalid(
                "og.PoseMorph requires a unit axis and a zero or unit direction".into(),
            ));
        }
        if self.start == self.full || !(self.full - self.start).is_finite() {
            return Err(invalid(
                "og.PoseMorph.start and full must be distinct finite angles".into(),
            ));
        }
        Ok(())
    }

    pub fn weight(self, bind: Quat, local: Quat) -> f32 {
        let q = bind.conjugate() * local;
        let angle = if self.direction != Vec3::ZERO {
            og_core::math::acos((q * self.axis).dot(self.direction).clamp(-1., 1.))
        } else {
            let s = q.xyz().dot(self.axis);
            if s * s + q.w * q.w < 1e-12 {
                0.
            } else if q.w == 0. {
                std::f32::consts::PI
            } else {
                2. * og_core::math::atan2(s * q.w.signum(), q.w.abs())
            }
        };
        let t = ((angle - self.start) / (self.full - self.start)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivenMorph {
    pub mesh: u32,
    pub target: u32,
    pub weight: f32,
}

impl DrivenMorph {
    /// Whether both weigh the same shape.
    pub fn same(&self, other: &DrivenMorph) -> bool {
        (self.mesh, self.target) == (other.mesh, other.target)
    }
}

impl AnimOutput {
    pub fn weights_for(&self, mesh: u32) -> [f32; BLENDSHAPES] {
        let mut weights = if self.mesh == ALL_MESHES || self.mesh == mesh {
            self.weights
        } else {
            [0.; BLENDSHAPES]
        };
        for m in &self.driven {
            if m.mesh == mesh {
                weights[m.target as usize] = m.weight;
            }
        }
        weights
    }
}

pub(super) fn evaluate(
    asset: &SkeletonAsset,
    drivers: &[MorphDriver],
    local: &[Trs],
    out: &mut Vec<DrivenMorph>,
) {
    out.clear();
    out.extend(drivers.iter().map(|&driver| {
        let i = driver.node as usize;
        DrivenMorph {
            mesh: driver.mesh,
            target: driver.target,
            weight: driver.weight(asset.nodes[i].rest.rotation, local[i].rotation),
        }
    }));
    // The model's own shapes, but those a game's og.PoseMorph took over.
    let own = out.len();
    asset.pose_shapes(local, |mesh, target, weight| {
        let shape = DrivenMorph {
            mesh,
            target,
            weight,
        };
        if !out[..own].iter().any(|d| d.same(&shape)) {
            out.push(shape);
        }
    });
}
