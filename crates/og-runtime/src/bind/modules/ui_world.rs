//! og.ui's world-space members and what the
//! engine hands og-ui for them each tick: the camera anchored elements
//! project with and world panels' rays start from, and the poses of the
//! entities they sit on.
//!
//! The simulation never reads any of it: the UI's end reads og.Camera and
//! the entities' transforms after the game's systems, and writes nothing.

use super::*;
use og_audio::schema::{Parent, Transform};

/// What the UI's end reads to place world-space UI.
pub(crate) struct Feed {
    camera: Option<(og_ecs::SchemaId, crate::host::codec::Layout)>,
}

impl Feed {
    pub(crate) fn of(world: &World) -> Feed {
        let camera = world.id_by_name("og.Camera").ok().and_then(|id| {
            let schema = world.schema(id).ok()?;
            Some((
                id,
                crate::host::codec::Layout::from_schema(
                    schema,
                    crate::host::codec::RecordKind::Resource,
                ),
            ))
        });
        Feed { camera }
    }

    /// The UI's end system, reading what it places with.
    pub(crate) fn desc(&self, name: &str) -> SystemDesc {
        let mut d = SystemDesc::new(name).read::<Transform>().read::<Parent>();
        if self.camera.is_some() {
            d.reads.push("og.Camera".into());
        }
        d
    }

    /// The tick's camera on a `vp` surface, which anchored nodes project
    /// with; none without an og.Camera.
    pub(crate) fn view(
        &self,
        read: impl FnOnce(og_ecs::SchemaId) -> Option<Vec<u8>>,
        vp: &Viewport,
    ) -> Option<og_ui::view::WorldView> {
        let (id, layout) = self.camera.as_ref()?;
        let bytes = read(*id)?;
        let cam: crate::host::wire::record::Camera = layout.read(&bytes).ok()?;
        Some(crate::host::api::camera_of(
            &cam,
            vp.width.max(1.0),
            vp.height.max(1.0),
        ))
    }
}

/// Where an entity is by its bits, its parents' transforms and posed bone
/// attachment frames applied (`matrix`); `None` for a dead one or one without
/// a transform.
pub(crate) fn position(
    bits: u64,
    matrix: impl FnOnce(Entity) -> Option<og_core::glam::Mat4>,
) -> Option<og_core::glam::Vec3> {
    Some(
        matrix(Entity::from_bits(bits))?
            .to_scale_rotation_translation()
            .2,
    )
}
