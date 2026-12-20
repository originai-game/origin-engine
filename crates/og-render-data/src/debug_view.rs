//! Canonical diagnostic view modes (`Seam 5` single source of truth).
//!
//! Shared across `og-render`, `og-api`, `og-runtime`, and `og-probe` so no crate
//! maintains a partial duplicate enum. Replaces the legacy `View::lod_debug`
//! and `SceneObjects::lod_debug` bypasses with [`DebugView::Lod`].

use serde::{Deserialize, Serialize};

/// Pure objective diagnostic view rendered in place of or over the lit frame.
///
/// Contains zero taste judgments; every variant exposes raw shading, geometry,
/// temporal, or lighting facts for agent debugging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum DebugView {
    /// Normal lit rendering.
    #[default]
    None = 0,
    /// Shadow cascade coverage (RGB = cascades 0/1/2, black beyond).
    Cascades = 1,
    /// Screen-space ambient occlusion term (white = unoccluded).
    AmbientOcclusion = 2,
    /// Lit material base colour (albedo after maps and hooks), unlit.
    Albedo = 3,
    /// Diffuse image-based lighting contribution.
    IblDiffuse = 4,
    /// Specular image-based lighting contribution.
    IblSpecular = 5,
    /// Direct lighting contribution (directional, point, spot) with shadows.
    DirectLight = 6,
    /// Terrain triplanar projection weights with clipmap cell/morph overlay.
    Terrain = 7,
    /// Terrain strongest slope/control layer indexed colour.
    TerrainLayers = 8,
    /// Terrain normal-map mip footprint band per level.
    TerrainMip = 9,
    /// Dominant raw terrain layer XYZ projection weights without overlays.
    TerrainProjection = 10,
    /// Dominant raw layer XYZ vertical texel densities (`d / (1 + d)`).
    TerrainDensity = 11,
    /// Depth read by the AO pass as a per-metre fractional ramp.
    AoDepth = 12,
    /// Ambient occlusion term prior to depth-aware blur.
    AoRaw = 13,
    /// World-space surface normals mapped to `N * 0.5 + 0.5`.
    Normals = 14,
    /// Material channels: `R = roughness`, `G = metalness`, `B = ao`.
    RoughnessMetalness = 15,
    /// Linear view-space depth ramp (available independently of AO).
    LinearDepth = 16,
    /// Mesh wireframe overlay for topology and interpenetration inspection.
    Wireframe = 17,
    /// Additive fragment overdraw heatmap.
    Overdraw = 18,
    /// Screen-space motion vectors (RG = velocity, B = magnitude).
    MotionVectors = 19,
    /// TAA/FSR reactive mask grayscale visualisation.
    ReactiveMask = 20,
    /// OIT per-pixel transparent layer count heatmap (magenta = overflow).
    OitHeatmap = 21,
    /// Forward+ cluster light density heatmap.
    ClusterLights = 22,
    /// Level-of-detail colour coding (green/yellow/orange/red by LOD level).
    Lod = 23,
    /// The light on one pale matte material in place of each surface's own:
    /// form and lighting without colour, maps or gloss.
    Clay = 24,
}

