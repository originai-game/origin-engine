//! og.render.raycast: a BVH per geometry over the meshes drawn as the tick started.

use super::*;

/// The BVH of a mesh the ray `origin + t·dir` may cross before `reach`, in
/// the mesh's space. `None` where it misses the mesh's box. Built by the
/// first ray that meets the box: over a large ground it takes hundreds of
/// megabytes to make, which a game that never asks would hold for nothing.
fn bvh_met(
    g: &mut GeoState,
    meshes: TickMeshes,
    mesh: MeshHandle,
    (origin, dir, reach): (Vec3, Vec3, f32),
) -> Option<Rc<Bvh>> {
    let rev = meshes.revision(mesh.index());
    if let Some((r, b)) = g.bvh.get(&mesh.index())
        && *r == rev
    {
        return Some(b.clone());
    }
    let (min, max) = g.mesh_bounds(meshes, mesh)?;
    og_core::bvh::slab(min, max, origin, dir.recip(), reach)?;
    let b = Rc::new(Bvh::build(meshes.mesh(mesh)?));
    g.bvh.insert(mesh.index(), (rev, b.clone()));
    Some(b)
}

/// A loaded model's primitive takes the BVH its cook built (over the mesh
/// the scene now holds at `mesh`), so no raycast builds one; a primitive
/// cooked with `raycast false` keeps the lazy build.
/// Drops what was cached for a mesh (its raycast BVH, its bounds, its
/// coarser levels) and the coat it has yet to grow: a released uncooked
/// model's meshes (og.load.release) and a destroyed geometry's.
pub(crate) fn forget_mesh(rs: &mut RenderState, mesh: MeshHandle) {
    rs.geo.bvh.remove(&mesh.index());
    rs.geo.bounds.remove(&mesh.index());
    rs.geo.ungrown.remove(&mesh);
    let thinned = rs.geo.thinned.remove(&mesh);
    // (The first is the mesh itself.)
    for level in thinned.into_iter().flat_map(|t| t.levels).skip(1) {
        rs.scene.remove_mesh(level);
    }
    rs.geo.unmade.remove(&mesh);
    super::levels::drop_levels(rs, mesh);
}

pub(crate) fn adopt_cooked_bvh(
    rs: &mut RenderState,
    mesh: MeshHandle,
    prim: &mut og_bundle::runtime::CookedPrimitive,
) -> Result<(), String> {
    let RenderState { geo: g, scene, .. } = rs;
    let Some(data) = scene.mesh(mesh) else {
        return Ok(());
    };
    let Some(bvh) = prim.take_bvh(data) else {
        return Ok(());
    };
    let bvh = bvh?;
    g.bvh.insert(
        mesh.index(),
        (scene.mesh_revision(mesh.index()), Rc::new(bvh)),
    );
    Ok(())
}

/// Every og.Mesh and og.Model part as drawn from the world now, with `h`
/// read again (its slots brought to the read when the record is first
/// composed, [`Hierarchy::capture`]): the og.Mesh rows in query order (`kept`'s while their
/// columns are unchanged), and the og.Model rows of a loaded model in
/// entity order into `out` (cleared; their parts: [`parts`]).
pub(super) fn drawn(
    world: &World,
    rs: &RenderState,
    h: &mut Hierarchy,
    kept: &mut Meshes,
    out: &mut Vec<ModelRow>,
) -> Rc<Vec<Drawn>> {
    use crate::host::codec::{Rec, Slot};
    out.clear();
    h.capture(world);
    let meshes = match &rs.draw.mesh {
        Some(layout) if kept.still(world, &layout.schema, rs.geometries.puts()) => {
            kept.list.clone()
        }
        Some(layout) => {
            let mut list = Vec::new();
            for r in crate::present::extract::mesh_rows(world, layout) {
                let Some(&mesh) = rs.geometries.get(r.geometry) else {
                    continue;
                };
                list.push(Drawn {
                    entity: r.entity,
                    geometry: r.geometry,
                    mesh,
                    part: None,
                    visible: r.visible,
                    layers: r.layers,
                });
            }
            kept.list = Rc::new(list);
            kept.list.clone()
        }
        None => Rc::new(Vec::new()),
    };
    if let Some(layout) = &rs.draw.model {
        // Read in place, as extraction reads them (decoding each row to
        // JSON was half of this read).
        let (asset, visible, layers) = (
            Slot::of(layout, "asset"),
            Slot::of(layout, "visible"),
            Slot::of(layout, "layers"),
        );
        let rows = crate::present::extract::column_rows(world, layout);
        let mut rows: Vec<_> = rows.iter().collect();
        og_core::sort::sort_by_key(&mut rows, |(e, _)| og_ecs::Entity::from_bits(*e).index());
        for (e, v) in &rows {
            let asset = v.num(&asset).unwrap_or(0.0) as u64;
            // A model its streaming group hides is drawn nowhere, so no ray
            // of the view picks it (physics rays still meet its proxy).
            if !rs.models.contains_key(&asset) || rs.decoded.hidden_models.contains_key(&asset) {
                continue;
            }
            out.push(ModelRow {
                entity: *e,
                asset,
                visible: v.flag(&visible).unwrap_or(true),
                layers: v.uint(&layers).map_or(1, |x| x as u32),
            });
        }
    }
    meshes
}

