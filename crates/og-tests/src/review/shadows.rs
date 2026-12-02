//! Shadows: the sun's (soft, hard, per-instance flags; [`sun`]), its
//! cascades over 200 m ([`cascades`]) and past them ([`far`]), how
//! normal maps meet its terminator ([`terminator`]) and how casters meet
//! their receivers ([`casters`]), blended and transmissive casters'
//! ([`veils`]), and local lights' (point and spot, and the shadowed
//! lights' budget; [`local`], [`room`]). Each acceptance view is also
//! drawn at the compatibility tier and with hard shadows.

use crate::registry::{SceneDef, Tier, Variant};

mod cascades;
mod casters;
mod far;
mod local;
mod room;
mod sun;
mod terminator;
mod veils;

/// Hard shadows (`ShadowFilter::Hard`), the variant every acceptance view
/// takes.
const HARD: &[Variant] = &[Variant::path("hard", sun::hard)];

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("shadows-sun", sun::sun).variants(HARD),
    SceneDef::new("shadows-cascades", cascades::cascades)
        .variants(&[Variant::look("4", cascades::four)]),
    SceneDef::new("shadows-far", far::far)
        .variants(&[Variant::look("off", far::off)])
        .tiers(&[Tier::Compat]),
    SceneDef::new("shadows-terminator", terminator::terminator)
        .variants(HARD)
        .tiers(&[Tier::Compat]),
    SceneDef::new("shadows-casters", casters::casters)
        .variants(HARD)
        .tiers(&[Tier::Compat]),
    SceneDef::new("shadows-veils", veils::veils).tiers(&[Tier::Compat]),
    SceneDef::new("shadows-local-8", local::shadows_local_8),
    SceneDef::new("shadows-local-room", room::local_room)
        .variants(HARD)
        .tiers(&[Tier::Compat]),
    SceneDef::new("point-spot-lights", local::point_spot_lights).timed(),
];
