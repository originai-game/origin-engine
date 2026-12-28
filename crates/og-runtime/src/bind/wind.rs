//! og.Wind, the world's wind: read from the world in one place, og.Weather's
//! drawn wind added to it ([`WorldWind::of`]), and what each thing that
//! moves in the air takes from it, so vegetation, clouds, weather, the sea
//! and the soft bodies cannot disagree about where the air goes, nor about
//! the gust that is passing: how far the wind has come is world state
//! (og.WindState, [`before_tick`]), so a replay, a restore and every host
//! blow alike.
//!
//! The tick reads it, and the og.WindMotors pushing on it, once as it
//! starts ([`sync_env`]): the air ropes, cloths, garments and bodies
//! with an airDrag move through in physics, and the particle systems the
//! tick simulates are carried by. Extraction reads them for what is drawn
//! ([`extract`] for vegetation, [`frame_air`] for the renderer's particles).
//! Each of those adds its record's own `wind` to it.

use crate::bind::physics_ext::Reader;
use crate::host::codec::Layout;
use crate::host::wire::{WindMotorKind, record};
use glam::{DVec2, DVec3, Vec2, Vec3};
use og_ecs::World;
use og_env::air::{Air, Gusts, Motor};
use std::sync::{Arc, Mutex};

/// The air of one engine's world this tick, as [`sync_env`] read it:
/// shared with the systems the tick runs.
#[derive(Clone, Default)]
pub(crate) struct ModuleState(Arc<Mutex<Air>>);

impl ModuleState {
    /// Snapshot for what samples the air throughout this tick (particles, coats).
    pub(crate) fn particle_air(&self) -> Arc<Air> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .into()
    }
}

const WIND: &str = "og.Wind";

/// How far the wind has come, registered once a wind blows, so a world in
/// still air keeps its type table and hash.
pub(crate) const STATE: &str = "og.WindState";

/// The records the world's air is read from.
#[derive(Clone, Default)]
pub(crate) struct AirLayouts {
    pub wind: Option<Layout>,
    pub weather: Option<Layout>,
    motors: Option<Layout>,
    state: Option<Layout>,
    origin: Option<Layout>,
}

impl AirLayouts {
    pub(crate) fn from(get: impl Fn(&str) -> Option<Layout>) -> AirLayouts {
        AirLayouts {
            wind: get(WIND),
            weather: get("og.Weather"),
            motors: get("og.WindMotor"),
            state: get(STATE),
            origin: get(crate::world::origin::RESOURCE),
        }
    }

    fn of(eng: &crate::engine::Engine) -> AirLayouts {
        let st = eng.state.borrow();
        AirLayouts::from(|name| st.layouts.get(name).cloned())
    }

    /// The world's wind, and how far it has come.
    fn read(&self, r: &Reader<'_>) -> Result<(WorldWind, record::WindState), String> {
        let wind = WorldWind::of(
            r.declared_resource::<record::Wind>(self.wind.as_ref())?
                .as_ref(),
            r.declared_resource::<record::Weather>(self.weather.as_ref())?
                .as_ref(),
        );
        let state = r.declared_resource(self.state.as_ref())?;
        Ok((wind, state.unwrap_or_default()))
    }

    /// The world's air: that wind in its gusts, and every og.WindMotor that
    /// pushes where `pose` puts its entity (position, forward), in entity
    /// order.
    fn air(
        &self,
        r: &Reader<'_>,
        mut pose: impl FnMut(u64) -> Result<Option<(Vec3, Vec3)>, String>,
    ) -> Result<(WorldWind, record::WindState, Air), String> {
        let (wind, state) = self.read(r)?;
        let zero = r.zero(self.origin.as_ref())?;
        let mut motors = Vec::new();
        for (e, v) in r.typed_rows::<record::WindMotor>(self.motors.as_ref())? {
            if v.strength == 0.0 || v.radius <= 0.0 {
                continue;
            }
            if let Some((position, forward)) = pose(e)? {
                motors.push(motor(&v, position, forward));
            }
        }
        let air = Air {
            wind: wind.velocity,
            gusts: wind.gusts(&state, zero),
            motors,
            ..Default::default()
        };
        Ok((wind, state, air))
    }
}

