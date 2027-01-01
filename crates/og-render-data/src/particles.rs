use crate::scene::{MeshData, MeshHandle, TextureArrayHandle, TextureHandle};
use glam::{Mat4, Vec3, Vec4};
// The CPU path's transcendentals: bit-identical on every host, so a host's
// tick can run it (ParticleEvent, sub-emitters).
use og_core::math;
use og_env::air::Air;
use std::sync::Arc;

pub mod blade;
mod cpu;
mod noise;
mod schedule;
mod stand;
mod system;
pub use cpu::*;
pub use noise::*;
pub use schedule::*;
pub use stand::*;
pub use system::*;

/// Maximum slots in one emitter's ring.
pub const MAX_EMITTER_PARTICLES: u32 = 1 << 20;

/// The most keys a [`Curve`] or [`ColorCurve`] can have.
pub const MAX_CURVE_KEYS: usize = 8;
/// Points sampled from a mesh for [`EmitterShape::Mesh`].
pub const MESH_SAMPLE_POINTS: usize = 512;
/// How fast (metres per second, into the surface) a particle must hit a
/// collider for the hit to be a [`ParticleEventKind::Collision`]: one
/// resting on the ground touches it every tick and sends none.
pub const IMPACT_SPEED: f32 = 0.5;

/// The most sub-emitters one emitter fires ([`ParticleEmitter::sub_emitters`]).
pub const MAX_SUB_EMITTERS: usize = 4;

/// A small keyframe table over a particle's life (0 at birth, 1 at death),
/// linear between keys, constant beyond the ends. At most
/// [`MAX_CURVE_KEYS`] keys, sorted by time.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Curve {
    pub keys: Vec<(f32, f32)>,
}

impl Curve {
    pub fn new(keys: &[(f32, f32)]) -> Curve {
        Curve {
            keys: keys.to_vec(),
        }
    }

    pub fn constant(v: f32) -> Curve {
        Curve::new(&[(0.0, v)])
    }

    /// From `a` at birth to `b` at death.
    pub fn linear(a: f32, b: f32) -> Curve {
        Curve::new(&[(0.0, a), (1.0, b)])
    }

    pub fn eval(&self, t: f32) -> f32 {
        eval_keys(&self.keys, t, |k| k.0, |k| k.1, |a, b, f| a + (b - a) * f)
    }

    /// The area under the curve from 0 to `t` (the curve constant beyond
    /// its ends): how far a rate or a speed scaled by it has carried by
    /// `t`. `curve_integral` in particle_common.wgsl, operation for
    /// operation.
    pub fn integral(&self, t: f32) -> f32 {
        let n = self.keys.len().min(MAX_CURVE_KEYS);
        if n == 0 {
            return t;
        }
        let k = &self.keys[..n];
        let mut area = 0.0;
        // Before the first key: its value.
        let mut prev = (0.0f32, k[0].1);
        for &(kt, kv) in k {
            if kt <= prev.0 {
                prev.1 = kv;
                continue;
            }
            if t <= kt {
                let f = (t - prev.0) / (kt - prev.0);
                let v = prev.1 + (kv - prev.1) * f.max(0.0);
                return area + (t - prev.0).max(0.0) * (prev.1 + v) * 0.5;
            }
            area += (kt - prev.0) * (prev.1 + kv) * 0.5;
            prev = (kt, kv);
        }
        area + (t - prev.0).max(0.0) * prev.1
    }
}

impl Default for Curve {
    fn default() -> Self {
        Curve::constant(1.0)
    }
}

/// A colour keyframe table over a particle's life: linear RGBA (alpha is
/// opacity), at most [`MAX_CURVE_KEYS`] keys.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ColorCurve {
    pub keys: Vec<(f32, [f32; 4])>,
}

impl ColorCurve {
    pub fn new(keys: &[(f32, [f32; 4])]) -> ColorCurve {
        ColorCurve {
            keys: keys.to_vec(),
        }
    }

    pub fn constant(c: [f32; 4]) -> ColorCurve {
        ColorCurve::new(&[(0.0, c)])
    }

    pub fn eval(&self, t: f32) -> [f32; 4] {
        let v = eval_keys(
            &self.keys,
            t,
            |k| k.0,
            |k| Vec4::from(k.1),
            |a, b, f| a + (b - a) * f,
        );
        v.to_array()
    }
}

