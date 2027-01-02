use super::*;
use glam::Vec2;

/// What og.physics.waterHeight and the bodies in water read of the world: the
/// world itself (between ticks, and as a tick starts), or, inside a system
/// (a boat a game floats in its own tick), its context, through the
/// system's declared reads: og.Water, its form (og.Sea, og.Lake, og.River,
/// og.TerrainWater) and og.Transform (og.Parent for a water under a parent;
/// og.WorldOrigin when the world has one; og.Wind for a sea blowing with it).
pub(crate) enum Reader<'a> {
    World(&'a World),
    Owned(crate::engine::WorldRef<'a>),
    System(&'a og_ecs::SystemContext<'a>),
}

impl<'a> Reader<'a> {
    pub(crate) fn of(eng: &'a Engine, world: u32) -> Result<Reader<'a>, String> {
        Ok(match running(world) {
            // SAFETY: the frame is published while its system runs.
            Some(f) => Reader::System(unsafe { f.ctx() }),
            None => Reader::Owned(eng.world_ref()?),
        })
    }

    #[inline]
    fn split(&self) -> Result<&World, &og_ecs::SystemContext<'a>> {
        match self {
            Reader::World(w) => Ok(w),
            Reader::Owned(w) => Ok(w),
            Reader::System(c) => Err(c),
        }
    }

    pub(crate) fn get<T: og_core::reflect::Reflect>(&self, e: Entity) -> Option<T> {
        match self.split() {
            Ok(w) => w.get::<T>(e).ok(),
            Err(c) => c.get::<T>(e).ok(),
        }
    }

    /// Every row of a component as packed bytes, in entity order (zero JSON
    /// decoding); in a system, an error when the component is undeclared.
    pub(crate) fn raw_rows(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<Vec<(u64, Vec<u8>)>, String> {
        let Some(layout) = layout else {
            return Ok(Vec::new());
        };
        let q = og_ecs::QueryDesc {
            read: vec![layout.schema.clone()],
            ..og_ecs::QueryDesc::default()
        };
        match self.split() {
            Ok(w) => {
                let Ok(id) = w.id_by_name(&layout.schema) else {
                    return Ok(Vec::new());
                };
                let all = w.query(&q).map_err(|e| e.to_string())?;
                let mut entities: Vec<Entity> = all.flat_map(|a| a.entities().to_vec()).collect();
                og_core::sort::sort_by_key(&mut entities, |e| e.index());
                Ok(entities
                    .into_iter()
                    .filter_map(|e| Some((e.to_bits(), w.get_bytes(e, id).ok()?)))
                    .collect())
            }
            Err(c) => {
                let Ok(id) = c.id_by_name(&layout.schema) else {
                    return Ok(Vec::new());
                };
                let all = c.query_with(&q).map_err(|e| e.to_string())?;
                let mut entities: Vec<Entity> = all.flat_map(|a| a.entities().to_vec()).collect();
                og_core::sort::sort_by_key(&mut entities, |e| e.index());
                Ok(entities
                    .into_iter()
                    .filter_map(|e| Some((e.to_bits(), c.get_bytes(e, id).ok()?)))
                    .collect())
            }
        }
    }

    /// Packed bytes of one entity's component, in O(1) without JSON decoding.
    pub(crate) fn row_bytes(
        &self,
        layout: Option<&crate::host::codec::Layout>,
        e: Entity,
    ) -> Option<Vec<u8>> {
        let layout = layout?;
        match self.split() {
            Ok(w) => {
                let id = w.id_by_name(&layout.schema).ok()?;
                w.get_bytes(e, id).ok()
            }
            Err(c) => {
                let id = c.id_by_name(&layout.schema).ok()?;
                c.get_bytes(e, id).ok()
            }
        }
    }

    /// Every row of a component in entity order; undeclared system reads fail.
    pub(crate) fn typed_rows<T: wire::FromPacked + Default>(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<Vec<(u64, T)>, String> {
        let Some(layout) = layout else {
            return Ok(Vec::new());
        };
        Ok(self
            .raw_rows(Some(layout))?
            .into_iter()
            .filter_map(|(e, bytes)| Some((e, layout.read(&bytes).ok()?)))
            .collect())
    }

    /// Where og.WorldOrigin puts the world's zero (zero without one).
    pub(crate) fn zero(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<glam::DVec3, String> {
        use crate::host::codec::{Rec, Row};
        let Some(layout) = layout else {
            return Ok(glam::DVec3::ZERO);
        };
        let bytes = match self.split() {
            Ok(w) => {
                let Ok(id) = w.id_by_name(crate::world::origin::RESOURCE) else {
                    return Ok(glam::DVec3::ZERO);
                };
                if !w.has_resource_id(id) {
                    return Ok(glam::DVec3::ZERO);
                }
                w.resource_bytes(id).map_err(|e| e.to_string())?
            }
            Err(c) => {
                let Ok(id) = c.id_by_name(crate::world::origin::RESOURCE) else {
                    return Ok(glam::DVec3::ZERO);
                };
                if !c.has_resource_id(id).unwrap_or(false) {
                    return Ok(glam::DVec3::ZERO);
                }
                c.resource_bytes(id).map_err(|e| e.to_string())?
            }
        };
        let row = Row::new(layout, &bytes);
        Ok(glam::DVec3::new(
            row.num("x").unwrap_or(0.0),
            row.num("y").unwrap_or(0.0),
            row.num("z").unwrap_or(0.0),
        ))
    }

    /// A packed resource read directly into its generated record.
    pub(crate) fn typed_resource<T: wire::FromPacked + Default>(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Option<T> {
        let l = layout?;
        let bytes = match self.split() {
            Ok(w) => {
                let id = w.id_by_name(&l.schema).ok()?;
                w.resource_bytes(id).ok()?
            }
            Err(c) => {
                let id = c.id_by_name(&l.schema).ok()?;
                if !c.has_resource_id(id).unwrap_or(false) {
                    return None;
                }
                c.resource_bytes(id).ok()?
            }
        };
        l.read(&bytes).ok()
    }

    /// A packed resource read into its generated record, `None` where the
    /// world has none; in a system, an error where it has one the system
    /// did not declare (so the answer is never made without it).
    pub(crate) fn declared_resource<T: wire::FromPacked + Default>(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<Option<T>, String> {
        let Some(l) = layout else {
            return Ok(None);
        };
        let bytes = match self.split() {
            Ok(w) => {
                let Ok(id) = w.id_by_name(&l.schema) else {
                    return Ok(None);
                };
                if !w.has_resource_id(id) {
                    return Ok(None);
                }
                w.resource_bytes(id).map_err(|e| e.to_string())?
            }
            Err(c) => {
                let Ok(id) = c.id_by_name(&l.schema) else {
                    return Ok(None);
                };
                if !c.has_resource_id(id).map_err(|e| e.to_string())? {
                    return Ok(None);
                }
                c.resource_bytes(id).map_err(|e| e.to_string())?
            }
        };
        l.read(&bytes).map(Some)
    }

    pub(crate) fn time(&self) -> og_core::Time {
        match self.split() {
            Ok(w) => w.time(),
            Err(c) => c.time(),
        }
    }

    /// An entity's world position: its og.Transform after its parents'
    /// (including parent scale, matching `Hierarchy::world_of`).
    pub(crate) fn position(&self, e: Entity) -> Option<Vec3> {
        self.pose(e).map(|(at, _, _)| at)
    }

    /// The og.Volume on `e` (as [`crate::world::region::volume_of`]).
    pub(crate) fn volume(
        &self,
        layout: Option<&crate::host::codec::Layout>,
        e: Entity,
    ) -> Option<og_env::volume::Volume> {
        let c = match self.split() {
            Ok(w) => return crate::world::region::volume_of(w, layout, e),
            Err(c) => c,
        };
        let l = layout?;
        let id = c.id_by_name(&l.schema).ok()?;
        let v: record::Volume = l.read(&c.get_bytes(e, id).ok()?).ok()?;
        Some(og_env::volume::Volume {
            size: v.size,
            radius: v.radius,
            fade: v.fade,
        })
    }

    /// An entity's world position, rotation and accumulated scale (matching
    /// `Hierarchy::world_of` so physics and rendering agree under scaled parents).
    pub(crate) fn pose(&self, e: Entity) -> Option<(Vec3, Quat, Vec3)> {
        use og_physics::{Parent, Transform};
        let t = self.get::<Transform>(e)?;
        Some(og_core::math::world_pose(
            e,
            (t.position, t.quaternion, t.scale),
            |c| {
                self.get::<Parent>(c)
                    .filter(|p| p.entity != 0)
                    .map(|p| Entity::from_bits(p.entity))
            },
            |p| {
                self.get::<Transform>(p)
                    .map(|t| (t.position, t.quaternion, t.scale))
            },
        ))
    }
}

/// The world's og.Water bodies in entity order, each built from its form
/// ([`crate::bind::water`]): an og.Sea's waves (`Ocean::of` of the same
/// `SeaState` the frame draws) over its seabed, an og.Lake's level (its
/// rectangle or its outline mesh), an og.River's course, an
/// og.TerrainWater's lakes, rivers and sea. Cached by a fingerprint over
/// the packed water and form rows, og.Wind, world poses, og.WorldOrigin,
/// the og.Terrains read and the lakes' mesh revisions, so repeated
/// `og.physics.water` / `og.physics.waterHeight` calls rebuild nothing.
pub(crate) fn waters_cached(
    eng: &Engine,
    r: &Reader<'_>,
) -> Result<std::sync::Arc<Vec<og_physics::WaterBody>>, String> {
    use crate::bind::water::{self, Form};
    use crate::host::codec::{Rec, Row};
    let (layouts, origin, terrain) = {
        let st = eng.state.borrow();
        (
            water::WaterLayouts::from(|n| st.layouts.get(n).cloned()),
            st.layouts.get(crate::world::origin::RESOURCE).cloned(),
            st.layouts.get("og.Terrain").cloned(),
        )
    };
    let rows = water::rows(r, &layouts)?;
    if rows.is_empty() {
        return Ok(std::sync::Arc::new(Vec::new()));
    }
    let zero = r.zero(origin.as_ref())?;
    let rs = eng.render.borrow();
    let terrains = &rs.terrain;
    // og.Wind and og.Weather, read only where a sea blows with them (a
    // system calling og.physics.waterHeight declares them then).
    let needs_wind = rows.iter().any(|w| match &w.form {
        Form::Sea(s) => s.wind.length_squared() == 0.0,
        Form::Terrain {
            terrain: tw, sea, ..
        } => {
            sea.wind.length_squared() == 0.0
                && crate::bind::terrain_water::waters_of(terrains, terrain.as_ref(), r, tw.terrain)
                    .is_some_and(|t| t.sea_level.is_some())
        }
        Form::Lake(_) | Form::River(_) => false,
    });
    let wind = if needs_wind {
        water::world_wind(r, &layouts)?
    } else {
        Vec2::ZERO
    };

    // A fingerprint over every input the bodies are made from.
    let mut hash = og_core::hash::StableHasher::new();
    for c in [zero.x, zero.y, zero.z] {
        hash.write_u64(c.to_bits());
    }
    hash.write_u32(wind.x.to_bits());
    hash.write_u32(wind.y.to_bits());
    let hash_pose = |hash: &mut og_core::hash::StableHasher, pose: Option<(Vec3, Quat, Vec3)>| {
        if let Some((at, q, scale)) = pose {
            hash.write(&[1]);
            for f in at
                .to_array()
                .into_iter()
                .chain(q.to_array())
                .chain(scale.to_array())
            {
                hash.write_u32(f.to_bits());
            }
        } else {
            hash.write(&[0]);
        }
    };
    let mut parsed = Vec::with_capacity(rows.len());
    for mut w in rows {
        let pose = r.pose(Entity::from_bits(w.entity));
        if let (Form::Sea(sea), Some((at, ..))) = (&mut w.form, pose) {
            sea.seabed = crate::bind::seabed::under(terrains, terrain.as_ref(), r, sea, at)?;
        }
        hash.write_u64(w.entity);
        hash.write_u64(w.key);
        hash_pose(&mut hash, pose);
        if let Some(target) = water::terrain_of(&w.form) {
            let te = Entity::from_bits(target);
            hash.write_u64(target);
            hash_pose(&mut hash, r.pose(te));
            if let (Some(tl), Some(tb)) = (terrain.as_ref(), r.row_bytes(terrain.as_ref(), te)) {
                hash.write(&tb);
                if let Some(idx) = Row::new(tl, &tb)
                    .uint("data")
                    .and_then(|d| crate::world::assets::index_of(d as f64))
                    && let Some(loaded) = terrains.loaded.get(idx)
                {
                    hash.write_u64(loaded.generation);
                }
            }
        }
        if let Form::Lake(l) = &w.form
            && l.geometry != 0
            && let Some(&handle) = rs.geometries.get((l.geometry & 0xffff_ffff) as usize)
        {
            hash.write_u64(rs.scene.mesh_revision(handle.index()));
        }
        parsed.push((pose, w));
    }
    let fingerprint = hash.finish();
    if let Some(cached) = eng.modules.water.cached_bodies(fingerprint) {
        return Ok(cached);
    }

    let mut out = Vec::new();
    let body =
        |entity: u64, sub_id: u32, position: Vec3, depth: f32, shape| og_physics::WaterBody {
            entity,
            sub_id,
            position,
            depth,
            shape,
            stirred: Default::default(),
        };
    // A sea at `position` (its extent, its seabed) as the tick floats bodies on it.
    let sea_shape = |sea: &crate::host::wire::record::Sea,
                     seabed: u64,
                     position: Vec3,
                     size: Vec2,
                     turn: Quat| {
        let extent = (!sea.endless).then_some((size, turn));
        let ocean = water::ocean_of(eng.id, &water::sea_state(sea, wind));
        let hs = ocean.as_ref().map_or(0.0, |o| o.significant_height());
        let shore = water::sea_shore(
            terrains,
            terrain.as_ref(),
            r,
            seabed,
            position,
            size,
            sea.endless,
            hs,
            sea.shore_waves,
        );
        match ocean {
            Some(ocean) => og_physics::WaterShape::Sea {
                extent,
                ocean,
                zero,
                shore,
            },
            None => og_physics::WaterShape::Plane {
                extent,
                shore: shore.map(|(field, _)| field),
            },
        }
    };
    for (pose, w) in parsed {
        let Some((position, q, scale)) = pose else {
            continue;
        };
        let (id, depth, first) = (w.entity, w.water.depth, out.len());
        match &w.form {
            Form::Sea(sea) => {
                let shape = sea_shape(sea, sea.seabed, position, sea.size, water::level(q));
                out.push(body(id, 0, position, depth, shape));
            }
            Form::Lake(lake) if lake.geometry != 0 => {
                let world = glam::Mat4::from_scale_rotation_translation(scale, q, position);
                let mesh = rs
                    .geometries
                    .get((lake.geometry & 0xffff_ffff) as usize)
                    .and_then(|&h| water::water_mesh(eng, &rs.scene, lake.geometry, h, world));
                if let Some(mesh) = mesh {
                    let shape = og_physics::WaterShape::Mesh(mesh);
                    out.push(body(id, 0, position, depth, shape));
                }
            }
            Form::Lake(lake) => {
                let shape = og_physics::WaterShape::Plane {
                    extent: Some((lake.size, water::level(q))),
                    shore: None,
                };
                out.push(body(id, 0, position, depth, shape));
            }
            Form::River(river) => {
                if let Some(course) = water::river_of(eng.id, river) {
                    let shape = og_physics::WaterShape::River(eng.modules.water.current(&course));
                    out.push(body(id, 0, position, depth, shape));
                }
            }
            Form::Terrain {
                terrain: tw, sea, ..
            } => {
                // A generated terrain's lakes, rivers and sea, each with a
                // stable sub_id under this water entity.
                let Some(t) = crate::bind::terrain_water::waters_of(
                    terrains,
                    terrain.as_ref(),
                    r,
                    tw.terrain,
                ) else {
                    continue;
                };
                let mut sub_id = 0u32;
                for (_, mesh, deepest) in &t.lakes {
                    let shape = og_physics::WaterShape::Mesh(mesh.clone());
                    out.push(body(id, sub_id, position, deepest + 1.0, shape));
                    sub_id += 1;
                }
                for (course, deepest) in &t.rivers {
                    let shape = og_physics::WaterShape::River(eng.modules.water.current(course));
                    out.push(body(id, sub_id, position, deepest + 1.0, shape));
                    sub_id += 1;
                }
                if let Some(sea_y) = t.sea_level {
                    let at = Vec3::new(t.centre.x, sea_y, t.centre.z);
                    let shape = sea_shape(sea, tw.terrain, at, t.size, water::level(t.rotation));
                    out.push(body(id, sub_id, at, depth, shape));
                }
            }
        }
        for b in &mut out[first..] {
            b.stirred.place = Vec2::new(position.x, position.z);
            b.stirred.scale = w.water.disturbance.max(0.0);
        }
    }
    let arc = std::sync::Arc::new(out);
    eng.modules.water.store_bodies(fingerprint, arc.clone());
    Ok(arc)
}

/// Owned clone of [`waters_cached`], used by `ENV_SYSTEM` to feed `PhysicsSystem::set_waters`.
pub(crate) fn waters(eng: &Engine, r: &Reader<'_>) -> Result<Vec<og_physics::WaterBody>, String> {
    Ok((*waters_cached(eng, r)?).clone())
}

/// The name of the pre-physics environment sync system (og.Water and its
/// forms, og.Wind,
/// og.WindMotor and og.ForceField), running after game systems and scene/cell
/// loads so physics and particles see same-tick environment state with zero lag.
pub(crate) const ENV_SYSTEM: &str = "og.physics.env";

const ENV_LAZY: &[&str] = &[
    "og.Water",
    "og.Sea",
    "og.Lake",
    "og.River",
    "og.TerrainWater",
    "og.Terrain",
    "og.Wind",
    "og.Weather",
    crate::bind::wind::STATE,
    crate::bind::weather::STATE,
    "og.WindMotor",
    "og.WaterStir",
    "og.ForceField",
    "og.Volume",
    crate::bind::weathered::NAME,
    crate::world::origin::RESOURCE,
];

/// Grants a lazily registered environment record to [`ENV_SYSTEM`] and to
/// og.weathered, which asks the same air and water after the step.
pub(crate) fn enable_env(world: &mut World, name: &str) -> og_core::Result<()> {
    for system in [ENV_SYSTEM, crate::bind::weathered::SYSTEM] {
        grant_mounted(world, system, name)?;
    }
    Ok(())
}

/// Grants `name` to `system`, if the world has mounted it.
pub(crate) fn grant_mounted(world: &mut World, system: &str, name: &str) -> og_core::Result<()> {
    match world.grant(system, &[name]) {
        Err(e) if e.kind() == og_core::ErrorKind::NotFound && !e.reason().contains("type") => {
            Ok(())
        }
        r => r,
    }
}

/// What [`ENV_SYSTEM`] reads of a world as it is assembled.
pub(crate) fn env_reads(world: &World) -> og_ecs::SystemDesc {
    let mut desc = og_ecs::SystemDesc::new(ENV_SYSTEM);
    desc.reads.push("og.Transform".into());
    desc.reads.push("og.Parent".into());
    for &name in ENV_LAZY {
        if world.id_by_name(name).is_ok() {
            desc.reads.push(name.into());
        }
    }
    desc
}

/// Schedules [`ENV_SYSTEM`] right before `og.physics`: gathers og.Water (and
/// its forms), og.Wind, og.WindMotor and og.ForceField from the world's current state
/// after game systems, scenes, timelines and streamed cells have run.
pub(crate) fn schedule_env(
    world: &mut World,
    engine_id: u32,
    physics: &PhysicsSystem,
) -> Result<(), String> {
    let desc = env_reads(world);
    let physics = physics.clone();
    world
        .add_system(desc, move |ctx| {
            let Ok(eng) = engine(engine_id) else {
                return Ok(());
            };
            let r = Reader::System(ctx);
            let weather = eng
                .state
                .borrow()
                .layouts
                .get(crate::bind::weather::STATE)
                .cloned();
            let ground = r.declared_resource::<record::WeatherState>(weather.as_ref());
            let ground = ground.unwrap_or_default().unwrap_or_default();
            physics.set_snow(ground.snow_depth);
            if ctx.id_by_name("og.Water").is_ok() {
                let mut bodies = waters(&eng, &r).unwrap_or_default();
                let dry_time = ground.dry_time;
                let dt = ctx.scaled_dt();
                eng.modules.water.advance(&mut bodies, dt, dry_time);
                physics.set_waters(bodies);
                physics.set_stirs(crate::bind::water::stirs(&eng, &r));
            }
            crate::bind::wind::sync_env(&eng, Some(&physics), &r);
            crate::bind::forces::sync_env(&eng, Some(&physics), &r);
            if ctx.id_by_name(crate::bind::weathered::NAME).is_ok() {
                crate::bind::weathered::soak(&eng, &physics, &r)
                    .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
            }
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.reason().to_string())
}

/// An og.Water's surface world y (the highest matching sub-body over world
/// `(x, z)` this tick, or `default_y` outside all of the entity's sub-bodies)
/// without the waves things raise, and how much of those it shows there; `None`
/// for an entity without an og.Water.
fn body_height(
    eng: &Engine,
    r: &Reader<'_>,
    e: Entity,
    default_y: f32,
    x: f64,
    z: f64,
) -> Result<Option<(f32, f32)>, String> {
    let all = waters_cached(eng, r)?;
    let bits = e.to_bits();
    let mut found = false;
    let mut best: Option<(f32, f32)> = None;
    let seconds = r.time().elapsed();
    for b in all.iter().filter(|b| b.entity == bits) {
        found = true;
        if let Some(h) = b.height(x, z, seconds) {
            let y = b.position.y + h;
            if best.is_none_or(|(prev, _)| y > prev) {
                best = Some((y, b.stirred.scale));
            }
        }
    }
    if !found {
        return Ok(None);
    }
    Ok(Some(best.unwrap_or((default_y, 0.0))))
}

/// `og.physics.waterHeight`: the entity's og.Water surface world y (or rest
/// level outside it) plus the waves bodies raised on its og.WaterSurface or
/// og.WaterLine, each from the one function the simulation floats bodies on.
pub fn og_physics_water_height(world: u32, e: f64, x: f64, z: f64) -> Result<f32, String> {
    (|| {
        let eng = engine(world)?;
        let e = entity(e)?;
        let r = Reader::of(&eng, world)?;
        let at = r.position(e).ok_or_else(|| {
            format!(
                "entity {} has no og.Transform (or the running system does not read it)",
                e.to_bits()
            )
        })?;
        let body = body_height(&eng, &r, e, at.y, x, z)?;
        let ripple = match (physics(&eng), body) {
            (Ok(p), _) => {
                let scale = body.map_or(0.0, |b| b.1);
                p.water_ripple(e, at, scale, x as f32, z as f32)
            }
            (Err(_), Some(_)) => None,
            (Err(why), None) => return Err(why),
        };
        if body.is_none() && ripple.is_none() {
            return Err(format!(
                "entity {} has no og.Water, og.WaterSurface or og.WaterLine (or its waves have not stepped yet)",
                e.to_bits()
            ));
        }
        Ok(body.map_or(at.y, |b| b.0) + ripple.unwrap_or(0.0))
    })()
}

/// The world y of the water's surface over each of `points`, where one lies
/// in it ([`og_physics_water`]'s answer).
pub(crate) fn water_over(
    eng: &Engine,
    r: &Reader<'_>,
    p: &og_physics::PhysicsSystem,
    points: impl ExactSizeIterator<Item = Vec3>,
) -> Result<Vec<Option<f32>>, String> {
    if points.len() == 0 {
        return Ok(Vec::new());
    }
    let (bodies, places, seconds) = water_now(eng, r, p)?;
    Ok(points
        .map(|at| p.water_at(&bodies, &places, at, seconds).map(|w| w.height))
        .collect())
}

type WaterNow = (
    std::sync::Arc<Vec<og_physics::WaterBody>>,
    Vec<(u64, Vec3)>,
    f64,
);

/// Every water as `r` reads it: the bodies, the stepped surfaces' places and
/// the clock their waves are at.
fn water_now(
    eng: &Engine,
    r: &Reader<'_>,
    p: &og_physics::PhysicsSystem,
) -> Result<WaterNow, String> {
    let bodies = waters_cached(eng, r)?;
    let places = p
        .water_fields()
        .into_iter()
        .filter_map(|e| Some((e, r.position(Entity::from_bits(e))?)))
        .collect();
    Ok((bodies, places, r.time().elapsed()))
}

/// `og.physics.water`: the water whose surface stands highest over the
/// point, as [`og_physics::PhysicsSystem::water_at`] answers: every
/// og.Water as [`waters_cached`] reads it and every og.WaterSurface and
/// og.WaterLine that has stepped, each at its entity's world position, at
/// the tick over its rate. A world without physics has no water to ask.
pub fn og_physics_water(
    world: u32,
    point: &[u8],
) -> Result<Option<crate::wire::WaterPoint>, String> {
    (|| {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let point: Vec3 = wire::decode(Some(point), "point")?;
        if !point.is_finite() {
            return Err("point is not finite".to_string());
        }
        let r = Reader::of(&eng, world)?;
        let (bodies, places, seconds) = water_now(&eng, &r, &p)?;
        Ok(p.water_at(&bodies, &places, point, seconds)
            .map(|w| crate::wire::WaterPoint {
                water: w.water,
                height: w.height,
                depth: w.depth,
                raised: w.raised,
                velocity: w.velocity,
                acceleration: w.acceleration,
                normal: w.normal,
            }))
    })()
}

/// `og.physics.breakingWater`: the power every og.Water loses near the point
/// as it breaks, and the middle of where it does.
pub fn og_physics_breaking_water(
    world: u32,
    point: &[u8],
    radius: f64,
) -> Result<Option<crate::wire::BreakingWater>, String> {
    (|| {
        let eng = engine(world)?;
        let point: Vec3 = wire::decode(Some(point), "point")?;
        if !point.is_finite() {
            return Err("point is not finite".to_string());
        }
        let radius = radius as f32;
        if !(radius.is_finite() && radius > 0.0) {
            return Err(format!("radius is {radius}; it must be above 0"));
        }
        let r = Reader::of(&eng, world)?;
        let seconds = r.time().elapsed();
        let mut lost = og_env::Breaking::default();
        for body in waters_cached(&eng, &r)?.iter() {
            let more = body.breaking(point, radius, seconds);
            lost.power += more.power;
            lost.moment += more.moment;
        }
        Ok((lost.power > 0.0).then(|| crate::wire::BreakingWater {
            power: lost.power,
            point: point + lost.moment / lost.power,
        }))
    })()
}
