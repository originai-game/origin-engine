//! The colliders particles, visual bodies and debris meet, and the force
//! fields particles are accelerated by.

use super::*;
use crate::bind::stands::{Bounded, Placing, poses, primitive, standing};
use std::collections::BTreeMap;
use std::sync::Arc;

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

/// A triangle mesh as colliders meet it, with its tree: solid behind its
/// faces (counter-clockwise from outside).
#[derive(Clone)]
pub(crate) struct SolidMesh {
    pub positions: Arc<[Vec3]>,
    pub indices: Arc<[[u32; 3]]>,
    pub nodes: Arc<[og_core::bvh::BvhNode]>,
    pub order: Arc<[u32]>,
}

impl SolidMesh {
    /// `None` without a face; a face with no area has no side and is none.
    pub(crate) fn new(positions: Vec<Vec3>, faces: impl Iterator<Item = [u32; 3]>) -> Option<Self> {
        let corners = |t: &[u32; 3]| t.map(|i| positions[i as usize]);
        let indices: Vec<[u32; 3]> = faces
            .filter(|t| {
                t.iter().all(|&i| (i as usize) < positions.len()) && {
                    let [a, b, c] = corners(t);
                    (b - a).cross(c - a).length() > 1e-12
                }
            })
            .collect();
        let (nodes, order) = og_core::bvh::build(&indices.iter().map(corners).collect::<Vec<_>>());
        (!order.is_empty()).then(|| SolidMesh {
            positions: positions.into(),
            indices: indices.into(),
            nodes: nodes.into(),
            order: order.into(),
        })
    }

    fn collider(&self) -> og_render::SceneCollider {
        og_render::SceneCollider::TriMesh {
            transform: Mat4::IDENTITY,
            positions: self.positions.clone(),
            indices: self.indices.clone(),
            nodes: self.nodes.clone(),
            order: self.order.clone(),
        }
    }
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

/// Mesh `geometry`'s convex hull, and the box about it.
fn hull(
    scene: &og_render::RenderScene,
    geometries: &crate::world::assets::Slots<og_render::MeshHandle>,
    kept: &mut BTreeMap<u64, (og_render::MeshHandle, u64, Bounded)>,
    geometry: u64,
) -> Option<Bounded> {
    let &handle =
        crate::world::assets::index_of(geometry as f64).and_then(|i| geometries.get(i))?;
    let revision = scene.mesh_revision(handle.index());
    if let Some((old, rev, hull)) = kept.get(&geometry)
        && *old == handle
        && *rev == revision
    {
        return Some(hull.clone());
    }
    let points: Vec<_> = scene
        .mesh(handle)?
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position).as_dvec3())
        .collect();
    let hull = og_shape::generators::hull::hull_mesh(&points).ok()?;
    let planes: Vec<_> = hull
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| hull.positions[i as usize]);
            let n = (b - a).cross(c - a).normalize();
            n.as_vec3().extend(n.dot(a) as f32)
        })
        .collect();
    let bounds = hull
        .positions
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.as_vec3()), hi.max(p.as_vec3()))
        });
    let shape = og_render::SceneCollider::Convex {
        transform: Mat4::IDENTITY,
        planes: planes.into(),
    };
    let hull = (shape, bounds);
    kept.insert(geometry, (handle, revision, hull.clone()));
    Some(hull)
}

/// Mesh `geometry` as the solid behind its faces.
fn solid_mesh(
    scene: &og_render::RenderScene,
    geometries: &crate::world::assets::Slots<og_render::MeshHandle>,
    kept: &mut BTreeMap<u64, (og_render::MeshHandle, u64, SolidMesh)>,
    geometry: u64,
) -> Option<og_render::SceneCollider> {
    let &handle =
        crate::world::assets::index_of(geometry as f64).and_then(|i| geometries.get(i))?;
    let revision = scene.mesh_revision(handle.index());
    if let Some((old, rev, mesh)) = kept.get(&geometry)
        && *old == handle
        && *rev == revision
    {
        return Some(mesh.collider());
    }
    let mesh = scene.mesh(handle)?;
    let mesh = SolidMesh::new(
        mesh.vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect(),
        mesh.indices.as_chunks::<3>().0.iter().copied(),
    )?;
    let collider = mesh.collider();
    kept.insert(geometry, (handle, revision, mesh));
    Some(collider)
}

