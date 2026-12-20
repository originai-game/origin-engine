//! The colliders particles, visual bodies and debris meet, and the force
//! fields particles are accelerated by.

use super::*;

/// Where each collider was when a tick last placed it, and the rigid
/// motion that tick gave it: what a visual fluid it meets is carried by.
/// The renderer's own, never the world's.
#[derive(Default)]
pub(crate) struct ColliderHistory {
    /// By entity bits.
    placed: IdMap<u64, Placed>,
}

struct Placed {
    tick: u64,
    /// In the absolute world, so a moved og.WorldOrigin is no motion.
    at: glam::DVec3,
    turn: glam::Quat,
    /// m/s and rad/s over the ticks up to `tick`.
    linear: Vec3,
    angular: Vec3,
}

/// The velocity and spin that take a pose to another in `seconds`.
fn motion_between(
    before: (glam::DVec3, glam::Quat),
    now: (glam::DVec3, glam::Quat),
    seconds: f32,
) -> (Vec3, Vec3) {
    let (axis, angle) = (now.1 * before.1.inverse()).to_axis_angle();
    // The short way round.
    let angle = if angle > std::f32::consts::PI {
        angle - std::f32::consts::TAU
    } else {
        angle
    };
    (
        (now.0 - before.0).as_vec3() / seconds,
        axis * (angle / seconds),
    )
}

impl ColliderHistory {
    /// The motion of the collider of `entity`, placed at `at` and `turn`
    /// at `tick`: none the first time it is seen, after a rewind, or when
    /// it was snapped (`cut`) or jumped further than `snap` in a tick.
    fn motion(
        &mut self,
        entity: u64,
        tick: u64,
        rate: f32,
        (at, turn): (glam::DVec3, glam::Quat),
        (cut, snap): (bool, f32),
    ) -> (Vec3, Vec3) {
        let rest = (Vec3::ZERO, Vec3::ZERO);
        let moved = match self.placed.get(&entity) {
            // Display frames between ticks: as the tick left it.
            Some(p) if p.tick == tick => return (p.linear, p.angular),
            Some(p) if p.tick < tick && !cut && rate > 0.0 => {
                let ticks = (tick - p.tick) as f32;
                let far = snap > 0.0 && (at - p.at).as_vec3().length() > snap * ticks;
                if far {
                    rest
                } else {
                    motion_between((p.at, p.turn), (at, turn), ticks / rate)
                }
            }
            _ => rest,
        };
        self.placed.insert(
            entity,
            Placed {
                tick,
                at,
                turn,
                linear: moved.0,
                angular: moved.1,
            },
        );
        moved
    }
}