impl Default for ColorCurve {
    /// White, fading out over the last quarter of life.
    fn default() -> Self {
        ColorCurve::new(&[
            (0.0, [1.0; 4]),
            (0.75, [1.0; 4]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ])
    }
}

fn eval_keys<K, V: Copy>(
    keys: &[K],
    t: f32,
    time: impl Fn(&K) -> f32,
    value: impl Fn(&K) -> V,
    lerp: impl Fn(V, V, f32) -> V,
) -> V {
    let n = keys.len().min(MAX_CURVE_KEYS);
    let mut v = value(&keys[0]);
    for i in 1..n {
        let (t0, t1) = (time(&keys[i - 1]), time(&keys[i]));
        if t >= t1 {
            v = value(&keys[i]);
        } else if t > t0 {
            v = lerp(
                value(&keys[i - 1]),
                value(&keys[i]),
                (t - t0) / (t1 - t0).max(1e-6),
            );
            break;
        } else {
            break;
        }
    }
    v
}

/// Where particles are born, in the emitter's local space, and which way
/// they start moving (before [`ParticleEmitter::spread_degrees`]).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EmitterShape {
    /// The origin, moving along +y (spread 180° makes it omnidirectional).
    Point,
    /// In a ball (or on its surface), moving outwards.
    Sphere { radius: f32, surface: bool },
    /// From a disc of `radius` in the xz plane, moving within
    /// `angle_degrees` of +y (a fountain, a thruster).
    Cone { angle_degrees: f32, radius: f32 },
    /// From the xz plane between `inner` and `radius` of the origin, moving
    /// outwards along it (dust driven over the ground).
    Ring { inner: f32, radius: f32 },
    /// Anywhere in a box, moving along +y (rain falls with negative speed
    /// or gravity).
    Box { half_extents: Vec3 },
    /// On the surface of a mesh of the scene (area weighted), moving along
    /// its normals.
    Mesh { mesh: MeshHandle },
    /// Along a Catmull-Rom curve through the first `count` (2 to
    /// [`MAX_SPLINE_POINTS`]) of `points` (closed back to the first when
    /// `closed`), evenly by length, moving along its tangent: a sword's
    /// arc, a ring of a portal, a river of motes.
    Spline {
        points: [Vec3; MAX_SPLINE_POINTS],
        count: u32,
        closed: bool,
    },
    /// From between one and the next of the points the renderer lays out for a
    /// system of its own, all within `radius` of the origin, each with its velocity
    /// as a share of the speed.
    #[serde(skip)]
    Points { radius: f32 },
    /// Along x, `half` to either side of the origin, moving along +y: the edge a
    /// sheet of water leaves from, of a system of the renderer's own.
    #[serde(skip)]
    Line { half: f32 },
}

impl EmitterShape {
    /// Whether what it throws is a splash's: a white mist too fine to tell its
    /// streaks apart, out in the open.
    pub fn splashes(&self) -> bool {
        matches!(self, Self::Points { .. } | Self::Line { .. })
    }
}

/// The most control points of an [`EmitterShape::Spline`].
pub const MAX_SPLINE_POINTS: usize = 8;

/// The most [`Attractor`]s of one emitter.
pub const MAX_ATTRACTORS: usize = 4;

/// The most cells along a side of a [`VectorField::Grid`].
pub const MAX_FIELD_CELLS: u32 = 16;

/// A point in the emitter's space that pulls particles towards it (a
/// negative strength pushes them away) and optionally swirls them about the
/// emitter's up axis (`swirl`): a vortex's eye, a black hole, a heal
/// gathering motes. With a `radius` the force falls linearly from full
/// strength at the point to 0 at that distance; without (0), it scales by
/// `1 / (1 + d²)` at distance `d`. Units per second².
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Attractor {
    pub position: Vec3,
    pub strength: f32,
    pub radius: f32,
    pub swirl: f32,
}

/// A field of accelerations the particles move through.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VectorField {
    /// Curl noise (Bridson et al. 2007): the curl of three smooth noise
    /// fields, swirling and divergence free, so particles curl round each
    /// other instead of bunching (smoke, magic wisps, embers).
    /// `frequency` cells per unit, `scroll` cells per second.
    Curl {
        strength: f32,
        frequency: f32,
        scroll: f32,
    },
    /// A tiling grid of `cells`³ vectors (x fastest, then y, then z),
    /// `size` units a side, read trilinearly: a wind, a vortex or a flow
    /// painted in a tool and baked by the cook from a texture (`field
    /// "<texture>"`).
    Grid {
        strength: f32,
        size: f32,
        cells: u32,
        vectors: Vec<Vec3>,
    },
}

/// The particles an emitter keeps alive at once on average however far a
/// frame's quality thins it ([`ParticleEmitter::thinned`]).
pub const THIN_KEEP: f32 = 8.0;

/// Particles emitted at once: `count` at `time` seconds into each emission
/// cycle (below its duration), repeated `cycles` times `interval` apart (a
/// repeat at or past the duration is cut off).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Burst {
    pub time: f32,
    pub count: u32,
    pub cycles: u32,
    pub interval: f32,
}

impl Burst {
    pub fn once(time: f32, count: u32) -> Burst {
        Burst {
            time,
            count,
            cycles: 1,
            interval: 0.0,
        }
    }
}

/// Turbulence: smooth 3D value noise added to the velocity.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleNoise {
    /// Acceleration in units per second².
    pub strength: f32,
    /// Spatial frequency (cells per unit).
    pub frequency: f32,
    /// How fast the field moves through time (cells per second).
    pub scroll: f32,
}

impl Default for ParticleNoise {
    fn default() -> Self {
        ParticleNoise {
            strength: 0.0,
            frequency: 0.5,
            scroll: 0.3,
        }
    }
}

/// How a sprite sheet animates.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SheetMode {
    /// One frame for the whole life (the first).
    #[default]
    Off,
    /// Through all frames `cycles` times over the life.
    OverLife { cycles: f32 },
    /// At a fixed rate.
    Fps(f32),
    /// One random frame per particle.
    Random,
}

/// A grid of frames in the particle texture, left to right, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpriteSheet {
    pub columns: u32,
    pub rows: u32,
    /// Frames used (0: columns × rows).
    pub frames: u32,
    /// Equal runs of frames around local Y, from +Z towards +X.
    pub directions: u32,
    pub mode: SheetMode,
    /// Cross-fade each frame into the next as it plays (`life` and `fps`):
    /// a smooth flipbook from few frames. Billboards only.
    pub blend: bool,
}

impl Default for SpriteSheet {
    fn default() -> Self {
        SpriteSheet {
            columns: 1,
            rows: 1,
            frames: 0,
            directions: 1,
            mode: SheetMode::Off,
            blend: false,
        }
    }
}

