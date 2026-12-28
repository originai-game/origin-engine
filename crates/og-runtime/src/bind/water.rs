//! The world's water as the tick and the frame both read it: og.Water and
//! its form beside it (og.TerrainWater, og.Sea, og.Lake or og.River), each
//! entity's rows read once ([`rows`]), a sea's state resolved by one
//! function ([`sea_state`], og.Wind when the og.Sea names no wind of its
//! own), and the shared, cached derived records: the sea's waves
//! ([`ocean_of`]), a river's course ([`river_of`]), a lake's outline
//! ([`water_mesh`]) and the seabed's field and trains ([`sea_shore`]).
//! og-physics' bodies (`physics_ext::environment::waters_cached`) and
//! og-render's (`present::atmosphere::water`) are built from these, so a
//! floater rides the water that is drawn.

use crate::bind::physics_ext::Reader;
use crate::bind::terrain::TerrainState;
use crate::host::codec::Layout;
use crate::host::wire::{WaterStirKind, record};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_core::IdMap;
use og_env::ocean::{Ocean, SeaState, Shore, ShoreTrains, Swell};
use og_env::river::River;
use og_env::stir::{Stir, StirKind, StirPush};
use std::cell::RefCell;
use std::sync::Arc;

mod currents;
pub(crate) use currents::{RIVER_BLOCK, attach};

/// The most water an og.WaterStir bears with (m).
pub(crate) const MAX_HEAD: f32 = 2.0;

/// Every og.WaterStir where its entity stands this tick, in entity order.
pub(crate) fn stirs(eng: &crate::engine::Engine, r: &Reader<'_>) -> Vec<Stir> {
    let layout = eng.state.borrow().layouts.get("og.WaterStir").cloned();
    let rows = r.typed_rows::<record::WaterStir>(layout.as_ref());
    let stirs = rows.unwrap_or_default().into_iter().filter_map(|(e, v)| {
        let (position, turn, _) = r.pose(og_ecs::Entity::from_bits(e))?;
        let strength = v.strength.clamp(-MAX_HEAD, MAX_HEAD);
        let press = (turn * v.direction).normalize_or_zero() * strength;
        let splash = v.splash.clamp(0.0, 1.0);
        let forward = turn * Vec3::NEG_Z;
        let forward = Vec2::new(forward.x, forward.z);
        let bears = press != Vec3::ZERO || splash > 0.0;
        let sized = v.radius > 0.0 && v.radius.is_finite();
        (bears && sized && press.is_finite() && position.is_finite()).then(|| Stir {
            entity: e,
            position,
            axis: -forward.try_normalize().unwrap_or(Vec2::NEG_Y).perp(),
            radius: v.radius,
            length: v.length.max(0.0),
            push: StirPush {
                kind: match v.kind {
                    WaterStirKind::Disc => StirKind::Disc,
                    WaterStirKind::Ring => StirKind::Ring,
                    WaterStirKind::Strip => StirKind::Strip,
                },
                band: v.band.max(0.0),
                press,
                splash,
                ..Default::default()
            },
        })
    });
    stirs.collect()
}

/// The records the water reads, by name.
#[derive(Clone, Default)]
pub(crate) struct WaterLayouts {
    pub water: Option<Layout>,
    pub sea: Option<Layout>,
    pub lake: Option<Layout>,
    pub river: Option<Layout>,
    pub terrain_water: Option<Layout>,
    /// og.Wind and og.Weather (its drawn wind added): what raises a sea
    /// that names no wind.
    pub wind: Option<Layout>,
    pub weather: Option<Layout>,
}

impl WaterLayouts {
    pub(crate) fn from(get: impl Fn(&str) -> Option<Layout>) -> WaterLayouts {
        WaterLayouts {
            water: get("og.Water"),
            sea: get("og.Sea"),
            lake: get("og.Lake"),
            river: get("og.River"),
            terrain_water: get("og.TerrainWater"),
            wind: get("og.Wind"),
            weather: get("og.Weather"),
        }
    }
}

/// A water's form: the first of its entity's og.TerrainWater, og.Sea,
/// og.Lake and og.River (og.Water alone: the default og.Lake). Beside an
/// og.TerrainWater the others are its bodies' parameters, their defaults
/// where absent.
#[derive(Clone, Debug)]
pub(crate) enum Form {
    Sea(record::Sea),
    Lake(record::Lake),
    River(record::River),
    Terrain {
        terrain: record::TerrainWater,
        sea: record::Sea,
        lake: record::Lake,
        river: record::River,
    },
}