/// Gives a 3D world nothing restyles the breeze of og.Wind's defaults when its
/// start named none, and registers what a blowing air keeps: before the first
/// tick, so a save taken there restores to the type table and hash it had.
pub(crate) fn after_start(eng: &crate::engine::Engine) -> Result<(), String> {
    let mut world = eng.world()?;
    let world = &mut *world;
    if world.id_by_name(WIND).is_err()
        && crate::present::fx::look::lifelike(eng, &Reader::World(world))?
    {
        // (A record without a layout stays unregistered, as og.WindState.)
        let _ = crate::engine::lazy::ensure(eng, world, WIND);
    }
    let (wind, _) = AirLayouts::of(eng).read(&Reader::World(world))?;
    if wind.velocity != Vec3::ZERO {
        let _ = crate::engine::lazy::ensure(eng, world, STATE);
    }
    Ok(())
}

/// Carries the gusts on by this tick's wind (og.WindState): before anything
/// reads the air, and only once a wind blows.
pub(crate) fn before_tick(eng: &crate::engine::Engine, world: &mut World) {
    // The tick a save was taken in carried them on before it was.
    if world.resumes() {
        return;
    }
    let layouts = AirLayouts::of(eng);
    let (wind, was) = layouts.read(&Reader::World(world)).unwrap_or_default();
    let step = wind.velocity.as_dvec3() * world.time_scale().seconds(&world.time());
    let next = record::WindState {
        x: was.x + step.x,
        z: was.z + step.z,
        step_x: step.x,
        step_z: step.z,
    };
    if next == was || crate::engine::lazy::ensure(eng, world, STATE).is_err() {
        return;
    }
    let (Some(layout), Ok(id)) = (layouts.state, world.id_by_name(STATE)) else {
        return;
    };
    let value = serde_json::json!({
        "x": next.x, "z": next.z, "stepX": next.step_x, "stepZ": next.step_z,
    });
    if let Ok(bytes) = layout.encode(None, Some(&value)) {
        let _ = world.insert_resource_bytes(id, &bytes);
    }
}

/// How much faster the air carries the clouds than it blows at the ground.
const ALOFT: f32 = 2.0;

/// The world's wind this tick: still without an og.Wind or a windy og.Weather.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WorldWind {
    /// Where the air moves over the ground and how fast (m/s, horizontal).
    pub velocity: Vec3,
    gust: f32,
    turbulence: f32,
    gust_size: f32,
}

impl WorldWind {
    /// og.Wind with og.Weather's drawn wind added: its speed along
    /// og.Wind's direction (+x, with og.Wind's defaults, without one), its
    /// gust raising og.Wind's. Still without either.
    pub(crate) fn of(wind: Option<&record::Wind>, weather: Option<&record::Weather>) -> WorldWind {
        let added = weather.map(crate::bind::weather::facts);
        let blows = added.is_some_and(|f| f.wind > 0.0);
        let base = match wind {
            Some(w) => w.clone(),
            None if blows => record::Wind::default(),
            None => return WorldWind::default(),
        };
        let (speed, gust) = added.map_or((0.0, 0.0), |f| (f.wind, f.gust));
        let direction = Vec3::new(base.direction.x, 0.0, base.direction.z)
            .try_normalize()
            .unwrap_or(Vec3::X);
        WorldWind {
            velocity: direction * (base.speed.max(0.0) + speed.max(0.0)),
            gust: base.gust.max(gust),
            turbulence: base.turbulence,
            gust_size: base.gust_size,
        }
    }

    /// Its gusts at places from the world's zero, which og.WorldOrigin put
    /// at `zero`.
    fn gusts(self, state: &record::WindState, zero: DVec3) -> Gusts {
        if self.gust <= 0.0 || self.velocity == Vec3::ZERO {
            return Gusts::default();
        }
        let direction = Vec2::new(self.velocity.x, self.velocity.z).normalize_or_zero();
        let drift = DVec2::new(state.x - zero.x, state.z - zero.z);
        Gusts::new(self.gust, self.gust_size, direction, drift)
    }

    /// What vegetation sways in: `None` in still air.
    pub(crate) fn vegetation(self) -> Option<og_render::Wind> {
        let speed = self.velocity.length();
        (speed > 0.0).then(|| og_render::Wind {
            gust: self.gust,
            turbulence: self.turbulence,
            gust_size: self.gust_size,
            ..og_render::Wind::blowing(self.velocity / speed, speed)
        })
    }

    /// What carries the clouds (m/s).
    pub(crate) fn aloft(self) -> Vec3 {
        self.velocity * ALOFT
    }
}

