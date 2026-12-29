//! The world → `RenderScene` extraction and the renderer a host attached.
//!
//! Rendering reads the world after the tick and never writes it back
//! (AGENTS.md: rendering never feeds back into simulation). Everything here
//! takes the world shared, so the probe's `Capture` hook can extract the
//! frame of the current tick from the `&World` it is handed.
//!
//! What is drawn:
//! - entities with `og.Model` (a loaded glTF's default scene) at their world
//!   transform, composed from `og.Transform` down the `og.Parent` chain;
//! - entities with `og.Mesh` (geometry and material handles), when og-core
//!   can register its bool fields;
//! - the brightest `og.DirectionalLight` (`og_render::key_light`; else the
//!   renderer's default sun), the
//!   `og.PointLight` / `og.SpotLight` (og-render culls and clusters them);
//! - the `og.Camera` and `og.RenderSettings` resources;
//! - the text `og.render.text` queued during the tick, drawn from the
//!   glyph atlas its characters are rastered into.

mod frame;
mod hierarchy;
pub(crate) mod kept;
mod sway;

use crate::{
    author::review, bind::modules, bind::skeleton2d, bind::terrain, bind::video, present::art,
    present::atmosphere, present::baked, present::environment, present::feel, present::fx,
    present::geometry, present::interpolate, present::probes, present::views, world::assets,
};
pub(crate) use frame::{Seeded, SolidMesh, Touch, chip_id, chip_meshes, extract, push_piece};
pub use hierarchy::Hierarchy;
pub(crate) use hierarchy::{Blend, PacedFrame, blend};
pub(crate) use kept::KeptModels;
pub(crate) use sway::SwayModel;

use crate::host::codec::{Cells, Col, ColRow, Layout, Rec, Slot as FieldSlot};
use glam::{Mat4, Quat, Vec3};
use og_core::IdMap;
use og_ecs::{Entity, World};
use og_render::{MaterialHandle, MeshHandle, RenderScene};
use serde_json::Value;

mod backend;
mod columns;
mod state;

pub use backend::*;
pub(crate) use columns::*;
pub(crate) use state::*;

/// The IDL `AoResolutionSetting`'s variants, in order: RenderSettings.aoResolution.
const AO_RESOLUTION_SETTINGS: &[&str] = &["postEffects", "full", "half"];

/// RenderSettings.aoResolution's variant for a quality's AO resolution.
pub(crate) fn ao_resolution_setting(r: Option<og_render::AoResolution>) -> &'static str {
    AO_RESOLUTION_SETTINGS[match r {
        None => 0,
        Some(og_render::AoResolution::Full) => 1,
        Some(og_render::AoResolution::Half) => 2,
    }]
}

/// The IDL `Upscaler`'s variants, in order (RenderSettings.upscaler).
const UPSCALERS: &[&str] = &["taau", "fsr3", "auto"];

/// RenderSettings.upscaler's variant for a quality's upscaler.
pub(crate) fn upscaler_setting(u: og_render::Upscaler) -> &'static str {
    UPSCALERS[match u {
        og_render::Upscaler::Taau => 0,
        og_render::Upscaler::Fsr3 => 1,
        og_render::Upscaler::Auto => 2,
    }]
}

/// The IDL `TerrainQualitySetting`'s variant for a terrain quality
/// (RenderSettings.terrainQuality).
pub(crate) fn terrain_quality_setting(q: og_render::TerrainQuality) -> &'static str {
    match q {
        og_render::TerrainQuality::Low => "low",
        og_render::TerrainQuality::Medium => "medium",
        og_render::TerrainQuality::High => "high",
    }
}

/// The IDL `GraphicsQuality`'s variant for a preset (RenderSettings.waterQuality).
pub(crate) fn graphics_quality_setting(q: og_render::QualityPreset) -> &'static str {
    match q {
        og_render::QualityPreset::Low => "low",
        og_render::QualityPreset::Medium => "medium",
        og_render::QualityPreset::High => "high",
    }
}

/// RenderCapabilities.upscalers: the upscalers a device with `caps` draws
/// (FSR 3.1 is compute passes; `auto` draws one of these).
pub(crate) fn upscalers(caps: og_render::Caps) -> &'static [&'static str] {
    if caps.contains(og_render::Caps::COMPUTE) {
        &UPSCALERS[..2]
    } else {
        &UPSCALERS[..1]
    }
}

