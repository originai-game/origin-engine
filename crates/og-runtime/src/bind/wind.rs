//! og.Wind, the world's wind: read from the world in one place, og.Weather's
//! drawn wind added to it ([`WorldWind::of`]), and what each thing that
//! moves in the air takes from it, so vegetation, clouds, weather, the sea
//! and the soft bodies cannot disagree about where the air goes.
//!
//! The tick reads it, and the og.WindMotors pushing on it, once as it
//! starts ([`before_tick`]): the air ropes, cloths, garments and bodies
//! with an airDrag move through in physics, and the particle systems the
//! tick simulates are carried by. Extraction reads them for what is drawn
//! ([`extract`] for vegetation, [`frame_air`] for the renderer's particles).
//! Each of those adds its record's own `wind` to it.

use crate::bind::physics_ext::Reader;
use crate::host::codec::Layout;
use crate::host::wire::{WindMotorKind, record};
use glam::Vec3;
use og_ecs::World;
use og_env::air::{Air, Motor};
use std::sync::{Arc, Mutex};

/// The air of one engine's world this tick, as [`before_tick`] read it:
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

    /// The world's wind as the world holds it ([`WorldWind::of`]).
    pub(crate) fn read(
        world: &World,
        wind: Option<&Layout>,
        weather: Option<&Layout>,
    ) -> WorldWind {
        let r = Reader::World(world);
        WorldWind::of(
            r.typed_resource::<record::Wind>(wind).as_ref(),
            r.typed_resource::<record::Weather>(weather).as_ref(),
        )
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
    let (wind, weather, motors) = {
        let st = eng.state.borrow();
        (
            st.layouts.get("og.Wind").cloned(),
            st.layouts.get("og.Weather").cloned(),
            st.layouts.get("og.WindMotor").cloned(),
        )
    };
    let wind_vel = WorldWind::of(
        r.typed_resource::<record::Wind>(wind.as_ref()).as_ref(),
        r.typed_resource::<record::Weather>(weather.as_ref())
            .as_ref(),
    )
    .velocity;
    let motors = r
        .typed_rows::<record::WindMotor>(motors.as_ref())
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| v.strength != 0.0 && v.radius > 0.0)
        .filter_map(|(e, v)| {
            let (position, turn, _) = r.pose(og_ecs::Entity::from_bits(e))?;
            Some(motor(&v, position, og_core::facing::camera_forward(turn)))
        })
        .collect();
    let air = Air {
        wind: wind_vel,
        motors,
        ..Default::default()
    };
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

/// The air a frame draws: og.Wind with og.Weather's, and every og.WindMotor where the frame's
/// hierarchy places its entity, in entity order.
pub(crate) fn frame_air(
    world: &World,
    wind: Option<&Layout>,
    weather: Option<&Layout>,
    motors: Option<&Layout>,
    h: &mut crate::present::extract::Hierarchy,
) -> (WorldWind, Air) {
    let world_wind = WorldWind::read(world, wind, weather);
    let motors = Reader::World(world)
        .typed_rows::<record::WindMotor>(motors)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| v.strength != 0.0 && v.radius > 0.0)
        .map(|(e, v)| {
            let m = h.world_of(e);
            motor(
                &v,
                m.transform_point3(Vec3::ZERO),
                m.transform_vector3(og_core::facing::CAMERA_FORWARD)
                    .normalize_or_zero(),
            )
        })
        .collect();
    let air = Air {
        wind: world_wind.velocity,
        motors,
        ..Default::default()
    };
    (world_wind, air)
}

/// og.Wind and the og.WindMotors into `scene`: what vegetation sways in.
/// Returns the world's wind for what else moves in it this frame.
pub(crate) fn extract(
    world: &World,
    scene: &mut og_render::RenderScene,
    wind: Option<&Layout>,
    weather: Option<&Layout>,
    motors: Option<&Layout>,
    h: &mut crate::present::extract::Hierarchy,
) -> WorldWind {
    // og.Wind: what vegetation sways in here; the clouds, the weather and
    // the visual cloths below add their own to it. og.WindMotor: local
    // pushes on the simulated wind field, placed by their entities
    // (wind_field.rs keeps the nearest).
    let (world_wind, air) = frame_air(world, wind, weather, motors, h);
    scene.atmosphere.wind = world_wind.vegetation();
    scene.atmosphere.wind_motors = air.motors;
    world_wind
}
