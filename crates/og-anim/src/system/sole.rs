//! Skin support along the ground normal, independent of the two points
//! used to recognise a stance. A rolling shoe can land beyond either one.

use super::*;
use og_core::glam::Vec4;

/// Shared by every foot-IK clip solved onto the same target rig.
pub struct FootRig {
    pub(super) map: HumanoidMap,
    soles: Vec<Sole>,
}

pub(super) struct Sole {
    foot: u32,
    pub toe: u32,
    shin: u32,
    points: Vec<(Vec3, Vec4, Vec3)>,
    pivots: Option<[usize; 2]>,
}

impl FootRig {
    pub fn map(&self) -> &HumanoidMap {
        &self.map
    }

    pub fn new(map: HumanoidMap) -> Self {
        Self {
            map,
            soles: Vec::new(),
        }
    }

    /// Read the boot model once, retaining only the lower foot surface.
    pub fn bind_soles<I: ExactSizeIterator<Item = Vec3>>(
        &mut self,
        skeleton: &SkeletonAsset,
        skins: &[u32],
        streams: &[crate::cooked::SkinStream],
        positions: impl Fn(usize) -> Option<I>,
    ) {
        self.soles.clear();
        let rest = skeleton.model_space(&skeleton.rest_pose());
        for (ankle, toes) in [("leftFoot", "leftToes"), ("rightFoot", "rightToes")] {
            let Some(foot) = self.map.node(ankle) else {
                continue;
            };
            let shin = skeleton.nodes[foot as usize].parent;
            if shin == NONE {
                continue;
            }
            let toe = self.map.node(toes).unwrap_or(foot);
            let ankle_local = skeleton.nodes[foot as usize].rest.translation;
            let ankle_rest = rest[foot as usize];
            let mut points = Vec::new();
            let forward = (rest[toe as usize].translation - ankle_rest.translation)
                .with_y(0.)
                .try_normalize();
            let mut best = [f32::NEG_INFINITY; 2];
            let mut pivots = [0; 2];
            for (node, &index) in skeleton.nodes.iter().zip(skins) {
                let Some(skin) = skeleton.skins.get(index as usize) else {
                    continue;
                };
                for stream in streams.iter().filter(|s| s.mesh == node.mesh as usize) {
                    let Some(vertices) = positions(stream.primitive) else {
                        continue;
                    };
                    if vertices.len() != stream.joints.len() {
                        continue;
                    }
                    for ((js, ws), vertex) in
                        stream.joints.iter().zip(&stream.weights).zip(vertices)
                    {
                        let mut a = Vec4::ZERO;
                        let mut b = Vec4::ZERO;
                        let mut c = Vec4::ZERO;
                        for (&j, &w) in js.iter().zip(ws) {
                            let j = j as usize;
                            let Some(&bone) = skin.joints.get(j) else {
                                continue;
                            };
                            if bone == foot || bone == toe || bone == shin {
                                let p =
                                    skin.inverse_bind[j].transform_point3(vertex).extend(1.) * w;
                                if bone == foot {
                                    a += p;
                                } else if bone == toe {
                                    b += p;
                                } else {
                                    c += p;
                                }
                            }
                        }
                        if a.w + b.w > 0.5 {
                            let weight = a.w + b.w + c.w;
                            let p = ankle_rest.to_mat4() * a
                                + rest[toe as usize].to_mat4() * b
                                + rest[shin as usize].to_mat4() * c;
                            if p.y < weight * ankle_rest.translation.y {
                                // The material points touching a floor tipped toward
                                // heel and toe. Keep their identities as the foot rolls.
                                if let Some(dir) = forward {
                                    let along = dir.dot(p.truncate());
                                    for (i, z) in [-along, along].into_iter().enumerate() {
                                        let score = (0.5 * z - p.y) / weight;
                                        if score > best[i] {
                                            best[i] = score;
                                            pivots[i] = points.len();
                                        }
                                    }
                                }
                                // The heel can blend into the shin. Measure that
                                // contribution about the ankle, not the knee.
                                let heel = c.truncate() - ankle_local * c.w;
                                points.push((a.truncate() / weight, b / weight, heel / weight));
                            }
                        }
                    }
                }
            }
            if !points.is_empty() {
                self.soles.push(Sole {
                    foot,
                    toe,
                    shin,
                    points,
                    pivots: (pivots[0] != pivots[1]).then_some(pivots),
                });
            }
        }
    }

    pub(super) fn sole(&self, foot: u32) -> Option<&Sole> {
        self.soles.iter().find(|s| s.foot == foot)
    }
}

impl Sole {
    pub fn shin_offset(&self, pivot: usize) -> Option<Vec3> {
        let offset = self.points[self.pivots?[pivot]].2;
        (offset != Vec3::ZERO).then_some(offset)
    }

    pub fn roll(&self, pose: &[Trs]) -> Option<[Vec3; 2]> {
        let foot = pose[self.foot as usize];
        let toe = pose[self.toe as usize];
        let shin = pose[self.shin as usize];
        Some(self.pivots?.map(|i| {
            let (p, q, r) = self.points[i];
            foot.rotation * (foot.scale * p)
                + toe.rotation * (toe.scale * q.truncate())
                + (toe.translation - foot.translation) * q.w
                + shin.rotation * (shin.scale * r)
        }))
    }

    /// Project the plane into each joint instead of skinning the entire
    /// shoe. The foot and toe tilt together, but the shin does not.
    pub fn depth(&self, pose: &[Trs], up: Vec3, tilt: Quat) -> f32 {
        let foot = pose[self.foot as usize];
        let toe = pose[self.toe as usize];
        let shin = pose[self.shin as usize];
        let normal = tilt.conjugate() * up;
        let a = (foot.rotation.conjugate() * normal) * foot.scale;
        let b = ((toe.rotation.conjugate() * normal) * toe.scale)
            .extend(normal.dot(toe.translation - foot.translation));
        let c = (shin.rotation.conjugate() * up) * shin.scale;
        self.points
            .iter()
            .map(|(p, q, r)| -a.dot(*p) - b.dot(*q) - c.dot(*r))
            .fold(f32::NEG_INFINITY, f32::max)
    }
}