/// One og.Water and its form.
#[derive(Clone, Debug)]
pub(crate) struct WaterRow {
    pub entity: u64,
    pub water: record::Water,
    pub form: Form,
    /// A hash of the packed rows it was read from (og.Water's and its
    /// form records').
    pub key: u64,
}

/// One form record's rows by entity, with their packed bytes.
type Rows<T> = IdMap<u64, (T, Vec<u8>)>;

fn form_rows<T: crate::host::wire::FromPacked + Default>(
    r: &Reader<'_>,
    layout: Option<&Layout>,
) -> Result<Rows<T>, String> {
    let mut out = IdMap::new();
    let Some(layout) = layout else {
        return Ok(out);
    };
    for (e, bytes) in r.raw_rows(Some(layout))? {
        out.insert(e, (layout.read(&bytes)?, bytes));
    }
    Ok(out)
}

/// Every og.Water with its form, in entity order. In a system, an error
/// when it reads a record its system did not declare.
pub(crate) fn rows(r: &Reader<'_>, l: &WaterLayouts) -> Result<Vec<WaterRow>, String> {
    let Some(water_layout) = l.water.as_ref() else {
        return Ok(Vec::new());
    };
    let waters = r.raw_rows(Some(water_layout))?;
    if waters.is_empty() {
        return Ok(Vec::new());
    }
    let mut seas = form_rows::<record::Sea>(r, l.sea.as_ref())?;
    let mut lakes = form_rows::<record::Lake>(r, l.lake.as_ref())?;
    let mut rivers = form_rows::<record::River>(r, l.river.as_ref())?;
    let mut terrains = form_rows::<record::TerrainWater>(r, l.terrain_water.as_ref())?;
    let mut out = Vec::with_capacity(waters.len());
    for (e, bytes) in waters {
        let water: record::Water = water_layout.read(&bytes)?;
        let mut hash = og_core::hash::StableHasher::new();
        let mut take = |tag: u8, bytes: Option<&[u8]>| {
            hash.write(&[tag]);
            if let Some(b) = bytes {
                hash.write_u64(b.len() as u64);
                hash.write(b);
            }
        };
        take(0, Some(&bytes));
        let (sea, lake, river, terrain) = (
            seas.remove(&e),
            lakes.remove(&e),
            rivers.remove(&e),
            terrains.remove(&e),
        );
        take(1, sea.as_ref().map(|(_, b)| b.as_slice()));
        take(2, lake.as_ref().map(|(_, b)| b.as_slice()));
        take(3, river.as_ref().map(|(_, b)| b.as_slice()));
        take(4, terrain.as_ref().map(|(_, b)| b.as_slice()));
        let form = match (terrain, sea, lake, river) {
            (Some((terrain, _)), sea, lake, river) => Form::Terrain {
                terrain,
                sea: sea.map(|(s, _)| s).unwrap_or_default(),
                lake: lake.map(|(s, _)| s).unwrap_or_default(),
                river: river.map(|(s, _)| s).unwrap_or_default(),
            },
            (None, Some((sea, _)), ..) => Form::Sea(sea),
            (None, None, Some((lake, _)), _) => Form::Lake(lake),
            (None, None, None, Some((river, _))) => Form::River(river),
            (None, None, None, None) => Form::Lake(record::Lake::default()),
        };
        out.push(WaterRow {
            entity: e,
            water,
            form,
            key: hash.finish(),
        });
    }
    Ok(out)
}

/// The world's wind over the ground (og.Wind with og.Weather's drawn wind,
/// `crate::bind::wind::WorldWind::of`): its horizontal velocity in xz (m/s;
/// still without either). In a system, an error when og.Wind or og.Weather
/// exists and the system did not declare it.
pub(crate) fn world_wind(r: &Reader<'_>, l: &WaterLayouts) -> Result<Vec2, String> {
    let wind = r.declared_resource::<record::Wind>(l.wind.as_ref())?;
    let weather = r.declared_resource::<record::Weather>(l.weather.as_ref())?;
    let v = crate::bind::wind::WorldWind::of(wind.as_ref(), weather.as_ref()).velocity;
    Ok(Vec2::new(v.x, v.z))
}

