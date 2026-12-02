//! Lights: area lights and a shadowed spot in a dark gallery
//! ([`gallery`]), cookies, daylight through a door and a shadowed lamp in
//! a glass box in a crypt ([`crypt`]), fog lit as a medium, and 256
//! clustered lights ([`clustered`]).

use crate::registry::{GfxScene, SceneDef, Variant};

mod clustered;
mod crypt;
mod fog;
mod gallery;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("lights-gallery", gallery::gallery),
    SceneDef::new("lights-crypt", crypt::crypt),
    SceneDef::new("lights-volumetric-fog", fog::volumetric_fog)
        .variants(&[Variant::path("raymarch", raymarch)]),
    SceneDef::new("lights-256", clustered::lights_256).timed(),
];

/// `lights-volumetric-fog@raymarch`: the fog marched along each pixel's
/// ray in the fragment shader (`VolumetricMethod::Raymarch`, what a device
/// without compute draws).
fn raymarch(g: &mut GfxScene) -> Result<(), String> {
    g.desc.volumetric = Some(og_render::VolumetricMethod::Raymarch);
    Ok(())
}