/// The space particles move in.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum SimulationSpace {
    /// Born at the emitter, then independent of it (smoke trails behind a
    /// moving emitter).
    #[default]
    World,
    /// Carried with the emitter (a shield's sparkles).
    Local,
}

/// The points of its path a particle with a trail remembers, besides
/// where it is ([`ParticleTrail`]).
pub const TRAIL_POINTS: usize = 8;

/// A trail behind each particle ([`ParticleEmitter::trail`]): the path it
/// took over `lifetime`, remembered at [`TRAIL_POINTS`] points (a sample
/// every `lifetime / (TRAIL_POINTS - 1)` seconds of particle time, at
/// least a tick), drawn as a camera-facing strip from the particle to its
/// tail in the particle's colour, its width and alpha falling to nothing
/// at the tail.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleTrail {
    /// Seconds of its path behind each particle.
    pub lifetime: f32,
    /// Its width at the particle, a share of the particle's width.
    pub width: f32,
    /// Whether the particle draws too; `false` draws its trail alone (a
    /// streak of light).
    pub head: bool,
}

impl ParticleTrail {
    /// Seconds of particle time between its samples at `tick_rate`.
    pub fn interval(&self, tick_rate: f32) -> f32 {
        (self.lifetime / (TRAIL_POINTS - 1) as f32).max(1.0 / tick_rate.max(1e-3))
    }
}

/// Which way a particle quad faces.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ParticleAlign {
    /// Facing the camera, rotated by the particle's rotation.
    Camera,
    /// Stretched along the screen-space velocity: length is `size + speed
    /// * stretch` (sparks, rain).
    Velocity { stretch: f32 },
    /// Standing along `axis` (the emitter's space; its +y is upright),
    /// turned about it to face the eye: flames, trees of light, a pillar
    /// seen from any side but never from above.
    Upright { axis: Vec3 },
    /// Lying across `normal` (the emitter's space), whatever the camera:
    /// a shockwave flat on the ground (`0 1 0`), a portal standing still.
    /// Its up is the emitter's +y laid into its plane (its +x when the
    /// normal is the +y).
    Facing { normal: Vec3 },
}

/// Particles bounce off what [`ParticleCollision::against`] names, in
/// compute with nothing read back; on the CPU path
/// ([`ParticleSimulation::Cpu`], a host's simulation, sub-emitters) they
/// bounce off [`crate::RenderScene::colliders`] whatever it names. A CPU
/// system with no colliders to meet passes through and
/// [`crate::FrameStats::particle_collision_skipped`] counts it. A
/// local-space particle meets them where it is drawn, in the world.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleCollision {
    /// Fraction of the normal speed kept (0 sticks, 1 bounces fully).
    pub bounce: f32,
    /// Fraction of the tangential speed lost per hit.
    pub friction: f32,
    pub against: CollisionTarget,
    /// The particle dies where it first hits (rain, sparks that go out on
    /// the ground): a death event there, for a sub-emitter's splash.
    pub die: bool,
}

impl Default for ParticleCollision {
    fn default() -> Self {
        ParticleCollision {
            bounce: 0.4,
            friction: 0.2,
            against: CollisionTarget::Colliders,
            die: false,
        }
    }
}

/// What compute-simulated particles bounce off ([`ParticleCollision::against`]).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum CollisionTarget {
    /// The depth prepass (turning it on): whatever the camera sees, and
    /// nothing it does not (off screen, behind something), so what a
    /// particle meets depends on the view and on the frame it was
    /// simulated in (a replay draws them differently from the stepped
    /// run). Billboards and meshes; a sprite-mode emitter, which has no
    /// depth to read, meets the colliders instead.
    Depth,
    /// The scene's colliders ([`crate::RenderScene::colliders`]: the
    /// game's boxes, spheres, capsules, planes and height fields), as the
    /// CPU path meets them, on or off screen, so both paths and every
    /// replay meet the same things. Every render mode; the default.
    #[default]
    Colliders,
}

/// How much larger the particles of a system simulated with `thinning`
/// of its emission ([`ParticleEmitter::thinned`]) are drawn, so the fewer
/// cover what the many did: `1 / sqrt(thinning)`.
pub fn thinned_size(thinning: f32) -> f32 {
    1.0 / thinning.clamp(1e-3, 1.0).sqrt()
}

impl ParticleEmitter {
    /// Whether its compute simulation meets the scene's colliders
    /// (`collision` against them, or a sprite-mode emitter's).
    pub fn collides_with_colliders(&self) -> bool {
        self.collision.is_some_and(|c| {
            c.against == CollisionTarget::Colliders
                || matches!(self.render, ParticleRender::Sprite { .. })
        })
    }
}

/// Where a system draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ParticleRender {
    /// Camera-facing (or velocity-aligned) quads in the 3D pass.
    #[default]
    Billboard,
    /// Sprites in the 2D batch on `layer` (positions in the xy plane, z
    /// from the emitter), simulated in compute like billboards (on the CPU
    /// with sub-emitters).
    Sprite { layer: i32 },
    /// A mesh of the scene per particle (debris, leaves, shell casings),
    /// `size` its scale, turned by the particle's rotation about an axis
    /// of its own (its random value) or, with [`ParticleAlign::Velocity`],
    /// its +y along the velocity; its vertex colours times the particle's.
    Mesh { mesh: MeshHandle },
}

