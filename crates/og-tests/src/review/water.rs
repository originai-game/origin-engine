//! Water: the sea, the shore, rivers and streams, the island's lake from
//! above and below, the surface's fields side by side, two planar
//! reflections, a height field, and particle fluid.

use crate::registry::{SceneDef, Tier, Variant};

pub mod fields;
pub mod fluid;
pub mod heights;
pub mod lake;
pub mod ocean;
pub mod river;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("water-ocean", ocean::ocean)
        .variants(&[
            Variant::look("night", ocean::night),
            Variant::look("sunset", ocean::sunset),
        ])
        .tiers(&[Tier::Compat]),
    SceneDef::new("water-ocean-storm", ocean::storm),
    SceneDef::new("water-shore", ocean::shore),
    SceneDef::new("water-shallows", ocean::shallows),
    SceneDef::new("water-wake", ocean::wake).variants(&[Variant::path("lake", ocean::wake_lake)]),
    SceneDef::new("water-river", river::river),
    SceneDef::new("water-flow-map", river::flow_map),
    SceneDef::new("water-lake", lake::lake_scene),
    SceneDef::new("water-underwater", lake::underwater),
    SceneDef::new("water-fields", fields::fields),
    SceneDef::new("water-planar-two", fields::planar_two),
    SceneDef::new("water-heights", heights::heights),
    SceneDef::new("water-fluid-3d", fluid::fluid),
];
