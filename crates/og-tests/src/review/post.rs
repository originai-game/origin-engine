//! Post-processing as shots of a game in the old town and the shrine:
//! bloom and the tone curves over a festival street ([`bloom`]), the
//! grading stack, a lens distortion and a custom post pass over the
//! market square ([`square`]), the camera's own effects (metered
//! exposure, depth of field, lens flare, god rays; [`optics`]) and motion
//! blur ([`motion`]).

use crate::registry::{SceneDef, Variant};

mod bloom;
mod motion;
mod optics;
mod square;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("post-bloom", bloom::bloom).variants(&[
        Variant::path("neutral", bloom::neutral),
        Variant::path("unreal", bloom::unreal),
        Variant::look("zoom-blur", bloom::zoom_blur),
        Variant::look("aces", bloom::aces),
    ]),
    SceneDef::new("post-exposure", optics::exposure),
    SceneDef::new("post-grade", square::grade),
    SceneDef::new("post-lens", square::lens),
    SceneDef::new("post-crt", square::crt),
    SceneDef::new("post-dof", optics::dof).variants(&[Variant::look("low", optics::dof_low)]),
    SceneDef::new("post-god-rays", optics::god_rays),
    SceneDef::new("post-flare", optics::flare)
        .variants(&[Variant::look("lights", optics::flare_lights)]),
    SceneDef::new("post-motion-blur", motion::motion_blur),
];
