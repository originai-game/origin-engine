//! Seam 5 read-only physics spatial probes (`clearance`, `raycast`, `overlap`)
//! for `og-probe` v2. Pure objective geometry and contact facts only — never
//! mutates physics or world state, and compiled out in `--features publish`.

#![allow(dead_code)]

use crate::engine::engine;
use crate::present::extract::extract;
use glam::{Mat4, Quat, Vec3};
use og_ecs::{Entity, World};
use og_physics::{
    OverlapDesc, QueryFilter, RaycastAllDesc, RaycastDesc, SHAPE_BOX, SHAPE_CAPSULE, SHAPE_SPHERE,
    ShapeDesc,
};
use serde::{Deserialize, Serialize};

/// Parameters for the Seam 5 `clearance` read-only probe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClearanceParams {
    pub entity: String,
    pub max_probe_distance: Option<f32>,
}

/// One active penetrating contact involving the probed entity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PenetrationFact {
    pub other_entity: String,
    pub depth_m: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

/// Pure objective spatial alignment and ground-clearance facts for an entity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClearanceResult {
    pub entity: String,
    pub collider_world_aabb: Option<[[f32; 3]; 2]>,
    pub visual_mesh_world_aabb: Option<[[f32; 3]; 2]>,
    /// Signed distance from the collider bottom to the nearest supporting
    /// surface below (positive = airborne, 0 = flush, negative = penetrating).
    pub ground_clearance_m: Option<f32>,
    pub ground_entity: Option<String>,
    /// Signed delta `collider_min_y - visual_mesh_min_y` in metres.
    pub collider_vs_mesh_bottom_delta_m: Option<f32>,
    pub penetrating_contacts: Vec<PenetrationFact>,
}

/// Parameters for the Seam 5 `raycast` read-only probe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RaycastParams {
    pub origin: [f32; 3],
    pub dir: [f32; 3],
    pub max_distance: f32,
    pub layer_mask: Option<u32>,
    pub include_sensors: Option<bool>,
    pub max_hits: Option<u32>,
}

/// One hit returned by [`raycast_probe`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RaycastHitFact {
    pub entity: String,
    pub collider_index: u32,
    pub distance: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub sensor: bool,
    pub layer: u32,
}

/// Query shape for [`overlap_probe`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum OverlapShape {
    #[serde(rename_all = "camelCase")]
    Sphere { radius: f32 },
    #[serde(rename_all = "camelCase")]
    Box { half_extents: [f32; 3] },
    #[serde(rename_all = "camelCase")]
    Capsule { half_height: f32, radius: f32 },
}

/// Parameters for the Seam 5 `overlap` read-only probe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OverlapParams {
    pub shape: OverlapShape,
    pub position: [f32; 3],
    pub rotation: Option<[f32; 4]>,
    pub layer_mask: Option<u32>,
    pub include_sensors: Option<bool>,
}

fn entity_label(world: &World, bits: u64) -> String {
    let e = Entity::from_bits(bits);
    if world.is_alive(e) {
        og_probe::Names.id_of(world, e)
    } else {
        bits.to_string()
    }
}

fn merge_aabb(acc: Option<[[f32; 3]; 2]>, next: [[f32; 3]; 2]) -> [[f32; 3]; 2] {
    match acc {
        None => next,
        Some([a_min, a_max]) => [
            [
                a_min[0].min(next[0][0]),
                a_min[1].min(next[0][1]),
                a_min[2].min(next[0][2]),
            ],
            [
                a_max[0].max(next[1][0]),
                a_max[1].max(next[1][1]),
                a_max[2].max(next[1][2]),
            ],
        ],
    }
}

