//! Visual benchmarks: the engine spike's glTF reference ([`spike`]) and the
//! four art-directed GPU showcase scenes — golden-hour coastal valley
//! ([`outdoor`]), vaulted architectural gallery ([`interior`]), cel/ink-comic
//! duel courtyard ([`stylised`]), and 2D lit subterranean sanctum ([`two_d`]).

use crate::registry::{SceneDef, Tier, Variant};

mod interior;
mod outdoor;
pub(crate) mod spike;
mod stylised;
mod two_d;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("gltf-reference", spike::gltf_reference)
        .timed()
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("showcase", outdoor::showcase)
        .timed()
        .variants(&[Variant::look("hud", outdoor::with_hud)]),
    SceneDef::new("showcase-interior", interior::showcase_interior),
    SceneDef::new("showcase-stylised", stylised::showcase_stylised),
    SceneDef::new("showcase-2d", two_d::showcase_2d),
];
