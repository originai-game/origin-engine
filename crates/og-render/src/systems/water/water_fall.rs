//! A river's falls ([`og_env::river::Fall`]) as the curtain the water
//! makes leaving its lip: [`SHEETS`] translucent sheets through the jet's
//! thickness, laid along its flight and drawn by `water_fall.wgsl` over
//! the river's surface. The falling drops, the spray, the mist and the
//! pool's foam are their own layers (the particles and the fog volume the
//! runtime places at each fall; `water_pool.rs`).
//!
//! The jet leaves the lip level at the course's speed and falls freely, so
//! it drops with the square of its run (x = v t, y = -g t²/2), its plan a
//! quadratic from the lip to the point it lands with its tangent there the
//! fall's heading: it lands running the way the channel below it runs.
//! Continuity thins it as it speeds up (h = q / v, `q` the discharge per
//! metre of width), and the air it takes spreads it: a falling jet's outer
//! edge opens at some 3 to 4 per cent of its fall at the turbulence of
//! natural streams (Ervine & Falvey, *Behaviour of turbulent water jets in
//! the atmosphere and in plunge pools*, Proc. ICE 83, 1987), here
//! [`SPREAD`] either side. It breaks into drops over its break-up length,
//! `6 q^0.32` m (Horeni 1956, as cited by Chanson, *Hydraulics of
//! Open Channel Flow*, 2004, §6.2): the curtain is glassy over the brink,
//! streaked white as it falls, and torn apart past that length.

use crate::Vertex;
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use og_env::river::Fall;

/// The sheets through the jet's thickness (its two faces and its core).
pub(crate) const SHEETS: usize = 3;
/// How far a falling jet's faces open per metre fallen, either side.
const SPREAD: f32 = 0.035;
/// The rows down a sheet: one every this many metres of its flight, within
/// [`ROWS`].
const ROW: f32 = 0.25;
const ROWS: [usize; 2] = [8, 96];
/// The columns across: one every this many metres of its width, within
/// [`COLUMNS`].
const COLUMN: f32 = 0.5;
const COLUMNS: [usize; 2] = [4, 48];
/// How far the curtain runs on under its pool's surface (m), so it meets
/// the water it lands in with no gap at any view.
const UNDER: f32 = 0.4;
const G: f32 = 9.81;

/// A fall's break-up length (m) for `q` m²/s per metre of width.
pub(crate) fn break_up(q: f32) -> f32 {
    6.0 * q.max(1e-4).powf(0.32)
}

/// The jet of one fall, as the curtain and the layers on it read it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Jet {
    pub fall: Fall,
    /// The seconds it takes to fall.
    pub time: f32,
    /// The discharge per metre of width (m²/s).
    pub q: f32,
}

impl Jet {
    pub(crate) fn new(fall: Fall) -> Jet {
        let drop = fall.drop().max(1e-3);
        let time = (2.0 * drop / G).sqrt();
        Jet {
            fall,
            time,
            q: fall.depth.max(0.02) * fall.speed.max(0.1),
        }
    }

    /// The jet's half width where it lands (m).
    pub(crate) fn landing(&self) -> f32 {
        0.5 * self.fall.width + SPREAD * self.fall.drop().max(0.0)
    }

    /// Its pool: where the jet lands (the surface's level there) and the
    /// radius its aerated water boils over. A plunging jet's bubble plume
    /// reaches out some quarter of its fall around its impact before the
    /// bubbles rise out (Chanson 1997, ch. 6), a low step's no less than its
    /// own width.
    pub(crate) fn pool(&self) -> (Vec3, f32) {
        let radius = self.landing() + 0.25 * self.fall.drop().clamp(0.0, 16.0);
        (self.fall.foot, radius.max(self.fall.width * 0.5 + 0.5))
    }

