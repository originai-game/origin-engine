//! `assets-gltf-lights`: a glTF's punctual lights through the cook.

use super::gltf::{add_model, model};
use crate::registry::GfxScene;
use glam::Vec3;
use og_cook::runtime::CookedModel;
use og_render::{Background, Camera, DirectionalLight, LightDesc, LightKind, RenderScene};

/// The model's lights as og-runtime spawns them (`og_runtime` assets'
/// `model_lights`, then the frame's extraction): glTF's point and spot
/// lights as local lights (range 0, infinite, ends where the radiance
/// falls to 0.01; the spot's outer cone its angle, `1 - inner / outer`
/// its penumbra), its directional light as the scene's sun. Each shines
/// along its node's -Z.
fn model_lights(model: &CookedModel, scene: &mut RenderScene) {
    use og_cook::format::light;
    let world = model.node_world();
    for l in &model.lights {
        let (_, rotation, position) = world[l.node].to_scale_rotation_translation();
        let direction = rotation * Vec3::NEG_Z;
        let color = Vec3::from(l.color);
        let range = if l.range > 0.0 {
            l.range
        } else {
            (l.intensity.max(0.0) / 0.01).sqrt().max(0.01)
        };
        let kind = match l.kind {
            light::DIRECTIONAL => {
                scene.lighting.light = DirectionalLight {
                    direction_to_light: -direction,
                    color,
                    intensity: l.intensity,
                    ..Default::default()
                };
                continue;
            }
            light::SPOT => {
                let [inner, outer] = l.cone;
                LightKind::Spot {
                    direction,
                    angle_degrees: outer.to_degrees(),
                    penumbra: if outer > 0.0 {
                        (1.0 - inner / outer).clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                }
            }
            _ => LightKind::Point,
        };
        scene.lighting.lights.push(LightDesc {
            kind,
            position,
            color,
            intensity: l.intensity,
            range,
            radius: 0.0,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Movable,
        });
    }
}

/// `KHR_lights_punctual` carried through the cook (`CookedModel::lights`)
/// and lit as og-runtime spawns a model's lights ([`model_lights`]): a dark
/// floor with a box at its middle, a warm point light of infinite range
/// on the left (its pool reaching as far as og-runtime's reach for it), a
/// cool spot pointing down on the right (a disc with a soft rim), and a
/// dim directional light from the front, the scene's sun, lighting the
/// box's top and front.
pub(super) fn lights(g: &mut GfxScene) -> Result<(), String> {
    let model = model("lights")?;
    let mut scene = RenderScene::new();
    let parts = add_model(&mut scene, &model)?;
    for &(mesh, material, at) in &parts.parts {
        scene.add_instance(mesh, material, at);
    }
    model_lights(&model, &mut scene);
    // Next to no light but the model's (a dim environment, a near-black
    // background): the point and spot lights' pools are what this frame
    // shows.
    scene.lighting.environment.intensity = 0.05;
    scene.lighting.environment.background = Background::Color(Vec3::new(0.02, 0.02, 0.03));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 5.5, 8.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