/// The colliders CPU-simulated particles bounce off, visual bodies meet and
/// the debris layer's pieces land on (`RenderScene::colliders`): every
/// solid, nonzero-layer og.Collider that is a box, sphere, capsule,
/// cylinder, convex hull or terrain height field, placed as physics
/// places it, while the frame has debris, a visual body or fluid, or a
/// particle system with collision. Compute particles
/// read these where their emitter names them (`collision ... colliders`)
/// and in sprite mode, the depth buffer otherwise; the CPU path always
/// reads these, so sparks bounce on the ground and on solid shapes.
pub(super) fn colliders(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    rs.scene.world.colliders.clear();
    rs.scene.world.collider_motion.clear();
    let colliding = !rs.scene.objects.debris.is_empty()
        || rs.scene.has_visual_bodies()
        || rs.scene.world.fluids_3d.iter().any(|f| f.visual.is_some())
        || rs.scene.effects.particles.iter().any(|s| {
            rs.scene.emitter(s.emitter).is_some_and(|e| {
                e.collision.is_some()
                    || e.sub_emitters.iter().any(|sub| {
                        rs.scene
                            .emitter(sub.emitter)
                            .is_some_and(|ce| ce.collision.is_some())
                    })
            })
        });
    let Some(layout) = rs.draw.collider.as_ref().filter(|_| colliding) else {
        rs.collider_history.placed.clear();
        return;
    };
    let rows = column_rows(world, layout);
    if rows.is_empty() {
        rs.collider_history.placed.clear();
        return;
    }
    let (tick, rate) = (rs.scene.frame.tick, rs.scene.frame.tick_rate);
    let zero = crate::world::origin::zero(world, rs.draw.origin.as_ref());
    let snap =
        read_resource::<crate::host::wire::record::RenderSettings>(world, rs.settings.as_ref())
            .map_or(crate::present::interpolate::SNAP_DISTANCE, |s| {
                s.snap_distance
            });
    let slot = |key| FieldSlot::of(layout, key);
    let (shape_s, size_s, radius_s, height_s) =
        (slot("shape"), slot("size"), slot("radius"), slot("height"));
    let (mesh_s, offset_s, quat_s) = (slot("mesh"), slot("offset"), slot("quaternion"));
    let (sensor_s, layers_s) = (slot("sensor"), slot("layers"));
    for (e, v) in rows.iter() {
        if v.flag(&sensor_s).unwrap_or(false) || v.uint(&layers_s) == Some(0) {
            continue;
        }
        let num = |s: &FieldSlot, d: f32| v.num(s).map_or(d, |x| x as f32);
        let vec3 = |s: &FieldSlot, d: Vec3| {
            Vec3::new(
                v.lane(s, "x").map_or(d.x, |x| x as f32),
                v.lane(s, "y").map_or(d.y, |x| x as f32),
                v.lane(s, "z").map_or(d.z, |x| x as f32),
            )
        };
        let quat = glam::Quat::from_xyzw(
            v.lane(&quat_s, "x").map_or(0.0, |x| x as f32),
            v.lane(&quat_s, "y").map_or(0.0, |x| x as f32),
            v.lane(&quat_s, "z").map_or(0.0, |x| x as f32),
            v.lane(&quat_s, "w").map_or(1.0, |x| x as f32),
        )
        .normalize();
        let offset = vec3(&offset_s, Vec3::ZERO);
        let world_m = h.tick_world_of(e);
        let local = Mat4::from_rotation_translation(quat, offset);
        let m = world_m * local;
        let shape_name = v.text(&shape_s);
        let shape = shape_name
            .as_deref()
            .unwrap_or_else(|| match v.uint(&shape_s) {
                None | Some(0) => "box",
                Some(1) => "sphere",
                Some(2) => "capsule",
                Some(3) => "cylinder",
                Some(4) => "convex",
                Some(5) => "trimesh",
                Some(6) => "heightfield",
                _ => "",
            });
        let scale = world_m
            .to_scale_rotation_translation()
            .0
            .abs()
            .max_element();
        let collider = 'shape: {
            Some(match shape {
                "box" => og_render::SceneCollider::Box {
                    transform: m,
                    half_extents: vec3(&size_s, Vec3::ONE) * 0.5,
                },
                "sphere" => og_render::SceneCollider::Sphere {
                    center: m.transform_point3(Vec3::ZERO),
                    radius: num(&radius_s, 0.5) * scale,
                },
                "capsule" => {
                    let half = num(&height_s, 1.0) * 0.5;
                    og_render::SceneCollider::Capsule {
                        a: m.transform_point3(Vec3::new(0.0, -half, 0.0)),
                        b: m.transform_point3(Vec3::new(0.0, half, 0.0)),
                        radius: num(&radius_s, 0.5) * scale,
                    }
                }
                "cylinder" => og_render::SceneCollider::Cylinder {
                    transform: m,
                    radius: num(&radius_s, 0.5),
                    half_height: num(&height_s, 1.0) * 0.5,
                },
                "convex" => {
                    let geometry = v.uint(&mesh_s).unwrap_or(0);
                    let Some(&handle) = crate::world::assets::index_of(geometry as f64)
                        .and_then(|i| rs.geometries.get(i))
                    else {
                        break 'shape None;
                    };
                    let revision = rs.scene.mesh_revision(handle.index());
                    if let Some((old, rev, planes)) = rs.convex_planes.get(&geometry)
                        && *old == handle
                        && *rev == revision
                    {
                        break 'shape Some(og_render::SceneCollider::Convex {
                            transform: m,
                            planes: planes.clone(),
                        });
                    }
                    let Some(mesh) = rs.scene.mesh(handle) else {
                        break 'shape None;
                    };
                    let points: Vec<_> = mesh
                        .vertices
                        .iter()
                        .map(|v| Vec3::from(v.position).as_dvec3())
                        .collect();
                    let Ok(hull) = og_shape::generators::hull::hull_mesh(&points) else {
                        break 'shape None;
                    };
                    let planes: Vec<_> = hull
                        .triangles
                        .iter()
                        .map(|t| {
                            let [a, b, c] = t.map(|i| hull.positions[i as usize]);
                            let n = (b - a).cross(c - a).normalize();
                            n.as_vec3().extend(n.dot(a) as f32)
                        })
                        .collect();
                    let planes: std::sync::Arc<[glam::Vec4]> = planes.into();
                    rs.convex_planes
                        .insert(geometry, (handle, revision, planes.clone()));
                    og_render::SceneCollider::Convex {
                        transform: m,
                        planes,
                    }
                }
                "trimesh" => {
                    let geometry = v.uint(&mesh_s).unwrap_or(0);
                    let Some(&handle) = crate::world::assets::index_of(geometry as f64)
                        .and_then(|i| rs.geometries.get(i))
                    else {
                        break 'shape None;
                    };
                    let revision = rs.scene.mesh_revision(handle.index());
                    if let Some((old, rev, positions, indices, nodes, order)) =
                        rs.trimesh_bvhs.get(&geometry)
                        && *old == handle
                        && *rev == revision
                    {
                        break 'shape Some(og_render::SceneCollider::TriMesh {
                            transform: m,
                            positions: positions.clone(),
                            indices: indices.clone(),
                            nodes: nodes.clone(),
                            order: order.clone(),
                        });
                    }
                    let Some(mesh) = rs.scene.mesh(handle) else {
                        break 'shape None;
                    };
                    let positions: Vec<Vec3> = mesh
                        .vertices
                        .iter()
                        .map(|v| Vec3::from(v.position))
                        .collect();
                    let indices: Vec<[u32; 3]> = mesh
                        .indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .copied()
                        .filter(|t| {
                            t.iter().all(|&i| (i as usize) < positions.len())
                                && t[0] != t[1]
                                && t[1] != t[2]
                                && t[2] != t[0]
                        })
                        .collect();
                    if indices.is_empty() {
                        break 'shape None;
                    }
                    let corners: Vec<[Vec3; 3]> = indices
                        .iter()
                        .map(|t| t.map(|i| positions[i as usize]))
                        .collect();
                    let (nodes, order) = og_core::bvh::build(&corners);
                    let positions: std::sync::Arc<[Vec3]> = positions.into();
                    let indices: std::sync::Arc<[[u32; 3]]> = indices.into();
                    let nodes: std::sync::Arc<[og_core::bvh::BvhNode]> = nodes.into();
                    let order: std::sync::Arc<[u32]> = order.into();
                    rs.trimesh_bvhs.insert(
                        geometry,
                        (
                            handle,
                            revision,
                            positions.clone(),
                            indices.clone(),
                            nodes.clone(),
                            order.clone(),
                        ),
                    );
                    og_render::SceneCollider::TriMesh {
                        transform: m,
                        positions,
                        indices,
                        nodes,
                        order,
                    }
                }
                "heightfield" => {
                    let geometry = v.uint(&mesh_s).unwrap_or(0);
                    let Some(data) = super::terrain::field_of_geometry(&rs.terrain, geometry)
                    else {
                        break 'shape None;
                    };
                    og_render::SceneCollider::HeightField { data, transform: m }
                }
                _ => break 'shape None,
            })
        };
        let Some(collider) = collider else {
            continue;
        };
        let (_, turn, at) = m.to_scale_rotation_translation();
        let (linear, angular) = rs.collider_history.motion(
            e,
            tick,
            rate,
            (at.as_dvec3() + zero, turn),
            (rs.interp.snapped(e, tick), snap),
        );
        if linear != Vec3::ZERO || angular != Vec3::ZERO {
            rs.scene
                .world
                .collider_motion
                .push(og_render::ColliderMotion {
                    collider: rs.scene.world.colliders.len() as u32,
                    about: at,
                    linear,
                    angular,
                });
        }
        rs.scene.world.colliders.push(collider);
    }
    // A collider that is gone starts from rest when it comes back.
    rs.collider_history.placed.retain(|_, p| p.tick == tick);
}

