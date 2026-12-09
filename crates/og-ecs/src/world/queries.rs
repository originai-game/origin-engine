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
    pub fn query_plan<'w>(&'w self, plan: &'w mut QueryPlan) -> QueryIter<'w> {
        plan.iter(self)
    }

    /// Iterates all non-empty archetypes containing component `id` (read-only)
    /// using the world's `O(1)` component-to-archetype index (zero name resolution
    /// or full-archetype scan).
    pub fn query_id(&self, id: crate::SchemaId) -> Result<QueryIter<'_>> {
        self.registry.check(id)?;
        let access = Arc::new(QueryAccess::single_read(id));
        Ok(QueryIter::from_plan(
            self,
            access,
            self.archetypes_with(id),
            self.world_since(),
        ))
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
        referencing(self, field, target)
    }

    /// A spatial index of the entities `desc` selects, placed at their
    /// `desc.field` value as it is now ([`crate::spatial`]). Refused for a
    /// field that is not a `vec3` or `vec2`, or an unknown type.
    pub fn spatial(&self, desc: &SpatialDesc) -> Result<SpatialHash> {
        spatial_points(self, desc)
    }
}

/// The points of `desc` in `world`.
pub(crate) fn spatial_points(world: &World, desc: &SpatialDesc) -> Result<SpatialHash> {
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
    let transform_id = world.id_by_name("og.Transform").ok();
    let parent_id = world.id_by_name("og.Parent").ok();
    let is_transform_pos = transform_id == Some(field.component) && field.field == 0;
    let mut points = Vec::new();
    for arch in &world.archetypes {
        if !arch.has(field.component)
            || !desc.with.iter().all(|id| arch.has(*id))
            || desc.without.iter().any(|id| arch.has(*id))
            || arch.entities.is_empty()
        {
            continue;
        }
        if is_transform_pos && parent_id.is_some_and(|p| arch.has(p)) {
            for &e in &arch.entities {
                let p = world.matrix_world(e)?.w_axis.truncate();
                if p.is_finite() {
                    points.push((e, p.to_array()));
                }
            }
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
        let col = arch.columns[c]
            .try_borrow()
            .map_err(|_| busy(&world.registry.field_name(field)))?;
        read(col.bytes());
    }
    SpatialHash::new(points, desc.cell)
}

/// [`World::referencing`].
pub(crate) fn referencing(world: &World, field: FieldRef, target: Entity) -> Result<Vec<Entity>> {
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
        let col = arch.columns[c]
            .try_borrow()
            .map_err(|_| busy(&world.registry.field_name(field)))?;
        scan(col.bytes());
    }
    og_core::sort::sort(&mut out);
    Ok(out)
}

#[cfg(test)]
mod spatial_parent_tests {
    use super::*;
    use crate::transform::{Parent, Transform};

    #[test]
    fn spatial_points_composes_parent_world_position() {
        let mut world = World::new(&crate::WorldDesc::default()).unwrap();
        world.register::<Transform>().unwrap();
        world.register::<Parent>().unwrap();
        let parent = world
            .spawn((Transform {
                position: og_core::glam::Vec3::new(100.0, 0.0, 0.0),
                ..Transform::default()
            },))
            .unwrap();
        let child = world
            .spawn((
                Transform {
                    position: og_core::glam::Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
                Parent {
                    entity: parent.to_bits(),
                },
            ))
            .unwrap();
        let tid = world.id_by_name("og.Transform").unwrap();
        let hash = world
            .spatial(&SpatialDesc {
                field: FieldRef {
                    component: tid,
                    field: 0,
                    ty: og_core::reflect::FieldType::Vec3,
                },
                with: Vec::new(),
                without: Vec::new(),
                cell: 4.0,
            })
            .unwrap();
        let near_origin = hash.within([0.0, 0.0, 0.0], 5.0);
        assert!(
            !near_origin.iter().any(|n| n.entity == child),
            "child must not be indexed at local origin"
        );
        let near_world = hash.within([102.0, 0.0, 0.0], 1.0);
        assert!(
            near_world.iter().any(|n| n.entity == child),
            "child must be indexed at composed world position (102, 0, 0)"
        );
    }
}
