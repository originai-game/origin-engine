//! What an effect's `contact` elements and its beams with a `contact` meet,
//! found in the fixed step by a physics query: each keeps one og.VfxPart
//! child holding an og.VfxContact, sends og.VfxHit where it lands and plays
//! its effect there. The state is on that child, so a restored or
//! rolled-back world lands the same.

use super::{Loaded, Look, Records, invalid, placed, spawn_part, time_group};
use crate::host::codec::{Layout, Rec, Row, Slot};
use glam::{Mat4, Quat, Vec3};
use og_bundle::vfx::VfxContactNow;
use og_ecs::{Entity, SystemContext};
use og_physics::{
    PhysicsSystem, QueryFilter, RaycastAllDesc, RaycastDesc, SHAPE_SPHERE, ShapeCastAllDesc,
    ShapeCastDesc, ShapeDesc,
};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) const CONTACT: &str = "og.VfxContact";
pub(crate) const HIT: &str = "og.VfxHit";
/// What an effect with a contact needs registered beside og.Vfx.
pub(crate) const RECORDS: [&str; 2] = [CONTACT, HIT];

/// Colliders of the effect's own a query passes before it gives up.
const PASSED: u32 = 16;

/// The IDL layout of one of [`RECORDS`].
pub(crate) fn decl(name: &str) -> Option<&'static Layout> {
    static L: std::sync::OnceLock<Vec<(&'static str, Layout)>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let decls = og_api::host::RECORDS.iter();
        decls
            .filter(|d| RECORDS.contains(&d.schema))
            .filter_map(|d| Some((d.schema, Layout::from_decl(d).ok()?)))
            .collect()
    })
    .iter()
    .find_map(|(n, l)| (*n == name).then_some(l))
}

fn vec3(row: &Row<'_>, key: &str) -> Vec3 {
    let lane = |l| row.lane(key, l).unwrap_or(0.0) as f32;
    Vec3::new(lane("x"), lane("y"), lane("z"))
}

/// One playing effect as its contacts see it.
pub(super) struct Caster<'a> {
    pub entity: Entity,
    pub loaded: &'a Loaded,
    /// Its og.Vfx, packed.
    pub vfx: &'a [u8],
    pub asset: u64,
    pub source: u64,
    /// og.Vfx.beamTarget.
    pub beam_target: u64,
    pub seed: u32,
    pub start: u64,
    /// Its seconds after this tick.
    pub elapsed: f64,
    pub look: &'a Look,
}

/// Where a query ended.
pub(crate) struct Landed {
    other: Entity,
    body: Entity,
    share: f32,
    pub(crate) point: Vec3,
    pub(crate) normal: Vec3,
    surface_tag: u32,
}

/// The nearest collider from `from` to `to` that is none of `own`.
pub(crate) fn meet(
    physics: &PhysicsSystem,
    (from, to): (Vec3, Vec3),
    radius: f32,
    mask: u32,
    own: &[Entity],
) -> og_core::Result<Option<Landed>> {
    let way = to - from;
    let length = way.length();
    if !(length.is_finite() && length > 1e-6) {
        return Ok(None);
    }
    let filter = QueryFilter {
        mask,
        exclude: own.first().copied(),
        ..Default::default()
    };
    let query = physics.tick_query()?;
    let mine = |other: &Entity, body: &Entity| own.contains(other) || own.contains(body);
    if radius <= 0.0 {
        let hits = query.raycast_all(&RaycastAllDesc {
            ray: RaycastDesc {
                origin: from,
                direction: way,
                max_distance: length,
                filter,
                ..Default::default()
            },
            max_hits: PASSED,
        })?;
        let first = hits.into_iter().find(|h| !mine(&h.entity, &h.body));
        return Ok(first.map(|h| Landed {
            other: h.entity,
            body: h.body,
            share: h.distance / length,
            point: h.point,
            normal: h.normal,
            surface_tag: h.surface_tag,
        }));
    }
    let hits = query.shape_cast_all(&ShapeCastAllDesc {
        cast: ShapeCastDesc {
            shape: ShapeDesc {
                shape: SHAPE_SPHERE,
                radius,
                ..Default::default()
            },
            position: from,
            direction: way,
            max_distance: length,
            filter,
            ..Default::default()
        },
        max_hits: PASSED,
    })?;
    let first = hits.into_iter().find(|h| !mine(&h.entity, &h.body));
    Ok(first.map(|h| Landed {
        other: h.entity,
        body: h.body,
        share: h.distance / length,
        point: h.point,
        normal: h.normal,
        surface_tag: h.surface_tag,
    }))
}

