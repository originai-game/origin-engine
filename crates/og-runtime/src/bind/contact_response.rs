//! og.contactResponses: answers each og.SurfaceContact with what the game's
//! og.ContactResponse entities say ([`og_play::response`]): the entity's
//! og.AudioEvent heard at the contact, an og.Vfx standing on the surface
//! there and a noise agents hear, all in the tick that reads the contact.
//! Voices and effects are entities, so a restored or rolled-back world plays
//! what it had, once.

use crate::engine::Mount;
use crate::host::codec::Layout;
use glam::{Mat3, Quat, Vec3};
use og_audio::{AudioEvent, EVENT_WRITES, EVENTS_SYSTEM, EventPlay};
use og_core::Reflect;
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use og_physics::{SurfaceContact, Transform};
use og_play::response::{ContactResponse, Touch, answers, between};
use serde_json::json;

pub(crate) const COMPONENT: &str = ContactResponse::NAME;
pub(crate) const SYSTEM: &str = "og.contactResponses";

fn invalid(e: impl Into<String>) -> og_core::Error {
    og_core::Error::new(og_core::ErrorKind::Invalid, e.into())
}

/// Adds the system before the audio events', once a world has og.ContactResponse
/// (registered after the records it answers with, the registry's NEEDS).
pub(crate) fn enable(world: &mut World, mount: Mount<'_>) -> og_core::Result<()> {
    world.register::<ContactResponse>()?;
    if world.systems().contains(&SYSTEM) {
        return Ok(());
    }
    let mut writes: Vec<String> = EVENT_WRITES.map(String::from).to_vec();
    writes.extend([COMPONENT.into(), crate::bind::vfx::COMPONENT.into()]);
    let engine_id = mount.id;
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads: vec![SurfaceContact::NAME.into()],
            writes,
            queries: vec![QueryDesc::new().write::<ContactResponse>()],
            ..SystemDesc::default()
        },
        move |ctx| run(ctx, engine_id),
    )?;
    world.move_system_before(SYSTEM, EVENTS_SYSTEM)
}

/// An effect's turn on a surface: its +Y out of it, its +Z along the slip.
fn stand(normal: Vec3, slip: Vec3) -> Quat {
    let along = slip - normal * slip.dot(normal);
    match along.try_normalize().filter(|_| slip.length() > 0.05) {
        Some(z) => Quat::from_mat3(&Mat3::from_cols(normal.cross(z), normal, z)).normalize(),
        None => og_core::math::quat_from_rotation_arc(Vec3::Y, normal),
    }
}

/// Plays `r`'s effect for contact `c`, the `n`th of the tick.
fn effect(
    ctx: &mut SystemContext<'_>,
    r: &ContactResponse,
    c: &SurfaceContact,
    (share, n): (f32, usize),
) -> og_core::Result<()> {
    let tick = ctx.time().tick;
    let seed = og_core::hash::splitmix64(tick << 16 | n as u64) as u32;
    let volume = between(r.volume, share);
    let layout: &Layout = crate::bind::vfx::layout_decl().ok_or_else(|| invalid("og.Vfx"))?;
    let vfx = json!({
        "asset": r.vfx,
        "seed": seed.max(1),
        "source": c.entity,
        "surfaceTag": c.other_surface_tag,
        "startTick": tick,
        "scale": between(r.scale, share),
        "emission": between(r.emission, share).min(1.0),
        "volume": volume,
        "priority": r.priority,
        "despawn": true,
    });
    let vfx = layout.encode(None, Some(&vfx)).map_err(invalid)?;
    let id = ctx.id_by_name(crate::bind::vfx::COMPONENT)?;
    let e = ctx.spawn((Transform {
        position: c.point,
        quaternion: stand(c.normal, c.slip),
        ..Transform::default()
    },))?;
    ctx.insert_bytes(e, id, &vfx)
}

fn run(ctx: &mut SystemContext<'_>, engine_id: u32) -> og_core::Result<()> {
    let contacts = ctx.events::<SurfaceContact>()?;
    if contacts.is_empty() {
        return Ok(());
    }
    let entities: Vec<Entity> = (ctx.query(0)?)
        .flat_map(|a| a.entities().to_vec())
        .collect();
    let mut responses = Vec::with_capacity(entities.len());
    for &e in &entities {
        responses.push(ctx.get::<ContactResponse>(e)?);
    }
    let before = responses.clone();
    let mut plays: Vec<Vec<EventPlay>> = vec![Vec::new(); entities.len()];
    for (n, c) in contacts.iter().enumerate() {
        let touch = Touch {
            kind: c.kind,
            tags: [c.surface_tag, c.other_surface_tag],
            water_depth: c.water_depth,
            impulse: c.impulse,
            approach: c.approach,
            slip: c.slip.length(),
        };
        for (i, share) in answers(&before, &touch) {
            let r = &mut responses[i];
            // What answers for the water stands on it, not on the bed.
            let (point, normal) = if r.water_depth > 0.0 {
                (c.point + Vec3::Y * c.water_depth, Vec3::Y)
            } else {
                (c.point, c.normal)
            };
            r.answered = r.answered.wrapping_add(1);
            plays[i].push(EventPlay {
                at: Some(point),
                volume: between(r.volume, share),
                pitch: between(r.playback_rate, share).max(0.0625),
            });
            if r.vfx != 0 {
                let on = SurfaceContact {
                    point,
                    normal,
                    ..*c
                };
                effect(ctx, r, &on, (share, n))?;
                r.effects = r.effects.wrapping_add(1);
            }
            let loudness = between(r.loudness, share);
            if loudness > 0.0 {
                // A world without agents has nobody to hear it.
                let _ = crate::bind::ai::noise(engine_id, point, loudness, c.entity, 0);
            }
        }
    }
    for (i, &e) in entities.iter().enumerate() {
        if !plays[i].is_empty() && ctx.get::<AudioEvent>(e).is_ok() {
            og_audio::play_event(ctx, e, &plays[i])?;
        }
        if responses[i] != before[i] {
            ctx.set(e, responses[i])?;
        }
    }
    Ok(())
}