    /// Where its middle is a share `s` of its flight on (0 the lip, 1 the
    /// point it lands), and its velocity there.
    pub(crate) fn at(&self, s: f32) -> (Vec3, Vec3) {
        let f = &self.fall;
        let (a, c) = (f.lip.xz(), f.foot.xz());
        let run = a.distance(c);
        // The control point a half run back from the landing along the
        // heading: the plan's tangent there is the heading.
        let b = c - f.heading * (0.5 * run);
        let plan = a * (1.0 - s) * (1.0 - s) + b * 2.0 * s * (1.0 - s) + c * s * s;
        let dplan = (b - a) * 2.0 * (1.0 - s) + (c - b) * 2.0 * s;
        let y = f.lip.y - f.drop() * s * s;
        // d/dt = d/ds / time.
        let v = Vec3::new(dplan.x, -2.0 * f.drop() * s, dplan.y) / self.time;
        (Vec3::new(plan.x, y, plan.y), v)
    }
}

/// The curtains of `falls` in the surface's frame (`inverse`: the frame
/// from the world). Per vertex: uv (across 0 to 1, metres down its flight);
/// colour (the share of its flight, the seconds since it left the lip,
/// which sheet in 0 to 1, how far through its break-up length it is);
/// tangent (its speed, its thickness and width there, in metres, and the
/// fall's drop in decimetres, whole, plus its own hash in 0 to 1).
pub(crate) fn curtains(falls: &[Fall], inverse: Mat4) -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for &fall in falls {
        let jet = Jet::new(fall);
        let drop = fall.drop();
        // The flight's length, for the rows.
        let length = {
            let mut l = 0.0;
            let mut last = jet.at(0.0).0;
            for i in 1..=32 {
                let p = jet.at(i as f32 / 32.0).0;
                l += last.distance(p);
                last = p;
            }
            l
        };
        let rows = ((length + UNDER) / ROW)
            .ceil()
            .clamp(ROWS[0] as f32, ROWS[1] as f32) as usize;
        let cols = (fall.width / COLUMN)
            .ceil()
            .clamp(COLUMNS[0] as f32, COLUMNS[1] as f32) as usize;
        let lb = break_up(jet.q);
        // The fall's own hash, from where its lip stands: the chutes its
        // lip breaks into and the lumps its curtain throws are its own.
        let seed = {
            let h = fall.lip.to_array().iter().fold(0u64, |h, x| {
                og_core::hash::mix64(h ^ u64::from(x.to_bits()))
            });
            og_core::hash::unit24_of64(h).min(0.999)
        };
        let tag = (drop * 10.0).clamp(0.0, 9999.0).floor() + seed;
        // The share of the flight the run under the pool adds.
        let past = UNDER / drop.max(UNDER);
        for k in 0..SHEETS {
            let face = k as f32 / (SHEETS - 1) as f32 - 0.5;
            let base = vertices.len() as u32;
            let mut along = 0.0f32;
            let mut last: Option<Vec3> = None;
            for r in 0..=rows {
                let s = (r as f32 / rows as f32) * (1.0 + past);
                let (mid, v) = jet.at(s);
                along += last.map_or(0.0, |l| l.distance(mid));
                last = Some(mid);
                let speed = v.length().max(1e-3);
                let fallen = (fall.lip.y - mid.y).max(0.0);
                let thickness = jet.q / speed + 2.0 * SPREAD * fallen;
                let width = fall.width + 2.0 * SPREAD * fallen;
                let forward = v / speed;
                let across = Vec3::new(-forward.z, 0.0, forward.x).normalize_or(Vec3::X);
                // The face's normal: out of the curtain, away from the
                // rock behind it.
                let normal = forward.cross(across).normalize_or(Vec3::Y);
                let normal = if normal.y < 0.0 { -normal } else { normal };
                // The faces lie at the jet's thickness either side of its
                // core, and the outer ones run a little wider (the spray
                // its edges throw off).
                let centre = mid + normal * (face * thickness);
                let half = 0.5 * width * (1.0 + 0.1 * face.abs());
                for c in 0..=cols {
                    let u = c as f32 / cols as f32;
                    let p = centre + across * ((u - 0.5) * 2.0 * half);
                    vertices.push(Vertex {
                        position: inverse.transform_point3(p).to_array(),
                        normal: inverse
                            .transform_vector3(normal)
                            .normalize_or(Vec3::Y)
                            .to_array(),
                        uv: Vec2::new(u, along).to_array(),
                        color: [s.min(1.0), s * jet.time, face + 0.5, fallen / lb],
                        tangent: [speed, thickness, width, tag],
                    });
                }
            }
            let stride = cols as u32 + 1;
            for r in 0..rows as u32 {
                for c in 0..cols as u32 {
                    let i = base + r * stride + c;
                    indices.extend_from_slice(&[
                        i,
                        i + stride,
                        i + 1,
                        i + 1,
                        i + stride,
                        i + stride + 1,
                    ]);
                }
            }
        }
    }
    (vertices, indices)
}

