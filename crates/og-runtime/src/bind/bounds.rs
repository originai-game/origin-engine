//! og.edge: after each physics step every entity with an og.EdgeRule is
//! judged by where it stands in the world against og.WorldBounds, and its
//! rule answered ([`og_play::bounds::step`]). The default invariants check
//! the same region ([`region_of`]); this runs in every build.

use crate::engine::{Mount, engine};
use crate::host::codec::Layout;
use crate::host::wire::{BoundsShape, WorldOriginPlane, record};
use glam::{Mat4, Vec3};
use og_core::Reflect;
use og_core::bounds::{Form, Region};
use og_ecs::transform::{Parent, Transform, Velocity};
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use og_physics::{CharacterController, PlatformerController};
use og_play::bounds::{Answer, EdgeEvent, EdgeRule, Moved, step};

pub(crate) const BOUNDS: &str = "og.WorldBounds";
pub(crate) const RULE: &str = EdgeRule::NAME;
pub(crate) const EVENT: &str = EdgeEvent::NAME;
/// Registered together (the registry's TOGETHER), after [`BOUNDS`] (NEEDS).
pub(crate) const RECORDS: [&str; 2] = [RULE, EVENT];
const SYSTEM: &str = "og.edge";

/// og.WorldBounds as the shape both the rules and the invariants read.
pub(crate) fn region_of(b: &record::WorldBounds) -> Region {
    let form = match b.shape {
        BoundsShape::Box => Form::Box,
        BoundsShape::Ellipse => Form::Ellipse,
        BoundsShape::Polygon => Form::Polygon,
    };
    let axes: &[usize] = match b.plane {
        WorldOriginPlane::Xz => &[0, 2],
        WorldOriginPlane::Xyz => &[0, 1, 2],
        WorldOriginPlane::Xy => &[0, 1],
    };
    Region::new(b.min, b.max, form, axes, &b.corners)
}

/// Adds the system right after the physics step once both records are there.
pub(crate) fn enable(world: &mut World, mount: Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|n| world.id_by_name(n).is_err()) {
        return Ok(());
    }
    world.register::<EdgeRule>()?;
    world.register::<EdgeEvent>()?;
    let engine_id = mount.id;
    let mut desc = SystemDesc::new(SYSTEM)
        .read::<Parent>()
        .write::<Transform>()
        .write::<Velocity>()
        .write::<CharacterController>()
        .write::<PlatformerController>()
        .write::<EdgeRule>()
        .write::<EdgeEvent>()
        .query(QueryDesc::new().write::<EdgeRule>().write::<Transform>());
    desc.reads.push(BOUNDS.into());
    world.add_system(desc, move |ctx| run(ctx, engine_id))?;
    if world.systems().contains(&crate::bind::weathered::SYSTEM) {
        world.move_system_before(SYSTEM, crate::bind::weathered::SYSTEM)?;
    }
    Ok(())
}

/// What carries an entity's velocity.
#[derive(Clone, Copy)]
enum Mover {
    None,
    Body(Velocity),
    Character(CharacterController),
    Platformer(PlatformerController),
}

impl Mover {
    fn of(ctx: &SystemContext<'_>, e: Entity) -> og_core::Result<Mover> {
        Ok(if let Some(c) = ctx.try_get(e)? {
            Mover::Character(c)
        } else if let Some(p) = ctx.try_get(e)? {
            Mover::Platformer(p)
        } else {
            ctx.try_get(e)?.map_or(Mover::None, Mover::Body)
        })
    }

    fn velocity(&self) -> Vec3 {
        match self {
            Mover::None => Vec3::ZERO,
            Mover::Body(v) => v.linear,
            Mover::Character(c) => c.velocity,
            Mover::Platformer(p) => p.velocity,
        }
    }