impl DebugView {
    /// Every variant in canonical declaration order.
    pub const ALL: &'static [DebugView] = &[
        DebugView::None,
        DebugView::Cascades,
        DebugView::AmbientOcclusion,
        DebugView::Albedo,
        DebugView::IblDiffuse,
        DebugView::IblSpecular,
        DebugView::DirectLight,
        DebugView::Terrain,
        DebugView::TerrainLayers,
        DebugView::TerrainMip,
        DebugView::TerrainProjection,
        DebugView::TerrainDensity,
        DebugView::AoDepth,
        DebugView::AoRaw,
        DebugView::Normals,
        DebugView::RoughnessMetalness,
        DebugView::LinearDepth,
        DebugView::Wireframe,
        DebugView::Overdraw,
        DebugView::MotionVectors,
        DebugView::ReactiveMask,
        DebugView::OitHeatmap,
        DebugView::ClusterLights,
        DebugView::Lod,
        DebugView::Clay,
    ];

    /// Whether any diagnostic view is active.
    #[inline]
    pub const fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Canonical `camelCase` wire name matching `serde`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Cascades => "cascades",
            Self::AmbientOcclusion => "ambientOcclusion",
            Self::Albedo => "albedo",
            Self::IblDiffuse => "iblDiffuse",
            Self::IblSpecular => "iblSpecular",
            Self::DirectLight => "directLight",
            Self::Terrain => "terrain",
            Self::TerrainLayers => "terrainLayers",
            Self::TerrainMip => "terrainMip",
            Self::TerrainProjection => "terrainProjection",
            Self::TerrainDensity => "terrainDensity",
            Self::AoDepth => "aoDepth",
            Self::AoRaw => "aoRaw",
            Self::Normals => "normals",
            Self::RoughnessMetalness => "roughnessMetalness",
            Self::LinearDepth => "linearDepth",
            Self::Wireframe => "wireframe",
            Self::Overdraw => "overdraw",
            Self::MotionVectors => "motionVectors",
            Self::ReactiveMask => "reactiveMask",
            Self::OitHeatmap => "oitHeatmap",
            Self::ClusterLights => "clusterLights",
            Self::Lod => "lod",
            Self::Clay => "clay",
        }
    }

    /// Parses a canonical `camelCase` name into a [`DebugView`].
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "cascades" => Some(Self::Cascades),
            "ambientOcclusion" => Some(Self::AmbientOcclusion),
            "albedo" => Some(Self::Albedo),
            "iblDiffuse" => Some(Self::IblDiffuse),
            "iblSpecular" => Some(Self::IblSpecular),
            "directLight" => Some(Self::DirectLight),
            "terrain" => Some(Self::Terrain),
            "terrainLayers" => Some(Self::TerrainLayers),
            "terrainMip" => Some(Self::TerrainMip),
            "terrainProjection" => Some(Self::TerrainProjection),
            "terrainDensity" => Some(Self::TerrainDensity),
            "aoDepth" => Some(Self::AoDepth),
            "aoRaw" => Some(Self::AoRaw),
            "normals" => Some(Self::Normals),
            "roughnessMetalness" => Some(Self::RoughnessMetalness),
            "linearDepth" => Some(Self::LinearDepth),
            "wireframe" => Some(Self::Wireframe),
            "overdraw" => Some(Self::Overdraw),
            "motionVectors" => Some(Self::MotionVectors),
            "reactiveMask" => Some(Self::ReactiveMask),
            "oitHeatmap" => Some(Self::OitHeatmap),
            "clusterLights" => Some(Self::ClusterLights),
            "lod" => Some(Self::Lod),
            "clay" => Some(Self::Clay),
            _ => None,
        }
    }

    /// Shader uniform integer code (`FrameUniform.debug_mode` / `light_color.w`).
    #[inline]
    pub const fn shader_code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Cascades => 1,
            Self::AmbientOcclusion | Self::AoDepth | Self::AoRaw => 2,
            Self::Albedo => 3,
            Self::IblDiffuse => 4,
            Self::IblSpecular => 5,
            Self::DirectLight => 6,
            Self::Terrain => 7,
            Self::TerrainLayers => 8,
            Self::TerrainMip => 9,
            Self::TerrainProjection => 10,
            Self::TerrainDensity => 11,
            Self::Normals => 13,
            Self::RoughnessMetalness => 14,
            Self::LinearDepth => 15,
            Self::Wireframe => 16,
            Self::Overdraw => 17,
            Self::MotionVectors => 18,
            Self::ReactiveMask => 19,
            Self::OitHeatmap => 20,
            Self::ClusterLights => 21,
            Self::Lod => 22,
            Self::Clay => 23,
        }
    }

    /// `FrameUniform.light_color.w` floating-point code read by lit WGSL shaders.
    /// 0 for [`Self::Lod`]: its draws shade as usual under their level's tint
    /// (`FrameUniform.drawn.y`, meshlet.wgsl's look), which a lit shader's
    /// unsupported-view checker would replace.
    #[inline]
    pub const fn lit_code(self) -> f32 {
        match self {
            Self::Lod => 0.0,
            _ => self.shader_code() as f32,
        }
    }

    /// `FxPostUniform.cam.w`: AO pass override code (0 = term, 1 = depth ramp, 2 = raw AO).
    #[inline]
    pub const fn ao_code(self) -> f32 {
        match self {
            Self::AoDepth => 1.0,
            Self::AoRaw => 2.0,
            _ => 0.0,
        }
    }

    /// Whether any surface draws this view. The others are names only:
    /// every 3D surface shows the unsupported checker under them.
    pub const fn draws(self) -> bool {
        matches!(
            self,
            Self::Cascades
                | Self::AmbientOcclusion
                | Self::Albedo
                | Self::IblDiffuse
                | Self::IblSpecular
                | Self::DirectLight
                | Self::Terrain
                | Self::TerrainLayers
                | Self::TerrainMip
                | Self::TerrainProjection
                | Self::TerrainDensity
                | Self::AoDepth
                | Self::AoRaw
                | Self::Normals
                | Self::Lod
                | Self::Clay
        )
    }

    /// Whether this view enables LOD colour-coding on clustered/meshlet and model draws.
    #[inline]
    pub const fn is_lod(self) -> bool {
        matches!(self, Self::Lod)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_variants_round_trip_name_and_serde() {
        assert_eq!(DebugView::ALL.len(), 25);
        assert_eq!(DebugView::default(), DebugView::None);
        assert!(!DebugView::None.is_active());
        assert!(DebugView::Lod.is_lod());
        assert_eq!(DebugView::Lod.shader_code(), 22);
        assert_eq!(DebugView::Lod.lit_code(), 0.0);
        assert_eq!(DebugView::Normals.shader_code(), 13);
        assert_eq!(DebugView::ClusterLights.shader_code(), 21);
        assert_eq!(DebugView::AoDepth.ao_code(), 1.0);
        assert_eq!(DebugView::AoRaw.ao_code(), 2.0);
        assert_eq!(DebugView::None.ao_code(), 0.0);

        for &v in DebugView::ALL {
            let name = v.as_str();
            assert_eq!(DebugView::from_name(name), Some(v), "from_name({name})");
            if v != DebugView::None {
                assert!(v.is_active());
                assert_ne!(v.shader_code(), 0);
            }
        }
    }

    #[test]
    fn unknown_name_returns_none() {
        assert_eq!(DebugView::from_name("bogus"), None);
        assert_eq!(DebugView::from_name("Lod"), None);
    }
}