/// What happens to a particle ([`ParticleEvent::kind`], a
/// [`SubEmitter::trigger`]).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ParticleEventKind {
    /// Spawned.
    Birth,
    /// Reached the end of its lifetime (a particle the ring overwrites
    /// before then sends none).
    #[default]
    Death,
    /// Bounced off a collider ([`ParticleEmitter::collision`], the CPU path's
    /// [`SceneCollider`]s) at more than [`IMPACT_SPEED`].
    Collision,
}

/// One particle event of a CPU step: where, how fast, which particle.
/// Positions and velocities are in the world (a local-space system's are
/// carried out by its transform at that tick).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleEvent {
    pub kind: ParticleEventKind,
    /// The tick it happened in.
    pub tick: u64,
    /// The particle's index in its system's spawn order (low 32 bits).
    pub index: u32,
    pub position: Vec3,
    pub velocity: Vec3,
}

/// Another emitter fired at this one's particle events: `count` of its
/// particles are born where a parent particle was born, died or hit
/// something, moving at their own start velocity plus `inherit_velocity`
/// times the parent's (sparks off a bullet's impact, a firework's burst at
/// the end of its trail). With `life`, each parent particle instead runs
/// the child's own emission (its rate, bursts, duration and looping) from
/// its birth for as long as it lives, born where the parent is at each
/// tick (a comet's sparks, an effect spawned per instance of another:
/// Effekseer's child nodes, Unity's Birth sub-emitter, Niagara's
/// particle-spawned emitters). One level deep: a sub-emitter's own
/// sub-emitters are not fired.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubEmitter {
    pub trigger: SubTrigger,
    pub emitter: EmitterHandle,
    /// Particles per event (unused with [`SubTrigger::Life`]).
    pub count: u32,
    pub inherit_velocity: f32,
}

/// When a [`SubEmitter`] fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SubTrigger {
    /// `count` particles at each of the parent's events of this kind.
    Event(ParticleEventKind),
    /// The child's emission, run by each parent particle while it lives.
    Life,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PrecipitationLayer {
    #[default]
    None,
    Snow,
    Rain,
    DistantRain,
    /// What does not fall: the wind blows it along, and walls keep it out.
    Dust,
}

impl PrecipitationLayer {
    /// The drops each of its particles draws, a quad each: a distant rain
    /// particle is that many, scattered round it (particle_billboard.wgsl).
    pub const fn drops(self) -> u32 {
        match self {
            Self::DistantRain => 10,
            _ => 1,
        }
    }
}

