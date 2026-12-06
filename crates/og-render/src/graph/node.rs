//! Render node abstractions and data-driven predicates for the 13 pre-graph
//! compute passes.
//!
//! Pure 2D scenes activate **zero** 3D pre-graph compute nodes (`PreGraphPredicates::any_active() == false`),
//! eliminating unconditional compute scheduling overhead on compute-capable devices.

use crate::Caps;
use crate::graph::{PassBuilder, PassKind};
use crate::post::FramePass;
use crate::scene::{Background, RenderScene};

/// Stable identifier for top-level render graph nodes.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeId {
    // 13 conditional Pre-Graph Compute nodes
    CrowdCull = 0,
    CullCounts,
    Wind,
    WaterFields,
    Trails,
    SkyLut,
    CloudShadow,
    Visual,
    Surfaces,
    TerrainCorners,
    CoverField,
    Grass,
    Scatter,
    // Core scene, main, post & after-graph families
    ScenePrep,
    MainPass,
    PostChain,
    AfterGraph,
}

/// Self-describing render node interface for strongly-typed graph composition.
pub trait RenderNode {
    fn id(&self) -> NodeId;
    fn pass_kind(&self) -> PassKind;
    fn required_caps(&self) -> Caps {
        Caps::NONE
    }
    fn is_active(&self, preds: &PreGraphPredicates) -> bool;
    fn declare(&self, builder: &mut PassBuilder<'_>);
}

/// Data-driven activation predicates for all 13 pre-graph compute passes.
///
/// Every field is `false` on a pure 2D scene (`Background::Color`, sprites/tiles,
/// no 3D terrains/water/foliage/crowds/clouds/surfaces/trails), guaranteeing
/// zero 3D pre-graph compute passes are queued in 2D games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PreGraphPredicates {
    pub crowd_cull: bool,
    pub cull_counts: bool,
    pub wind: bool,
    pub water_fields: bool,
    pub trails: bool,
    pub sky_lut: bool,
    pub cloud_shadow: bool,
    pub visual: bool,
    pub surfaces: bool,
    pub terrain_corners: bool,
    pub cover_field: bool,
    pub grass: bool,
    pub scatter: bool,
}

/// Runtime state inputs used beside `&RenderScene` to compute exact pre-graph
/// compute predicates without ever dropping active GPU work.
#[derive(Clone, Copy, Debug, Default)]
pub struct PreGraphRuntimeFlags {
    pub crowd_cull: bool,
    pub cull_counts: bool,
    pub wind_active: bool,
    pub trample_active: bool,
    pub gpu_trails_active: bool,
    pub sky_lut_pending: bool,
    pub cloud_shadow_pending: bool,
    pub visual_active: bool,
    pub surfaces_active: bool,
    pub terrain_draws_active: bool,
    pub cover_field_active: bool,
    pub grass_active: bool,
    pub scatter_active: bool,
}

impl PreGraphPredicates {
    /// Computes data-driven activation predicates from scene data alone (useful
    /// for offline/unit-test graph planning and 2D/3D classification).
    pub fn from_scene(scene: &RenderScene) -> Self {
        let has_water = !scene.world.water.is_empty();
        let has_terrains = !scene.world.terrains.is_empty();
        let has_grass = !scene.world.grass.is_empty();
        let has_scatters = !scene.world.scatters.is_empty();
        let has_crowds = !scene.objects.crowds.is_empty();
        let has_clouds = scene.atmosphere.clouds.is_some();
        let has_sky = matches!(scene.lighting.background(), Background::Procedural);
        let has_wind = !scene.atmosphere.wind_motors.is_empty()
            || !scene.atmosphere.grass_pushers.is_empty()
            || has_grass
            || has_scatters;
        let has_trails = !scene.effects.trails.is_empty();
        let has_visual = scene.mesh_visual.iter().any(Option::is_some);
        let has_surfaces = scene.mesh_surfaces.iter().any(Option::is_some);

        Self {
            crowd_cull: has_crowds,
            cull_counts: false,
            wind: has_wind,
            water_fields: has_water,
            trails: has_trails,
            sky_lut: has_sky,
            cloud_shadow: has_clouds,
            visual: has_visual,
            surfaces: has_surfaces,
            terrain_corners: has_terrains,
            cover_field: has_scatters || has_grass,
            grass: has_grass,
            scatter: has_scatters,
        }
    }

    /// Computes exact per-frame predicates combining scene contents and prepared
    /// renderer state flags.
    pub fn evaluate(scene: &RenderScene, rt: PreGraphRuntimeFlags) -> Self {
        Self {
            crowd_cull: rt.crowd_cull,
            cull_counts: rt.cull_counts,
            wind: rt.wind_active || rt.trample_active,
            water_fields: !scene.world.water.is_empty(),
            trails: rt.gpu_trails_active,
            sky_lut: rt.sky_lut_pending,
            cloud_shadow: rt.cloud_shadow_pending,
            visual: rt.visual_active,
            surfaces: rt.surfaces_active,
            terrain_corners: rt.terrain_draws_active,
            cover_field: rt.cover_field_active,
            grass: rt.grass_active,
            scatter: rt.scatter_active,
        }
    }

    /// Returns the active pre-graph passes in deterministic declaration order.
    pub fn active_passes(&self) -> Vec<FramePass> {
        let mut out = Vec::new();
        let pairs = [
            (self.crowd_cull, FramePass::CrowdCull),
            (self.cull_counts, FramePass::CullCounts),
            (self.wind, FramePass::Wind),
            (self.water_fields, FramePass::WaterFields),
            (self.trails, FramePass::Trails),
            (self.sky_lut, FramePass::SkyLut),
            (self.cloud_shadow, FramePass::CloudShadow),
            (self.visual, FramePass::Visual),
            (self.surfaces, FramePass::Surfaces),
            (self.terrain_corners, FramePass::TerrainCorners),
            (self.cover_field, FramePass::CoverField),
            (self.grass, FramePass::Grass),
            (self.scatter, FramePass::Scatter),
        ];
        for (on, pass) in pairs {
            if on {
                out.push(pass);
            }
        }
        out
    }

    #[inline]
    pub fn active_count(&self) -> usize {
        self.active_passes().len()
    }
}