/// The colliders CPU-simulated particles bounce off, visual bodies meet and
/// the debris layer's pieces land on (`RenderScene::colliders`): every
/// solid, nonzero-layer og.Collider that is a box, sphere, capsule,
/// cylinder, convex hull, triangle mesh or terrain (its height field, and
/// its cliffs and boulders as a triangle mesh), placed as physics places
/// it, while the frame has debris, a visual body or fluid, leaves falling
/// from its trees, or a particle system with collision. Compute particles
/// read these where their emitter names them (`collision ... colliders`)
/// and in sprite mode, the depth buffer otherwise; the CPU path always
/// reads these, so sparks bounce on the ground and on solid shapes. One with
/// `instances` is a stand ([`crate::bind::stands`]): every reader picks the
/// places near its own reach out of it.
pub(super) fn colliders(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    rs.scene.world.colliders.clear();
    rs.scene.world.collider_motion.clear();
    let colliding = !rs.scene.objects.debris.is_empty()
        || rs.scene.has_visual_bodies()
        || rs.scene.world.fluids_3d.iter().any(|f| f.visual.is_some())
        || (rs.scene.world.leaf_falls.iter()).any(|f| f.amount * f.share > 0.0)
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
    let (instances_s, kind_s) = (slot("instances"), slot("instanceKind"));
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
        let m = standing(&world_m, offset, quat);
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
        let geometry = v.uint(&mesh_s).unwrap_or(0);
        let bounded = match shape {
            "convex" => hull(&rs.scene, &rs.geometries, &mut rs.convex_planes, geometry),
            _ => primitive(
                shape,
                vec3(&size_s, Vec3::ONE),
                num(&radius_s, 0.5),
                num(&height_s, 1.0),
            ),
        };
        // A terrain's cliffs and boulders: the solid its field cannot hold.
        let mut stamps = None;
        let set = v.uint(&instances_s).unwrap_or(0);
        let collider = if set != 0 {
            // As in physics, no mesh or terrain stands at instances.
            let (scale, turn, at) = world_m.to_scale_rotation_translation();
            let from = Placing {
                set,
                kind: v.uint(&kind_s).unwrap_or(0) as u32,
                offset,
                quaternion: quat,
                scale,
            };
            bounded.zip(poses(rs.engine, set)).and_then(|(b, set)| {
                let frame = Mat4::from_rotation_translation(turn, at);
                rs.collider_stands.collider(e, from, set, b, frame)
            })
        } else {
            match shape {
                "trimesh" => solid_mesh(&rs.scene, &rs.geometries, &mut rs.trimesh_bvhs, geometry)
                    .map(|c| c.placed(&m)),
                "heightfield" => super::terrain::solids_of_geometry(&rs.terrain, geometry).map(
                    |(data, cliffs)| {
                        stamps = cliffs.map(|c| c.collider().placed(&m));
                        og_render::SceneCollider::HeightField { data, transform: m }
                    },
                ),
                _ => bounded.map(|(c, _)| c.placed(&m)),
            }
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
        let world = &mut rs.scene.world;
        for collider in std::iter::once(collider).chain(stamps) {
            if linear != Vec3::ZERO || angular != Vec3::ZERO {
                world.collider_motion.push(og_render::ColliderMotion {
                    collider: world.colliders.len() as u32,
                    about: at,
                    linear,
                    angular,
                });
            }
            world.colliders.push(collider);
        }
    }
    rs.collider_stands.sweep();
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