/// A finite vector, else zero.
fn finite(v: Vec2) -> Vec2 {
    if v.is_finite() { v } else { Vec2::ZERO }
}

/// A finite number, else `or`.
fn finite_or(v: f32, or: f32) -> f32 {
    if v.is_finite() { v } else { or }
}

/// The sea an og.Sea raises: its own wind, or `world_wind` (the world's,
/// [`world_wind`]) where it names none; its swell travelling its own way or
/// with the wind. The one resolution the tick's waves and the frame's are
/// made from.
pub(crate) fn sea_state(sea: &record::Sea, world_wind: Vec2) -> SeaState {
    let own = finite(sea.wind);
    let wind = if own.length_squared() > 0.0 {
        own
    } else {
        finite(world_wind)
    };
    let height = finite_or(sea.swell_height, 0.0);
    let swell = (height > 0.0).then(|| Swell {
        direction: finite(sea.swell_direction)
            .try_normalize()
            .or_else(|| wind.try_normalize())
            .unwrap_or(Vec2::X),
        height,
        period: finite_or(sea.swell_period, 11.0).max(1.0),
    });
    SeaState {
        wind,
        fetch: finite_or(sea.fetch, 0.0).max(0.0),
        swell,
        choppiness: finite_or(sea.choppiness, 0.6).clamp(0.0, 1.0),
    }
}

/// A sea's and a rectangular lake's turn: about y only (where it turns
/// its +z), so their surface lies level whatever the entity's pitch and
/// roll. Square roots alone (the tick's extent is made from it), no host
/// trigonometry.
pub(crate) fn level(q: Quat) -> Quat {
    let forward = q * Vec3::Z;
    let Some(f) = Vec2::new(forward.x, forward.z).try_normalize() else {
        return Quat::IDENTITY;
    };
    // The half angle of the yaw whose sine and cosine are f.x and f.y.
    let cos = ((1.0 + f.y) * 0.5).max(0.0).sqrt();
    let sin = ((1.0 - f.y) * 0.5).max(0.0).sqrt().copysign(f.x);
    Quat::from_xyzw(0.0, sin, 0.0, cos).normalize()
}

/// A river's path handle and its width's and speed's bits.
type RiverKey = (u64, u32, u32);

/// A lake mesh's geometry handle, its mesh's revision and its world
/// matrix's bits.
type MeshKey = (u64, u64, [u32; 16]);

/// A sea state's bits: wind, fetch, choppiness, then the swell's
/// direction, height and period (zeros without one).
type OceanKey = [u32; 8];

fn ocean_key(s: &SeaState) -> OceanKey {
    let sw = s.swell.map_or([0.0; 4], |w| {
        [w.direction.x, w.direction.y, w.height, w.period]
    });
    [
        s.wind.x,
        s.wind.y,
        s.fetch,
        s.choppiness,
        sw[0],
        sw[1],
        sw[2],
        sw[3],
    ]
    .map(f32::to_bits)
}

/// The water's caches on one engine: rivers by [`RiverKey`], lake meshes by
/// [`MeshKey`], seas' waves by [`OceanKey`], and the tick's last
/// `og_physics::WaterBody` list by its inputs' fingerprint.
#[derive(Default)]
pub(crate) struct ModuleState {
    rivers: RefCell<Vec<(RiverKey, Arc<River>)>>,
    currents: currents::Currents,
    meshes: RefCell<Vec<(MeshKey, Arc<og_env::WaterMesh>)>>,
    oceans: RefCell<Vec<(OceanKey, Arc<Ocean>)>>,
    bodies: RefCell<Option<(u64, Arc<Vec<og_physics::WaterBody>>)>>,
}

impl ModuleState {
    /// Read the last physics snapshot. Neither frame extraction nor a water
    /// query is allowed to advance time, even on a course cache miss.
    pub(crate) fn current(&self, bed: &Arc<River>) -> Arc<River> {
        self.currents.read(bed)
    }

    /// How high over its level a lake's or sea's shore is still wet from when
    /// it stood higher (m); a river's course knows its own.
    pub(crate) fn soaked(&self, entity: u64, sub_id: u32) -> f32 {
        self.currents.soaked((entity, sub_id))
    }

