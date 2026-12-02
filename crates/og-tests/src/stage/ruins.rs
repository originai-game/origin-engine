//! The ruins the outdoor scenes are dressed with: a ruined gate across a
//! way ([`ruined_gate`]).

use crate::stage::kit;
use crate::stage::textures::hash2;
use glam::{Vec2, Vec3};
use og_render::RenderScene;

/// A ruined gate `height` metres tall across a way: the kit's arch at `at`
/// (xz) turned `facing` about +y, a column standing either side of it and
/// a broken stump beyond each, every foot on the ground `ground` gives for
/// an xz.
pub fn ruined_gate(
    scene: &mut RenderScene,
    ground: impl Fn(Vec2) -> Vec3,
    at: Vec2,
    facing: f32,
    height: f32,
) {
    // The arch's own x across the way.
    let across = Vec2::new(facing.cos(), -facing.sin());
    let turn = |i: i32| hash2(i, (at.x * 7.0 + at.y) as i32, 0x9a7e) * std::f32::consts::TAU;
    kit::prop(scene, "arch").place(scene, ground(at), facing, height);
    let column = kit::prop(scene, "column");
    let broken = kit::prop(scene, "column_broken");
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let i = i as i32;
        column.place(
            scene,
            ground(at + across * side * 0.9 * height),
            turn(i),
            0.74 * height,
        );
        broken.place(
            scene,
            ground(at + across * side * 1.65 * height),
            turn(i + 2),
            0.3 * height,
        );
    }
}