/// The source of the effect at `entity`, first, and what it is on, up to the
/// root: what fires a bolt or carries it is not what it meets.
pub(crate) fn lineage(
    source: u64,
    entity: u64,
    parent: impl Fn(Entity) -> Option<Entity>,
) -> Vec<Entity> {
    let mut out = Vec::new();
    if source != 0 {
        out.push(Entity::from_bits(source));
    }
    let up = std::iter::successors(parent(Entity::from_bits(entity)), |e| parent(*e));
    out.extend(up.take(32));
    out
}

/// Plays `loaded`'s effect `asset` where a contact landed, standing on the
/// surface, as the effect that landed is played: its size, colours, sound and
/// what it may do to time and the picture.
fn land(
    ctx: &mut SystemContext<'_>,
    r: &Records,
    c: &Caster<'_>,
    asset: f64,
    at: &Landed,
    seed: u32,
) -> og_core::Result<()> {
    let layout: &Layout = super::layout_decl().ok_or_else(|| invalid("og.Vfx"))?;
    let tick = ctx.time().tick;
    let value = json!({
        "asset": asset, "seed": seed, "surfaceTag": at.surface_tag, "startTick": tick,
        "stopTick": 0, "params": [], "despawn": true, "ran": super::UNSET, "ranFrom": super::UNSET,
        "elapsed": 0, "stoppedAt": -1, "ended": false,
        "trailTarget": 0, "beamTarget": 0, "body": at.body.to_bits(),
        "trailAxis": { "x": 0, "y": 0, "z": 0 },
    });
    let vfx = layout.encode(Some(c.vfx), Some(&value)).map_err(invalid)?;
    let up = if at.normal.is_normalized() {
        at.normal
    } else {
        Vec3::Y
    };
    let q: Quat = og_core::math::quat_from_rotation_arc(Vec3::Y, up);
    let place = json!({
        "position": { "x": at.point.x, "y": at.point.y, "z": at.point.z },
        "quaternion": { "x": q.x, "y": q.y, "z": q.z, "w": q.w },
    });
    let mut parts = vec![
        (r.vfx.0, vfx),
        (
            r.transform.0,
            r.transform.1.encode(None, Some(&place)).map_err(invalid)?,
        ),
    ];
    parts.extend(time_group(ctx, c.look)?);
    ctx.spawn_bytes(parts)?;
    Ok(())
}