/// The emitter description: an asset. `[min, max]` pairs are uniform random
/// ranges per particle. The default is a small fountain of soft white
/// points of lit spray.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleEmitter {
    /// Ring capacity: the newest particles overwrite the oldest beyond it.
    pub max_particles: u32,
    /// Renderer-generated precipitation follows the weather shelter map.
    #[serde(skip)]
    pub precipitation: PrecipitationLayer,
    pub shape: EmitterShape,
    /// Random deviation of the start direction, degrees (180: any direction).
    pub spread_degrees: f32,
    /// Continuous particles per second.
    pub rate: f32,
    pub bursts: Vec<Burst>,
    /// Seconds per emission cycle: above 0 when looping; a one-shot of 0
    /// is an instant (its bursts at 0).
    pub duration: f32,
    /// Cycles repeat forever; otherwise the emitter stops after one.
    pub looping: bool,
    pub lifetime: [f32; 2],
    pub speed: [f32; 2],
    /// Start size (the quad's side) in world units.
    pub size: [f32; 2],
    /// Scales the size over the life: the width and, without
    /// [`Self::height_over_life`], the height.
    pub size_over_life: Curve,
    /// Scales the height alone over the life (a quad's side along its up,
    /// or the velocity when stretched; a mesh's y): a flame tall and
    /// narrow, a shockwave flat and wide. None: the height is the width.
    pub height_over_life: Option<Curve>,
    pub color_over_life: ColorCurve,
    /// A second colour over the life: each particle's colour is between
    /// [`Self::color_over_life`] and this, at a share of its own (Unity's
    /// random between two gradients): embers from orange to red, a
    /// crowd of confetti. None: every particle takes the first.
    pub random_color_over_life: Option<ColorCurve>,
    /// Linear tint multiplied with the colour curve and the texture; above 1
    /// is emissive (blooms).
    pub color: [f32; 4],
    /// Optional semantic Look / Mood colour binding; when set, resolves into `color`.
    pub color_source: Option<crate::ColorSource>,
    pub rotation_degrees: [f32; 2],
    pub angular_velocity_degrees: [f32; 2],
    /// Acceleration in the simulation space (units per second²).
    pub gravity: Vec3,
    /// Linear drag per second (velocity scales by 1 / (1 + drag dt)).
    pub drag: f32,
    /// How much of the air's motion `drag` closes on, 0 to 1: at 0 a
    /// particle slows to rest; at 1 to the air's velocity where the particle
    /// is ([`ParticleSystem::air`] in og-render: og.Wind and the
    /// og.WindMotors), so smoke leans and leaves are carried.
    pub wind: f32,
    /// How much of the og.ForceField acceleration where a particle is it
    /// takes, 0 (none, the default) to 1 (as a body does): an updraft
    /// lifting smoke, a vortex swirling sparks
    /// ([`crate::RenderScene`]'s `world.force_fields`). World-space
    /// particles only.
    pub force_fields: f32,
    pub noise: ParticleNoise,
    /// `None`: a soft round dot; on a billboard of [`crate::FxLook::Medium`]
    /// a puff torn by turbulence, as dense on average.
    pub texture: Option<TextureHandle>,
    /// Sprite mode: draw each particle from a layer of this texture array
    /// instead of `texture` (one draw per array, whichever layers the
    /// particles show). The layers are the sheet's frames: `sheet.mode`
    /// picks a particle's layer by its age (`OverLife`, `Fps`) or at
    /// random per particle (`Random`), and `sheet.frames` (0: every layer)
    /// limits them; `columns` and `rows` are not read. A billboard emitter
    /// with an array is refused ([`crate::RenderError::InvalidData`]).
    pub array: Option<TextureArrayHandle>,
    /// Sprite mode: fade each particle's quad to a round soft edge (the
    /// soft dot's falloff, which an untextured particle always has) over
    /// its texture or array layer.
    pub round: bool,
    pub sheet: SpriteSheet,
    /// How the particles draw ([`crate::FxLook`]): a glow (fire, sparks,
    /// magic), a lit medium (smoke, dust, steam, spray), lit solid pieces
    /// (mesh particles), a distortion, a multiply or a subtraction. None:
    /// [`ParticleEmitter::look`]'s default for its render mode.
    pub look: Option<crate::FxLook>,
    pub space: SimulationSpace,
    pub align: ParticleAlign,
    /// Soft particles: fade where the quad comes within this distance of the
    /// scene behind it. 0: the engine's, half of each particle's radius for
    /// billboards and trails, none for meshes. Turns the depth prepass on.
    pub soft_distance: f32,
    pub collision: Option<ParticleCollision>,
    pub render: ParticleRender,
    /// Emitters fired at this one's particle events. They simulate in
    /// compute with their parent, except a sprite-mode child or a `Life`
    /// child with `rate_over_time`, more than two bursts or a burst of more
    /// than 16 cycles, which puts the system on the CPU.
    pub sub_emitters: Vec<SubEmitter>,
    /// The particle events gameplay reads (`og.ParticleEvent`), in no
    /// order; empty sends none. A host that reads them simulates the
    /// system in its tick ([`CpuParticles::advance`]) and the renderer
    /// draws that simulation as it stands ([`crate::RenderScene::hosted_particles`]).
    pub events: Vec<ParticleEventKind>,
    /// An effect material ([`crate::EffectMaterial`]) the particles are
    /// drawn with, over their texture and curves: billboards, velocity
    /// stretched and mesh particles (not distortion or sprite mode). A
    /// mesh particle with one is drawn as an effect mesh: blended, no
    /// depth written, both faces when the material is double sided.
    pub effect: Option<crate::EffectMaterialHandle>,
    /// How fast particles move over their life, against their velocity
    /// (Shuriken's speed modifier): each step moves `velocity × dt ×
    /// speed_over_life(t)`, the forces still acting on the velocity. `None`
    /// is 1.
    pub speed_over_life: Option<Curve>,
    /// The angular velocity over life, against each particle's own: the
    /// rotation is its integral (a spin that slows to a stop). `None` is 1.
    pub spin_over_life: Option<Curve>,
    /// The emission rate over each cycle (t 0 to 1 of `duration`), against
    /// `rate`: a stream that swells and dies. `None` is 1.
    pub rate_over_time: Option<Curve>,
    /// A trail behind each particle: the path it took over the trail's
    /// lifetime, a camera-facing strip narrowing and fading to its tail
    /// (sparks' streaks, comets, a firework's tails). Billboards,
    /// velocity-stretched and mesh particles, on both paths; not sprite
    /// mode or a sub-emitter's particles. `None`: no trail.
    pub trail: Option<ParticleTrail>,
    /// Points that pull or push the particles (at most [`MAX_ATTRACTORS`]).
    pub attractors: Vec<Attractor>,
    /// From this share of its life (0 to 1) each particle turns to the system's
    /// target ([`ParticleSystem::target`]), wherever that has gone, and reaches
    /// it as it dies. `None`: none does.
    pub seek: Option<f32>,
    /// A field the particles move through.
    pub field: Option<VectorField>,
    /// The fraction of the emitter's own velocity (its transform's motion
    /// from tick to tick) a world-space particle starts with: sparks
    /// thrown from a swung sword, exhaust from a moving ship.
    pub inherit_velocity: f32,
    /// The share of the scheduled particles that are born (0..1; the rest
    /// take their slot unborn), each chosen by its own index: an emitter
    /// thins and thickens with it and no living particle is replaced. A
    /// changed `rate` moves every later particle's index, so what is in
    /// the air is overwritten at random (rain that builds, smoke that
    /// dies down: keep the rate and change this).
    pub emission: f32,
    /// Continuous particles per world unit moved by the emitter (0: off):
    /// footprints, dust kicked up by a running character, contrails that
    /// keep constant density regardless of speed.
    pub rate_over_distance: f32,
    /// Starts a looping emitter already filled at its `start_tick`, as if it
    /// had been running for its steady-state lifetime (`max_lifetime.max(duration)`):
    /// fires, waterfalls, ambient motes present on frame 0.
    pub prewarm: bool,
    /// Quad pivot offset in units of the particle's size (`[0, 0]` centre,
    /// `[0, -0.5]` bottom edge so flames and pillars rise from their spawn point).
    pub pivot: [f32; 2],
    /// Above 0 each particle is a blade so far across (m) that falls as a leaf does,
    /// swaying or tumbling ([`blade`]), and lies for a while where it lands: a mesh
    /// whose +y is its face, in the world, of a system of the renderer's own.
    #[serde(skip)]
    pub blade: f32,
    /// How heavy it is for its face, against a leaf: a petal is a fifth.
    #[serde(skip)]
    pub blade_weight: f32,
}

