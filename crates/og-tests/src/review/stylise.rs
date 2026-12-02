//! Stylisation (`og-render/src/systems/stylise`, the IDL's `Stylise` and
//! `MaterialStyle`): the per-material toon fields, the look's screen
//! primitives (quantize, print, halftone, paint, depth bands, retro), a
//! drawing in surface and object space, and the look's material style.

use crate::registry::{SceneDef, Variant};

mod material;
mod screen;
mod sets;
mod surface;
mod toon;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("stylise-toon", toon::toon),
    SceneDef::new("stylise-quantize", screen::quantize)
        .variants(&[Variant::path("posterize", screen::posterize)]),
    SceneDef::new("stylise-print", screen::print),
    SceneDef::new("stylise-halftone", screen::halftone)
        .variants(&[Variant::path("surface", screen::halftone_surface)]),
    SceneDef::new("stylise-paint", screen::paint),
    SceneDef::new("stylise-bands", screen::bands)
        .variants(&[Variant::look("tint", screen::bands_tint)]),
    SceneDef::new("stylise-retro", screen::retro),
    SceneDef::new("stylise-surface", surface::surface)
        .variants(&[Variant::path("object", surface::object)]),
    SceneDef::new("stylise-material", material::material).variants(&[
        Variant::look("flat", material::flat),
        Variant::look("far-ground", material::far_ground),
    ]),
];