#[test]
fn a_collider_moves_as_its_ticks_placed_it() {
    use glam::DVec3;
    let mut h = ColliderHistory::default();
    let still = (false, 10.0);
    let at = |x: f64, turn: f32| {
        (
            DVec3::new(x, 0.0, 0.0),
            og_core::math::quat_from_axis_angle(Vec3::Y, turn),
        )
    };
    assert_eq!(
        h.motion(1, 5, 60.0, at(0.0, 0.0), still),
        (Vec3::ZERO, Vec3::ZERO)
    );
    // 5 cm and 0.01 rad in one sixtieth of a second.
    let (linear, angular) = h.motion(1, 6, 60.0, at(0.05, 0.01), still);
    assert!((linear - Vec3::X * 3.0).length() < 1e-4, "{linear}");
    assert!((angular - Vec3::Y * 0.6).length() < 1e-3, "{angular}");
    // A display frame between ticks keeps what the tick gave it.
    assert_eq!(
        h.motion(1, 6, 60.0, at(0.05, 0.01), still),
        (linear, angular)
    );
    // Turning back is the short way round, never most of a turn forward.
    let (_, back) = h.motion(1, 7, 60.0, at(0.05, 0.0), still);
    assert!((back + Vec3::Y * 0.6).length() < 1e-3, "{back}");
    // Neither a snap, a jump past the snap distance nor a rewind is motion.
    for (tick, x, cut) in [(8, 0.1, true), (9, 30.0, false), (3, 0.0, false)] {
        let moved = h.motion(1, tick, 60.0, at(x, 0.0), (cut, 10.0));
        assert_eq!(moved, (Vec3::ZERO, Vec3::ZERO), "tick {tick}");
    }
}

/// The force fields visual bodies and particles with a `forceFields`
/// share are accelerated by (`RenderScene::world.force_fields`): every
/// enabled og.ForceField where the frame places it, while either is drawn.
pub(super) fn force_fields(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let pulled = rs.scene.has_visual_bodies()
        || rs.scene.world.fluids_3d.iter().any(|f| f.visual.is_some())
        || rs.scene.effects.particles.iter().any(|s| {
            rs.scene.emitter(s.emitter).is_some_and(|e| {
                e.force_fields > 0.0
                    || e.sub_emitters.iter().any(|sub| {
                        rs.scene
                            .emitter(sub.emitter)
                            .is_some_and(|ce| ce.force_fields > 0.0)
                    })
            })
        });
    rs.scene.world.force_fields = if pulled {
        crate::bind::forces::frame_forces(
            world,
            rs.draw.force_field.as_ref(),
            rs.draw.volume.as_ref(),
            h,
        )
    } else {
        Default::default()
    };
}