/// The layouts of the drawing components the engine registered.
#[derive(Default)]
pub(crate) struct DrawLayouts {
    pub model: Option<Layout>,
    pub mesh: Option<Layout>,
    pub directional: Option<Layout>,
    pub point: Option<Layout>,
    pub spot: Option<Layout>,
    /// og.RectLight (area lights).
    pub rect: Option<Layout>,
    /// The effect records (`crate::present::fx`).
    pub fx: crate::present::fx::FxLayouts,
    /// The atmosphere's and the physics extras' records (`crate::present::atmosphere`).
    pub atmo: crate::present::atmosphere::AtmoLayouts,
    /// og.Environment (`crate::present::environment`).
    pub environment: Option<Layout>,
    /// og.Terrain and og.GroundCover with its forms (`crate::bind::terrain`;
    /// the 2D profile draws neither).
    pub terrain: Option<Layout>,
    pub cover: Option<Layout>,
    pub cover_blades: Option<Layout>,
    pub cover_mesh: Option<Layout>,
    pub cover_model: Option<Layout>,
    pub stamp: Option<Layout>,
    /// og.CoverPusher (`crate::bind::terrain`, the trample map).
    pub cover_pusher: Option<Layout>,
    /// og.Weathered (`crate::bind::weathered`).
    pub weathered: Option<Layout>,
    /// og.RigidBody and og.CharacterController: what moves by itself keeps
    /// its edges (`crate::present::seam`).
    pub body: Option<Layout>,
    pub character: Option<Layout>,
    /// og.WindowLight, and og.Resident for who is at home
    /// (`crate::present::windows`).
    pub window_light: Option<Layout>,
    pub resident: Option<Layout>,
    /// og.CoverClearing (`crate::bind::terrain`): where nothing grows.
    pub cover_clearing: Option<Layout>,
    /// og.Collider: what CPU-simulated particles bounce off.
    pub collider: Option<Layout>,
    /// og.ForceField: what particles with `forceFields` are accelerated by.
    pub force_field: Option<Layout>,
    /// og.Lines and og.Points (`crate::present::geometry`).
    pub lines: Option<Layout>,
    pub points: Option<Layout>,
    /// og.ReflectionProbe (`crate::present::probes`).
    pub probe: Option<Layout>,
    /// og.IrradianceRegion
    /// (`crate::present::probes::extract_irradiance_regions`).
    pub irradiance_region: Option<Layout>,
    /// og.Volume: the box of a reflection probe or irradiance region on its
    /// entity.
    pub volume: Option<Layout>,
    /// og.SightMap (`crate::bind::sight`): the fog of war's look.
    pub sight: Option<Layout>,
    /// og.Interpolation (`crate::present::interpolate`).
    pub interpolation: Option<Layout>,
    /// og.WorldOrigin (R12): the render origin's grid is in the absolute world.
    pub origin: Option<Layout>,
    /// og.CameraView and og.Mirror (`crate::present::views`).
    pub views: crate::present::views::ViewLayouts,
    /// The engine's physics, for the debug view (`crate::present::geometry`).
    pub physics: Option<og_physics::PhysicsSystem>,
    pub engine: u32,
}

/// The layouts extraction reads, from an engine's registered records.
pub(crate) fn extract_layouts(
    eng: &crate::engine::Engine,
) -> (Option<Layout>, Option<Layout>, DrawLayouts) {
    let st = eng.state.borrow();
    let get = |n: &str| st.layouts.get(n).cloned();
    (
        get("og.Camera"),
        get("og.RenderSettings"),
        DrawLayouts {
            model: get("og.Model"),
            mesh: get("og.Mesh"),
            directional: get("og.DirectionalLight"),
            point: get("og.PointLight"),
            spot: get("og.SpotLight"),
            rect: get("og.RectLight"),
            fx: super::fx::FxLayouts::from(get),
            atmo: super::atmosphere::AtmoLayouts::from(get, st.physics.clone()),
            environment: get("og.Environment"),
            terrain: get("og.Terrain"),
            cover: get("og.GroundCover"),
            cover_blades: get("og.CoverBlades"),
            cover_mesh: get("og.CoverMesh"),
            cover_model: get("og.CoverModel"),
            stamp: get("og.TerrainStamp"),
            cover_pusher: get("og.CoverPusher"),
            weathered: get(crate::bind::weathered::NAME),
            body: get("og.RigidBody"),
            character: get("og.CharacterController"),
            window_light: get(crate::present::windows::STATE),
            resident: get(crate::bind::town::RESIDENT),
            cover_clearing: get("og.CoverClearing"),
            collider: get("og.Collider"),
            force_field: get("og.ForceField"),
            lines: get("og.Lines"),
            points: get("og.Points"),
            probe: get("og.ReflectionProbe"),
            irradiance_region: get("og.IrradianceRegion"),
            volume: get("og.Volume"),
            sight: get(crate::bind::sight::MAP),
            interpolation: get("og.Interpolation"),
            origin: get(crate::world::origin::RESOURCE),
            views: super::views::ViewLayouts::from(get),
            physics: st.physics.clone(),
            engine: eng.id,
        },
    )
}
