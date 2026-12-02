//! Everything at once: the engine spike's glTF reference ([`spike`]) and
//! a camp of glTF figures at dusk with its effects and a HUD ([`camp`]).
//! Both are timed by the perf suite too.

use crate::registry::{SceneDef, Tier, Variant};

mod camp;
pub(crate) mod spike;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("gltf-reference", spike::gltf_reference)
        .timed()
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("showcase", camp::showcase)
        .timed()
        .variants(&[Variant::look("hud", camp::with_hud)]),
];