/// Moves each contact in its life through this tick. `parts` are the effect's
/// own with one, whatever run made them.
pub(super) fn keep<'a>(
    ctx: &mut SystemContext<'_>,
    r: &Records,
    physics: Option<&PhysicsSystem>,
    c: &Caster<'_>,
    playing: impl Iterator<Item = VfxContactNow<'a>>,
    parts: &[(usize, Entity)],
    parent: impl Fn(usize) -> Entity,
) -> og_core::Result<()> {
    let mut kept = Vec::new();
    let mut mine = None;
    for now in playing {
        let (Ok(id), Ok(hit_id), Some(l), Some(hit_l)) = (
            ctx.id_by_name(CONTACT),
            ctx.id_by_name(HIT),
            decl(CONTACT),
            decl(HIT),
        ) else {
            continue;
        };
        let el = &c.loaded.vfx.elements[now.element];
        let on = parent(now.element);
        // A part spawned this tick has no place yet.
        let Ok(world) = ctx.matrix_world(on) else {
            continue;
        };
        let local = world * Mat4::from_scale(Vec3::splat(c.look.scale)) * el.local_at(now.seconds);
        let place = local.w_axis.truncate();
        let part = parts.iter().find(|(i, _)| *i == now.element).map(|p| p.1);
        let was = part.map(|p| ctx.get_bytes(p, id)).transpose()?;
        let (mut other, mut struck, mut from) = (0, -1.0, place);
        if let Some(was) = &was {
            let row = Row::new(l, was);
            other = row.uint("other").unwrap_or(0);
            struck = row.num("struck").unwrap_or(-1.0);
            from = vec3(&row, "place");
        }
        let way = match now.to {
            None => Some((from, place)),
            Some(_) if now.beam && c.beam_target != 0 => ctx
                .matrix_world(Entity::from_bits(c.beam_target))
                .ok()
                .map(|m| (place, m.w_axis.truncate())),
            Some(to) => Some((place, local.transform_point3(to))),
        };
        let own = mine.get_or_insert_with(|| {
            lineage(c.source, c.entity.to_bits(), |e| {
                let bytes = ctx.get_bytes(e, r.parent.0).ok()?;
                let up = Row::new(&r.parent.1, &bytes).uint(&r.parent.2)?;
                (up != 0).then(|| Entity::from_bits(up))
            })
        });
        let landed = match (physics, way) {
            (Some(p), Some(way)) => {
                let radius = now.what.radius * c.look.scale;
                meet(p, way, radius, now.what.layers, own)?
            }
            _ => None,
        };
        let again = now.what.every > 0.0 && c.elapsed - struck >= f64::from(now.what.every) - 1e-6;
        if let Some(at) = &landed
            && (at.other.to_bits() != other || struck < 0.0 || again)
        {
            struck = c.elapsed;
            let v = |v: Vec3| json!({ "x": v.x, "y": v.y, "z": v.z });
            let hit = json!({
                "entity": c.entity.to_bits(), "asset": c.asset, "element": now.element,
                "source": c.source, "other": at.other.to_bits(), "body": at.body.to_bits(),
                "point": v(at.point), "normal": v(at.normal), "surfaceTag": at.surface_tag,
            });
            let hit = hit_l.encode(None, Some(&hit)).map_err(invalid)?;
            ctx.send_bytes(hit_id, &hit)?;
            if let Some(asset) = c.loaded.contacts.get(now.element).copied().flatten() {
                let tick = ctx.time().tick;
                let seed = og_core::hash::splitmix64(
                    u64::from(c.seed) ^ tick << 16 ^ (now.element as u64) << 56,
                );
                land(ctx, r, c, asset, at, (seed as u32).max(1))?;
            }
        }
        let held = json!({
            "effect": c.entity.to_bits(), "element": now.element,
            "other": landed.as_ref().map_or(0, |h| h.other.to_bits()),
            "reach": landed.as_ref().map_or(1.0, |h| h.share.clamp(0.0, 1.0)),
            "place": { "x": place.x, "y": place.y, "z": place.z },
            "struck": struck,
        });
        let held = l.encode(None, Some(&held)).map_err(invalid)?;
        match (part, was) {
            (Some(part), Some(was)) => {
                kept.push(part);
                if was != held {
                    ctx.set_bytes(part, id, &held)?;
                }
            }
            _ => {
                let born = (now.element, c.start, f64::from(el.at));
                let at = placed(el, now.seconds, c.look.scale);
                spawn_part(ctx, r, on, c.look, born, &at, vec![(id, held)])?;
            }
        }
    }
    for (_, part) in parts {
        if !kept.contains(part) {
            ctx.despawn(*part)?;
        }
    }
    Ok(())
}

/// How much of its way each contact gets before it touches something, by its
/// effect's entity and element.
pub(crate) fn reaches(world: &og_ecs::World) -> BTreeMap<(u64, usize), f32> {
    let mut out = BTreeMap::new();
    let Some(l) = decl(CONTACT).filter(|_| world.id_by_name(CONTACT).is_ok()) else {
        return out;
    };
    let rows = crate::present::extract::column_rows(world, l);
    let slot = |key| Slot::of(l, key);
    let (effect, element, reach) = (slot("effect"), slot("element"), slot("reach"));
    for (_, row) in rows.iter() {
        let key = (
            row.uint(&effect).unwrap_or(0),
            row.uint(&element).unwrap_or(0) as usize,
        );
        out.insert(key, row.num(&reach).map_or(1.0, |x| x as f32));
    }
    out
}
