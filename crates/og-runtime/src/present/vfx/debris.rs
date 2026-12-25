//! A `debris` element's pieces in the renderer's debris layer
//! (og_render::DebrisPiece), on the effect's own clock. Every number of a
//! piece is the effect's seed hashed, so each frame throws the same ones.

use crate::bind::vfx::Link;
use crate::present::extract::{RenderState, Seeded, chip_id, push_piece};
use crate::present::fx::ModelLook;
use glam::{Mat4, Quat, Vec3};
use og_bundle::vfx::{VfxDebris, VfxDrawKind};
use og_core::IdMap;
use og_core::math::{cos, quat_from_axis_angle, sin};

/// Where a piece's element was when it threw: the pieces leave from there,
/// wherever what the effect is on has gone since.
#[derive(Clone, Copy)]
struct Home {
    at: (Vec3, Quat),
    /// Its element's seconds at the last frame; fewer are another throw.
    elapsed: f32,
    live: bool,
}

/// The homes of the elements whose pieces are in the air or at rest, by
/// element id.
#[derive(Clone, Default)]
pub(crate) struct Thrown(IdMap<u64, Home>);

impl Thrown {
    fn home(&mut self, id: u64, now: (Vec3, Quat), elapsed: f32) -> (Vec3, Quat) {
        let known = self.0.get(&id).filter(|h| h.elapsed <= elapsed);
        let at = known.map_or(now, |h| h.at);
        let live = true;
        self.0.insert(id, Home { at, elapsed, live });
        at
    }

    /// Lets go of what the frame did not draw.
    pub(super) fn settle(&mut self) {
        self.0.retain(|_, h| std::mem::take(&mut h.live));
    }
}

pub(super) struct Throw<'a> {
    pub id: u64,
    pub what: &'a VfxDebris,
    pub link: &'a Link,
    /// Of the pieces, under a budget.
    pub share: f32,
    pub tint: Vec3,
    /// Seconds of the effect's clock the frame is before its tick.
    pub late: f32,
}

pub(super) fn throw(
    rs: &mut RenderState,
    kind: &VfxDrawKind,
    on: &Throw,
    keys: &mut Vec<(u64, u32)>,
) {
    let (
        &VfxDrawKind::Debris {
            transform,
            scale,
            seed,
            count,
            elapsed,
            reveal,
        },
        Link::Solid {
            meshes, material, ..
        },
    ) = (kind, on.link)
    else {
        return;
    };
    let (_, turn, place) = transform.to_scale_rotation_translation();
    let (place, turn) = rs.thrown.home(on.id, (place, turn), elapsed);
    let what = on.what;
    let ticks = ((elapsed - on.late) * rs.scene.frame.tick_rate).max(0.0);
    let clock = og_render::DebrisClock {
        tick: ticks.ceil() as u64,
        behind: ticks.ceil() - ticks,
    };
    let narrow = cos(what.spread.clamp(0.0, 180.0).to_radians());
    let within = |r: [f32; 2], u: f32| r[0] + (r[1] - r[0]) * u;
    for k in 0..(count as f32 * on.share).ceil() as u32 {
        let id = chip_id(on.id, k);
        let mut r = Seeded(chip_id(seed, k));
        let (mesh, points) = &meshes[(r.next() * meshes.len() as f32) as usize % meshes.len()];
        // Many small, a few large.
        let u = r.next();
        let size = within(what.size, u * u) * scale;
        let uneven = Vec3::new(1.0, 0.65 + 0.35 * r.next(), 0.5 + 0.35 * r.next());
        let shape = Vec3::from(what.proportions)
            * if what.shape.is_some() {
                Vec3::ONE
            } else {
                uneven
            };
        let about = |a: f32| Vec3::new(cos(a), 0.0, sin(a));
        let from = about(r.next() * std::f32::consts::TAU) * r.next().sqrt() * what.radius * scale;
        let up = 1.0 - r.next() * (1.0 - narrow);
        let way = about(r.next() * std::f32::consts::TAU) * (1.0 - up * up).max(0.0).sqrt()
            + Vec3::Y * up;
        let axis = r.unit();
        let rotation = quat_from_axis_angle(axis, r.next() * std::f32::consts::TAU);
        let velocity = turn * way * within(what.speed, r.next()) * scale;
        let angular_velocity = r.unit() * r.next() * what.spin.to_radians();
        // Its middle is where it is balanced.
        let (lo, hi) = (points.iter()).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        let middle = if points.is_empty() {
            Vec3::ZERO
        } else {
            (lo + hi) * 0.5
        };
        let piece = og_render::DebrisPiece {
            id,
            tick: 0,
            clock: Some(clock),
            position: place + turn * from,
            rotation,
            scale: shape * size,
            velocity,
            angular_velocity,
            points: points.iter().map(|p| *p - middle).collect(),
            friction: 0.7,
            restitution: what.bounce,
            // As far as it could fly over level ground, and what it falls and
            // rolls besides.
            reach: 6.0 + velocity.length_squared() / 9.81,
            instances: Vec::new(),
        };
        let look = ModelLook {
            fx: og_render::InstanceFx {
                reveal,
                grain: size * 0.4,
                tint: on.tint,
                ..og_render::InstanceFx::NONE
            },
            cast: true,
            receive: true,
            hair: true,
        };
        let to_mesh = Mat4::from_translation(-middle);
        if !push_piece(rs, piece, (*mesh, *material, to_mesh), &look, keys) {
            return;
        }
    }
}