/// What a fall adds to a frame besides its curtain, in world space: the
/// emitters of the engine's one particle system, each with the transform it
/// emits from, and the mist over its pool, lit by the volumetric medium.
#[derive(Clone, Debug, PartialEq)]
pub struct FallLook {
    /// The water falling as drops off the curtain, the spray its impact
    /// throws up and the whitewater boiling over its pool.
    pub emitters: [(crate::ParticleEmitter, Mat4); 3],
    pub mist: crate::FogVolume,
}

/// 0 below `a`, 1 above `b`, Hermite between.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A fall's particles and mist ([`FallLook`]), `fall` in world space.
/// Their amounts follow the water: the drops with the discharge over the
/// lip; the spray and the mist with how far the jet shatters where it
/// strikes, which its impact speed sets (not its power: a narrow stream
/// off a high ledge stands in mist as a river's plunge does, only a
/// narrower cloud of it).
pub fn fall_look(fall: &Fall) -> FallLook {
    use crate::{
        ColorCurve, Curve, EmitterShape, ParticleAlign, ParticleBlend, ParticleCollision,
        ParticleEmitter, ParticleNoise, SimulationSpace,
    };
    let jet = Jet::new(*fall);
    let drop = fall.drop().max(0.0);
    let q = fall.discharge().max(1e-3);
    let strike = fall.impact();
    // How much of the jet shatters into spray where it strikes: a plunging
    // jet entrains air from about 1 m/s (Ervine & Falvey 1987) but tears
    // into drops only once its surface turbulence beats its tension, a few
    // m/s on; a jet that has fallen 4 m or more (9 m/s) strikes as spray.
    let shatter = smooth(3.0, 9.0, strike);
    // The spray and the whitewater are as big as the drop throws them: a
    // half-metre step's splash is drops and a little froth, a plunge's
    // is clouds (their sizes, growth and lives scale with it, full from a
    // 4 m drop).
    let scale = (drop / 4.0).clamp(0.12, 1.0);
    let (pool, radius) = jet.pool();
    let up = Vec3::Y;
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
    // The drops leave from the lip line, thrown the way the jet leaves it:
    // the emitter's +y along the launch, +x across.
    let (_, launch) = jet.at(0.02);
    let v0 = launch.length().max(0.3);
    let launch = launch.normalize_or(heading);
    let across = up.cross(launch).normalize_or(Vec3::Z);
    let lip_frame = Mat4::from_cols(
        across.extend(0.0),
        launch.extend(0.0),
        across.cross(launch).normalize_or(up).extend(0.0),
        fall.lip.extend(1.0),
    );
    let flight = jet.time * 1.15;
    let drops_rate =
        (fall.width * 160.0 * (q / fall.width.max(0.1)).sqrt().clamp(0.3, 3.0)).clamp(60.0, 6000.0);
    let lit_white = |a: f32| [0.92, 0.95, 0.98, a];
    let drops = ParticleEmitter {
        max_particles: (drops_rate * flight * 1.2).ceil() as u32,
        shape: EmitterShape::Box {
            half_extents: Vec3::new(0.5 * fall.width, 0.05, 0.5 * fall.depth.max(0.05)),
        },
        rate: drops_rate,
        lifetime: [flight * 0.8, flight * 1.1],
        speed: [v0 * 0.85, v0 * 1.1],
        spread_degrees: 9.0,
        // Drops a few millimetres across, drawn as the streaks they make in
        // a film camera's exposure (as the rain's, 1/48 s).
        size: [0.006, 0.014],
        color: lit_white(0.55),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.1, [1.0, 1.0, 1.0, 1.0]),
            (0.85, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: Vec3::new(0.0, -G, 0.0),
        drag: 0.05,
        blend: Some(ParticleBlend::Alpha),
        space: SimulationSpace::World,
        align: ParticleAlign::Velocity {
            stretch: 1.0 / 48.0,
        },
        collision: Some(ParticleCollision {
            die: true,
            ..ParticleCollision::default()
        }),
        lit: true,
        ..ParticleEmitter::default()
    };
    let at_pool = Mat4::from_translation(pool);
    // The spray: drops thrown up and out of the impact at a fraction of
    // the jet's speed, falling back in a few seconds and drifting with the
    // air, as many to a metre of the jet's width as it shatters.
    let spray_rate = (fall.width * 240.0 * shatter).clamp(30.0, 3000.0);
    let spray = ParticleEmitter {
        max_particles: (spray_rate * 3.0 * (0.3 + 0.7 * scale)).ceil() as u32,
        shape: EmitterShape::Cone {
            angle_degrees: 55.0,
            radius: jet.landing(),
        },
        rate: spray_rate,
        lifetime: [1.2 * (0.3 + 0.7 * scale), 2.8 * (0.3 + 0.7 * scale)],
        speed: [0.15 * strike, 0.35 * strike],
        size: [0.05 * scale, 0.16 * scale],
        size_over_life: Curve::new(&[(0.0, 0.6), (1.0, 1.0 + 1.2 * scale)]),
        color: lit_white(0.28),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.12, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: Vec3::new(0.0, -0.5 * G, 0.0),
        drag: 1.2,
        wind: 1.0,
        noise: ParticleNoise {
            strength: 0.6,
            frequency: 0.4,
            scroll: 0.3,
        },
        rotation_degrees: [0.0, 360.0],
        blend: Some(ParticleBlend::Alpha),
        space: SimulationSpace::World,
        soft_distance: 0.5,
        lit: true,
        ..ParticleEmitter::default()
    };
    // The whitewater: the aerated water boiling out over the pool, low,
    // spreading and bursting.
    let boil_rate = (radius * 40.0 * (0.3 + 0.7 * shatter)).clamp(20.0, 1500.0);
    let boil = ParticleEmitter {
        max_particles: (boil_rate * 2.5 * (0.4 + 0.6 * scale)).ceil() as u32,
        shape: EmitterShape::Cone {
            angle_degrees: 80.0,
            radius: jet.landing() * 1.2,
        },
        rate: boil_rate,
        lifetime: [0.8 * (0.4 + 0.6 * scale), 2.0 * (0.4 + 0.6 * scale)],
        speed: [0.3 * scale, 0.12 * strike + 0.5 * scale],
        size: [0.25 * scale, 0.6 * scale],
        size_over_life: Curve::new(&[(0.0, 0.5), (1.0, 1.0 + 0.6 * scale)]),
        color: lit_white(0.5),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.15, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: Vec3::new(0.0, -2.0, 0.0),
        drag: 2.5,
        rotation_degrees: [0.0, 360.0],
        angular_velocity_degrees: [-40.0, 40.0],
        blend: Some(ParticleBlend::Alpha),
        space: SimulationSpace::World,
        soft_distance: 0.3,
        lit: true,
        ..ParticleEmitter::default()
    };
    // The mist: droplets fine enough to hang, a cloud over the pool as wide
    // as the spray falls, densest at the impact.
    let reach = radius * 1.6 + 0.3 * drop.min(30.0);
    let mist = crate::FogVolume {
        at: og_env::volume::Placement {
            position: pool + up * (0.35 * reach),
            quaternion: glam::Quat::IDENTITY,
            scale: Vec3::ONE,
        },
        volume: Some(og_env::volume::Volume {
            size: Vec3::ONE,
            radius: reach,
            fade: reach * 0.8,
        }),
        color: Vec3::new(0.92, 0.95, 0.98),
        // The finest spray, made where the jet shatters: by the impact a
        // drizzle cloud of some 5 g/m³ in 30 µm drops, whose extinction
        // 3 · LWC / (2 ρ r) is 0.25 per metre (sight a few metres in), and
        // none from a riffle's step.
        density: 0.25 * shatter,
        scattering: 0.95,
    };
    FallLook {
        emitters: [(drops, lip_frame), (spray, at_pool), (boil, at_pool)],
        mist,
    }
}