impl Default for ParticleEmitter {
    fn default() -> Self {
        ParticleEmitter {
            max_particles: 256,
            precipitation: PrecipitationLayer::None,
            shape: EmitterShape::Cone {
                angle_degrees: 15.0,
                radius: 0.05,
            },
            spread_degrees: 0.0,
            rate: 40.0,
            bursts: Vec::new(),
            duration: 1.0,
            looping: true,
            lifetime: [1.0, 1.5],
            speed: [1.5, 2.5],
            size: [0.08, 0.12],
            size_over_life: Curve::default(),
            height_over_life: None,
            color_over_life: ColorCurve::default(),
            random_color_over_life: None,
            color: [1.0; 4],
            color_source: None,
            rotation_degrees: [0.0, 0.0],
            angular_velocity_degrees: [0.0, 0.0],
            gravity: Vec3::new(0.0, -2.0, 0.0),
            drag: 0.0,
            wind: 0.0,
            force_fields: 0.0,
            noise: ParticleNoise::default(),
            texture: None,
            array: None,
            round: false,
            sheet: SpriteSheet::default(),
            look: None,
            space: SimulationSpace::World,
            align: ParticleAlign::Camera,
            soft_distance: 0.0,
            collision: None,
            render: ParticleRender::Billboard,
            sub_emitters: Vec::new(),
            events: Vec::new(),
            effect: None,
            speed_over_life: None,
            spin_over_life: None,
            rate_over_time: None,
            attractors: Vec::new(),
            seek: None,
            field: None,
            inherit_velocity: 0.0,
            emission: 1.0,
            rate_over_distance: 0.0,
            prewarm: false,
            pivot: [0.0, 0.0],
            trail: None,
            blade: 0.0,
            blade_weight: 1.0,
        }
    }
}

impl Curve {
    /// Refuses a curve [`Curve::eval`] cannot read, naming it `name`: 1 to
    /// [`MAX_CURVE_KEYS`] finite keys ordered by time.
    pub fn validate(&self, name: &str) -> Result<(), String> {
        keys_valid(name, &self.keys, |k| k.0, |k| k.1.is_finite())
    }
}

impl ColorCurve {
    /// Refuses a colour curve [`ColorCurve::eval`] cannot read, naming it
    /// `name`: 1 to [`MAX_CURVE_KEYS`] finite keys ordered by time.
    pub fn validate(&self, name: &str) -> Result<(), String> {
        keys_valid(
            name,
            &self.keys,
            |k| k.0,
            |k| k.1.iter().all(|v| v.is_finite()),
        )
    }
}

fn keys_valid<K>(
    name: &str,
    keys: &[K],
    time: impl Fn(&K) -> f32,
    finite: impl Fn(&K) -> bool,
) -> Result<(), String> {
    if keys.is_empty() || keys.len() > MAX_CURVE_KEYS {
        return Err(format!(
            "{name} has {} keys (1 to {MAX_CURVE_KEYS})",
            keys.len()
        ));
    }
    let mut prev = f32::NEG_INFINITY;
    for k in keys {
        let t = time(k);
        if !(t.is_finite() && finite(k)) || t < prev {
            return Err(format!("{name} keys must be finite and ordered by time"));
        }
        prev = t;
    }
    Ok(())
}

impl ParticleEmitter {
    /// How it draws: its own look, or for a mesh a matte surface and
    /// otherwise a lit medium.
    pub fn look(&self) -> crate::FxLook {
        self.look.unwrap_or(match self.render {
            ParticleRender::Mesh { .. } => crate::FxLook::SURFACE,
            _ => crate::FxLook::MEDIUM,
        })
    }

    /// The longest a particle lives, in seconds.
    pub fn max_lifetime(&self) -> f32 {
        self.lifetime[0].max(self.lifetime[1]).max(0.0)
    }

    /// The share of its particles this emitter keeps where a frame's
    /// quality thins every emitter to `scale` (og-render's
    /// `RenderQuality::particle_emission`, 0..1): `scale`, or more for an
    /// emitter that would then have fewer than [`THIN_KEEP`] alive at once,
    /// so a flash, a ring or a handful of embers keeps them all. Its alive
    /// count is its rate and each burst's count over one longest lifetime
    /// (a repeating burst counted as often as its repeats overlap), within
    /// `max_particles`.
    ///
    /// Its particles are then drawn [`thinned_size`] larger.
    pub fn thinned(&self, scale: f32) -> f32 {
        let scale = scale.clamp(0.0, 1.0);
        if scale >= 1.0 {
            return 1.0;
        }
        let alive = self.estimated_alive();
        if alive <= THIN_KEEP {
            return 1.0;
        }
        scale.max(THIN_KEEP / alive)
    }

    /// Nominal population from continuous emission and overlapping bursts
    /// over one maximum lifetime. Independent of camera and GPU readback.
    pub fn estimated_alive(&self) -> f32 {
        let life = self.max_lifetime();
        let bursts: f32 = self
            .bursts
            .iter()
            .map(|b| {
                let overlap = if b.interval > 0.0 {
                    (life / b.interval)
                        .ceil()
                        .clamp(1.0, b.cycles.max(1) as f32)
                } else {
                    1.0
                };
                b.count as f32 * overlap
            })
            .sum();
        (self.rate * life + bursts).min(self.max_particles as f32)
    }