    /// Writes what the edge left of the velocity.
    fn answer(self, ctx: &SystemContext<'_>, e: Entity, a: &Answer) -> og_core::Result<()> {
        if !a.still && a.velocity == Vec3::ZERO {
            return Ok(());
        }
        match self {
            Mover::None => Ok(()),
            Mover::Body(v) => ctx.set(
                e,
                if a.still {
                    Velocity::default()
                } else {
                    Velocity {
                        linear: v.linear + a.velocity,
                        ..v
                    }
                },
            ),
            // The walk is the game's input again each tick: what the
            // controller carries on by itself is what the edge takes.
            Mover::Character(mut c) => {
                if a.still {
                    c.velocity = Vec3::ZERO;
                    c.inherited_velocity = Vec3::ZERO;
                    c.add_velocity = Vec3::ZERO;
                } else if a.at.is_some() {
                    let n = a.velocity.normalize_or_zero();
                    c.inherited_velocity -= n * c.inherited_velocity.dot(n).min(0.0);
                    let into = c.velocity.dot(n).min(0.0);
                    c.velocity -= n * into;
                    // What a bounce gives beyond stopping.
                    c.add_velocity += n * (a.velocity.length() + into).max(0.0);
                } else {
                    c.add_velocity += a.velocity;
                }
                ctx.set(e, c)
            }
            Mover::Platformer(mut p) => {
                p.velocity = if a.still {
                    Vec3::ZERO
                } else {
                    p.velocity + a.velocity
                };
                ctx.set(e, p)
            }
        }
    }
}

/// The frame `e`'s og.Transform is in, or `None` for a root's.
fn frame(ctx: &SystemContext<'_>, e: Entity) -> og_core::Result<Option<Mat4>> {
    let bone = ctx.with_parent_frames(|f| f.get(&e.to_bits()).copied())?;
    let parent = (ctx.parent_of(e))
        .map(|p| ctx.matrix_world(p))
        .transpose()?;
    Ok(match (parent, bone) {
        (None, None) => None,
        (p, b) => Some(p.unwrap_or(Mat4::IDENTITY) * b.unwrap_or(Mat4::IDENTITY)),
    })
}

fn depth(ctx: &SystemContext<'_>, e: Entity) -> u32 {
    std::iter::successors(ctx.parent_of(e), |p| ctx.parent_of(*p))
        .take(256)
        .count() as u32
}

fn run(ctx: &mut SystemContext<'_>, engine_id: u32) -> og_core::Result<()> {
    // Parents first: a child is judged where its parent was put.
    let mut entities: Vec<(u32, Entity)> = Vec::new();
    for a in ctx.query(0)? {
        entities.extend(a.entities().iter().map(|&e| (0, e)));
    }
    if entities.is_empty() {
        return Ok(());
    }
    for (d, e) in &mut entities {
        *d = depth(ctx, *e);
    }
    og_core::sort::sort_by_key(&mut entities, |(d, e)| (*d, e.index()));
    let eng = engine(engine_id)
        .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))?;
    let layout: Option<Layout> = eng.state.borrow().layouts.get(BOUNDS).cloned();
    let Some(layout) = layout else {
        return Ok(());
    };
    let bytes = ctx.resource_bytes(ctx.id_by_name(BOUNDS)?)?;
    let bounds = (layout.read::<record::WorldBounds>(&bytes))
        .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
    let region = region_of(&bounds);
    let physics = eng.state.borrow().physics.clone();
    let (dt, tick) = (ctx.scaled_dt(), ctx.time().tick);
    for (_, e) in entities {
        let before = ctx.get::<EdgeRule>(e)?;
        let mut rule = before;
        let mover = Mover::of(ctx, e)?;
        let moved = Moved {
            at: ctx.matrix_world(e)?.w_axis.truncate(),
            velocity: mover.velocity(),
            dt,
        };
        let (answer, event) = step(&mut rule, &region, moved);
        if rule != before {
            ctx.set(e, rule)?;
        }
        if let Some(event) = event {
            ctx.send(EdgeEvent {
                entity: e.to_bits(),
                ..event
            })?;
        }
        if answer.despawn {
            ctx.defer(move |w| {
                if w.is_alive(e) {
                    w.despawn_recursive(e)?;
                }
                Ok(())
            });
            continue;
        }
        if let Some(at) = answer.at {
            let mut t = ctx.get::<Transform>(e)?;
            let local = match frame(ctx, e)? {
                None => Some(at),
                Some(f) if f.determinant().abs() <= 1e-12 => None,
                Some(f) => Some(f.inverse().transform_point3(at)),
            };
            if let Some(local) = local.filter(|p| p.is_finite()) {
                t.position = local;
                ctx.set(e, t)?;
                if answer.cut {
                    eng.render
                        .borrow_mut_detached()
                        .interp
                        .snap(e.to_bits(), tick);
                } else if matches!(mover, Mover::Character(_) | Mover::Platformer(_))
                    && let Some(physics) = &physics
                {
                    physics.stop_controller(e, at);
                }
            }
        }
        mover.answer(ctx, e, &answer)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
