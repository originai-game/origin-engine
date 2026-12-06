//! Direct world queries, pre-compiled query plans, entity-link scans, and spatial indices.

use super::{World, busy};
use crate::entity::Entity;
use crate::query::{QueryAccess, QueryDesc, QueryIter};
use crate::query_plan::QueryPlan;
use crate::registry::FieldRef;
use crate::spatial::{SpatialDesc, SpatialHash};
use og_core::{Error, ErrorKind, Result};
use std::sync::Arc;

impl World {
    /// Pre-compiles a [`QueryDesc`] into a reusable [`QueryPlan`].
    pub fn compile_query(&self, desc: &QueryDesc) -> Result<QueryPlan> {
        QueryPlan::compile(self, desc)
    }

    /// Iterates a pre-compiled [`QueryPlan`] without re-parsing component names.
    pub fn query_plan<'w>(&'w self, plan: &mut QueryPlan) -> QueryIter<'w> {
        plan.iter(self)
    }

    // ---- queries ----------------------------------------------------------

    /// Iterates the archetypes matching `desc`, outside the schedule, with
    /// exactly the read and write access `desc` lists.
    pub fn query(&self, desc: &QueryDesc) -> Result<QueryIter<'_>> {
        let access = QueryAccess::resolve(&self.registry, desc, "world query")?;
        for id in access
            .changed
            .iter()
            .chain(&access.added)
            .chain(&access.removed)
        {
            if !self.is_tracked(*id) {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!(
                        "world query: '{}' is not tracked, so it has no changes to filter by (a system filtering on it, or World::track, tracks it)",
                        self.registry.name(*id)
                    ),
                ));
            }
        }
        Ok(QueryIter::new(self, Arc::new(access), self.world_since()))
    }

    /// The entities whose `field` (a `u64` entity link, such as a parent)
    /// holds `target`, in entity order (index, then generation).
    pub fn referencing(&self, field: FieldRef, target: Entity) -> Result<Vec<Entity>> {
        referencing(self, field, target, true)
    }

    /// A spatial index of the entities `desc` selects, placed at their
    /// `desc.field` value as it is now ([`crate::spatial`]). Refused for a
    /// field that is not a `vec3` or `vec2`, or an unknown type.
    pub fn spatial(&self, desc: &SpatialDesc) -> Result<SpatialHash> {
        spatial_points(self, desc, true)
    }
}

/// The points of `desc` in `world` (`guarded`: refuse a borrowed column,
/// else read it in place, as a running system's snapshot does).
pub(crate) fn spatial_points(
    world: &World,
    desc: &SpatialDesc,
    guarded: bool,
) -> Result<SpatialHash> {
    let field = desc.field;
    world.registry.check_field(field)?;
    for id in desc.with.iter().chain(&desc.without) {
        world.registry.check(*id)?;
    }
    if !matches!(
        field.ty,
        og_core::reflect::FieldType::Vec3 | og_core::reflect::FieldType::Vec2
    ) {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "a spatial index places entities by a vec3 or vec2 field; {} is {}",
                world.registry.field_name(field),
                field.ty.name()
            ),
        ));
    }
    let mut points = Vec::new();
    for arch in &world.archetypes {
        if !arch.has(field.component)
            || !desc.with.iter().all(|id| arch.has(*id))
            || desc.without.iter().any(|id| arch.has(*id))
            || arch.entities.is_empty()
        {
            continue;
        }
        let c = arch
            .column_index(field.component, field.field)
            .expect("the archetype has the component");
        let mut read = |bytes: &[u8]| {
            let size = bytes.len() / arch.len();
            for (row, e) in arch.entities.iter().enumerate() {
                if let Some(p) =
                    crate::spatial::position(field.ty, &bytes[row * size..(row + 1) * size])
                {
                    points.push((*e, p));
                }
            }
        };
        match arch.columns[c].try_borrow() {
            Ok(col) => read(col.bytes()),
            Err(_) if !guarded => {
                // SAFETY: as in `World::write_columns`: only the running
                // system holds a column mutably, blocked in this call.
                read(unsafe { &*arch.columns[c].as_ptr() }.bytes())
            }
            Err(_) => return Err(busy(&world.registry.field_name(field))),
        }
    }
    SpatialHash::new(points, desc.cell)
}

/// [`World::referencing`] (`guarded` as in [`spatial_points`]).
pub(crate) fn referencing(
    world: &World,
    field: FieldRef,
    target: Entity,
    guarded: bool,
) -> Result<Vec<Entity>> {
    world.registry.check_field(field)?;
    if field.ty != og_core::reflect::FieldType::U64 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("{} is not an entity link", world.registry.field_name(field)),
        ));
    }
    let want = target.to_bits().to_le_bytes();
    let mut out = Vec::new();
    for arch in &world.archetypes {
        let Some(c) = arch.column_index(field.component, field.field) else {
            continue;
        };
        let mut scan = |bytes: &[u8]| {
            for (row, e) in arch.entities.iter().enumerate() {
                if bytes[row * 8..row * 8 + 8] == want {
                    out.push(*e);
                }
            }
        };
        match arch.columns[c].try_borrow() {
            Ok(col) => scan(col.bytes()),
            // SAFETY: as in `World::write_columns`.
            Err(_) if !guarded => scan(unsafe { &*arch.columns[c].as_ptr() }.bytes()),
            Err(_) => return Err(busy(&world.registry.field_name(field))),
        }
    }
    og_core::sort::sort(&mut out);
    Ok(out)
}
