//! Shadows: the sun's (soft, hard, per-instance flags, one box instead of
//! the cascades; [`sun`]), its cascades over 200 m ([`cascades`]), and
//! local lights' (point and spot, their storage and the shadowed lights'
//! budget; [`local`]).

use crate::registry::{SceneDef, Variant};

mod cascades;
mod local;
mod sun;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("shadows-sun", sun::sun).variants(&[
        Variant::path("hard", sun::hard),
        Variant::path("box", sun::shadow_box),
    ]),
    SceneDef::new("shadows-cascades", cascades::cascades)
        .variants(&[Variant::look("4", cascades::four)]),
    SceneDef::new("shadows-local-8", local::shadows_local_8)
        .variants(&[Variant::look("paraboloid", local::paraboloid)]),
    SceneDef::new("point-spot-lights", local::point_spot_lights)
        .timed()
        .variants(&[Variant::path("paraboloid", local::paraboloid)]),
];
