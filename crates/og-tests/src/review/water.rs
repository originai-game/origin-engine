//! Water: the default pond, the sea, the shore, a river and its fall, the
//! island's lake from above and below, media and forms side by side, two
//! planar reflections, a height field, and particle fluid.

use crate::registry::{SceneDef, Tier, Variant};

pub mod fields;
pub mod fluid;
pub mod forms;
pub mod heights;
pub mod lake;
pub mod ocean;
pub mod river;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("water-default", fields::default).tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("water-ocean", ocean::ocean)
        .variants(&[
            Variant::look("noon", ocean::noon),
            Variant::look("sunset", ocean::sunset),
            Variant::look("night", ocean::night),
            Variant::path("low", ocean::low),
        ])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("water-ocean-storm", ocean::storm),
    SceneDef::new("water-shore", ocean::shore),
    SceneDef::new("water-shallows", ocean::shallows),
    SceneDef::new("water-wake", ocean::wake).variants(&[Variant::path("lake", ocean::wake_lake)]),
    SceneDef::new("water-river", river::river).variants(&[
        Variant::look("flow", river::flow),
        Variant::look("fall", river::fall),
    ]),
    SceneDef::new("water-lake", lake::lake_scene).variants(&[
        Variant::path("planar", lake::planar),
        Variant::path("high", lake::high),
        Variant::path("probe", lake::probe),
    ]),
    SceneDef::new("water-underwater", lake::underwater)
        .variants(&[Variant::path("waterline", lake::waterline)]),
    SceneDef::new("water-fields", fields::fields),
    SceneDef::new("water-planar-two", fields::planar_two),
    SceneDef::new("water-heights", heights::heights),
    SceneDef::new("water-fluid-3d", fluid::fluid),
];
