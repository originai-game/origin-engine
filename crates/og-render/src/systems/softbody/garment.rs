//! Draw-only linear-blend skinning and welded normal gathering. No solver
//! state is owned here; the tick supplies points and their pinned targets.

use crate::DeformedVertices;
use glam::{Mat4, Vec3};
use std::sync::Arc;

/// Simulation triangles and one barycentric displacement stencil per welded draw point.
#[derive(Clone, Debug, PartialEq)]
pub struct GarmentProxy {
    pub triangles: Vec<[u32; 3]>,
    pub bindings: Vec<([u32; 3], [f32; 3])>,
    /// Fitted clothing moves out from its corrected skin, before skinning.
    pub outward: Option<Vec<Vec3>>,
}

/// Immutable, welded drawing topology, in the model's authoring space.
#[derive(Clone, Debug, PartialEq)]
pub struct GarmentTopology {
    pub proxy: Option<Arc<GarmentProxy>>,
    pub rest: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub skin: Vec<([u16; 4], [f32; 4])>,
    pub triangles: Vec<[u32; 3]>,
    /// Each drawn vertex's welded point and normal-facing sign.
    pub vertices: Vec<(u32, f32)>,
}

/// A frame's garment presentation, including procedural motion's palette.
#[derive(Clone, Debug, PartialEq)]
pub struct GarmentDeformation {
    pub blend: f32,
    pub key: (u64, usize),
    pub topology: Arc<GarmentTopology>,
    pub palette: Arc<Vec<Mat4>>,
    /// World-space simulated points and their tick's skin targets.
    pub points: Arc<Vec<Vec3>>,
    pub targets: Arc<Vec<Vec3>>,
    pub world: Mat4,
    /// Converts a saved frame to the current instance's space for CPU fallback.
    pub output_transform: Mat4,
    /// Simulated on the GPU (og.Garment's SIMULATION_VISUAL): `points` are
    /// then the skinned targets and the renderer moves the points from
    /// there, for looks only; reach and pins are per welded point.
    pub visual: Option<Arc<crate::VisualBody>>,
}

impl GarmentDeformation {
    /// Coarse CPU fallback, preserving the original drawing algorithm.
    pub fn evaluate(&self) -> DeformedVertices {
        let t = &self.topology;
        let inverse = self.world.inverse();
        let outward = t.proxy.as_ref().and_then(|p| p.outward.as_ref());
        let mut authored = Vec::with_capacity(t.rest.len());
        let points: Vec<_> = t
            .rest
            .iter()
            .zip(&t.skin)
            .enumerate()
            .map(|(i, (r, (joints, weights)))| {
                let total: f32 = weights.iter().sum();
                let mut m = Mat4::IDENTITY;
                if total >= 1e-6 && !self.palette.is_empty() {
                    m = Mat4::ZERO;
                    for (j, w) in joints.iter().zip(weights) {
                        m += self.palette[(*j as usize).min(self.palette.len() - 1)] * (w / total);
                    }
                }
                authored.push(if outward.is_some() {
                    t.normals[i]
                } else {
                    m.transform_vector3(t.normals[i])
                });
                let delta = |k: usize| self.points[k] - self.targets[k];
                let offset = if let Some(proxy) = &t.proxy {
                    let (ids, weights) = proxy.bindings[i];
                    ids.into_iter()
                        .zip(weights)
                        .map(|(k, w)| delta(k as usize) * w)
                        .sum()
                } else {
                    delta(i)
                };
                let d = inverse.transform_vector3(offset) * self.blend;
                if let Some(directions) = outward {
                    let n = directions[i];
                    *r + n * d.dot(m.transform_vector3(n)).max(0.)
                } else {
                    m.transform_point3(*r) + d
                }
            })
            .collect();
        let mut normals = vec![Vec3::ZERO; points.len()];
        for &[a, b, c] in &t.triangles {
            let (a, b, c) = (a as usize, b as usize, c as usize);
            let face = (points[b] - points[a]).cross(points[c] - points[a]);
            let rest = (t.rest[b] - t.rest[a]).cross(t.rest[c] - t.rest[a]);
            for k in [a, b, c] {
                let sign = if rest.dot(t.normals[k]) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                normals[k] += if outward.is_some() {
                    t.normals[k] * rest.length() + (face - rest) * sign
                } else {
                    face * sign
                };
            }
        }
        for (i, n) in normals.iter_mut().enumerate() {
            let fixed = t.proxy.as_ref().is_some_and(|p| p.bindings[i].1 == [0.; 3]);
            let blend = if fixed { 0. } else { self.blend };
            let face = n.try_normalize().unwrap_or(t.normals[i]);
            *n = authored[i]
                .lerp(face, blend)
                .try_normalize()
                .unwrap_or(face);
        }
        DeformedVertices {
            positions: t
                .vertices
                .iter()
                .map(|&(i, _)| self.output_transform.transform_point3(points[i as usize]))
                .collect(),
            normals: t
                .vertices
                .iter()
                .map(|&(i, s)| normals[i as usize] * s)
                .collect(),
            garment: None,
        }
    }
}