/// The parts of the og.Model `rows`, in their order.
pub(super) fn parts(
    models: &IdMap<u64, Parts>,
    geometries: &crate::world::assets::Slots<MeshHandle>,
    rows: &[ModelRow],
) -> Vec<Drawn> {
    // Each part's geometry index through a map (its first position, as
    // a search gave): a search per part made this read parts × geometries
    // (Daguanyuan, native: a 8.7 ms tick, 1.8 ms after).
    let mut geometry_of = std::collections::HashMap::new();
    for (i, g) in geometries.iter() {
        geometry_of.entry(*g).or_insert(i);
    }
    let mut out = Vec::new();
    for r in rows {
        let Some(parts) = models.get(&r.asset) else {
            continue;
        };
        for &(mesh, _, local) in parts.iter() {
            out.push(Drawn {
                entity: r.entity,
                geometry: geometry_of.get(&mesh).copied().unwrap_or(usize::MAX),
                mesh,
                part: Some(local),
                visible: r.visible,
                layers: r.layers,
            });
        }
    }
    out
}

/// The targets of `drawn`, their world matrices from `h`.
pub(super) fn compose(h: &mut Hierarchy, drawn: &[Drawn]) -> Vec<Target> {
    drawn
        .iter()
        .map(|d| {
            let m = h.world_of(d.entity);
            Target {
                entity: d.entity,
                geometry: d.geometry,
                mesh: d.mesh,
                transform: d.part.map_or(m, |local| m * local),
                visible: d.visible,
                layers: d.layers,
            }
        })
        .collect()
}

/// The probe's tick start: the drawn meshes as the tick starts, for a
/// raycast from inside a system. Their world matrices wait for the first
/// such raycast ([`Record`]).
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    // Record ECS rows and CPU asset handles. Resolving and intersecting
    // the actual meshes waits for a raycast.
    let Ok(mut rs) = eng.render.try_borrow_mut_detached() else {
        return;
    };
    if rs.backend.is_none() && rs.geometries.is_empty() && rs.models.is_empty() {
        rs.geo.record = None;
        return;
    }
    let tick = world.time().tick;
    let mut models = match rs.geo.record.take() {
        Some((_, Record::Drawn(_, models))) => models,
        _ => Vec::new(),
    };
    let mut h = std::mem::take(&mut rs.geo.hierarchy);
    let mut kept = std::mem::take(&mut rs.geo.meshes);
    let meshes = drawn(world, &rs, &mut h, &mut kept, &mut models);
    rs.geo.hierarchy = h;
    rs.geo.meshes = kept;
    rs.geo.record = Some((tick, Record::Drawn(meshes, models)));
}

