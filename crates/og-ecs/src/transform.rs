//! The components every engine module shares: where an entity is
//! (`og.Transform`), what it is relative to (`og.Parent`) and how it moves
//! (`og.Velocity`). One Rust type for each, so physics, animation, audio
//! and navigation read and write the same rows through the same type; a
//! world that registered the schema from the IDL adopts it.

use og_core::Reflect;
use og_core::glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Where an entity is, relative to its parent (or the world).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Transform")]
pub struct Transform {
    /// The position, as three.js Object3D.position.
    #[reflect(unit = "m")]
    pub position: Vec3,
    /// The rotation, as three.js Object3D.quaternion.
    #[reflect(default = [0, 0, 0, 1])]
    pub quaternion: Quat,
    /// The scale, as three.js Object3D.scale.
    #[reflect(default = [1, 1, 1])]
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            position: Vec3::ZERO,
            quaternion: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    /// The authored local matrix, before any parent frame.
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quaternion, self.position)
    }

    /// An unrotated, unscaled transform at `position`.
    pub fn at(position: Vec3) -> Transform {
        Transform {
            position,
            ..Transform::default()
        }
    }
}

/// The entity this one's Transform is relative to. Set by SpawnDesc.parent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.Parent")]
pub struct Parent {
    /// The parent (an entity's bits).
    pub entity: u64,
}

/// The simulation world matrix written after posing an attachment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.MatrixWorld")]
pub struct MatrixWorld {
    /// The composed world matrix.
    pub matrix: Mat4,
}

/// Linear and angular velocity. Physics writes it back for dynamic bodies
/// every tick (and adds it to them when missing) and moves a kinematic
/// body by it; navigation steers an agent by it. Set it to launch or stop
/// a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.Velocity")]
pub struct Velocity {
    /// Metres per second (2D uses x and y).
    #[reflect(unit = "m/s", tunable)]
    pub linear: Vec3,
    /// Radians per second about each axis (2D uses z).
    #[reflect(unit = "rad/s", tunable)]
    pub angular: Vec3,
}

/// A module that supplies posed parent frames (animation sockets): frames
/// derived from the components it names and its own state.
pub trait ParentFrameSource: Send + Sync {
    /// A count the module bumps whenever its own state the frames derive
    /// from (poses, assets) changes. Not world state.
    fn serial(&self) -> u64;
    /// The frames, by child entity bits.
    fn frames(&self, world: &crate::World) -> og_core::Result<og_core::IdMap<u64, Mat4>>;
}

/// The installed source and the frames it last produced, with what they
/// were derived from. Derived state: never in a snapshot or the hash.
pub(crate) struct ParentFrames {
    reads: Vec<crate::SchemaId>,
    source: Box<dyn ParentFrameSource>,
    cache: std::cell::RefCell<Option<(FramesKey, og_core::IdMap<u64, Mat4>)>>,
}

/// Everything cached frames depend on: the world's structure and restores,
/// the source's serial, and the latest write to a component it reads.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FramesKey {
    structural: u64,
    restores: u64,
    serial: u64,
    written: u64,
}

impl crate::World {
    /// Installs the optional module that supplies posed parent frames,
    /// derived from components `reads` and the module's own state. Frames
    /// are derived from the module's snapshot state, never saved twice;
    /// they are computed once and shared by every reader until the world's
    /// structure, a column of `reads`, or the source's serial changes.
    pub fn set_parent_frames(
        &mut self,
        reads: Vec<crate::SchemaId>,
        source: impl ParentFrameSource + 'static,
    ) {
        self.parent_frames = Some(ParentFrames {
            reads,
            source: Box::new(source),
            cache: std::cell::RefCell::new(None),
        });
    }

    /// What frames derived now would depend on; `None` while a column of
    /// `reads` is borrowed for writing (frames are then derived uncached).
    fn frames_key(&self, pf: &ParentFrames) -> Option<FramesKey> {
        let mut written = 0;
        for arch in &self.archetypes {
            for &id in &pf.reads {
                let Some(position) = arch.position(id) else {
                    continue;
                };
                for c in arch.columns_of(position) {
                    written = written.max(arch.columns[c].try_borrow().ok()?.written());
                }
            }
        }
        Some(FramesKey {
            structural: self.structural,
            restores: self.restores,
            serial: pf.source.serial(),
            written,
        })
    }

