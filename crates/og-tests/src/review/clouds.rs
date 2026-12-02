//! Volumetric clouds: a fair day from the ground (with its overcast, its
//! storm from afar and from under it, and a raining deck), into a sunset
//! under every layer, from up in the air, inside the layer and over the
//! storms' anvils, and over an authored sky.

use crate::registry::{SceneDef, Variant};

mod aloft;
#[cfg(not(target_arch = "wasm32"))]
mod authored;
mod fair;
mod sunset;
pub(crate) mod view;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("clouds-fair", fair::fair).variants(&[
        Variant::look("overcast", fair::overcast),
        Variant::path("storm", fair::storm),
        Variant::look("sky", fair::sky),
        Variant::look("overhead", fair::overhead_view),
        Variant::look("cumulonimbus", fair::cumulonimbus),
        Variant::look("nimbostratus", fair::nimbostratus),
    ]),
    SceneDef::new("clouds-sunset", sunset::sunset),
    SceneDef::new("clouds-aloft", aloft::aloft).variants(&[
        Variant::path("inside", aloft::inside),
        Variant::look("anvil", aloft::anvil),
    ]),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[SceneDef::new("clouds-authored", authored::authored)];
