//! Volumetric clouds: a fair day from the ground (with its overcast and its
//! storm), into a sunset under every layer, under the gradient sky, from
//! up in the air and inside the layer, and over an authored sky.

use crate::registry::{SceneDef, Variant};

mod aloft;
#[cfg(not(target_arch = "wasm32"))]
mod authored;
mod fair;
mod gradient;
mod sunset;
pub(crate) mod view;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("clouds-fair", fair::fair).variants(&[
        Variant::look("overcast", fair::overcast),
        Variant::path("storm", fair::storm),
    ]),
    SceneDef::new("clouds-sunset", sunset::sunset),
    SceneDef::new("clouds-gradient", gradient::gradient),
    SceneDef::new("clouds-aloft", aloft::aloft).variants(&[Variant::path("inside", aloft::inside)]),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[SceneDef::new("clouds-authored", authored::authored)];