    /// Runs the rivers on by `dt`; the banks and shores the water has left dry
    /// in `dry_time` seconds.
    pub(crate) fn advance(&self, bodies: &mut [og_physics::WaterBody], dt: f32, dry_time: f32) {
        let levels: Vec<_> = (bodies.iter())
            .filter(|body| !matches!(body.shape, og_physics::WaterShape::River(_)))
            .map(|body| (body.key(), body.position.y))
            .collect();
        self.currents.soak(&levels, dt, dry_time);
        let mut next: Vec<(Arc<River>, Option<f32>)> = Vec::new();
        let mut targets = std::collections::BTreeMap::new();
        // Where one runs into another it ends as that stood a tick ago,
        // whichever of them comes first.
        let rivers = bodies.iter().map(|body| match &body.shape {
            og_physics::WaterShape::River(course) => Some(course),
            _ => None,
        });
        let ends: Vec<Option<f32>> = (rivers.clone())
            .map(|course| {
                let course = course.filter(|course| course.evolves())?;
                (rivers.clone().flatten())
                    .filter(|other| !other.same_course(course))
                    .find_map(|other| course.joins(other))
            })
            .collect();
        for (body, end) in bodies.iter().zip(ends) {
            let og_physics::WaterShape::River(course) = &body.shape else {
                continue;
            };
            if !course.evolves() {
                continue;
            }
            let same = next.iter().position(|(r, _)| r.same_course(course));
            targets.insert(body.key(), same.unwrap_or(next.len()));
            if same.is_none() {
                next.push((course.clone(), end));
            }
        }
        og_lanes::for_each_mut(og_lanes::Site::Water, &mut next, 1, |(river, end)| {
            let river = Arc::make_mut(river);
            if let Some(level) = end {
                river.end_at(*level);
            }
            river.advance(dt);
            river.soak(dt, dry_time);
        });
        let next: Vec<_> = next.into_iter().map(|(river, _)| river).collect();
        for body in bodies {
            if let Some(&i) = targets.get(&body.key())
                && let og_physics::WaterShape::River(course) = &mut body.shape
            {
                *course = next[i].clone();
            }
        }
        if self.currents.publish(next, targets) {
            self.bodies.replace(None);
        }
    }

    pub(crate) fn react(&self, drag: &[og_physics::RiverDrag]) {
        self.currents.react(drag);
        self.bodies.replace(None);
    }

    /// Moves cached world-space rivers by `d` (og.WorldOrigin's shift) and
    /// drops the world-space lake meshes and the tick's bodies.
    pub(crate) fn shift(&self, d: glam::DVec3) {
        let delta = d.as_vec3();
        if let Ok(mut rivers) = self.rivers.try_borrow_mut() {
            for (_, r) in rivers.iter_mut() {
                *r = Arc::new(r.translated(delta));
            }
        }
        if let Ok(mut meshes) = self.meshes.try_borrow_mut() {
            meshes.clear();
        }
        if let Ok(mut bodies) = self.bodies.try_borrow_mut() {
            *bodies = None;
        }
    }

    pub(crate) fn cached_bodies(
        &self,
        fingerprint: u64,
    ) -> Option<Arc<Vec<og_physics::WaterBody>>> {
        if self.currents.restored() {
            self.bodies.replace(None);
        }
        let guard = self.bodies.try_borrow().ok()?;
        let (key, bodies) = guard.as_ref()?;
        (*key == fingerprint).then(|| bodies.clone())
    }

    pub(crate) fn store_bodies(&self, fingerprint: u64, bodies: Arc<Vec<og_physics::WaterBody>>) {
        if let Ok(mut guard) = self.bodies.try_borrow_mut() {
            *guard = Some((fingerprint, bodies));
        }
    }
}

/// Keeps `value` under `key` in `cache`, the oldest out past `keep`.
fn keep<K, V: Clone>(cache: &RefCell<Vec<(K, V)>>, keep: usize, key: K, value: &V) {
    if let Ok(mut c) = cache.try_borrow_mut() {
        if c.len() >= keep {
            c.remove(0);
        }
        c.push((key, value.clone()));
    }
}

