//! Partitioned ECS write buckets for `og-tween`: `og.tween.transform`,
//! `og.tween.visual`, and `og.tween.custom`.

use og_core::Result;
use og_ecs::World;
use std::collections::BTreeSet;

/// System writing `og.Transform` tweens.
pub const SYSTEM_TRANSFORM: &str = "og.tween.transform";
/// System writing visual engine component tweens (sprites, meshes, models,
/// lights, decals, particles, trails, cameras, etc.).
pub const SYSTEM_VISUAL: &str = "og.tween.visual";
/// System writing custom/game-defined and on-demand engine component tweens.
pub const SYSTEM_CUSTOM: &str = "og.tween.custom";

/// Visual engine components handled by [`SYSTEM_VISUAL`].
/// Every entry matches a real `#[og::component]` in `crates/og-api/api/`.
pub const VISUAL_COMPONENTS: &[&str] = &[
    "og.Sprite",
    "og.Mesh",
    "og.Model",
    "og.DirectionalLight",
    "og.PointLight",
    "og.SpotLight",
    "og.RectLight",
    "og.Light2D",
    "og.Decal",
    "og.ParticleSystem",
    "og.Trail",
    "og.EffectMesh",
    "og.Beam",
    "og.Lines",
    "og.Points",
    "og.Afterimage",
    "og.ReflectionProbe",
    "og.CameraView",
    "og.Mirror",
    "og.Tilemap",
    "og.VirtualCamera",
    "og.FogVolume",
];

/// Whether `component` is handled by one of the built-in tween write buckets
/// (`og.tween.transform` or `og.tween.visual`).
pub fn is_builtin_bucket_component(component: &str) -> bool {
    component == "og.Transform" || VISUAL_COMPONENTS.contains(&component)
}

/// Grants write access for `component` to its owning tween bucket system
/// (`og.tween.transform`, `og.tween.visual`, or `og.tween.custom`).
pub fn grant_custom(world: &mut World, component: &str) -> Result<()> {
    let system = if component == "og.Transform" {
        SYSTEM_TRANSFORM
    } else if VISUAL_COMPONENTS.contains(&component) {
        SYSTEM_VISUAL
    } else {
        SYSTEM_CUSTOM
    };
    world.grant(system, &[component])
}

/// Which of the three tween systems owns writes to a target component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteBucket {
    Transform,
    Visual,
    Custom,
}

impl WriteBucket {
    pub(crate) fn bit(self) -> u8 {
        match self {
            WriteBucket::Transform => 1 << 0,
            WriteBucket::Visual => 1 << 1,
            WriteBucket::Custom => 1 << 2,
        }
    }
}

/// Whether a node's leaves all live in one bucket or span multiple buckets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NodeBucket {
    Single(WriteBucket),
    Mixed,
}

pub(crate) fn bucket_from_mask(mask: u8) -> NodeBucket {
    match mask {
        0 => NodeBucket::Single(WriteBucket::Custom),
        1 => NodeBucket::Single(WriteBucket::Transform),
        2 => NodeBucket::Single(WriteBucket::Visual),
        4 => NodeBucket::Single(WriteBucket::Custom),
        _ => NodeBucket::Mixed,
    }
}

/// Resolved component schema indices for the three write buckets, plus
/// components waiting on a deferred tick-boundary grant.
#[derive(Clone, Debug, Default)]
pub(crate) struct Buckets {
    pub(crate) transform: Option<u32>,
    pub(crate) visual: Vec<u32>,
    pub(crate) custom: Vec<u32>,
    pub(crate) pending: BTreeSet<u32>,
}

impl Buckets {
    pub(crate) fn of(&self, component: u32) -> WriteBucket {
        if self.transform == Some(component) {
            WriteBucket::Transform
        } else if self.visual.contains(&component) {
            WriteBucket::Visual
        } else {
            WriteBucket::Custom
        }
    }

    pub(crate) fn has_access(&self, component: u32) -> bool {
        self.transform == Some(component)
            || self.visual.contains(&component)
            || self.custom.contains(&component)
    }

    pub(crate) fn is_pending(&self, component: u32) -> bool {
        self.pending.contains(&component)
    }
}
