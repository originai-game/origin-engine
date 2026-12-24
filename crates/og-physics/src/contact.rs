//! What two surfaces that met tell sound and effects (og.SurfaceContact):
//! one event whoever found the contact, thinned by one rule, so a slide of
//! rubble costs what the game allows.
//!
//! The rule reads the contacts alone, never the order they were found in:
//! they are put in a total order first (the harder first; among equals by
//! where and how they met, and by entity last, for a world built again hands
//! its entities other ids), so two hosts, a restored world and a restarted
//! one keep and merge the same ones.

use og_core::glam::Vec3;
use og_core::{Reflect, Result};
use og_ecs::{SystemContext, World};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// `SurfaceContact.kind`: two solid surfaces struck each other.
pub const SURFACE_IMPACT: u32 = 0;
/// `SurfaceContact.kind`: something crossed the surface of water.
pub const SURFACE_SPLASH: u32 = 1;
/// `SurfaceContact.kind`: a hit volume struck a target.
pub const SURFACE_STRIKE: u32 = 2;
/// `SurfaceContact.kind`: a foot came down on the ground.
pub const SURFACE_STEP: u32 = 3;

/// Two surfaces met during the tick: the one event sound and effects answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.SurfaceContact")]
pub struct SurfaceContact {
    /// How they met.
    #[reflect(variants = ["impact", "splash", "strike", "step"])]
    pub kind: u32,
    /// Where in its course the contact is.
    #[reflect(variants = ["began"])]
    pub phase: u32,
    /// Who met the other: the dynamic one of the two, else the lower id; for a splash what crossed the water, for a strike the hit volume's owner, for a step who walks.
    pub entity: u64,
    /// What it met; for a splash the water.
    pub other: u64,
    /// Which part of `entity` met it (0: the whole), for a step which foot.
    pub part: u32,
    /// Where they met, in world space.
    #[reflect(unit = "m")]
    pub point: Vec3,
    /// The unit normal there, out of `other` towards `entity`.
    pub normal: Vec3,
    /// How fast they closed along the normal; negative for what leaves water.
    #[reflect(unit = "m/s")]
    pub approach: f32,
    /// `entity`'s velocity along the surface, relative to `other`.
    #[reflect(unit = "m/s")]
    pub slip: Vec3,
    /// How hard they met, this contact alone (0 for a strike and a step: they have no mass).
    #[reflect(min = 0, unit = "N*s")]
    pub impulse: f32,
    /// `entity`'s surface tag at the point.
    #[reflect(name = "surfaceTag")]
    pub surface_tag: u32,
    /// `other`'s surface tag at the point.
    #[reflect(name = "otherSurfaceTag")]
    pub other_surface_tag: u32,
    /// Metres of water over the point.
    #[reflect(name = "waterDepth", min = 0, unit = "m")]
    pub water_depth: f32,
    /// The contacts folded into this one.
    pub merged: u32,
}

/// How many og.SurfaceContact a tick sends, and what it left out.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.SurfaceContacts")]
pub struct SurfaceContacts {
    /// The most events of one kind a tick.
    #[reflect(min = 0, max = 1024, default = 64)]
    pub limit: u32,
    /// The tick `merged` and `dropped` count (written).
    #[reflect(unit = "ticks")]
    pub tick: u32,
    /// Contacts folded into others that tick (written).
    pub merged: u32,
    /// Contacts no event tells of that tick (written).
    pub dropped: u32,
    /// `merged` over the world's life (written).
    #[reflect(name = "totalMerged")]
    pub total_merged: u32,
    /// `dropped` over the world's life (written).
    #[reflect(name = "totalDropped")]
    pub total_dropped: u32,
}

impl Default for SurfaceContacts {
    fn default() -> Self {
        SurfaceContacts {
            limit: 64,
            tick: 0,
            merged: 0,
            dropped: 0,
            total_merged: 0,
            total_dropped: 0,
        }
    }
}

/// Registers the event and its resource with `world` and grants them to
/// scheduled `system`, which sends it ([`send_surface_contacts`]): until then a world has neither.
pub fn enable_surface_contacts(world: &mut World, system: &str) -> Result<()> {
    world.register::<SurfaceContact>()?;
    world.register::<SurfaceContacts>()?;
    if !world.has_resource::<SurfaceContacts>() {
        world.insert_resource(SurfaceContacts::default())?;
    }
    world.grant(system, &[SurfaceContact::NAME, SurfaceContacts::NAME])
}

/// Whether anything listens for [`SurfaceContact`]s in this world.
pub fn surface_contacts_wanted(ctx: &SystemContext<'_>) -> bool {
    ctx.id_by_name(SurfaceContact::NAME).is_ok()
}

/// Sends one tick's contacts of a kind or more, thinned by
/// og.SurfaceContacts. Each kind has one sender.
pub fn send_surface_contacts(ctx: &SystemContext<'_>, contacts: Vec<SurfaceContact>) -> Result<()> {
    if contacts.is_empty() {
        return Ok(());
    }
    let now = ctx.time().tick as u32;
    let mut told = *ctx.resource::<SurfaceContacts>()?;
    let thinned = thin(contacts, told.limit as usize);
    for c in &thinned.kept {
        ctx.send(*c)?;
    }
    if thinned.merged > 0 || thinned.dropped > 0 {
        if told.tick != now {
            (told.tick, told.merged, told.dropped) = (now, 0, 0);
        }
        for (n, more) in [
            (&mut told.merged, thinned.merged),
            (&mut told.total_merged, thinned.merged),
            (&mut told.dropped, thinned.dropped),
            (&mut told.total_dropped, thinned.dropped),
        ] {
            *n = n.saturating_add(more);
        }
        *ctx.resource_mut::<SurfaceContacts>()? = told;
    }
    Ok(())
}

