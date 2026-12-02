//! The sky: the gradient day-night look in fog and at night, the physical
//! sky by day, at sunset and in haze, the moon and its light, the aurora.

use crate::registry::{SceneDef, Variant};

mod aurora;
pub(crate) mod gradient;
mod moon;
mod physical;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("sky-gradient-fog", gradient::fog)
        .variants(&[Variant::look("dusk", gradient::dusk)]),
    SceneDef::new("sky-gradient-night", gradient::night),
    SceneDef::new("sky-physical", physical::physical).variants(&[
        Variant::look("sunset", physical::sunset),
        Variant::look("twilight", physical::twilight),
        Variant::look("hazy", physical::hazy),
    ]),
    SceneDef::new("sky-moon", moon::moon).variants(&[
        Variant::look("full", moon::full),
        Variant::look("new", moon::new_moon),
        Variant::path("clouds", moon::clouds),
    ]),
    SceneDef::new("sky-aurora", aurora::aurora).variants(&[Variant::look("arcs", aurora::arcs)]),
];
