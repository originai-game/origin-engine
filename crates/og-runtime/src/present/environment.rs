//! Cooked environment maps (IDL `load.environment`, `render.Environment`):
//! an environment blob decoded into og-render's `EnvironmentMapData`
//! and added to the renderer once per path; og.Environment picks the map a
//! frame is lit by (`RenderScene::environment_map`) and whether it is the
//! background.
//!
//! The blob is read like any other: from the boot bundle (the web host
//! fetched it with the bundle's other files before the engine started), or
//! from a streaming group's pack once the group is resident. A map whose
//! group is not resident yet is pending: its handle is live, the sky lights
//! the scene, and the map is added at the first tick boundary its pack is
//! there ([`resolve`]). When the group unloads, `crate::world::stream` removes the
//! map from the renderer and makes its handle pending again (kept, with a
//! warning, while og.Environment still lights the frame with it).

use crate::engine::Engine;
use crate::host::wire::record;
use crate::present::extract::RenderState;
use og_ecs::World;
use std::collections::BTreeMap;

/// The environment maps an engine loaded.
#[derive(Default)]
pub(crate) struct EnvState {
    /// By load index: the asset id and its map once added.
    pub maps: Vec<(String, Option<og_render::EnvironmentMapHandle>)>,
    pub by_path: BTreeMap<String, usize>,
    pub map_bundles: BTreeMap<usize, usize>,
}

/// Decodes `id` and adds it to the renderer, when its bytes can be read.
fn add(eng: &Engine, id: &str) -> Result<og_render::EnvironmentMapHandle, String> {
    let map = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(id)?;
        bundle
            .environment(id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    Ok(eng.render.borrow_mut().scene.add_environment_map(map))
}

/// `og.load.environment`: the map's load index (its handle's).
pub(crate) fn load(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.render.borrow().env.by_path.get(&id) {
        return Ok(i);
    }
    let (group, owner) = {
        let assets = eng.assets.borrow();
        (assets.group_of(&id), assets.source(&id, None).ok())
    };
    let handle = match group {
        // In a streaming group's pack: pending until the group is resident.
        Some(_) => add(eng, &id).ok(),
        None => Some(add(eng, &id)?),
    };
    let mut rs = eng.render.borrow_mut();
    rs.env.maps.push((id.clone(), handle));
    let i = rs.env.maps.len() - 1;
    rs.env.by_path.insert(id, i);
    if let Some(b) = owner {
        rs.env.map_bundles.insert(i, b);
    }
    Ok(i)
}

/// `og.load.environmentSun`: the sun the cook took out of the map's image.
pub(crate) fn sun(
    eng: &Engine,
    index: Option<usize>,
    rotation: f32,
    intensity: f32,
) -> Result<og_render::EnvironmentSun, String> {
    let rs = eng.render.borrow();
    let (id, handle) = index
        .and_then(|i| rs.env.maps.get(i))
        .ok_or("not an environment map og.load.environment answered")?;
    let map = handle
        .and_then(|h| rs.scene.environment_map_data(h))
        .ok_or_else(|| {
            format!("{id} is not loaded: its streaming group is not resident (og.stream.status)")
        })?;
    let mut sun = map.sun;
    sun.direction = (og_core::math::quat_from_axis_angle(og_core::glam::Vec3::Y, rotation)
        * og_core::glam::Vec3::from_array(sun.direction))
    .to_array();
    // In suns, as og.DirectionalLight.intensity counts them.
    sun.intensity *= intensity.max(0.0) / og_render::SUN_ILLUMINANCE;
    Ok(sun)
}

/// At a tick boundary: adds the pending maps whose pack is now resident.
pub(crate) fn resolve(eng: &Engine) {
    let pending: Vec<(usize, String)> = {
        let rs = eng.render.borrow_detached();
        rs.env
            .maps
            .iter()
            .enumerate()
            .filter(|(_, (_, h))| h.is_none())
            // Cooked loads only: an uncooked map released is never re-added.
            .filter(|(i, (id, _))| rs.env.by_path.get(id) == Some(i))
            .map(|(i, (id, _))| (i, id.clone()))
            .collect()
    };
    for (i, id) in pending {
        if let Ok(h) = add(eng, &id) {
            eng.render.borrow_mut().env.maps[i].1 = Some(h);
        }
    }
}

/// og.Environment into the frame: the sky light's strength (1 without the
/// resource; the day-night cycle and the clouds scale it after), the map,
/// its turn, and the background when asked. Runs after the camera's
/// background, which a map's background replaces.
pub(crate) fn extract(world: &World, rs: &mut RenderState) {
    rs.scene.lighting.environment.intensity = 1.0;
    rs.scene.lighting.environment_map = None;
    rs.scene.lighting.environment.background_blurriness = 0.0;
    rs.scene.lighting.environment.ground = None;
    let Some(v) = crate::present::extract::read_resource::<record::Environment>(
        world,
        rs.draw.environment.as_ref(),
    ) else {
        return;
    };
    rs.scene.lighting.environment.intensity = v.intensity.max(0.0);
    rs.scene.lighting.environment.background_blurriness = v.background_blurriness.clamp(0.0, 1.0);
    let height = v.ground_height;
    if height > 0.0 {
        rs.scene.lighting.environment.ground = Some(og_render::GroundProjection {
            height,
            radius: v.ground_radius,
            center: v.ground_center,
            shadows: v.ground_shadows.clamp(0.0, 1.0),
        });
    }
    let live = |h: u64| {
        crate::world::assets::index_of(h as f64)
            .and_then(|i| rs.env.maps.get(i))
            .and_then(|(_, h)| *h)
    };
    let Some(map) = live(v.map) else {
        return;
    };
    // Live maps only: a pending one (its group not resident) is no blend.
    let blend = live(v.blend_to).map(|to| og_render::EnvironmentBlend {
        to,
        weight: v.blend_weight,
    });
    rs.scene.lighting.environment_map = Some(og_render::EnvironmentMap {
        map,
        rotation: v.rotation,
        background_intensity: v.background_intensity.max(0.0),
        blend,
    });
    if v.background {
        rs.scene.lighting.environment.background = og_render::Background::Sky;
    }
}