    /// Calls `f` with the posed frames: the cached ones while nothing they
    /// derive from changed, else freshly derived (and cached).
    pub fn with_parent_frames<R>(
        &self,
        f: impl FnOnce(&og_core::IdMap<u64, Mat4>) -> R,
    ) -> og_core::Result<R> {
        let Some(pf) = &self.parent_frames else {
            return Ok(f(&og_core::IdMap::new()));
        };
        let key = self.frames_key(pf);
        if let Some(key) = key
            && let Some((cached, frames)) = &*pf.cache.borrow()
            && *cached == key
        {
            return Ok(f(frames));
        }
        let frames = pf.source.frames(self)?;
        let out = f(&frames);
        if let Some(key) = key {
            *pf.cache.borrow_mut() = Some((key, frames));
        }
        Ok(out)
    }

    /// Posed model-space frames between a parent and its child's local
    /// transform. Empty when no module supplies them.
    pub fn parent_frames(&self) -> og_core::Result<og_core::IdMap<u64, Mat4>> {
        self.with_parent_frames(Clone::clone)
    }

    /// The simulation matrix, including optional posed parent frames.
    pub fn matrix_world(&self, entity: crate::Entity) -> og_core::Result<Mat4> {
        self.with_parent_frames(|frames| {
            world_matrix(
                entity,
                frames,
                |e| {
                    self.get::<Parent>(e)
                        .ok()
                        .map(|p| crate::Entity::from_bits(p.entity))
                },
                |e| self.get::<Transform>(e).ok(),
            )
        })
    }
}

/// Whether this entity's chain passes through a posed frame.
pub fn under_parent_frame(
    entity: crate::Entity,
    frames: &og_core::IdMap<u64, Mat4>,
    parent_of: impl Fn(crate::Entity) -> Option<crate::Entity>,
) -> bool {
    if frames.is_empty() {
        return false;
    }
    let mut cur = entity;
    for _ in 0..=256 {
        if frames.contains_key(&cur.to_bits()) {
            return true;
        }
        match parent_of(cur) {
            Some(parent) => cur = parent,
            None => break,
        }
    }
    false
}

/// Compose a chain in root-to-leaf order, inserting a posed frame before
/// each authored local transform. Shared by simulation consumers.
pub fn world_matrix(
    entity: crate::Entity,
    frames: &og_core::IdMap<u64, Mat4>,
    parent_of: impl Fn(crate::Entity) -> Option<crate::Entity>,
    transform_of: impl Fn(crate::Entity) -> Option<Transform>,
) -> Mat4 {
    const STACK_CAP: usize = 32;
    let mut stack = [crate::Entity::from_bits(0); STACK_CAP];
    let mut stack_len = 0usize;
    let mut heap: Option<Vec<crate::Entity>> = None;
    let mut cur = entity;
    for _ in 0..=256 {
        if let Some(ref mut v) = heap {
            if v.contains(&cur) {
                break;
            }
            v.push(cur);
        } else if stack[..stack_len].contains(&cur) {
            break;
        } else if stack_len < STACK_CAP {
            stack[stack_len] = cur;
            stack_len += 1;
        } else {
            let mut v = Vec::with_capacity(STACK_CAP * 2);
            v.extend_from_slice(&stack);
            v.push(cur);
            heap = Some(v);
        }
        match parent_of(cur) {
            Some(p) => cur = p,
            None => break,
        }
    }
    let slice: &[crate::Entity] = match heap.as_deref() {
        Some(v) => v,
        None => &stack[..stack_len],
    };
    let mut matrix = Mat4::IDENTITY;
    for &e in slice.iter().rev() {
        if let Some(frame) = frames.get(&e.to_bits()) {
            matrix *= *frame;
        }
        if let Some(t) = transform_of(e) {
            matrix *= t.matrix();
        }
    }
    matrix
}