    /// Refuses an emitter the renderer cannot draw, naming why (the
    /// parser checks every file with it, so the cook refuses it too).
    pub fn validate(&self) -> Result<(), String> {
        if self.max_particles == 0 || self.max_particles > MAX_EMITTER_PARTICLES {
            return Err(format!(
                "max_particles {} (1 to {MAX_EMITTER_PARTICLES})",
                self.max_particles
            ));
        }
        self.size_over_life.validate("size_over_life")?;
        self.color_over_life.validate("color_over_life")?;
        if let Some(c) = &self.random_color_over_life {
            c.validate("random_color_over_life")?;
        }
        if !(self.rate.is_finite() && self.rate >= 0.0) {
            return Err(format!("rate {}", self.rate));
        }
        if !(self.rate_over_distance.is_finite() && self.rate_over_distance >= 0.0) {
            return Err(format!("rate_over_distance {}", self.rate_over_distance));
        }
        if !(self.duration.is_finite() && self.duration >= 0.0) {
            return Err(format!("duration {}", self.duration));
        }
        if self.looping && self.duration <= 0.0 {
            return Err(
                "a looping emitter repeats a cycle of its duration: write a duration above 0, or looping false for one instant"
                    .into(),
            );
        }
        if !self.lifetime.iter().all(|&v| v.is_finite() && v >= 0.0) {
            return Err(format!("lifetime {:?}", self.lifetime));
        }
        if !self.size.iter().all(|&v| v.is_finite() && v >= 0.0) {
            return Err(format!("size {:?}", self.size));
        }
        if !self.speed.iter().all(|v| v.is_finite())
            || !self.rotation_degrees.iter().all(|v| v.is_finite())
            || !self.angular_velocity_degrees.iter().all(|v| v.is_finite())
            || !self.spread_degrees.is_finite()
            || !self.inherit_velocity.is_finite()
            || !self.gravity.is_finite()
            || !self.color.iter().all(|v| v.is_finite())
            || !self.pivot.iter().all(|v| v.is_finite())
            || !self.noise.strength.is_finite()
            || !self.noise.frequency.is_finite()
            || !self.noise.scroll.is_finite()
        {
            return Err("emitter fields must be finite".into());
        }
        if !(self.soft_distance.is_finite() && self.soft_distance >= 0.0) {
            return Err(format!("soft_distance {}", self.soft_distance));
        }
        if !(self.drag.is_finite() && self.drag >= 0.0) {
            return Err(format!("drag {}", self.drag));
        }
        if !(self.emission.is_finite() && (0.0..=1.0).contains(&self.emission)) {
            return Err(format!("emission {}", self.emission));
        }
        if !(self.wind.is_finite() && self.force_fields.is_finite()) {
            return Err("wind and force_fields must be finite".into());
        }
        for b in &self.bursts {
            if !(b.time.is_finite() && b.time >= 0.0 && b.interval.is_finite() && b.interval >= 0.0)
            {
                return Err(format!("burst time {} interval {}", b.time, b.interval));
            }
            // A cycle of no duration is an instant: only a burst at 0 fires.
            if b.time > 0.0 && b.time >= self.duration {
                return Err(format!(
                    "a burst at {} s never fires in a cycle of {} s: write a time below the duration, or a longer duration",
                    b.time, self.duration
                ));
            }
        }
        if self.array.is_some() && !matches!(self.render, ParticleRender::Sprite { .. }) {
            return Err("a texture array is drawn by a sprite-mode emitter (render sprite)".into());
        }
        if let Some(t) = &self.trail {
            if !(t.lifetime.is_finite() && t.lifetime > 0.0 && t.width.is_finite()) {
                return Err(format!("trail lifetime {} width {}", t.lifetime, t.width));
            }
            if matches!(self.render, ParticleRender::Sprite { .. }) {
                return Err(
                    "a trail is drawn behind billboard or mesh particles, not sprite mode".into(),
                );
            }
        }
        let look = self.look();
        look.validate()?;
        let sprite = matches!(self.render, ParticleRender::Sprite { .. });
        match look {
            crate::FxLook::Multiply | crate::FxLook::Subtract if sprite => {
                return Err(
                    "a multiply or subtract look draws billboards and meshes, not sprite mode"
                        .into(),
                );
            }
            crate::FxLook::Surface { .. }
                if !matches!(self.render, ParticleRender::Mesh { .. }) =>
            {
                return Err("a surface look is drawn by mesh particles (render mesh)".into());
            }
            crate::FxLook::Distortion { .. } if self.render != ParticleRender::Billboard => {
                return Err("a distortion look is drawn by billboards (render billboard)".into());
            }
            _ => {}
        }
        let views = self.sheet.directions;
        if views != 1 {
            let cells = self
                .sheet
                .columns
                .checked_mul(self.sheet.rows)
                .ok_or("sheet dimensions overflow")?;
            let frames = if self.sheet.frames == 0 {
                cells
            } else {
                self.sheet.frames
            };
            if views == 0 || frames == 0 || frames > cells || !frames.is_multiple_of(views) {
                return Err("sheet directions must divide total frames within the atlas".into());
            }
            if self.render != ParticleRender::Billboard
                || self.effect.is_some()
                || self.trail.is_some()
            {
                return Err(
                    "directional sheets need billboards without trails or effect materials".into(),
                );
            }
        }
        if self.sheet.blend {
            if !matches!(
                self.sheet.mode,
                SheetMode::OverLife { .. } | SheetMode::Fps(_)
            ) {
                return Err("a blended sheet plays its frames (life or fps)".into());
            }
            if self.render != ParticleRender::Billboard {
                return Err("a blended sheet is drawn by billboards (render billboard)".into());
            }
        }
        for (name, c) in [
            ("height_over_life", &self.height_over_life),
            ("speed_over_life", &self.speed_over_life),
            ("spin_over_life", &self.spin_over_life),
            ("rate_over_time", &self.rate_over_time),
        ] {
            if let Some(c) = c {
                c.validate(name)?;
            }
        }
        // A rate is never negative: the particles spawned by a time never
        // fall back.
        if let Some(v) = self
            .rate_over_time
            .iter()
            .flat_map(|c| &c.keys)
            .map(|k| k.1)
            .find(|v| *v < 0.0)
        {
            return Err(format!(
                "rate_over_time has a key of {v}: a rate's share is 0 or more (write 0 where the stream stops)"
            ));
        }
        if self.attractors.len() > MAX_ATTRACTORS {
            return Err(format!(
                "{} attractors (at most {MAX_ATTRACTORS})",
                self.attractors.len()
            ));
        }
        for a in &self.attractors {
            if !(a.position.is_finite()
                && a.strength.is_finite()
                && a.radius.is_finite()
                && a.radius >= 0.0
                && a.swirl.is_finite())
            {
                return Err("attractor fields must be finite with non-negative radius".into());
            }
        }
        if self.seek.is_some_and(|s| !(0.0..1.0).contains(&s)) {
            return Err("seek is the share of its life after which a particle turns to its target: write 0 to less than 1".into());
        }
        if let EmitterShape::Spline { count, .. } = self.shape
            && !(2..=MAX_SPLINE_POINTS as u32).contains(&count)
        {
            return Err(format!(
                "a spline has {count} points (2 to {MAX_SPLINE_POINTS})"
            ));
        }
        if let Some(VectorField::Grid {
            size,
            cells,
            vectors,
            ..
        }) = &self.field
            && (!(1..=MAX_FIELD_CELLS).contains(cells)
                || vectors.len() != (*cells as usize).pow(3)
                || !(size.is_finite() && *size > 0.0))
        {
            return Err(format!(
                "a field grid of {cells}³ cells holds {} vectors over {size} units (1 to {MAX_FIELD_CELLS} cells a side, a positive size)",
                vectors.len()
            ));
        }
        if self.sub_emitters.len() > MAX_SUB_EMITTERS {
            return Err(format!(
                "{} sub-emitters (at most {MAX_SUB_EMITTERS})",
                self.sub_emitters.len()
            ));
        }
        self.validate_motion()
    }