pub fn og_render_raycast(
    world: u32,
    ray: &[u8],
    desc: Option<&[u8]>,
) -> Result<Vec<crate::host::wire::GeometryHit>, String> {
    (|| {
        let eng = engine(world)?;
        let r: wire::Ray = wire::decode(Some(ray), "ray")?;
        let d: wire::RaycastGeometryDesc = wire::decode(desc, "desc")?;
        let (origin, dir) = (r.origin, r.direction);
        if !origin.is_finite() || !dir.is_finite() || dir.length_squared() < 1e-20 {
            return Err(
                "the ray's origin and direction must be finite and its direction not zero".into(),
            );
        }
        let dir = dir.normalize();
        let max = d.max_distance;
        let max = if max > 0.0 && max.is_finite() {
            max
        } else {
            f32::INFINITY
        };
        let (first, invisible) = (d.first, d.invisible);
        // Three.js layers: a mesh is tested when its mask shares a bit
        // (`crate::present::views`).
        let layers = d.layers;
        let list: Rc<Vec<Target>> = if running(eng.id).is_some() {
            let mut rs = eng.render.borrow_mut();
            let RenderState {
                geo: GeoState {
                    record, hierarchy, ..
                },
                models,
                geometries,
                ..
            } = &mut *rs;
            match record {
                Some((_, r)) => r.targets(hierarchy, models, geometries),
                None => Rc::new(Vec::new()),
            }
        } else {
            let mut rs = eng.render.borrow_mut();
            let mut h = std::mem::take(&mut rs.geo.now);
            let mut rows = Vec::new();
            let meshes = drawn(
                &*eng.world_ref()?,
                &rs,
                &mut h,
                &mut Meshes::default(),
                &mut rows,
            );
            let mut targets = compose(&mut h, &meshes);
            targets.extend(compose(&mut h, &parts(&rs.models, &rs.geometries, &rows)));
            rs.geo.now = h;
            Rc::new(targets)
        };
        let mut rs = eng.render.borrow_mut();
        let RenderState {
            geo: g,
            scene,
            deferred_meshes,
            ..
        } = &mut *rs;
        let meshes = TickMeshes {
            scene,
            next: deferred_meshes,
        };
        let mut hits = Vec::new();
        let mut reach = max;
        for t in list
            .iter()
            .filter(|t| (t.visible || invisible) && t.layers & layers != 0)
        {
            let det = t.transform.determinant();
            if !det.is_finite() || det.abs() < 1e-12 {
                continue;
            }
            let inv = t.transform.inverse();
            // Not normalised: t along it is the world distance.
            let lo = inv.transform_point3(origin);
            let ld = inv.transform_vector3(dir);
            let bvh = bvh_met(g, meshes, t.mesh, (lo, ld, reach));
            let Some((mesh, bvh)) = meshes.mesh(t.mesh).zip(bvh) else {
                continue;
            };
            let normal_m = inv.transpose();
            for hit in bvh.raycast(mesh, lo, ld, reach, first) {
                let n = normal_m.transform_vector3(hit.normal).normalize_or_zero();
                let p = origin + dir * hit.t;
                hits.push((
                    hit.t,
                    wire::GeometryHit {
                        entity: t.entity,
                        geometry: if t.geometry == usize::MAX {
                            0
                        } else {
                            assets::handle(t.geometry)
                        },
                        distance: hit.t,
                        point: p,
                        normal: n,
                        uv: Vec2::from_array(hit.uv),
                        face_index: hit.face,
                    },
                ));
                if first {
                    reach = reach.min(hit.t);
                }
            }
        }
        og_core::sort::sort_by(&mut hits, |a, b| a.0.total_cmp(&b.0));
        if first {
            hits.truncate(1);
        }
        Ok(hits.into_iter().map(|(_, v)| v).collect::<Vec<_>>())
    })()
}

/// Whether a visible mesh drawn as the tick started, other than
/// `skip`'s, meets the segment from `from` to `to` (og.render.raycast's
/// record, every layer): what hides an anchored TSX node with
/// `occlusion` from the eye, as a depth test would (og-ui's
/// anchored elements). Nothing occludes before a tick has recorded.
pub(crate) fn blocked(
    g: &mut GeoState,
    meshes: TickMeshes,
    models: &IdMap<u64, Parts>,
    geometries: &crate::world::assets::Slots<MeshHandle>,
    (from, to): (Vec3, Vec3),
    skip: Option<u64>,
) -> bool {
    let Some(ray) = Sightline::new(from, to) else {
        return false;
    };
    let GeoState {
        record, hierarchy, ..
    } = g;
    let list = match record {
        Some((_, r)) => r.targets(hierarchy, models, geometries),
        None => return false,
    };
    list.iter()
        .filter(|t| t.visible && Some(t.entity) != skip)
        .any(|t| ray.hits(g, meshes, t.mesh, t.transform))
}

pub(crate) struct Sightline {
    from: Vec3,
    dir: Vec3,
    reach: f32,
}

impl Sightline {
    pub(crate) fn new(from: Vec3, to: Vec3) -> Option<Self> {
        let run = to - from;
        let length = run.length();
        if !length.is_finite() || length < 1e-4 {
            return None;
        }
        // Short of the target itself, so a surface it stands on is not in front.
        Some(Self {
            from,
            dir: run / length,
            reach: length * (1.0 - 1e-3),
        })
    }

    pub(crate) fn hits(
        &self,
        g: &mut GeoState,
        meshes: TickMeshes,
        mesh: MeshHandle,
        transform: Mat4,
    ) -> bool {
        let det = transform.determinant();
        if !det.is_finite() || det.abs() < 1e-12 {
            return false;
        }
        let inv = transform.inverse();
        // Not normalised: t along it is the world distance.
        let lo = inv.transform_point3(self.from);
        let ld = inv.transform_vector3(self.dir);
        let bvh = bvh_met(g, meshes, mesh, (lo, ld, self.reach));
        let Some((data, bvh)) = meshes.mesh(mesh).zip(bvh) else {
            return false;
        };
        !bvh.raycast(data, lo, ld, self.reach, true).is_empty()
    }
}