struct Thinned {
    kept: Vec<SurfaceContact>,
    merged: u32,
    dropped: u32,
}

/// The harder first within a kind; total over the contacts' own values.
fn order(a: &SurfaceContact, b: &SurfaceContact) -> Ordering {
    let vector = |a: Vec3, b: Vec3| {
        (a.x.total_cmp(&b.x))
            .then(a.y.total_cmp(&b.y))
            .then(a.z.total_cmp(&b.z))
    };
    (a.kind.cmp(&b.kind))
        .then(b.impulse.total_cmp(&a.impulse))
        .then_with(|| b.approach.abs().total_cmp(&a.approach.abs()))
        .then_with(|| vector(a.point, b.point))
        .then_with(|| vector(a.normal, b.normal))
        .then_with(|| a.approach.total_cmp(&b.approach))
        .then_with(|| vector(a.slip, b.slip))
        .then(a.surface_tag.cmp(&b.surface_tag))
        .then(a.other_surface_tag.cmp(&b.other_surface_tag))
        .then_with(|| a.water_depth.total_cmp(&b.water_depth))
        .then(a.part.cmp(&b.part))
        .then(a.entity.cmp(&b.entity))
        .then(a.other.cmp(&b.other))
        .then(a.merged.cmp(&b.merged))
}

fn thin(mut contacts: Vec<SurfaceContact>, limit: usize) -> Thinned {
    og_core::sort::sort_by(&mut contacts, order);
    let found = contacts.len() as u32;
    let fold = |into: &mut SurfaceContact, c: &SurfaceContact| into.merged += 1 + c.merged;
    // The hardest of a pair's contacts at one part stands for them all.
    let mut firsts = BTreeMap::new();
    let mut single: Vec<SurfaceContact> = Vec::with_capacity(contacts.len());
    for c in contacts {
        let pair = (c.entity.min(c.other), c.entity.max(c.other));
        let at = *firsts.entry((c.kind, pair, c.part)).or_insert(single.len());
        match single.get_mut(at) {
            Some(first) => fold(first, &c),
            None => single.push(c),
        }
    }
    // Past the limit, the nearest kept one of its kind and materials.
    let materials = |c: &SurfaceContact| {
        let (a, b) = (c.surface_tag, c.other_surface_tag);
        (a.min(b), a.max(b))
    };
    let mut kept: Vec<SurfaceContact> = Vec::with_capacity(single.len());
    for of_kind in single.chunk_by(|a, b| a.kind == b.kind) {
        let (stand, rest) = of_kind.split_at(limit.min(of_kind.len()));
        let from = kept.len();
        kept.extend_from_slice(stand);
        for c in rest {
            let nearest = (kept[from..].iter_mut())
                .filter(|k| materials(k) == materials(c))
                .min_by(|a, b| {
                    let away = |k: &SurfaceContact| k.point.distance_squared(c.point);
                    away(a).total_cmp(&away(b))
                });
            if let Some(k) = nearest {
                fold(k, c);
            }
        }
    }
    // Each contact found is kept, merged into a kept one or dropped.
    let merged = kept.iter().map(|c| c.merged).sum();
    Thinned {
        merged,
        dropped: found - kept.len() as u32 - merged,
        kept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(entity: u64, other: u64, impulse: f32, x: f32, tags: (u32, u32)) -> SurfaceContact {
        SurfaceContact {
            entity,
            other,
            impulse,
            point: Vec3::new(x, 0.0, 0.0),
            surface_tag: tags.0,
            other_surface_tag: tags.1,
            ..SurfaceContact::default()
        }
    }

    /// (entity, impulse, merged) of what is kept, then the merged and dropped.
    fn told(contacts: &[SurfaceContact], limit: usize) -> (Vec<(u64, f32, u32)>, u32, u32) {
        let t = thin(contacts.to_vec(), limit);
        let kept = t.kept.iter().map(|c| (c.entity, c.impulse, c.merged));
        (kept.collect(), t.merged, t.dropped)
    }

    #[test]
    fn the_same_contacts_in_any_order_are_kept_and_merged_alike() {
        let contacts = [
            // One pair three times, named either way round.
            hit(1, 9, 5.0, 0.0, (1, 2)),
            hit(9, 1, 7.0, 0.1, (2, 1)),
            hit(1, 9, 5.0, 0.2, (1, 2)),
            // Equals: by where they met, whatever their ids.
            hit(3, 9, 3.0, 50.0, (1, 2)),
            hit(4, 9, 3.0, 10.0, (1, 2)),
            // Past a limit of two: nearest to the one at 10 m; no such materials.
            hit(5, 9, 1.0, 9.0, (2, 1)),
            hit(6, 9, 2.0, 0.0, (8, 8)),
            // Another kind has a limit of its own.
            SurfaceContact {
                kind: SURFACE_SPLASH,
                ..hit(7, 8, 0.1, 0.0, (0, 0))
            },
        ];
        let expected = (vec![(9, 7.0, 2), (4, 3.0, 2), (7, 0.1, 0)], 4, 1);
        let mut order = contacts;
        for turn in 0..contacts.len() {
            order.rotate_left(1);
            order.swap(turn, (turn * 3 + 1) % contacts.len());
            assert_eq!(told(&order, 2), expected, "{turn}");
        }
        assert_eq!(told(&contacts, 0), (vec![], 0, 8));
    }
}
