//! 2D: the sprite batch at scale, texture-array sprites, sprites in a 3D
//! set, text, 2D lighting over a tilemap, the 2D skeleton, 2D water and
//! metaball fluids.

use crate::registry::{SceneDef, Tier, Variant};

mod fluid;
mod hd2d;
mod lights;
mod set;
#[cfg(not(target_arch = "wasm32"))]
mod skeleton;
mod sprites;
mod text;
mod water;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("sprites-20k", sprites::field).timed(),
    SceneDef::new("2d-sprites-array", sprites::array),
    SceneDef::new("2d-sprites-3d", hd2d::sprites_3d).variants(&[
        Variant::path("terrain", hd2d::terrain),
        Variant::path("untonemapped", hd2d::untonemapped),
    ]),
    SceneDef::new("2d-text", text::text),
    // 2D lights at the compatibility tier (the only 2D frame there) and
    // at the mini-game tier.
    SceneDef::new("2d-lights", lights::lights).tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("2d-water", water::water),
    SceneDef::new("2d-fluid", fluid::fluid),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[SceneDef::new("2d-skeleton", skeleton::skeleton)];