/// The sea `state` raises (`Ocean::of`), cached per engine; `None` in a
/// calm with no swell.
pub(crate) fn ocean_of(engine: u32, state: &SeaState) -> Option<Arc<Ocean>> {
    let key = ocean_key(state);
    let eng = crate::engine::engine(engine).ok();
    if let Some(eng) = &eng
        && let Ok(cache) = eng.modules.water.oceans.try_borrow()
        && let Some((_, ocean)) = cache.iter().find(|(k, _)| *k == key)
    {
        return Some(ocean.clone());
    }
    let ocean = Arc::new(Ocean::of(state)?);
    if let Some(eng) = &eng {
        keep(&eng.modules.water.oceans, 16, key, &ocean);
    }
    Some(ocean)
}

/// An og.River's course (its path sampled every metre or so, its width
/// and speed), the one record the tick drifts floaters with and the
/// renderer draws: made once per path, width and speed (the same `Arc`
/// frame after frame). None without a live path.
pub(crate) fn river_of(engine: u32, river: &record::River) -> Option<Arc<River>> {
    let handle = Some(river.path).filter(|h| *h != 0)?;
    let eng = crate::engine::engine(engine).ok()?;
    let rivers = &eng.modules.water.rivers;
    let (width, speed) = (river.width.max(0.0), river.speed.max(0.0));
    let key = (handle, width.to_bits(), speed.to_bits());
    if let Some(r) = rivers
        .borrow()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, r)| r.clone())
    {
        return Some(r);
    }
    let path = crate::bind::timeline::path_of(engine, handle)?;
    // A point every metre, at least the path's own segments, at most 2048.
    let n = (path.length().ceil() as usize)
        .max(path.segments() + 1)
        .clamp(2, 2048);
    let points: Vec<Vec3> = (0..n)
        .map(|i| path.sample(i as f32 / (n - 1) as f32).position)
        .collect();
    let made = Arc::new(River::new(&points, width, speed)?);
    keep(rivers, 64, key, &made);
    Some(made)
}

/// An og.Lake's outline mesh in the world (`geometry`'s triangles placed by
/// `world`, the entity's pose with its scale): made once per geometry, mesh
/// revision and pose.
pub(crate) fn water_mesh(
    eng: &crate::engine::Engine,
    scene: &og_render::RenderScene,
    geometry: u64,
    handle: og_render::MeshHandle,
    world: Mat4,
) -> Option<Arc<og_env::WaterMesh>> {
    let key = (
        geometry,
        scene.mesh_revision(handle.index()),
        world.to_cols_array().map(f32::to_bits),
    );
    let meshes = &eng.modules.water.meshes;
    if let Some(m) = meshes
        .borrow()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, m)| m.clone())
    {
        return Some(m);
    }
    let data = scene.mesh(handle)?;
    let at = |i: u32| {
        data.vertices
            .get(i as usize)
            .map(|v| world.transform_point3(Vec3::from(v.position)))
    };
    let made = Arc::new(og_env::WaterMesh::new(
        data.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?])),
    )?);
    keep(meshes, 64, key, &made);
    Some(made)
}

/// A sea's seabed at its rest point `position`, over `size` (or endless):
/// the og.Terrain `seabed`'s field and the trains rolling in on it, a
/// quarter of the sea's significant height `hs` times `strength` high,
/// 40 m from crest to crest. `None` without a seabed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sea_shore(
    terrains: &TerrainState,
    terrain_layout: Option<&Layout>,
    r: &Reader<'_>,
    seabed: u64,
    position: Vec3,
    size: Vec2,
    endless: bool,
    hs: f32,
    strength: f32,
) -> Option<(Arc<Shore>, ShoreTrains)> {
    let field = crate::bind::seabed::shore_of(
        terrains,
        terrain_layout,
        r,
        seabed,
        position,
        size,
        endless,
    )?;
    Some((field, ShoreTrains::new(hs, strength, 0.0)))
}

/// The og.Terrain a water reads (its sea's seabed, its og.TerrainWater's
/// terrain), for the tick's fingerprint.
pub(crate) fn terrain_of(form: &Form) -> Option<u64> {
    let e = match form {
        Form::Sea(s) => s.seabed,
        Form::Terrain { terrain, .. } => terrain.terrain,
        Form::Lake(_) | Form::River(_) => 0,
    };
    (e != 0).then_some(e)
}