/// How a motor pushes, as the air takes it.
fn kind_of(kind: WindMotorKind) -> og_env::air::MotorKind {
    match kind {
        WindMotorKind::Directional => og_env::air::MotorKind::Directional,
        WindMotorKind::Vortex => og_env::air::MotorKind::Vortex,
        WindMotorKind::Omni => og_env::air::MotorKind::Omni,
    }
}

/// An og.WindMotor at its entity's world place, pushing along `forward`.
fn motor(v: &record::WindMotor, position: Vec3, forward: Vec3) -> Motor {
    Motor {
        position,
        direction: forward,
        radius: v.radius,
        strength: v.strength,
        band_width: v.band_width,
        kind: kind_of(v.kind),
    }
}

/// Runs right before `og.physics` (`og.physics.env`): reads the world's air
/// (og.Wind with og.Weather's, and every og.WindMotor at its entity's world pose, in entity order),
/// keeps it for particle systems and gives it to physics so changes made by
/// game systems, scenes or streamed cells act in the same tick.
pub(crate) fn sync_env(
    eng: &crate::engine::Engine,
    physics: Option<&og_physics::PhysicsSystem>,
    r: &crate::bind::physics_ext::Reader<'_>,
) {
    let (_, _, air) = AirLayouts::of(eng)
        .air(r, |e| Ok(tick_pose(r, e)))
        .unwrap_or_default();
    let mut kept = eng
        .modules
        .air
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(p) = physics {
        p.set_air(air.clone());
    }
    *kept = air;
}

/// Where a motor's entity stands in the tick, and where it faces.
fn tick_pose(r: &Reader<'_>, e: u64) -> Option<(Vec3, Vec3)> {
    let (position, turn, _) = r.pose(og_ecs::Entity::from_bits(e))?;
    Some((position, og_core::facing::camera_forward(turn)))
}

/// `og.atmosphere.windAt`: the air at a point as the tick moves things in it,
/// read from the world as it stands (what [`sync_env`] kept is the last
/// tick's, and another world's after a restore).
pub fn og_atmosphere_wind_at(world: u32, point: &[u8]) -> Result<Vec3, String> {
    let point: Vec3 = crate::host::wire::decode(Some(point), "point")?;
    if !point.is_finite() {
        return Err("point is not finite".to_string());
    }
    let eng = crate::engine::engine(world)?;
    let r = Reader::of(&eng, world)?;
    let (_, _, mut air) = AirLayouts::of(&eng).air(&r, |e| {
        tick_pose(&r, e).map(Some).ok_or_else(|| {
            format!("og.WindMotor {e} has no og.Transform (or the running system does not read it)")
        })
    })?;
    if eng.state.borrow().profile == og_physics::PROFILE_2D {
        air.axis = Vec3::Z;
    }
    Ok(air.at(point))
}

/// The air a frame draws: og.Wind with og.Weather's, how far it has come, and
/// every og.WindMotor where the frame's hierarchy places its entity, in entity
/// order.
pub(crate) fn frame_air(
    world: &World,
    layouts: &AirLayouts,
    mut matrix: impl FnMut(u64) -> glam::Mat4,
) -> (WorldWind, og_render::WindDrift, Air) {
    let r = Reader::World(world);
    let (wind, state, air) = layouts
        .air(&r, |e| {
            let m = matrix(e);
            Ok(Some((
                m.transform_point3(Vec3::ZERO),
                m.transform_vector3(og_core::facing::CAMERA_FORWARD)
                    .normalize_or_zero(),
            )))
        })
        .unwrap_or_default();
    let drift = og_render::WindDrift {
        at: DVec2::new(state.x, state.z),
        step: DVec2::new(state.step_x, state.step_z),
    };
    (wind, drift, air)
}

/// og.Wind and the og.WindMotors into `scene`: what vegetation sways in.
/// Returns the world's wind for what else moves in it this frame.
pub(crate) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    layouts: &AirLayouts,
    h: &mut crate::present::extract::Hierarchy,
) -> WorldWind {
    // og.Wind: what vegetation sways in here; the clouds, the weather and
    // the visual cloths below add their own to it. og.WindMotor: local
    // pushes on the simulated wind field, placed by their entities
    // (wind_field.rs keeps the nearest).
    let (wind, drift, air) = frame_air(world, layouts, |e| h.world_of(e));
    scene.atmosphere.wind = wind.vegetation();
    scene.atmosphere.wind_drift = drift;
    scene.atmosphere.wind_motors = air.motors;
    wind
}
