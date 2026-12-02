//! Lights: area lights and a shadowed spot in a dark gallery
//! ([`gallery`]), cookies, daylight through a door and a shadowed lamp in
//! a glass box in a crypt ([`crypt`]), the hemisphere light
//! ([`hemisphere`]), fog lit as a medium, and 256 clustered lights
//! ([`clustered`]).

use crate::registry::{GfxScene, SceneDef, Variant};

mod clustered;
mod crypt;
mod gallery;
mod hemisphere;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("lights-gallery", gallery::gallery),
    SceneDef::new("lights-crypt", crypt::crypt),
    SceneDef::new("lights-hemisphere", hemisphere::hemisphere),
    SceneDef::new("lights-volumetric-fog", volumetric_fog)
        .variants(&[Variant::path("raymarch", raymarch)]),
    SceneDef::new("lights-256", clustered::lights_256).timed(),
];

/// `lights-volumetric-fog`: fog lit as a medium in the default froxel
/// grid: a pine wood at sunrise, the sun low behind the trees ahead
/// throwing shafts between their trunks and crowns towards the camera
/// (forward scattering) and bright bars on the forest floor; a lantern
/// over the watchtower's door in the clearing draws its warm cone in the
/// fog (a shadowed spot, its light in the clusters the froxels read).
fn volumetric_fog(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crate::light_scenes::volumetric_fog_scene();
    Ok(())
}

/// `lights-volumetric-fog@raymarch`: the fog marched along each pixel's
/// ray in the fragment shader (`VolumetricMethod::Raymarch`, what a device
/// without compute draws).
fn raymarch(g: &mut GfxScene) -> Result<(), String> {
    g.desc.volumetric = Some(og_render::VolumetricMethod::Raymarch);
    Ok(())
}
