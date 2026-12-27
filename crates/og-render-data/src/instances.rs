//! Instance sets: placed copies of a few kinds at 32 bytes each, what
//! `file.scatter` cooks, og-worldgen's place stages emit and og-render's
//! scatter draws.
//!
//! A set is its origin in metres (f64, so a set far from the world's origin
//! keeps its precision) and its instances, each placed in metres from it.
//! Its blob is the origin's three f64, the instance count as a u32, then
//! the instances as they are in memory, all little-endian.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use og_core::half::{f16_to_f32, f32_to_f16};
use std::sync::OnceLock;

/// What a kind of instance is at run time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Drawn only: nothing in the simulation sees it.
    #[default]
    Draw,
    /// Drawn, and a fixed collider of its kind's shape stands at each one.
    Collide,
    /// Each one is an entity of the scene.
    Entity,
}

/// One placed copy: 32 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Instance {
    /// Metres from its set's origin.
    pub position: [f32; 3],
    /// A unit quaternion (x, y, z, w), each component `round(q · 32767)`.
    pub rotation: [i16; 4],
    /// Its scale along its own x, y and z, as IEEE half floats.
    pub scale: [u16; 3],
    /// Its kind: an index into the kinds of whatever draws the set.
    pub kind: u16,
    /// The game's bits for it.
    pub tags: u32,
}

const _: () = assert!(std::mem::size_of::<Instance>() == 32);

impl Instance {
    /// The instance at `position` turned by `rotation` (normalised) and
    /// scaled by `scale`, both quantised as stored. Scalar arithmetic in a
    /// fixed order, so every host stores the same bits.
    pub fn new(position: Vec3, rotation: Quat, scale: Vec3, kind: u16, tags: u32) -> Instance {
        let [x, y, z, w] = rotation.to_array();
        let len = (x * x + y * y + z * z + w * w).sqrt();
        let snorm = |v: f32| ((v / len).clamp(-1.0, 1.0) * 32767.0).round() as i16;
        Instance {
            position: position.to_array(),
            rotation: [snorm(x), snorm(y), snorm(z), snorm(w)],
            scale: scale.to_array().map(f32_to_f16),
            kind,
            tags,
        }
    }

    /// Its rotation, normalised again from the stored components.
    pub fn rotation(&self) -> Quat {
        let [x, y, z, w] = self.rotation.map(|v| f32::from(v) / 32767.0);
        Quat::from_xyzw(x, y, z, w).normalize()
    }

    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.scale.map(f16_to_f32))
    }

    /// Its transform from its kind's model space to the set's.
    pub fn transform(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            self.scale(),
            self.rotation(),
            Vec3::from_array(self.position),
        )
    }
}

/// Instances placed about an origin.
#[derive(Debug, Default)]
pub struct InstanceSet {
    /// Where its instances' positions are measured from, in metres.
    pub origin: [f64; 3],
    pub instances: Vec<Instance>,
    extent: OnceLock<Option<(Vec3, Vec3)>>,
}

/// A copy is often made to be changed: it measures its own extent.
impl Clone for InstanceSet {
    fn clone(&self) -> Self {
        InstanceSet::new(self.origin, self.instances.clone())
    }
}

impl PartialEq for InstanceSet {
    fn eq(&self, other: &Self) -> bool {
        self.origin == other.origin && self.instances == other.instances
    }
}

impl InstanceSet {
    pub fn new(origin: [f64; 3], instances: Vec<Instance>) -> InstanceSet {
        InstanceSet {
            origin,
            instances,
            extent: OnceLock::new(),
        }
    }

    /// The box its instances' positions span, from its origin; `None`
    /// without instances. Measured once, when first asked for: a frame asks
    /// for every plant drawn from the set, and a set in use is shared, so it
    /// no longer changes.
    pub fn extent(&self) -> Option<(Vec3, Vec3)> {
        *self.extent.get_or_init(|| {
            self.instances.iter().fold(None, |b, i| {
                let p = Vec3::from_array(i.position);
                Some(b.map_or((p, p), |(lo, hi): (Vec3, Vec3)| (lo.min(p), hi.max(p))))
            })
        })
    }

    /// Its blob (see the module's doc).
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(28 + self.instances.len() * 32);
        for o in self.origin {
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&(self.instances.len() as u32).to_le_bytes());
        for i in &self.instances {
            for p in i.position {
                out.extend_from_slice(&p.to_le_bytes());
            }
            for r in i.rotation {
                out.extend_from_slice(&r.to_le_bytes());
            }
            for s in i.scale {
                out.extend_from_slice(&s.to_le_bytes());
            }
            out.extend_from_slice(&i.kind.to_le_bytes());
            out.extend_from_slice(&i.tags.to_le_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<InstanceSet, String> {
        let head = bytes
            .get(..28)
            .ok_or("an instance set is shorter than its header")?;
        let f64_at = |k: usize| f64::from_le_bytes(head[k..k + 8].try_into().unwrap());
        let origin = [f64_at(0), f64_at(8), f64_at(16)];
        let count = u32::from_le_bytes(head[24..28].try_into().unwrap()) as usize;
        let body = &bytes[28..];
        if count.checked_mul(32) != Some(body.len()) {
            return Err(format!(
                "an instance set of {count} instances holds {} bytes of them",
                body.len()
            ));
        }
        let instances = body
            .as_chunks::<32>()
            .0
            .iter()
            .map(|b| {
                let f = |k: usize| f32::from_le_bytes(b[k..k + 4].try_into().unwrap());
                let i = |k: usize| i16::from_le_bytes(b[k..k + 2].try_into().unwrap());
                let u = |k: usize| u16::from_le_bytes(b[k..k + 2].try_into().unwrap());
                Instance {
                    position: [f(0), f(4), f(8)],
                    rotation: [i(12), i(14), i(16), i(18)],
                    scale: [u(20), u(22), u(24)],
                    kind: u(26),
                    tags: u32::from_le_bytes(b[28..32].try_into().unwrap()),
                }
            })
            .collect();
        Ok(InstanceSet::new(origin, instances))
    }
}