    /// Refuses the shape, field, alignment, sheet and collision values the
    /// simulation and the draw cannot read (not finite, or out of range).
    fn validate_motion(&self) -> Result<(), String> {
        let finite = |v: f32| v.is_finite();
        let size = |v: f32| v.is_finite() && v >= 0.0;
        let shape = match self.shape {
            EmitterShape::Point | EmitterShape::Mesh { .. } => true,
            EmitterShape::Sphere { radius, .. }
            | EmitterShape::Points { radius }
            | EmitterShape::Line { half: radius } => size(radius),
            EmitterShape::Cone {
                angle_degrees,
                radius,
            } => finite(angle_degrees) && size(radius),
            EmitterShape::Ring { inner, radius } => size(inner) && size(radius) && inner <= radius,
            EmitterShape::Box { half_extents } => half_extents.to_array().into_iter().all(size),
            EmitterShape::Spline { points, count, .. } => points
                [..(count as usize).min(MAX_SPLINE_POINTS)]
                .iter()
                .all(|p| p.is_finite()),
        };
        if !shape {
            return Err(format!(
                "shape {:?}: write finite points and sizes of 0 or more",
                self.shape
            ));
        }
        let field = match &self.field {
            None => true,
            Some(VectorField::Curl {
                strength,
                frequency,
                scroll,
            }) => finite(*strength) && finite(*frequency) && finite(*scroll),
            Some(VectorField::Grid {
                strength, vectors, ..
            }) => finite(*strength) && vectors.iter().all(|v| v.is_finite()),
        };
        if !field {
            return Err("a field's strength, frequency, scroll and vectors must be finite".into());
        }
        match self.align {
            ParticleAlign::Camera => {}
            ParticleAlign::Velocity { stretch } if !size(stretch) => {
                return Err(format!(
                    "align velocity stretch {stretch}: write a finite stretch of 0 or more"
                ));
            }
            ParticleAlign::Velocity { .. } => {}
            ParticleAlign::Upright { axis } | ParticleAlign::Facing { normal: axis } => {
                if !(axis.is_finite() && axis.length_squared() > 0.0) {
                    return Err(format!(
                        "align axis {axis}: write a finite axis that is not 0 0 0"
                    ));
                }
            }
        }
        match self.sheet.mode {
            SheetMode::OverLife { cycles: v } | SheetMode::Fps(v) if !size(v) => {
                return Err(format!(
                    "sheet {:?}: write cycles or fps of 0 or more",
                    self.sheet.mode
                ));
            }
            _ => {}
        }
        if let Some(c) = self.collision
            && !(size(c.bounce) && c.friction.is_finite() && (0.0..=1.0).contains(&c.friction))
        {
            return Err(format!(
                "collision bounce {} friction {}: write a bounce of 0 or more (1 keeps all the speed) and a friction from 0 to 1",
                c.bounce, c.friction
            ));
        }
        Ok(())
    }
}

/// A handle to an emitter of a [`crate::RenderScene`].
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct EmitterHandle(pub u32);

impl EmitterHandle {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_velocity_stretch_is_rejected() {
        let e = ParticleEmitter {
            align: ParticleAlign::Velocity { stretch: -0.5 },
            ..Default::default()
        };
        assert!(
            e.validate().is_err(),
            "negative velocity stretch must be rejected by validate()"
        );
    }
}
