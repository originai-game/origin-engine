//! Clouds from up in the air: over a low layer, and inside a field of
//! towering cumulus.

use crate::registry::GfxScene;
use crate::sky_scenes::{clouded, physical_sky_scene};
use glam::Vec3;
use og_render::{CloudKind, CloudLayer, Clouds, PhysicalAtmosphere, RenderScene};

/// `clouds-aloft`: from 3600 m over the low layer at 15:00, looking down
/// 15° along the colonnade's bearing: a sea of stratus (half of the layer)
/// with cumulus heaps standing out of it, their tops lit, the sea's flat
/// top shaded where the heaps cast on it, the land through its gaps far
/// below (the march from over the layer, clouds_shape.wgsl and
/// sky_look.wgsl seeing their tops).
pub(super) fn aloft(g: &mut GfxScene) -> Result<(), String> {
    g.scene = sky_view(
        clouded(
            physical_sky_scene(15.0, PhysicalAtmosphere::EARTH, false),
            low(CloudLayer {
                mix_kind: CloudKind::Stratus,
                mix: 0.5,
                coverage: 0.6,
                ..CloudLayer::default()
            }),
        ),
        3600.0,
        -15.0,
    );
    Ok(())
}

/// `clouds-aloft@inside`: 2300 m up inside a field of towering cumulus
/// (congestus) at 14:00, looking 4° up between the towers: the march from
/// a point inside the layer (the near towers' sides close by, the far ones
/// fading into the layer's own light).
pub(super) fn inside(g: &mut GfxScene) -> Result<(), String> {
    g.scene = sky_view(
        clouded(
            physical_sky_scene(14.0, PhysicalAtmosphere::EARTH, false),
            low(CloudLayer {
                kind: CloudKind::Congestus,
                ..CloudLayer::default()
            }),
        ),
        2300.0,
        4.0,
    );
    Ok(())
}

/// og.Clouds' defaults with `low` for the low layer.
fn low(low: CloudLayer) -> Clouds {
    Clouds {
        low,
        ..Clouds::default()
    }
}

/// `scene`'s camera lifted `height` metres over the colonnade and pitched
/// `pitch` degrees up along the bearing it had, its far plane out past
/// the clouds.
pub(crate) fn sky_view(mut scene: RenderScene, height: f32, pitch: f32) -> RenderScene {
    let camera = &mut scene.frame.camera;
    let view = camera.target - camera.position;
    let bearing = Vec3::new(view.x, 0.0, view.z).normalize_or(Vec3::NEG_Z);
    let pitch = pitch.to_radians();
    camera.position = Vec3::new(0.0, height, 30.0);
    camera.target = camera.position + bearing * pitch.cos() + Vec3::Y * pitch.sin();
    camera.far = 100_000.0;
    scene
}