fn transformed_aabb(min: Vec3, max: Vec3, m: Mat4, offset: Vec3) -> [[f32; 3]; 2] {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for ix in 0..2 {
        for iy in 0..2 {
            for iz in 0..2 {
                let corner = Vec3::new(
                    if ix == 0 { min.x } else { max.x },
                    if iy == 0 { min.y } else { max.y },
                    if iz == 0 { min.z } else { max.z },
                );
                let p = m.transform_point3(corner) + offset;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    [lo.to_array(), hi.to_array()]
}

fn visual_mesh_aabb(engine_id: u32, world: &World, entity_bits: u64) -> Option<[[f32; 3]; 2]> {
    let eng = engine(engine_id).ok()?;
    let mut rs = eng.render.try_borrow_mut().ok()?;
    extract(world, &mut rs);
    let back = rs.scene.frame.origin - rs.zero;
    let mut draws: Vec<(og_render::MeshHandle, Mat4)> = Vec::new();
    for (idx, &e) in rs.ids.instances.iter().enumerate() {
        if e == entity_bits
            && let Some(inst) = rs.scene.objects.instances.get(idx)
        {
            draws.push((inst.mesh, inst.transform));
        }
    }
    if let Some(&palette) = rs.atmo.palettes.get(&entity_bits) {
        for s in &rs.scene.objects.skinned_instances {
            if s.palette == palette {
                draws.push((s.mesh, s.transform));
            }
        }
    }
    let mut acc = None;
    for (mesh, transform) in draws {
        if let Some((min, max)) = crate::present::geometry::mesh_bounds(&mut rs, mesh) {
            acc = Some(merge_aabb(acc, transformed_aabb(min, max, transform, back)));
        }
    }
    acc
}

/// Computes pure objective ground-clearance, collider-vs-visual-mesh delta, and
/// active penetrating contact facts for `params.entity`.
pub(crate) fn clearance(
    engine_id: u32,
    world: &World,
    params: &ClearanceParams,
) -> Result<ClearanceResult, String> {
    let eng = engine(engine_id)?;
    let e = og_probe::Names
        .resolve(world, &params.entity)
        .ok_or_else(|| format!("no live entity '{}'", params.entity))?;
    let entity_bits = e.to_bits();
    let entity_name = og_probe::Names.id_of(world, e);
    let phys = eng.state.borrow().physics.clone();
    let visual_mesh_world_aabb = visual_mesh_aabb(engine_id, world, entity_bits);

    let Some(phys) = phys else {
        return Ok(ClearanceResult {
            entity: entity_name,
            collider_world_aabb: None,
            visual_mesh_world_aabb,
            ground_clearance_m: None,
            ground_entity: None,
            collider_vs_mesh_bottom_delta_m: None,
            penetrating_contacts: Vec::new(),
        });
    };

    let colliders = phys.dump_colliders();
    let mut collider_world_aabb = None;
    let mut sensor_fallback_aabb = None;
    for c in colliders.iter().filter(|c| c.entity == entity_bits) {
        if c.sensor {
            sensor_fallback_aabb = Some(merge_aabb(sensor_fallback_aabb, c.world_aabb));
        } else {
            collider_world_aabb = Some(merge_aabb(collider_world_aabb, c.world_aabb));
        }
    }
    let collider_world_aabb = collider_world_aabb.or(sensor_fallback_aabb);

    let mut penetrating_contacts = Vec::new();
    let mut deepest_ground_penetration: Option<(f32, u64)> = None;
    if let Some(dump) = phys.dump() {
        for c in &dump.contacts {
            if c.sensor || c.deepest_dist >= 0.0 {
                continue;
            }
            let (other, normal) = if c.a == entity_bits {
                (c.b, c.normal)
            } else if c.b == entity_bits {
                (c.a, -c.normal)
            } else {
                continue;
            };
            let depth_m = -c.deepest_dist;
            if normal.y.abs() > 0.5 && deepest_ground_penetration.is_none_or(|(d, _)| depth_m > d) {
                deepest_ground_penetration = Some((depth_m, other));
            }
            penetrating_contacts.push(PenetrationFact {
                other_entity: entity_label(world, other),
                depth_m,
                point: c.point.to_array(),
                normal: normal.to_array(),
            });
        }
    }

    let max_probe = params.max_probe_distance.unwrap_or(50.0).max(0.01);
    let (mut ground_clearance_m, mut ground_entity) = (None, None);
    if let Some([min, max]) = collider_world_aabb {
        const PROBE_LIFT: f32 = 0.02;
        let origin = Vec3::new(
            (min[0] + max[0]) * 0.5,
            min[1] + PROBE_LIFT,
            (min[2] + max[2]) * 0.5,
        );
        let desc = RaycastDesc {
            origin,
            direction: Vec3::NEG_Y,
            max_distance: max_probe + PROBE_LIFT,
            solid: true,
            filter: QueryFilter {
                mask: 0,
                include_sensors: false,
                exclude: Some(e),
                kind_flags: 0,
            },
        };
        if let Ok(q) = phys.query(world)
            && let Ok(Some(hit)) = q.raycast(&desc)
        {
            ground_clearance_m = Some(hit.distance - PROBE_LIFT);
            ground_entity = Some(entity_label(world, hit.entity.to_bits()));
        }
    }
    if let Some((depth_m, other)) = deepest_ground_penetration
        && ground_clearance_m.is_none_or(|d| d <= 0.005)
    {
        ground_clearance_m = Some(-depth_m);
        ground_entity = Some(entity_label(world, other));
    }

    let collider_vs_mesh_bottom_delta_m = match (collider_world_aabb, visual_mesh_world_aabb) {
        (Some([c_min, _]), Some([m_min, _])) => Some(c_min[1] - m_min[1]),
        _ => None,
    };

    Ok(ClearanceResult {
        entity: entity_name,
        collider_world_aabb,
        visual_mesh_world_aabb,
        ground_clearance_m,
        ground_entity,
        collider_vs_mesh_bottom_delta_m,
        penetrating_contacts,
    })
}

/// Read-only Seam 5 raycast over the authoritative Rapier BVH.
pub(crate) fn raycast_probe(
    engine_id: u32,
    world: &World,
    params: &RaycastParams,
) -> Result<Vec<RaycastHitFact>, String> {
    let eng = engine(engine_id)?;
    let Some(phys) = eng.state.borrow().physics.clone() else {
        return Ok(Vec::new());
    };
    let mask = params
        .layer_mask
        .map_or(0, |m| if m == u32::MAX { 0 } else { m });
    let filter = QueryFilter {
        mask,
        include_sensors: params.include_sensors.unwrap_or(false),
        exclude: None,
        kind_flags: 0,
    };
    let ray = RaycastDesc {
        origin: Vec3::from_array(params.origin),
        direction: Vec3::from_array(params.dir),
        max_distance: params.max_distance,
        solid: true,
        filter,
    };
    let q = phys.query(world).map_err(|e| e.reason().to_string())?;
    let max_hits = params.max_hits.unwrap_or(1);
    let hits = if max_hits <= 1 {
        q.raycast(&ray)
            .map_err(|e| e.reason().to_string())?
            .into_iter()
            .collect()
    } else {
        q.raycast_all(&RaycastAllDesc { ray, max_hits })
            .map_err(|e| e.reason().to_string())?
    };
    let colliders = phys.dump_colliders();
    Ok(hits
        .into_iter()
        .map(|h| {
            let bits = h.entity.to_bits();
            let meta = colliders.iter().find(|c| c.entity == bits);
            RaycastHitFact {
                entity: entity_label(world, bits),
                collider_index: meta.map_or(0, |c| c.index),
                distance: h.distance,
                point: h.point.to_array(),
                normal: h.normal.to_array(),
                sensor: meta.is_some_and(|c| c.sensor),
                layer: meta.map_or(0, |c| c.membership_bits),
            }
        })
        .collect())
}

/// Read-only Seam 5 shape overlap over the authoritative Rapier BVH.
pub(crate) fn overlap_probe(
    engine_id: u32,
    world: &World,
    params: &OverlapParams,
) -> Result<Vec<String>, String> {
    let eng = engine(engine_id)?;
    let Some(phys) = eng.state.borrow().physics.clone() else {
        return Ok(Vec::new());
    };
    let shape = match params.shape {
        OverlapShape::Sphere { radius } => ShapeDesc {
            shape: SHAPE_SPHERE,
            radius,
            ..ShapeDesc::default()
        },
        OverlapShape::Box { half_extents } => ShapeDesc {
            shape: SHAPE_BOX,
            size: Vec3::from_array(half_extents) * 2.0,
            ..ShapeDesc::default()
        },
        OverlapShape::Capsule {
            half_height,
            radius,
        } => ShapeDesc {
            shape: SHAPE_CAPSULE,
            height: half_height * 2.0,
            radius,
            ..ShapeDesc::default()
        },
    };
    let rotation = params
        .rotation
        .map(Quat::from_array)
        .unwrap_or(Quat::IDENTITY);
    let mask = params
        .layer_mask
        .map_or(0, |m| if m == u32::MAX { 0 } else { m });
    let desc = OverlapDesc {
        shape,
        position: Vec3::from_array(params.position),
        rotation,
        filter: QueryFilter {
            mask,
            include_sensors: params.include_sensors.unwrap_or(false),
            exclude: None,
            kind_flags: 0,
        },
    };
    let q = phys.query(world).map_err(|e| e.reason().to_string())?;
    let hits = q.overlap(&desc).map_err(|e| e.reason().to_string())?;
    Ok(hits
        .into_iter()
        .map(|e| entity_label(world, e.to_bits()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearance_result_serializes_camel_case_pure_facts() {
        let res = ClearanceResult {
            entity: "knight".into(),
            collider_world_aabb: Some([[-0.3, 0.05, -0.3], [0.3, 1.85, 0.3]]),
            visual_mesh_world_aabb: Some([[-0.4, 0.0, -0.4], [0.4, 1.8, 0.4]]),
            ground_clearance_m: Some(0.05),
            ground_entity: Some("floor".into()),
            collider_vs_mesh_bottom_delta_m: Some(0.05),
            penetrating_contacts: vec![PenetrationFact {
                other_entity: "wall".into(),
                depth_m: 0.012,
                point: [0.3, 0.9, 0.0],
                normal: [-1.0, 0.0, 0.0],
            }],
        };
        let v = serde_json::to_value(&res).expect("serialize ClearanceResult");
        assert_eq!(v["entity"], "knight");
        assert_eq!(v["groundEntity"], "floor");
        assert!(v.get("colliderWorldAabb").is_some());
        assert!(v.get("visualMeshWorldAabb").is_some());
        assert!(v.get("groundClearanceM").is_some());
        assert!(v.get("colliderVsMeshBottomDeltaM").is_some());
        assert_eq!(v["penetratingContacts"][0]["otherEntity"], "wall");
        assert!(v.get("fixHint").is_none());
    }

    #[test]
    fn transformed_aabb_handles_translation_and_rotation() {
        let m = Mat4::from_translation(Vec3::new(10.0, 2.0, -3.0));
        let [lo, hi] = transformed_aabb(
            Vec3::splat(-0.5),
            Vec3::splat(0.5),
            m,
            Vec3::new(1.0, 0.0, 0.0),
        );
        assert!((lo[0] - 10.5).abs() < 1e-5);
        assert!((lo[1] - 1.5).abs() < 1e-5);
        assert!((hi[2] - -2.5).abs() < 1e-5);
    }
}
