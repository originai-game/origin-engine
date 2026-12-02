//! The sky: og.Sky by day, at sunset, in the twilight and in haze, og.Fog
//! under it by day and at dusk, the clouds' shafts through its air, the
//! moon and its light, the aurora.

use crate::registry::{SceneDef, Tier, Variant};

mod aurora;
mod fog;
mod moon;
mod physical;
mod shafts;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("sky-fog", fog::fog).variants(&[Variant::look("dusk", fog::dusk)]),
    SceneDef::new("sky-physical", physical::physical).variants(&[
        Variant::look("sunset", physical::sunset),
        Variant::look("twilight", physical::twilight),
        Variant::look("hazy", physical::hazy),
    ]),
    SceneDef::new("sky-shafts", shafts::shafts)
        .variants(&[Variant::look("low", shafts::low)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("sky-moon", moon::moon).variants(&[
        Variant::look("full", moon::full),
        Variant::look("new", moon::new_moon),
        Variant::path("clouds", moon::clouds),
    ]),
    SceneDef::new("sky-aurora", aurora::aurora)
        .variants(&[Variant::look("arcs", aurora::arcs)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
];
