//! What stands at the instances of an og.Collider with `instances`, for
//! whatever meets colliders outside physics: the renderer's particles,
//! debris, visual bodies and fluids, and the particles a tick simulates.
//! Physics itself says where (`og_physics::instance_stands`), so none can
//! disagree with it. A stand is made again only when its set, its shape or
//! its scale is another: a still wood costs a look-up a frame.

use glam::{Mat4, Quat, Vec3};
use og_core::IdMap;
use og_physics::{Collider, InstancePose};
use og_render::{SceneCollider, Stand};
use std::sync::Arc;

/// A shape in its collider's own space, and the box it is within there.
pub(crate) type Bounded = (SceneCollider, (Vec3, Vec3));

/// An instanced collider's fields a stand is made from.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Placing {
    pub set: u64,
    pub kind: u32,
    pub offset: Vec3,
    pub quaternion: Quat,
    /// The entity's scale.
    pub scale: Vec3,
}

struct Kept {
    from: Placing,
    set: Arc<Vec<InstancePose>>,
    shape: SceneCollider,
    stand: Option<Arc<Stand>>,
    used: bool,
}

/// The stands of a world's colliders, by entity bits.
#[derive(Default)]
pub(crate) struct Stands(IdMap<u64, Kept>);

/// The instances registered with physics as `set`.
pub(crate) fn poses(engine: u32, set: u64) -> Option<Arc<Vec<InstancePose>>> {
    let eng = crate::engine::engine(engine).ok()?;
    let state = eng.state.borrow();
    state.physics_instances.get(&set).cloned()
}

impl Stands {
    /// The stand of `entity`'s collider, whose frame (its rotation and
    /// translation) is `frame`; `None` without an instance of its kind.
    pub(crate) fn collider(
        &mut self,
        entity: u64,
        from: Placing,
        set: Arc<Vec<InstancePose>>,
        (shape, bounds): Bounded,
        frame: Mat4,
    ) -> Option<SceneCollider> {
        let kept = self
            .0
            .get_mut(&entity)
            .filter(|k| k.from == from && Arc::ptr_eq(&k.set, &set) && k.shape == shape);
        let stand = match kept {
            Some(k) => {
                k.used = true;
                k.stand.clone()
            }
            None => {
                let c = Collider {
                    instance_kind: from.kind,
                    offset: from.offset,
                    quaternion: from.quaternion,
                    ..Collider::default()
                };
                let at = og_physics::instance_stands(&c, &set, from.scale)
                    .into_iter()
                    .map(|(at, turn, size)| Mat4::from_scale_rotation_translation(size, turn, at))
                    .collect();
                let stand = Stand::new(shape.clone(), bounds, at).map(Arc::new);
                self.0.insert(
                    entity,
                    Kept {
                        from,
                        set,
                        shape,
                        stand: stand.clone(),
                        used: true,
                    },
                );
                stand
            }
        };
        stand.map(|stand| SceneCollider::Stand {
            transform: frame,
            stand,
        })
    }

    /// Forgets the stands not asked for since the last call.
    pub(crate) fn sweep(&mut self) {
        self.0.retain(|_, k| std::mem::take(&mut k.used));
    }
}

/// Where an og.Collider without instances stands its shape: `offset` and
/// `quaternion` in the frame of an entity at `world`, scaled along the
/// shape's own axes, as physics scales it.
pub(crate) fn standing(world: &Mat4, offset: Vec3, quaternion: Quat) -> Mat4 {
    let (scale, turn, at) = world.to_scale_rotation_translation();
    Mat4::from_rotation_translation(turn, at)
        * Mat4::from_scale_rotation_translation(scale, quaternion, offset * scale)
}

/// A primitive og.Collider shape by its name, in its own space; `None` for
/// one that reads a mesh or that only physics has.
pub(crate) fn primitive(name: &str, size: Vec3, radius: f32, height: f32) -> Option<Bounded> {
    let tall = Vec3::Y * height * 0.5;
    let (shape, half) = match name {
        "box" => (
            SceneCollider::Box {
                transform: Mat4::IDENTITY,
                half_extents: size * 0.5,
            },
            size * 0.5,
        ),
        "sphere" => (
            SceneCollider::Sphere {
                center: Vec3::ZERO,
                radius,
            },
            Vec3::splat(radius),
        ),
        "capsule" => (
            SceneCollider::Capsule {
                a: -tall,
                b: tall,
                radius,
            },
            tall + Vec3::splat(radius),
        ),
        "cylinder" => (
            SceneCollider::Cylinder {
                transform: Mat4::IDENTITY,
                radius,
                half_height: height * 0.5,
            },
            Vec3::new(radius, height * 0.5, radius),
        ),
        _ => return None,
    };
    Some((shape, (-half, half)))
}
