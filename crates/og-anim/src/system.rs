//! The `og.anim` system: every skeleton's player, graph, root motion,
//! blendshapes and IK chains each tick (its pose every
//! og.Skeleton.updateEvery ticks, held between); the joint palettes it
//! leaves for the renderer; and the state block that saves it all.

mod constraints;
mod fan;
mod gait;
mod morph;
mod plant;
pub use morph::{DrivenMorph, MorphDriver};
mod playback;
mod prefetch;
mod sole;
mod state;
mod stroke;
mod turn;

use constraints::{
    Limits, PreparedFootLock, aim, apply_foot_lock, apply_pelvis_drop, hold, joint,
    prepare_foot_lock, solve, spring, tail_of,
};
use playback::{eval_graph, eval_player};
use prefetch::Prefetched;
pub use sole::FootRig;
use state::AnimState;

use crate::asset::{ALL_MESHES, ClipAsset, NONE, SkeletonAsset, bind};
use crate::graph::{GraphAsset, Interrupt, LayerMode, Motion};
use crate::ik;
use crate::machine::{LayerState, Phase};
use crate::pose::{Binding, Blend, Dominance, Fired, Leaf, Pose, RootMotion, stepped};
use crate::retarget::{FootPlants, Hand, HumanoidMap, TwistBone, share_twist, twist_bones};
use crate::schema::*;
use crate::scratch::AnimScratch;
use crate::xform::{Trs, nlerp, rotation_arc, unit};
use og_core::IdMap;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::glam::{Mat4, Quat, Vec3};
use og_core::{Error, ErrorKind, Result, Str64};
use og_ecs::{Entity, QueryDesc, StateBlock, SystemContext, SystemDesc, World};
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The scheduled system's and the state block's name.
pub const SYSTEM_NAME: &str = "og.anim";

/// A world-space surface reached by a ground ray or a spring's swept sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    /// Owning body, not a child collider. None for a world-fixed surface.
    pub body: Option<Entity>,
    pub point: Vec3,
    pub normal: Vec3,
}

/// A foot of an og.Gait that came down on the ground this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    /// The entity with the og.Gait.
    pub walker: Entity,
    /// Which of its feet, from 1.
    pub foot: u32,
    pub point: Vec3,
    pub normal: Vec3,
    /// How fast the foot came down there.
    pub velocity: Vec3,
    /// How far above and under `point` its ground may lie.
    pub reach: f32,
}

/// A foot of an og.FootLock that its clips put down on the ground this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// The entity with the og.Skeleton.
    pub walker: Entity,
    /// Which of its feet, from 1.
    pub foot: u32,
    /// The middle of its sole, and which way it points.
    pub point: Vec3,
    pub ahead: Vec3,
}

/// Casts a ray from an origin along a direction, so far, past the colliders
/// of an entity: the nearest ground surface it meets.
pub type GroundRay<'a> = dyn Fn(Vec3, Vec3, f32, Entity) -> Result<Option<SurfaceHit>> + Sync + 'a;

/// A drawn asset's handle, and whether it is a model or one geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Surface {
    Geometry(u64),
    Model(u64),
}

/// What a skeleton's controller wants of its humanoid's feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feet {
    /// It has no controller: a graph's gait locks them, and og.FootLock.
    Alone,
    /// Locked to the ground though no og.FootLock names them, up to this step.
    Held(f32),
    /// Left where the clips put them, a gait's too.
    Clips,
}

/// The host's environment queries and controller input. Animation owns the
/// constraints; the assembly layer supplies the other domains' answers.
pub trait AnimationEnvironment: Send + Sync {
    /// Holds the ground still while `run` casts rays at it, many of them and
    /// from several lanes at once. `run` calls nothing else of the host.
    fn with_rays(&self, ctx: &SystemContext<'_>, run: &mut dyn FnMut(&GroundRay<'_>))
    -> Result<()>;
    /// The entity whose collider `skeleton` moves in, which its rays pass.
    fn body(&self, _ctx: &SystemContext<'_>, skeleton: Entity) -> Result<Entity> {
        Ok(skeleton)
    }
    /// What the controller that moves `skeleton` wants of its feet.
    fn walks(&self, _ctx: &SystemContext<'_>, _skeleton: Entity) -> Result<Feet> {
        Ok(Feet::Alone)
    }
    /// Every entity that walks by an og.Gait, each tick, and the feet that came
    /// down in it, in the same order.
    fn tell_steps(
        &self,
        _ctx: &SystemContext<'_>,
        _walkers: &[Entity],
        _steps: &[Footfall],
    ) -> Result<()> {
        Ok(())
    }
    /// The feet that came down this tick of the skeletons whose og.FootLocks
    /// tell when they do.
    fn tell_prints(
        &self,
        _ctx: &SystemContext<'_>,
        _walkers: &[Entity],
        _prints: &[Footprint],
    ) -> Result<()> {
        Ok(())
    }
    /// Nearest ground surface, excluding the skeleton's own collider.
    fn raycast(
        &self,
        ctx: &SystemContext<'_>,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        exclude: Entity,
    ) -> Result<Option<SurfaceHit>> {
        let body = self.body(ctx, exclude)?;
        let mut hit = Ok(None);
        self.with_rays(ctx, &mut |cast| {
            hit = cast(origin, direction, max_distance, body);
        })?;
        hit
    }
    /// Sweep a sphere from `from` to `to`, using the requested contact mask
    /// and excluding the skeleton's own collider.
    fn cast_sphere(
        &self,
        from: Vec3,
        to: Vec3,
        radius: f32,
        mask: u32,
        exclude: Entity,
    ) -> Result<Option<SurfaceHit>>;
    /// Air velocity at a world-space point.
    fn wind_at(&self, point: Vec3) -> Vec3;
    /// Add this tick's world-space displacement to the entity's controller.
    /// The host must grant `og.anim` access to the component it writes.
    fn move_controller(
        &self,
        ctx: &mut SystemContext<'_>,
        entity: Entity,
        delta: Vec3,
    ) -> Result<()>;
    /// `entity`'s node matrices in model space as the host's simulation
    /// poses them, from `animated` (the animation's): a ragdoll's bones
    /// where its bodies lie. `None` leaves the animation's. Bone
    /// attachments ride on these.
    fn posed_nodes(
        &self,
        _world: &World,
        _entity: Entity,
        _skeleton: &SkeletonAsset,
        _animated: &[Mat4],
    ) -> Option<Vec<Mat4>> {
        None
    }
    /// What is drawn at and below `held`: each surface and its place in the
    /// frame `held`'s own Transform is in.
    fn held(&self, _ctx: &SystemContext<'_>, _held: Entity) -> Result<Vec<(Surface, Mat4)>> {
        Ok(Vec::new())
    }
    /// The triangles of a surface [`Self::held`] names.
    fn surface(&self, _of: Surface) -> Option<Vec<[Vec3; 3]>> {
        None
    }
    /// A count that changes whenever [`Self::posed_nodes`] may answer
    /// differently (a physics step). Not world state.
    fn pose_serial(&self) -> u64 {
        0
    }
}

/// The renderer side of the palette contract. The
/// host extracts every animated entity's output into its render scene
/// through this; og-render's skinning input implements it.
pub trait PaletteSink {
    /// The joint palette of `entity`'s skin `skin`: per joint, model matrix
    /// times inverse bind matrix, in the skeleton's model space. A skinned
    /// vertex is drawn at `matrixWorld(entity) · Σ wᵢ · joints[jᵢ] · v`; the
    /// skinned mesh node's own transform is not applied (glTF).
    fn joint_palette(&mut self, entity: Entity, skin: u32, joints: &[Mat4]);
    /// `entity`'s og.Skeleton.updateEvery and the ticks its pose has been
    /// held since it was evaluated (0 on the tick it was), told before its
    /// palette.
    fn pace(&mut self, entity: Entity, every: u32, held: u32) {
        let _ = (entity, every, held);
    }
    /// Posed model matrices in Animation.nodes order, before inverse bind.
    fn node_pose(&mut self, entity: Entity, nodes: &[Mat4]) {
        let _ = (entity, nodes);
    }
    /// The blendshape weights of `entity`'s mesh `mesh` (glTF mesh index),
    /// in target order; entities without `og.Blendshapes` report none.
    fn morph_weights(&mut self, entity: Entity, mesh: u32, weights: &[f32; BLENDSHAPES]) {
        let _ = (entity, mesh, weights);
    }
    fn driven_morphs(&mut self, _entity: Entity, _driven: &[DrivenMorph]) {}
}

/// A palette as a plain list of matrices (the stand-in until og-render's
/// `JointPalette` lands).
pub type JointPalette = Vec<Mat4>;

/// What the system produced for one entity in the last tick.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimOutput {
    pub skin: u32,
    pub palette: JointPalette,
    /// Posed model matrices in node order, shared by skinning and sockets.
    pub nodes: Vec<Mat4>,
    /// Lock entity, foot node and heel/ball offsets in joint space. Derived, never saved.
    soles: Vec<(u64, u32, [Vec3; 2])>,
    /// The mesh the weights are for ([`NONE`] without `og.Blendshapes`).
    pub mesh: u32,
    pub weights: [f32; BLENDSHAPES],
    pub driven: Vec<DrivenMorph>,
    /// Per skeleton node: whether it is drawn (it and every ancestor
    /// visible, [`SkeletonAsset::drawn`]). The renderer skips a node's
    /// primitives where this is false, so a hidden node costs no draw.
    pub drawn: Vec<bool>,
    /// The pose holds stepped playback (an og.AnimationPlayer at full
    /// weight with a `stepFps`, its own or [`StepDefault`]'s): it changes
    /// in steps on purpose, so presentation draws it as it is rather than
    /// blending it with the tick before's. False after a restore until the
    /// next tick.
    pub stepped: bool,
    /// The skeleton's og.Skeleton.updateEvery (1 after a restore until
    /// the next tick), and the ticks this pose has been held since it was
    /// evaluated (0 on the tick it was): presentation blends a held pose's
    /// changes over the period, not one tick.
    pub every: u32,
    pub held: u32,
    /// The pose does not follow from the tick before's: a player was sought or
    /// changed clips without a fade, or a graph went on to a state without
    /// one. What swings from the pose goes along with it. False after a restore
    /// until the next tick.
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct PlayerState {
    clip: u64,
    time: f32,
    /// The `time` the system last wrote (a different value is a seek).
    written: f32,
    speed: f32,
    looping: bool,
    prev_clip: u64,
    prev_time: f32,
    prev_speed: f32,
    prev_looping: bool,
    fade: f32,
    fade_duration: f32,
    /// Whether the last tick was a seek: a time written every tick plays the
    /// clip.
    sought: bool,
    /// Whether it was cut since the pose was last evaluated
    /// ([`AnimOutput::cut`]). Neither is saved.
    cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct GraphState {
    asset: u64,
    layers: Vec<LayerState>,
    /// As [`PlayerState::cut`].
    cut: bool,
}

/// Active C1 cubic-Hermite inertialization decay state per skeleton entity:
/// per-node `(delta_translation, delta_rotation_axis_angle, delta_scale)`.
#[derive(Clone, Debug, PartialEq)]
struct InertializeState {
    duration: f32,
    elapsed: f32,
    offsets: Vec<(Vec3, Vec3, Vec3)>,
}

#[derive(Clone, Debug, PartialEq)]
struct EntityState {
    skeleton: u64,
    skin: u32,
    mesh: u32,
    /// The final pose of the last tick (after IK).
    pose: Vec<Trs>,
    /// The final blendshape weights of the last tick.
    weights: [f32; BLENDSHAPES],
    drivers: Vec<MorphDriver>,
    /// The final per-node visible flags of the last tick.
    visible: Vec<bool>,
    player: PlayerState,
    graph: GraphState,
    /// Ticks since the pose was last evaluated (og.Skeleton.updateEvery),
    /// and their scaled seconds: what spring bones and foot-lock releases
    /// step by at the next evaluation, with its own tick's.
    held: u32,
    skipped: f32,
    /// Active C1 cubic-Hermite inertialization offsets (None when idle).
    inertialize: Option<InertializeState>,
}

impl EntityState {
    /// `self` made `src`, keeping its buffers; without `pose`, the pose
    /// and visible flags are left as they are (a tick that evaluates the
    /// pose writes them).
    fn copy_from(&mut self, src: &EntityState, pose_too: bool) {
        let EntityState {
            skeleton,
            skin,
            mesh,
            pose,
            weights,
            drivers: _,
            visible,
            player,
            graph,
            held,
            skipped,
            inertialize,
        } = src;
        self.skeleton = *skeleton;
        self.skin = *skin;
        self.mesh = *mesh;
        if pose_too {
            self.pose.clone_from(pose);
            self.visible.clone_from(visible);
        }
        self.weights = *weights;
        self.player.clone_from(player);
        self.graph.asset = graph.asset;
        self.graph.layers.clone_from(&graph.layers);
        self.held = *held;
        self.skipped = *skipped;
        self.inertialize.clone_from(inertialize);
    }
}

impl AnimOutput {
    /// Evaluate the same sole landmarks on the solved or interpolated node matrices.
    pub fn sole_points(&self, frame: Mat4) -> impl Iterator<Item = (u64, [Vec3; 2])> + '_ {
        self.soles.iter().map(move |&(lock, node, local)| {
            let m = frame * self.nodes[node as usize];
            (lock, local.map(|p| m.transform_point3(p)))
        })
    }

    /// `self` made `src`, keeping its buffers.
    fn copy_from(&mut self, src: &AnimOutput) {
        let AnimOutput {
            skin,
            palette,
            nodes,
            soles,
            mesh,
            weights,
            driven: _,
            drawn,
            stepped,
            every,
            held,
            cut,
        } = src;
        self.skin = *skin;
        self.palette.clone_from(palette);
        self.nodes.clone_from(nodes);
        self.soles.clone_from(soles);
        self.mesh = *mesh;
        self.weights = *weights;
        self.drawn.clone_from(drawn);
        self.stepped = *stepped;
        self.every = *every;
        self.held = *held;
        self.cut = *cut;
    }

    fn empty() -> AnimOutput {
        AnimOutput {
            skin: 0,
            palette: Vec::new(),
            nodes: Vec::new(),
            soles: Vec::new(),
            mesh: NONE,
            driven: Vec::new(),
            weights: [0.0; BLENDSHAPES],
            drawn: Vec::new(),
            stepped: false,
            every: 1,
            held: 0,
            cut: false,
        }
    }
}

/// Channel-to-node bindings by (skeleton, clip), derived from the assets.
type Bindings = BTreeMap<(u64, u64), Arc<Binding>>;

/// Foot plants by (skeleton, clip, mirrored, foot node), derived from the assets.
type Plants = BTreeMap<(u64, u64, bool, u32), Arc<FootPlants>>;

/// A clip mirrored for a skeleton (a graph's `mirror true`) and its binding.
type Mirrored = Arc<(ClipAsset, Binding)>;

/// Mirrored clips by (skeleton, clip).
type Mirrors = BTreeMap<(u64, u64), Mirrored>;

/// A skeleton's twist bones (on the limb segments of the humanoid map its
/// names give) and its rest pose in model space.
struct TwistRig {
    bones: Vec<TwistBone>,
    rest: Vec<Trs>,
    limits: BTreeMap<u32, JointLimit>,
    hands: [Option<Hand>; 2],
    /// The fingers of each hand at ease.
    ease: [Vec<(u32, Quat)>; 2],
}

/// Twist rigs by skeleton.
type TwistRigs = IdMap<u64, Arc<TwistRig>>;

/// What a clip does to each twist bone of a skeleton, by (skeleton, clip,
/// mirrored): [`TWIST_STILL`], [`TWIST_SEGMENT`] or [`TWIST_ANIMATED`].
type TwistRoles = BTreeMap<(u64, u64, bool), Arc<Vec<u8>>>;

/// Root motion setups by (skeleton, root node, mode).
type RootMotions = BTreeMap<(u64, u32, u32), Arc<RootMotion>>;

/// What a hand closes on: its skeleton asset and side, and the surfaces of
/// the thing it holds with where each is, by [`settled`].
type GripKey = (u64, usize, Vec<(Surface, [i32; 12])>);

/// The rotations of a hand's finger bones closed on something; none when it
/// is out of their reach.
type Fingers = Arc<Vec<(u32, Quat)>>;

/// The left and the right hand's fingers, and how far each goes there from
/// where the clips have them.
type Grip = [Option<(Fingers, f32)>; 2];

/// How hands close on what they hold, each worked out once however many hold
/// it so. Answers of the inputs alone, dropped when they grow too many.
#[derive(Default)]
struct Grips {
    known: BTreeMap<GripKey, Fingers>,
    /// The ones from before `known` last filled up.
    older: BTreeMap<GripKey, Fingers>,
    surfaces: BTreeMap<Surface, Arc<Vec<[Vec3; 3]>>>,
    /// What hangs on skeletons as [`held`] last read it, and when its
    /// attachments and parents were last written, by archetype.
    held: Vec<(u64, Entity, BoneAttachment)>,
    written: Option<Vec<[Option<Option<u64>>; 2]>>,
}

/// Grips known before the older ones are dropped.
const GRIPS: usize = 4096;

/// Layer masks as node weights by (graph, layer, skeleton); `None` for a
/// layer without a mask.
type Masks = BTreeMap<(u64, usize, u64), Option<Arc<Vec<f32>>>>;

/// Additive reference poses by (skeleton, clip, mirrored, mesh).
type References = BTreeMap<(u64, u64, bool, u32), Arc<Pose>>;

/// The clip turns neither the twist bone nor its segment.
const TWIST_STILL: u8 = 0;
/// The clip turns the segment (its bone or the next) and not the twist bone.
const TWIST_SEGMENT: u8 = 1;
/// The clip has the twist bone's rotation.
const TWIST_ANIMATED: u8 = 2;

/// What a clip that poses the legs played this tick: ((clip, mirrored),
/// the time it was sampled at, its share of the pose). The base layer's
/// and the player's clips, for foot locks.
type Stance = Vec<((u64, bool), f32, f32)>;

/// A foot lock between ticks (`og.FootLock`), in world space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Lock {
    #[default]
    Free,
    /// World anchor and sole point (0 under the ankle, 1 at the ball).
    Held(Vec3, usize),
    /// Takeoff pivot, progress and the last world-space correction (including lift).
    Turning(Vec3, usize, f32, Vec3),
    /// A braking foot ran out of reach. Step from its pivot to the idle shoe.
    Stepping(Vec3, usize, f32, Vec3),
    /// An interrupted swing cannot replant until the lift has faded.
    TurnRelease(Vec3, f32),
    /// The correction to fade out and elapsed time since lift-off.
    Releasing(Vec3, f32),
}

/// Last pre-IK sole samples and planted pivot, in support space (world if absent).
pub struct FootContact {
    pub skeleton: u64,
    pub solved_model: Option<[Vec3; 2]>,
    pub body: Option<Entity>,
    pub points: [Vec3; 2],
    pub anchor: Option<Vec3>,
    pub forefoot: bool,
}

/// One `og.FootLock` entity's state, keyed by that entity; a foot locked by its
/// controller alone is keyed by its skeleton's entity and [`FEET`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LockState {
    /// The skeleton entity it held (a lock moved to another restarts).
    skeleton: u64,
    lock: Lock,
    /// Body heading when this foot planted at rest.
    facing: Option<f32>,
    /// From a rolling heel/toe pivot to the ankle-fixed probe used when braking.
    roll_offset: Option<Vec3>,
    /// Last gait command while free or planted, for the braking handoff.
    gait_speed: f32,
    /// Held point and samples are local to this body, otherwise world space.
    body: Option<Entity>,
    /// Unconstrained points from the last posed tick, never IK output.
    sample: Option<(u32, [Vec3; 2])>,
    /// A controller's foot was down on the ground: what an og.FootLock tells
    /// of its own as `planted` and `locked`.
    down: bool,
    /// A walker's shoe between grounds: the normal it is tipped to (zero is
    /// level) and how far its leg has the hips lowered, metres (plant.rs).
    normal: Vec3,
    sink: f32,
}

/// What marks the key of a skeleton's left and right foot locked without an
/// og.FootLock: bits no entity's generation reaches.
const FEET: [u64; 2] = [1 << 62, 1 << 63];

/// The entity a lock's key names.
fn lock_entity(key: u64) -> u64 {
    key & !(FEET[0] | FEET[1])
}

impl LockState {
    fn transform(&mut self, frame: Mat4) {
        if let Some(offset) = &mut self.roll_offset {
            *offset = frame.transform_vector3(*offset);
        }
        if let Some(h) = &mut self.facing {
            let forward = frame.transform_vector3(og_core::facing::from_heading(*h) * Vec3::Z);
            *h = og_core::math::atan2(forward.x, forward.z);
        }
        if let Lock::Held(p, _) | Lock::Turning(p, ..) | Lock::Stepping(p, ..) = &mut self.lock {
            *p = frame.transform_point3(*p);
        }
        if let Some((_, points)) = &mut self.sample {
            *points = points.map(|p| frame.transform_point3(p));
        }
        self.normal = frame.transform_vector3(self.normal);
    }

    fn shift(&mut self, d: og_core::glam::DVec3) {
        if self.body.is_some() {
            return;
        }
        let m = |p: &mut Vec3| *p = (p.as_dvec3() + d).as_vec3();
        if let Lock::Held(p, _) | Lock::Turning(p, ..) | Lock::Stepping(p, ..) = &mut self.lock {
            m(p);
        }
        if let Some((_, points)) = &mut self.sample {
            points.iter_mut().for_each(m);
        }
    }
}

/// One `og.SpringBone` entity's tails between ticks, keyed by that
/// entity; positions and velocities in the spring's `space`.
#[derive(Clone, Debug, Default, PartialEq)]
struct SpringState {
    /// The skeleton entity it swung (a spring moved to another, or to
    /// another space, or given another length, restarts at rest).
    skeleton: u64,
    space: u32,
    root: Vec3,
    /// Per chain joint, top first: the tail's position and velocity.
    tails: Vec<(Vec3, Vec3)>,
}

/// One `og.GaitLeg` entity's step since its foot last lifted, keyed by that
/// entity: the ground is looked at once as it lifts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StepState {
    /// The place its leg made for, and where the foot comes down there.
    wish: Vec3,
    land: Vec3,
    normal: Vec3,
    /// How far out of its leg's reach that place lay when it was chosen.
    lack: f32,
    /// The level way it looked along for that, and how high the ground lies
    /// there in stretches of `gap`, from the heel where it stood to beyond the
    /// toes where it lands.
    along: Vec3,
    gap: f32,
    ground: [f32; gait::PROBES + 1],
    /// Where the foot is, on its way or as near as its leg brings it.
    foot: Vec3,
    /// How fast it goes; on the ground, how fast it came down.
    comes: Vec3,
}

/// What the state block holds.
#[derive(Clone, Debug, Default, PartialEq)]
struct Saved {
    states: IdMap<u64, EntityState>,
    locks: IdMap<u64, LockState>,
    springs: IdMap<u64, SpringState>,
    steps: IdMap<u64, StepState>,
}

/// What a tick's joint limits were read from. They are the same again while
/// all of it is: a stamp is given once ([`og_ecs::ArchetypeView::written`]).
#[derive(PartialEq)]
struct Limited {
    /// The stamps of the og.JointLimit columns.
    written: Vec<u64>,
    /// Each skeleton entity with its asset and skin.
    skeletons: Vec<(Entity, u64, u32)>,
}

/// The registered assets and the world state.
#[derive(Default)]
pub(crate) struct Shared {
    environment: Option<Box<dyn AnimationEnvironment>>,
    skeleton2d: Option<crate::Skeleton2dSystem>,
    skeletons: IdMap<u64, Arc<SkeletonAsset>>,
    clips: IdMap<u64, Arc<ClipAsset>>,
    /// Retargets use the same rig for graph mirrors and contacts.
    solved: BTreeMap<(u64, u64), Arc<FootRig>>,
    /// How skeletons with an og.Gait stand, by asset.
    stances: BTreeMap<u64, gait::Stance>,
    /// The feet of humanoid skeletons, left and right, by asset.
    feet: BTreeMap<(u64, u32), Option<[u32; 2]>>,
    /// The chains og.Stroke beats, by asset.
    beaten: BTreeMap<u64, stroke::Chains>,
    /// The joint limits as last read, and what from.
    limits: Arc<Limits>,
    limited: Option<Limited>,
    graphs: IdMap<u64, Arc<GraphAsset>>,
    /// Caches pre-resolved sequentially in `gather` (0 locks in `og_lanes`).
    bindings: RwLock<Bindings>,
    plants: RwLock<Plants>,
    mirrors: RwLock<Mirrors>,
    twist_rigs: RwLock<TwistRigs>,
    twist_roles: RwLock<TwistRoles>,
    roots: RwLock<RootMotions>,
    masks: RwLock<Masks>,
    grips: Grips,
    references: RwLock<References>,
    bound_graphs: RwLock<BTreeMap<(u64, u64, u32), Arc<prefetch::BoundGraph>>>,
    states: IdMap<u64, EntityState>,
    locks: IdMap<u64, LockState>,
    springs: IdMap<u64, SpringState>,
    steps: IdMap<u64, StepState>,
    outputs: IdMap<u64, AnimOutput>,
    /// The states and outputs of the tick before the last, kept for their
    /// buffers: a tick writes its own into these, so the last tick's stay
    /// whole until the tick succeeds.
    spare_states: IdMap<u64, EntityState>,
    spare_outputs: IdMap<u64, AnimOutput>,
    spare_scratches: Vec<playback::EvalScratch>,
    /// Bumped whenever the poses or skeleton assets attachment frames
    /// derive from change ([`og_ecs::transform::ParentFrameSource`]).
    serial: u64,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|p| p.into_inner())
}

fn read_cache<T>(m: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    m.read().unwrap_or_else(|p| p.into_inner())
}

fn write_cache<T>(m: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    m.write().unwrap_or_else(|p| p.into_inner())
}

impl Shared {
    fn node_matrices(&self, entity: Entity, skeleton: u64, asset: &SkeletonAsset) -> Vec<Mat4> {
        match self.states.get(&entity.to_bits()) {
            Some(st) if st.skeleton == skeleton && st.pose.len() == asset.nodes.len() => {
                asset.model_matrices(&st.pose)
            }
            _ => asset.model_matrices(&asset.rest_pose()),
        }
    }

    /// The nodes `clip`'s channels move, and the fingers of the hands it
    /// says nothing of at ease.
    fn bound(&self, skeleton: u64, asset: &SkeletonAsset, clip: &ClipAsset) -> Binding {
        let nodes = bind(asset, clip);
        let rig = self.twist_rig(skeleton, asset);
        let hands = rig.ease.iter();
        Binding {
            hands: hands
                .filter(|hand| !hand.iter().any(|(n, _)| nodes.contains(n)))
                .flatten()
                .copied()
                .collect(),
            nodes,
        }
    }

    fn binding(&self, skeleton: u64, clip: u64) -> Option<Arc<Binding>> {
        if let Some(b) = read_cache(&self.bindings).get(&(skeleton, clip)) {
            return Some(b.clone());
        }
        let (asset, c) = (self.skeletons.get(&skeleton)?, self.clips.get(&clip)?);
        let b = Arc::new(self.bound(skeleton, asset, c));
        Some(
            write_cache(&self.bindings)
                .entry((skeleton, clip))
                .or_insert(b)
                .clone(),
        )
    }

    fn plants(
        &self,
        skeleton: u64,
        (clip, mirrored): (u64, bool),
        foot: u32,
    ) -> Option<Arc<FootPlants>> {
        let key = (skeleton, clip, mirrored, foot);
        if let Some(p) = read_cache(&self.plants).get(&key) {
            return Some(p.clone());
        }
        let skel = self.skeletons.get(&skeleton)?;
        let flipped;
        let motion = if mirrored {
            flipped = self.mirrored(skeleton, clip).ok()??;
            &flipped.0
        } else {
            self.clips.get(&clip)?.as_ref()
        };
        let p = Arc::new(match self.solved.get(&(skeleton, clip)) {
            Some(rig) => FootPlants::with_map(skel, motion, foot, &rig.map),
            None => FootPlants::new(skel, motion, foot),
        });
        Some(write_cache(&self.plants).entry(key).or_insert(p).clone())
    }

    /// Clip `clip` mirrored for skeleton `skeleton` and its binding, made
    /// on first use (`None` when either is not registered).
    fn mirrored(&self, skeleton: u64, clip: u64) -> Result<Option<Mirrored>> {
        if let Some(m) = read_cache(&self.mirrors).get(&(skeleton, clip)) {
            return Ok(Some(m.clone()));
        }
        let (Some(skel), Some(c)) = (self.skeletons.get(&skeleton), self.clips.get(&clip)) else {
            return Ok(None);
        };
        let m = match self.solved.get(&(skeleton, clip)) {
            Some(rig) => crate::retarget::mirror(skel, c, &rig.map)?,
            None => crate::retarget::mirror(skel, c, &HumanoidMap::detect(skel))?,
        };
        let b = self.bound(skeleton, skel, &m);
        let m = Arc::new((m, b));
        Ok(Some(
            write_cache(&self.mirrors)
                .entry((skeleton, clip))
                .or_insert(m)
                .clone(),
        ))
    }

    /// Skeleton `skeleton`'s twist rig, made on first use.
    fn twist_rig(&self, skeleton: u64, asset: &SkeletonAsset) -> Arc<TwistRig> {
        if let Some(r) = read_cache(&self.twist_rigs).get(&skeleton) {
            return r.clone();
        }
        let rest = asset.model_space(&asset.rest_pose());
        let map = HumanoidMap::detect(asset);
        let bones = twist_bones(asset, &map, &rest);
        let hands = map.hands(&rest);
        let ease =
            (hands.each_ref()).map(|h| h.as_ref().map_or(Vec::new(), |h| h.ease(asset, &rest)));
        let r = Arc::new(TwistRig {
            bones,
            limits: map.joint_limits(&rest),
            hands,
            ease,
            rest,
        });
        write_cache(&self.twist_rigs)
            .entry(skeleton)
            .or_insert(r)
            .clone()
    }

    /// What clip `clip` (mirrored or not) does to each of `rig`'s twist
    /// bones on skeleton `skeleton` (`None` when it is not registered).
    fn twist_roles(
        &self,
        skeleton: u64,
        rig: &TwistRig,
        (clip, mirrored): (u64, bool),
    ) -> Result<Option<Arc<Vec<u8>>>> {
        let key = (skeleton, clip, mirrored);
        if let Some(r) = read_cache(&self.twist_roles).get(&key) {
            return Ok(Some(r.clone()));
        }
        let turned: Vec<u32> = if mirrored {
            let Some(m) = self.mirrored(skeleton, clip)? else {
                return Ok(None);
            };
            rotated(&m.0, &m.1.nodes)
        } else {
            let (Some(c), Some(b)) = (self.clips.get(&clip), self.binding(skeleton, clip)) else {
                return Ok(None);
            };
            rotated(c, &b.nodes)
        };
        let has = |n: usize| turned.contains(&(n as u32));
        let roles: Vec<u8> = rig
            .bones
            .iter()
            .map(|t| {
                if has(t.node) {
                    TWIST_ANIMATED
                } else if has(t.a) || has(t.c) {
                    TWIST_SEGMENT
                } else {
                    TWIST_STILL
                }
            })
            .collect();
        let r = Arc::new(roles);
        Ok(Some(
            write_cache(&self.twist_roles)
                .entry(key)
                .or_insert(r)
                .clone(),
        ))
    }

    /// Forgets what was derived from skeleton `skeleton` or clip `clip`.
    fn forget(&mut self, skeleton: Option<u64>, clip: Option<u64>) {
        self.solved
            .retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        self.stances.retain(|&k, _| Some(k) != skeleton);
        self.beaten.retain(|&k, _| Some(k) != skeleton);
        self.feet.retain(|&(k, _), _| Some(k) != skeleton);
        self.limited = None;
        write_cache(&self.twist_rigs).retain(|&k, _| Some(k) != skeleton);
        write_cache(&self.twist_roles).retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        write_cache(&self.bindings).retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        write_cache(&self.plants).retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        write_cache(&self.mirrors).retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        write_cache(&self.roots).retain(|k, _| Some(k.0) != skeleton);
        write_cache(&self.masks).retain(|k, _| Some(k.2) != skeleton);
        write_cache(&self.references).retain(|k, _| Some(k.0) != skeleton && Some(k.1) != clip);
        if clip.is_some() {
            write_cache(&self.bound_graphs).clear();
        } else if let Some(s) = skeleton {
            write_cache(&self.bound_graphs).retain(|k, _| k.0 != s);
        }
    }

    /// og.WorldOrigin moved the world's zero ([`og_ecs::StateBlock::shift`]).
    fn shift(&mut self, s: &og_ecs::Shift) {
        for l in self.locks.values_mut() {
            l.shift(s.d);
        }
        for step in self.steps.values_mut() {
            for p in [&mut step.wish, &mut step.land, &mut step.foot] {
                *p = (p.as_dvec3() + s.d).as_vec3();
            }
            for high in &mut step.ground {
                *high = (f64::from(*high) + s.d.y) as f32;
            }
        }
        for sp in self.springs.values_mut() {
            if sp.space == 0 {
                let d = s.d;
                sp.root = (sp.root.as_dvec3() + d).as_vec3();
                for (p, _) in &mut sp.tails {
                    *p = (p.as_dvec3() + d).as_vec3();
                }
            }
        }
    }

    fn recompute_outputs(&mut self) {
        self.outputs.clear();
        for (&e, st) in &self.states {
            if let Some(skel) = self.skeletons.get(&st.skeleton)
                && skel.nodes.len() == st.pose.len()
            {
                let nodes = skel.model_matrices(&st.pose);
                let mut palette = Vec::new();
                skel.palette_from_model(st.skin, &nodes, &mut palette);
                let mut driven = Vec::new();
                morph::evaluate(skel, &st.drivers, &st.pose, &mut driven);
                self.outputs.insert(
                    e,
                    AnimOutput {
                        skin: st.skin,
                        palette,
                        nodes,
                        soles: Vec::new(),
                        mesh: st.mesh,
                        driven,
                        weights: st.weights,
                        drawn: skel.drawn(&st.visible),
                        stepped: false,
                        every: 1,
                        held: st.held,
                        cut: false,
                    },
                );
            }
        }
    }

    /// Skeleton `skeleton`'s root motion setup for root `node` in `mode`,
    /// made on first use.
    fn root_motion(
        &self,
        skeleton: u64,
        asset: &SkeletonAsset,
        node: u32,
        mode: u32,
    ) -> Arc<RootMotion> {
        let key = (skeleton, node, mode);
        if let Some(r) = read_cache(&self.roots).get(&key) {
            return r.clone();
        }
        let r = Arc::new(RootMotion::new(asset, node, mode));
        write_cache(&self.roots).entry(key).or_insert(r).clone()
    }

    /// Layer `index` of graph `graph`'s mask as node weights on skeleton
    /// `skeleton` ([`crate::graph::Layer::node_weights`]), made on first use.
    fn mask(
        &self,
        graph: u64,
        index: usize,
        layer: &crate::graph::Layer,
        skeleton: u64,
        asset: &SkeletonAsset,
    ) -> Option<Arc<Vec<f32>>> {
        let key = (graph, index, skeleton);
        if let Some(m) = read_cache(&self.masks).get(&key) {
            return m.clone();
        }
        let m = layer.node_weights(asset).map(Arc::new);
        write_cache(&self.masks).entry(key).or_insert(m).clone()
    }

    /// The additive reference pose of clip `clip` (mirrored or not) on
    /// skeleton `skeleton` for mesh `mesh`, `make` on first use.
    fn reference(
        &self,
        skeleton: u64,
        (clip, mirrored): (u64, bool),
        mesh: u32,
        make: impl FnOnce() -> Pose,
    ) -> Arc<Pose> {
        let key = (skeleton, clip, mirrored, mesh);
        if let Some(r) = read_cache(&self.references).get(&key) {
            return r.clone();
        }
        let r = Arc::new(make());
        write_cache(&self.references)
            .entry(key)
            .or_insert(r)
            .clone()
    }

    /// Cached bound graph table for `(skeleton, graph, mesh)`.
    fn bound_graph(
        &self,
        skeleton: u64,
        graph: u64,
        mesh: u32,
        asset: &SkeletonAsset,
        ga: &GraphAsset,
    ) -> Arc<prefetch::BoundGraph> {
        let key = (skeleton, graph, mesh);
        if let Some(bg) = read_cache(&self.bound_graphs).get(&key) {
            return bg.clone();
        }
        let bg = Arc::new(prefetch::BoundGraph::build(
            self, skeleton, graph, mesh, asset, ga,
        ));
        write_cache(&self.bound_graphs)
            .entry(key)
            .or_insert(bg)
            .clone()
    }

    /// Forgets the masks derived from graph `graph`.
    fn forget_graph(&self, graph: u64) {
        write_cache(&self.masks).retain(|k, _| k.0 != graph);
        write_cache(&self.bound_graphs).retain(|k, _| k.1 != graph);
    }
}

/// The nodes a clip's rotation channels turn, by `binding`.
fn rotated(clip: &ClipAsset, binding: &[u32]) -> Vec<u32> {
    clip.channels
        .iter()
        .zip(binding)
        .filter(|(c, b)| c.path == crate::asset::ChannelPath::Rotation && **b != NONE)
        .map(|(_, &b)| b)
        .collect()
}

/// Twist distribution, per tick, for clips that are not retargeted: each
/// twist bone of `w`'s skeleton that a clip posing it this tick turns the
/// segment of, while none of them animates the twist bone itself, takes
/// its share of the segment's twist in the pose as it now is; the nodes
/// below it keep their model rotations. A skeleton without twist bones, or
/// whose clips animate them (retargeting writes them), is left bit for bit.
fn distribute_twist(sh: &Shared, w: &mut Work) -> Result<()> {
    if w.stance.iter().all(|s| s.2 <= 0.0) {
        return Ok(());
    }
    let rig = sh.twist_rig(w.skeleton.asset, &w.asset);
    if rig.bones.is_empty() {
        return Ok(());
    }
    let (mut segment, mut animated) = (vec![false; rig.bones.len()], vec![false; rig.bones.len()]);
    for &(clip, _, weight) in &w.stance {
        if weight <= 0.0 {
            continue;
        }
        if let Some(roles) = sh.twist_roles(w.skeleton.asset, &rig, clip)? {
            for (j, &r) in roles.iter().enumerate() {
                segment[j] |= r == TWIST_SEGMENT;
                animated[j] |= r == TWIST_ANIMATED;
            }
        }
    }
    let driven: Vec<&TwistBone> = rig
        .bones
        .iter()
        .enumerate()
        .filter(|&(j, _)| segment[j] && !animated[j])
        .map(|(_, t)| t)
        .collect();
    if driven.is_empty() {
        return Ok(());
    }
    // The nodes below a driven twist bone (nodes are in topological order).
    let nodes = &w.asset.nodes;
    let mut below = vec![false; nodes.len()];
    for n in 0..nodes.len() {
        let p = nodes[n].parent;
        below[n] = p != NONE && (below[p as usize] || driven.iter().any(|t| t.node == p as usize));
    }
    let fk = w.asset.model_space(&w.pose.nodes);
    share_twist(&w.asset, &driven, &rig.rest, &fk, &mut w.pose.nodes, |n| {
        below[n]
    });
    Ok(())
}

/// The handle to an installed animation system: asset registration and the
/// per-tick output. Cloning shares the same system.
#[derive(Clone)]
pub struct AnimationSystem {
    shared: Arc<Mutex<Shared>>,
}

impl std::fmt::Debug for AnimationSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnimationSystem").finish_non_exhaustive()
    }
}

fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, reason)
}

/// Registers the animation types and schedules the `og.anim` system (with
/// its state block) at this point of the schedule: after the systems that
/// set players and parameters, before the ones that read the moved
/// transforms (and before physics, which then sees root motion as a move).
pub fn install(world: &mut World) -> Result<AnimationSystem> {
    install_with(world, None)
}

/// Where a player whose own `stepFps` is 0 takes its stepped playback
/// from: an `f32` field of a resource, read every tick inside the system
/// (og-runtime's `ArtMotion.stepFps` under a project's art contract),
/// so it follows the world as a look changes it and a
/// replay or restore sees what the tick saw. The component is never
/// written with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepDefault {
    /// The resource's registered name.
    pub resource: String,
    /// The field's byte offset in the resource's packed value.
    pub offset: usize,
}

/// [`install`], with players defaulting their step to `step` (none: 0,
/// smooth, as [`install`]).
pub fn install_with(world: &mut World, step: Option<StepDefault>) -> Result<AnimationSystem> {
    world.register::<Transform>()?;
    world.register::<og_ecs::transform::Parent>()?;
    world.register::<og_ecs::transform::MatrixWorld>()?;
    world.register::<BoneAttachment>()?;
    world.register::<Skeleton>()?;
    world.register::<AnimationPlayer>()?;
    world.register::<AnimationGraph>()?;
    world.register::<Blendshapes>()?;
    world.register::<PoseMorph>()?;
    world.register::<IkChain>()?;
    world.register::<LookAt>()?;
    world.register::<JointLimit>()?;
    world.register::<FootLock>()?;
    world.register::<MotionWarp>()?;
    world.register::<Gait>()?;
    world.register::<GaitLeg>()?;
    world.register::<Stroke>()?;
    world.register::<Fan>()?;
    world.register::<Hang>()?;
    world.register::<SpringBone>()?;
    world.register::<SpringCollider>()?;
    world.register::<AnimationEvent>()?;
    let shared = Arc::new(Mutex::new(Shared::default()));
    let desc = SystemDesc::new(SYSTEM_NAME)
        .write::<Skeleton>()
        .write::<AnimationPlayer>()
        .write::<AnimationGraph>()
        .write::<Blendshapes>()
        .read::<PoseMorph>()
        .write::<IkChain>()
        .write::<LookAt>()
        .read::<JointLimit>()
        .write::<FootLock>()
        .read::<MotionWarp>()
        .write::<Gait>()
        .write::<GaitLeg>()
        .write::<Stroke>()
        .read::<Fan>()
        .write::<Hang>()
        .write::<SpringBone>()
        .read::<SpringCollider>()
        .write::<Transform>()
        .read::<og_ecs::transform::Parent>()
        .write::<AnimationEvent>()
        .query(QueryDesc::new().read::<Skeleton>())
        .query(
            QueryDesc::new()
                .read::<Skeleton>()
                .read::<AnimationPlayer>(),
        )
        .query(QueryDesc::new().read::<Skeleton>().read::<AnimationGraph>())
        .query(QueryDesc::new().read::<Skeleton>().read::<Blendshapes>())
        .query(QueryDesc::new().read::<Skeleton>().read::<Transform>())
        .query(QueryDesc::new().read::<IkChain>())
        .query(QueryDesc::new().read::<LookAt>())
        .query(QueryDesc::new().read::<JointLimit>())
        .query(QueryDesc::new().read::<FootLock>())
        .query(QueryDesc::new().read::<SpringBone>())
        .query(QueryDesc::new().read::<SpringCollider>())
        .query(QueryDesc::new().read::<Hang>())
        .query(QueryDesc::new().read::<MotionWarp>())
        .query(QueryDesc::new().read::<Skeleton>().read::<Gait>())
        .query(QueryDesc::new().read::<GaitLeg>())
        .query(QueryDesc::new().read::<PoseMorph>())
        .query(QueryDesc::new().read::<Stroke>())
        .query(QueryDesc::new().read::<Fan>())
        .read::<BoneAttachment>()
        .query(QueryDesc::new().read::<BoneAttachment>());
    let mut desc = desc;
    let step = match step {
        Some(st) => {
            let id = world.id_by_name(&st.resource)?;
            desc.reads.push(st.resource);
            Some((id, st.offset))
        }
        None => None,
    };
    let s = shared.clone();
    world.add_system(desc, move |ctx| run(ctx, &s, step))?;
    world.add_state_block(SYSTEM_NAME, Box::new(AnimState(shared.clone())))?;
    let system = AnimationSystem { shared };
    use og_ecs::transform::{MatrixWorld, Parent};
    let mut reads = vec![
        world.id::<BoneAttachment>()?,
        world.id::<Parent>()?,
        world.id::<Skeleton>()?,
    ];
    if let Ok(id2d) = world.id::<crate::Skeleton2D>() {
        reads.push(id2d);
    }
    world.set_parent_frames(reads, Sockets(system.clone()));
    world.add_system(
        SystemDesc::new("og.boneAttachments")
            .read::<Transform>()
            .read::<Parent>()
            .write::<MatrixWorld>()
            .query(QueryDesc::new().read::<Transform>().read::<Parent>())
            .query(QueryDesc::new().read::<Transform>().write::<MatrixWorld>()),
        |ctx| {
            let frames = ctx.parent_frames()?;
            let parent = |e| {
                ctx.get::<Parent>(e)
                    .ok()
                    .map(|p| Entity::from_bits(p.entity))
            };
            let mut entities = BTreeSet::new();
            if !frames.is_empty() {
                for a in ctx.query(0)? {
                    for &e in a.entities() {
                        if og_ecs::transform::under_parent_frame(e, &frames, parent) {
                            entities.insert(e);
                        }
                    }
                }
            }
            for a in ctx.query(1)? {
                entities.extend(a.entities().iter().copied());
            }
            for e in entities {
                let matrix = og_ecs::transform::world_matrix(
                    e,
                    &frames,
                    |p| {
                        ctx.get::<Parent>(p)
                            .ok()
                            .map(|p| Entity::from_bits(p.entity))
                    },
                    |p| ctx.get::<Transform>(p).ok(),
                );
                ctx.insert(e, MatrixWorld { matrix })?;
            }
            Ok(())
        },
    )?;
    Ok(system)
}

/// The world's parent-frame source: bone attachments' frames.
struct Sockets(AnimationSystem);

impl og_ecs::transform::ParentFrameSource for Sockets {
    fn serial(&self) -> u64 {
        let sh = lock(&self.0.shared);
        // Both only grow: their sum changes whenever either does.
        sh.serial
            .wrapping_add(sh.environment.as_ref().map_or(0, |e| e.pose_serial()))
    }

    fn frames(&self, world: &World) -> Result<IdMap<u64, Mat4>> {
        self.0.attachment_frames(world)
    }
}

impl AnimationSystem {
    /// Injects the host's world queries, wind and controller input wiring.
    pub fn set_environment(&self, environment: impl AnimationEnvironment + 'static) {
        lock(&self.shared).environment = Some(Box::new(environment));
    }

    /// Connects `og.skeleton2d` so `og.BoneAttachment` also resolves sockets on
    /// parent entities carrying `og.Skeleton2D`.
    pub fn set_skeleton2d(&self, skeleton2d: crate::Skeleton2dSystem) {
        let mut sh = lock(&self.shared);
        sh.skeleton2d = Some(skeleton2d);
        sh.serial = sh.serial.wrapping_add(1);
    }

    /// Zero-based morph target index for `name` on `skeleton`, or `None`.
    pub fn morph_index(&self, skeleton: u64, name: &str) -> Option<u32> {
        lock(&self.shared)
            .skeletons
            .get(&skeleton)
            .and_then(|s| s.morph_index(name))
    }

    /// Model-space node frames for bone children, from the final pose
    /// after IK (as the environment's simulation poses it: a ragdoll's
    /// bones where its bodies lie), or the asset's rest pose before its
    /// first tick. Supports both 3D `og.Skeleton` and 2D `og.Skeleton2D`.
    pub fn attachment_frames(&self, world: &World) -> Result<IdMap<u64, Mat4>> {
        let sh = lock(&self.shared);
        let mut models = IdMap::new();
        let mut frames = IdMap::new();
        for a in world.query(&QueryDesc::new().read::<BoneAttachment>())? {
            for &e in a.entities() {
                let attachment = world.get::<BoneAttachment>(e)?;
                let parent = world.get::<og_ecs::transform::Parent>(e).map_err(|_| {
                    invalid("og.BoneAttachment requires og.Parent naming a skeleton".into())
                })?;
                let parent = Entity::from_bits(parent.entity);
                if let Ok(skeleton) = world.get::<Skeleton>(parent) {
                    let asset = sh.skeletons.get(&skeleton.asset).ok_or_else(|| {
                        invalid("og.BoneAttachment's skeleton asset is not loaded".into())
                    })?;
                    let nodes = models.entry(parent.to_bits()).or_insert_with(|| {
                        let animated = sh.node_matrices(parent, skeleton.asset, asset);
                        sh.environment
                            .as_ref()
                            .and_then(|env| env.posed_nodes(world, parent, asset, &animated))
                            .unwrap_or(animated)
                    });
                    let frame = asset.socket(skeleton.skin, &attachment, nodes)?;
                    frames.insert(e.to_bits(), frame);
                } else if let Some(s2d) = sh.skeleton2d.as_ref()
                    && let Some(matrix) = s2d.bone_frame(
                        world,
                        parent,
                        attachment.bone.as_str(),
                        attachment.node,
                        attachment.inherit_scale,
                    )?
                {
                    frames.insert(e.to_bits(), matrix);
                } else {
                    return Err(invalid(
                        "og.BoneAttachment's parent must have og.Skeleton or og.Skeleton2D".into(),
                    ));
                }
            }
        }
        Ok(frames)
    }

    /// Registers (or replaces) skeleton asset `handle` (not 0).
    pub fn add_skeleton(&self, handle: u64, asset: SkeletonAsset) -> Result<()> {
        if handle == 0 {
            return Err(invalid("asset handle 0 means none".into()));
        }
        asset.validate()?;
        let mut sh = lock(&self.shared);
        sh.skeletons.insert(handle, Arc::new(asset));
        sh.forget(Some(handle), None);
        sh.serial += 1;
        Ok(())
    }

    /// Registers (or replaces) clip asset `handle` (not 0).
    pub fn add_clip(&self, handle: u64, asset: ClipAsset) -> Result<()> {
        self.add_clip_with_rig(handle, asset, None)
    }

    /// Register a clip with the target rig used to solve its feet, if any.
    pub fn add_clip_with_rig(
        &self,
        handle: u64,
        asset: ClipAsset,
        solved: Option<(u64, Arc<FootRig>)>,
    ) -> Result<()> {
        if handle == 0 {
            return Err(invalid("asset handle 0 means none".into()));
        }
        asset.validate()?;
        let mut sh = lock(&self.shared);
        if let Some((s, rig)) = &solved {
            let skel = sh
                .skeletons
                .get(s)
                .ok_or_else(|| invalid(format!("missing skeleton {s}")))?;
            if rig
                .map
                .nodes
                .iter()
                .any(|&n| n != NONE && n as usize >= skel.nodes.len())
            {
                return Err(invalid("foot IK rig refers to a missing node".into()));
            }
        }
        sh.clips.insert(handle, Arc::new(asset));
        sh.forget(None, Some(handle));
        if let Some((s, map)) = solved {
            sh.solved.insert((s, handle), map);
        }
        Ok(())
    }

    /// Registers (or replaces) graph asset `handle` (not 0); validates the
    /// graph and checks that every clip it plays is registered.
    pub fn add_graph(&self, handle: u64, asset: GraphAsset) -> Result<()> {
        if handle == 0 {
            return Err(invalid("asset handle 0 means none".into()));
        }
        asset.validate()?;
        let mut sh = lock(&self.shared);
        if let Some(c) = asset
            .clips()
            .into_iter()
            .find(|c| !sh.clips.contains_key(c))
        {
            return Err(invalid(format!(
                "the graph plays clip {c}, which is not registered"
            )));
        }
        sh.graphs.insert(handle, Arc::new(asset));
        sh.forget_graph(handle);
        Ok(())
    }

    pub fn remove_skeleton(&self, handle: u64) {
        let mut sh = lock(&self.shared);
        sh.skeletons.remove(&handle);
        sh.forget(Some(handle), None);
        sh.serial += 1;
    }

    pub fn remove_clip(&self, handle: u64) {
        let mut sh = lock(&self.shared);
        sh.clips.remove(&handle);
        sh.forget(None, Some(handle));
    }

    pub fn remove_graph(&self, handle: u64) {
        let mut sh = lock(&self.shared);
        sh.graphs.remove(&handle);
        sh.forget_graph(handle);
    }

    pub fn skeleton(&self, handle: u64) -> Option<Arc<SkeletonAsset>> {
        lock(&self.shared).skeletons.get(&handle).cloned()
    }

    pub fn clip(&self, handle: u64) -> Option<Arc<ClipAsset>> {
        lock(&self.shared).clips.get(&handle).cloned()
    }

    pub fn graph(&self, handle: u64) -> Option<Arc<GraphAsset>> {
        lock(&self.shared).graphs.get(&handle).cloned()
    }

    /// The final local pose of `entity` in the last tick (every node, in
    /// the skeleton's node order).
    pub fn pose(&self, entity: Entity) -> Option<Vec<Trs>> {
        lock(&self.shared)
            .states
            .get(&entity.to_bits())
            .map(|s| s.pose.clone())
    }

    /// A node's model matrix from the last completed tick's final pose,
    /// or rest before first use of `skeleton` on `entity`. No query cache:
    /// a restored state is visible immediately, without another tick.
    pub fn node_matrix(&self, entity: Entity, skeleton: u64, node: u32) -> Result<Mat4> {
        let sh = lock(&self.shared);
        let asset = sh
            .skeletons
            .get(&skeleton)
            .ok_or_else(|| invalid("og.anim.getNodeMatrix: skeleton asset is not loaded".into()))?;
        if node as usize >= asset.nodes.len() {
            return Err(invalid(format!(
                "og.anim.getNodeMatrix: node {node} is outside Animation.nodes ({} nodes)",
                asset.nodes.len()
            )));
        }
        Ok(sh.node_matrices(entity, skeleton, asset)[node as usize])
    }

    /// The final per-node visible flags of `entity` in the last tick (the
    /// pose's own; [`AnimOutput::drawn`] folds in the ancestors').
    pub fn visible(&self, entity: Entity) -> Option<Vec<bool>> {
        lock(&self.shared)
            .states
            .get(&entity.to_bits())
            .map(|s| s.visible.clone())
    }

    /// What the last tick produced for `entity`.
    pub fn output(&self, entity: Entity) -> Option<AnimOutput> {
        lock(&self.shared).outputs.get(&entity.to_bits()).cloned()
    }

    /// Whether `entity`'s last pose does not follow from the one before
    /// ([`AnimOutput::cut`]).
    pub fn cut(&self, entity: Entity) -> bool {
        (lock(&self.shared).outputs.get(&entity.to_bits())).is_some_and(|o| o.cut)
    }

    /// The pose-driven weights of a pose drawn in place of the simulation's,
    /// from its node matrices, without copying palettes or changing
    /// simulation.
    pub fn drive_nodes(
        &self,
        entity: Entity,
        handle: u64,
        nodes: &[Mat4],
        out: &mut Vec<DrivenMorph>,
    ) {
        out.clear();
        let sh = lock(&self.shared);
        if let Some(s) = sh
            .states
            .get(&entity.to_bits())
            .filter(|s| s.skeleton == handle)
            && let Some(asset) = sh
                .skeletons
                .get(&handle)
                .filter(|a| a.nodes.len() == nodes.len())
            && (!s.drivers.is_empty() || !asset.joint_shapes.is_empty())
        {
            let turned: Vec<Quat> = nodes.iter().map(|m| basis(*m)).collect();
            let local: Vec<Trs> = asset
                .nodes
                .iter()
                .zip(&turned)
                .map(|(n, q)| {
                    let parent = turned.get(n.parent as usize).copied();
                    let rotation = parent.unwrap_or(Quat::IDENTITY).conjugate() * *q;
                    Trs { rotation, ..n.rest }
                })
                .collect();
            morph::evaluate(asset, &s.drivers, &local, out);
        }
    }

    /// Contact of a FootLock entity, including after a restore.
    pub fn foot_contact(&self, entity: Entity) -> Option<FootContact> {
        let sh = lock(&self.shared);
        let state = *sh.locks.get(&entity.to_bits())?;
        Some(FootContact {
            skeleton: state.skeleton,
            solved_model: sh
                .outputs
                .get(&state.skeleton)?
                .sole_points(Mat4::IDENTITY)
                .find(|(id, _)| *id == entity.to_bits())
                .map(|(_, p)| p),
            body: state.body,
            points: state.sample?.1,
            anchor: match state.lock {
                Lock::Held(at, _) => Some(at),
                _ => None,
            },
            forefoot: matches!(state.lock, Lock::Held(_, 1)),
        })
    }

    /// `entity`'s og.Skeleton.updateEvery and the ticks its last pose has
    /// been held (`AnimOutput::every`, `held`), without its matrices.
    pub fn pace(&self, entity: Entity) -> Option<(u32, u32)> {
        lock(&self.shared)
            .outputs
            .get(&entity.to_bits())
            .map(|o| (o.every, o.held))
    }

    /// Hands every animated entity's palette (and blendshape weights) to
    /// `sink`, in entity order.
    pub fn write_outputs(&self, sink: &mut dyn PaletteSink) {
        let sh = lock(&self.shared);
        for (&e, out) in &sh.outputs {
            let e = Entity::from_bits(e);
            sink.pace(e, out.every, out.held);
            sink.joint_palette(e, out.skin, &out.palette);
            sink.node_pose(e, &out.nodes);
            if out.mesh != NONE {
                sink.morph_weights(e, out.mesh, &out.weights);
            }
            if !out.driven.is_empty() {
                sink.driven_morphs(e, &out.driven);
            }
        }
    }
}

// ---- the tick ----------------------------------------------------------------

/// A matrix's rotation, its scale left out.
fn basis(m: Mat4) -> Quat {
    let (_, rotation, _) = m.to_scale_rotation_translation();
    unit(rotation)
}

fn entities(ctx: &SystemContext<'_>, q: usize) -> Result<Vec<Entity>> {
    let mut out = Vec::new();
    for a in ctx.query(q)? {
        out.extend_from_slice(a.entities());
    }
    Ok(out)
}

/// Everything a tick reads about one skeleton entity, and what it writes back.
struct Work {
    entity: Entity,
    skeleton: Skeleton,
    orig_skeleton: Skeleton,
    asset: Arc<SkeletonAsset>,
    player: Option<AnimationPlayer>,
    orig_player: Option<AnimationPlayer>,
    graph: Option<AnimationGraph>,
    orig_graph: Option<AnimationGraph>,
    blend: Option<Blendshapes>,
    orig_blend: Option<Blendshapes>,
    transform: Option<Transform>,
    orig_transform: Option<Transform>,
    parent_world: Mat4,
    state: EntityState,
    pose: Pose,
    /// The clips posing the legs this tick, for foot locks.
    stance: Stance,
    /// This tick's scaled length for the entity: the global scaled dt
    /// times its time group's scale (og.TimeGroup).
    dt: f32,
    /// Whether this tick evaluates the pose (og.Skeleton.updateEvery); if
    /// not, `pose` is empty and `state.pose` holds the last one.
    posed: bool,
    /// What the time-stepped constraints step by: `dt` and the ticks
    /// skipped since the last evaluation.
    step: f32,
    /// The output being written, its buffers reused.
    output: AnimOutput,
    /// Its og.Gait's tick, from the ground to the pose.
    stride: Option<gait::Stride>,
}

impl Work {
    fn world_matrix(&self) -> Mat4 {
        self.parent_world * self.transform.map_or(Mat4::IDENTITY, Transform::matrix)
    }

    /// The pose as it stands: this tick's, or the one held from the last
    /// evaluation.
    fn shown(&self) -> &[Trs] {
        if self.posed {
            &self.pose.nodes
        } else {
            &self.state.pose
        }
    }
}

/// One skeleton entity on its way through the tick: what was read (serially,
/// from the world), then what its lane computed from that alone.
struct Eval {
    work: Work,
    /// The stepped playback of a player whose own `stepFps` is 0 (the art
    /// contract's ArtMotion.stepFps, [`StepDefault`]); 0 none.
    step_default: f32,
    graph_asset: Option<Arc<GraphAsset>>,
    root: Option<Arc<RootMotion>>,
    mesh: u32,
    /// All shared caches pre-resolved sequentially in [`gather`] so the
    /// parallel lane acquires 0 locks.
    prefetched: Prefetched,
    /// The fingers of the hands that hold something.
    grip: Grip,
    /// Reusable evaluation scratch returned to `Shared::spare_scratches`.
    scratch: playback::EvalScratch,
    /// Snapshot of previous tick's final pose when a graph has inertializing transitions.
    prev_pose: Vec<Trs>,
    /// The lane's result: the root motion delta and the events fired.
    out: Result<(Trs, Vec<Fired>)>,
}

fn missing(entity: Entity, what: &str, handle: u64) -> Error {
    Error::new(
        ErrorKind::DeadHandle,
        format!(
            "entity {}: {what} {handle} is not registered with the animation system",
            entity.to_bits()
        ),
    )
}

/// Reads one skeleton entity's components and state (serial: the world is
/// one thread's).
#[allow(clippy::too_many_arguments)]
fn gather(
    ctx: &SystemContext<'_>,
    sh: &Shared,
    spare: (&mut IdMap<u64, EntityState>, &mut IdMap<u64, AnimOutput>),
    tick: u64,
    e: Entity,
    players: &BTreeSet<u64>,
    graphs: &BTreeSet<u64>,
    blends: &BTreeSet<u64>,
    transforms: &BTreeSet<u64>,
    frames: &IdMap<u64, Mat4>,
) -> Result<Eval> {
    let key = e.to_bits();
    let skeleton: Skeleton = ctx.get(e)?;
    let asset = sh
        .skeletons
        .get(&skeleton.asset)
        .cloned()
        .ok_or_else(|| missing(e, "og.Skeleton.asset", skeleton.asset))?;
    let last = sh
        .states
        .get(&key)
        .filter(|s| s.skeleton == skeleton.asset && s.pose.len() == asset.nodes.len());
    let player = players
        .contains(&key)
        .then(|| ctx.get::<AnimationPlayer>(e))
        .transpose()?;
    let graph = graphs
        .contains(&key)
        .then(|| ctx.get::<AnimationGraph>(e))
        .transpose()?;
    let blend = blends
        .contains(&key)
        .then(|| ctx.get::<Blendshapes>(e))
        .transpose()?;
    let transform = transforms
        .contains(&key)
        .then(|| ctx.get::<Transform>(e))
        .transpose()?;
    let mesh = blend.map_or(NONE, |b| {
        if b.mesh < 0 {
            ALL_MESHES
        } else {
            b.mesh as u32
        }
    });
    // Posed every `updateEvery` ticks, spread by entity; at once when there
    // is no pose of this skeleton, skin and mesh to hold.
    let every = u64::from(skeleton.update_every.max(1));
    let posed = every == 1
        || last.is_none_or(|l| l.skin != skeleton.skin || l.mesh != mesh)
        || !sh.outputs.contains_key(&key)
        || (tick + u64::from(e.index())).is_multiple_of(every);
    // The state is written into a spare one's buffers (the last tick's
    // stays whole until this tick succeeds); a posed tick's pose is
    // evaluated into the spare's pose buffers.
    let spared = spare
        .0
        .remove(&key)
        .or_else(|| spare.0.pop_last().map(|s| s.1));
    let mut state = match (last, spared) {
        (Some(last), Some(mut state)) => {
            state.copy_from(last, !posed);
            state
        }
        (Some(last), None) => last.clone(),
        (None, _) => EntityState {
            skeleton: skeleton.asset,
            skin: skeleton.skin,
            mesh: NONE,
            pose: asset.rest_pose(),
            drivers: Vec::new(),
            weights: [0.0; BLENDSHAPES],
            visible: asset.rest_visibility(),
            player: PlayerState::default(),
            graph: GraphState::default(),
            held: 0,
            skipped: 0.0,
            inertialize: None,
        },
    };
    let mut pose = Pose::empty();
    if posed {
        pose.nodes = std::mem::take(&mut state.pose);
        pose.visible = std::mem::take(&mut state.visible);
        pose.set_rest(&asset);
    }
    let output = spare
        .1
        .remove(&key)
        .or_else(|| spare.1.pop_last().map(|o| o.1))
        .unwrap_or_else(AnimOutput::empty);
    // Every mode pins the root: `off` holds its travel in place, the others
    // move the Transform by it.
    let root = asset
        .joint_node(skeleton.skin, skeleton.root_joint)
        .map(|n| sh.root_motion(skeleton.asset, &asset, n, skeleton.root_motion));
    let graph_asset = match &graph {
        Some(g) => Some(
            sh.graphs
                .get(&g.asset)
                .cloned()
                .ok_or_else(|| missing(e, "og.AnimationGraph.asset", g.asset))?,
        ),
        None => None,
    };
    let prev_pose = if posed
        && graph_asset.as_ref().is_some_and(|ga| {
            ga.layers
                .iter()
                .any(|l| l.transitions.iter().any(|t| t.inertialize || t.match_feet))
        }) {
        last.map(|l| l.pose.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let prefetched = Prefetched::gather(
        sh,
        skeleton.asset,
        &asset,
        mesh,
        player.as_ref(),
        &state.player,
        graph
            .as_ref()
            .zip(graph_asset.as_deref())
            .map(|(g, ga)| (g.asset, ga)),
    );
    Ok(Eval {
        work: Work {
            dt: 0.0,
            posed,
            step: 0.0,
            stride: None,
            output,
            entity: e,
            skeleton,
            orig_skeleton: skeleton,
            asset,
            player,
            orig_player: player,
            graph,
            orig_graph: graph,
            blend,
            orig_blend: blend,
            transform,
            orig_transform: transform,
            parent_world: ctx
                .try_get::<og_ecs::transform::Parent>(e)?
                .filter(|p| p.entity != 0)
                .map_or(Mat4::IDENTITY, |p| {
                    og_ecs::transform::world_matrix(
                        Entity::from_bits(p.entity),
                        frames,
                        |p| {
                            ctx.try_get::<og_ecs::transform::Parent>(p)
                                .ok()
                                .flatten()
                                .map(|p| Entity::from_bits(p.entity))
                        },
                        |p| ctx.try_get::<Transform>(p).ok().flatten(),
                    )
                }),
            state,
            pose,
            stance: Vec::new(),
        },
        step_default: 0.0,
        graph_asset,
        root,
        mesh,
        prefetched,
        grip: [None, None],
        scratch: playback::EvalScratch::default(),
        prev_pose,
        out: Ok((Trs::IDENTITY, Vec::new())),
    })
}

/// One entity's lane: its graph and player evaluated into `work.pose`, from
/// what [`gather`] read and pre-resolved into `ev.prefetched` (0 locks).
fn evaluate(ev: &mut Eval, dt: f32) -> Result<(Trs, Vec<Fired>)> {
    let step_default = ev.step_default;
    let pre = &ev.prefetched;
    let prev_pose = &ev.prev_pose;
    let w = &mut ev.work;
    let scratch = &mut ev.scratch;
    let e = w.entity;
    let mut events: Vec<Fired> = Vec::new();
    let mut delta = Trs::IDENTITY;
    let mut inertialize_dur: Option<f32> = None;
    match (w.graph.as_mut(), ev.graph_asset.as_ref()) {
        (Some(g), Some(ga)) => {
            let (has_pose, gd, inert) = eval_graph(
                pre,
                e,
                &w.asset,
                ga,
                g,
                &mut w.state.graph,
                ev.root.as_deref(),
                ev.mesh,
                dt,
                w.posed,
                &mut events,
                &mut w.stance,
                scratch,
                prev_pose,
            )?;
            inertialize_dur = inert;
            for s in &mut w.stance {
                s.2 *= g.weight.clamp(0.0, 1.0);
            }
            if has_pose {
                w.pose.lerp_to(&scratch.accum, g.weight.clamp(0.0, 1.0));
            }
            delta = Trs::IDENTITY.lerp(&gd, g.weight.clamp(0.0, 1.0));
        }
        _ => w.state.graph = GraphState::default(),
    }
    match w.player.as_mut() {
        Some(p) => {
            if let Some((has_pose, pd)) = eval_player(
                pre,
                e,
                &w.asset,
                p,
                &mut w.state.player,
                ev.root.as_deref(),
                ev.mesh,
                dt,
                w.posed,
                step_default,
                &mut events,
                &mut w.stance,
                scratch,
            )? {
                let wt = p.weight.clamp(0.0, 1.0);
                if has_pose && let Some(pp) = scratch.player_blend.pose.as_ref() {
                    w.pose.lerp_to(pp, wt);
                }
                delta = delta.lerp(&pd, wt);
            }
        }
        None => w.state.player = PlayerState::default(),
    }
    if w.posed {
        if let Some(dur) = inertialize_dur
            && dur > 0.0
            && prev_pose.len() == w.pose.nodes.len()
        {
            let mut offsets = Vec::with_capacity(prev_pose.len());
            for (prev, cur) in prev_pose.iter().zip(w.pose.nodes.iter()) {
                let dp = prev.translation - cur.translation;
                let mut dq = unit(prev.rotation * cur.rotation.conjugate());
                if dq.w < 0.0 {
                    dq = -dq;
                }
                let sin_half = Vec3::new(dq.x, dq.y, dq.z).length();
                let drot = if sin_half > 1e-6 {
                    let angle = 2.0 * og_core::math::atan2(sin_half, dq.w);
                    Vec3::new(dq.x, dq.y, dq.z) * (angle / sin_half)
                } else {
                    Vec3::ZERO
                };
                let ds = prev.scale - cur.scale;
                offsets.push((dp, drot, ds));
            }
            w.state.inertialize = Some(InertializeState {
                duration: dur,
                elapsed: 0.0,
                offsets,
            });
        }
        if let Some(st) = w.state.inertialize.as_mut() {
            st.elapsed += dt;
            if st.elapsed >= st.duration || st.offsets.len() != w.pose.nodes.len() {
                w.state.inertialize = None;
            } else {
                let u = (st.elapsed / st.duration).clamp(0.0, 1.0);
                // C1 cubic-Hermite decay (slope 0 at u = 0 and u = 1).
                let h00 = 1.0 - 3.0 * u * u + 2.0 * u * u * u;
                for (node, &(dp, drot, ds)) in w.pose.nodes.iter_mut().zip(st.offsets.iter()) {
                    node.translation += dp * h00;
                    let rv = drot * h00;
                    let ang = rv.length();
                    if ang > 1e-6 {
                        node.rotation = unit(
                            og_core::math::quat_from_axis_angle(rv / ang, ang) * node.rotation,
                        );
                    }
                    node.scale += ds * h00;
                }
            }
        }
        // A hand that holds something is closed on it, whatever is played.
        for (fingers, grip) in ev.grip.iter().flatten() {
            for &(node, closed) in fingers.iter() {
                let rotation = &mut w.pose.nodes[node as usize].rotation;
                *rotation = nlerp(*rotation, closed, *grip);
            }
        }
    }
    Ok((delta, events))
}

/// Skeletons per lane task; a crowd splits from two tasks' worth. Measured with
/// 160 people of 65 joints, idle, walk and jog blended under a masked layer, on
/// four threads (M4 Pro): their evaluation takes 0.48 of one thread's time in
/// Chrome and 0.49 natively, their palettes 0.72 and 0.65. People of 12 joints
/// playing one clip are too light: they lose by it, 1.21 times in Chrome.
const GRAIN: usize = 64;
/// Creatures of an og.Gait per lane task: finding the ground and bending the
/// legs of one takes some tens of microseconds.
const HERD: usize = 4;

/// `place` in whole steps, `step` of its translation and a 256th of its size
/// of its turn, and what those make: a thing that sways in the hand by less is
/// held as it was.
fn settled(place: &Mat4, step: f32) -> ([i32; 12], Mat4) {
    let c = place.to_cols_array_2d();
    let size = (c[..3].iter().flatten()).fold(0f32, |a, v| a.max(v.abs()));
    // The power of two under it.
    let turn = f32::from_bits(size.to_bits() & 0x7f80_0000).max(f32::MIN_POSITIVE) / 256.;
    let unit = |i: usize| if i < 9 { turn } else { step };
    let cells = std::array::from_fn(|i| (c[i / 3][i % 3] / unit(i)).round() as i32);
    let at = |i: usize| Vec3::from_array([0, 1, 2].map(|k| cells[i + k] as f32 * unit(i)));
    let to = Mat4::from_cols(
        at(0).extend(0.),
        at(3).extend(0.),
        at(6).extend(0.),
        at(9).extend(1.),
    );
    (cells, to)
}

/// What hangs on skeleton entities to be gripped, by the entity it hangs on:
/// read again when an attachment or a parent was written.
fn held(ctx: &SystemContext<'_>, kept: &mut Grips) -> Result<()> {
    let ids = [
        ctx.id::<BoneAttachment>()?,
        ctx.id::<og_ecs::transform::Parent>()?,
    ];
    let written: Vec<_> = (ctx.query(18)?)
        .map(|a| ids.map(|id| a.has(id).then(|| a.written(id))))
        .collect();
    // One that cannot be told is `Some(None)`.
    let told = !written.iter().flatten().any(|w| *w == Some(None));
    if told && kept.written.as_ref() == Some(&written) {
        return Ok(());
    }
    let mut held = Vec::new();
    for e in entities(ctx, 18)? {
        let a: BoneAttachment = ctx.get(e)?;
        if a.grip > 0.
            && let Some(parent) = ctx.parent_of(e)
        {
            held.push((parent.to_bits(), e, a));
        }
    }
    held.sort_by_key(|h| h.0);
    kept.held = held;
    kept.written = told.then_some(written);
    Ok(())
}

/// The hands of the skeleton entity `w`, on which `held` hangs.
fn grip(
    ctx: &SystemContext<'_>,
    sh: &Shared,
    kept: &mut Grips,
    w: &Work,
    held: &[(u64, Entity, BoneAttachment)],
) -> Result<Grip> {
    let mut out = [None, None];
    let Some(env) = sh.environment.as_ref().filter(|_| w.posed) else {
        return Ok(out);
    };
    let asset = &*w.asset;
    let rig = sh.twist_rig(w.skeleton.asset, asset);
    for (_, e, a) in held {
        let holds = |h: &Option<Hand>| {
            h.as_ref().is_some_and(|h| match a.bone.as_str() {
                "" => h.node == a.node,
                bone => asset.nodes[h.node as usize].name == bone,
            })
        };
        // Of two things in a hand, it closes on the first it reaches.
        let Some(side) = (rig.hands.iter().position(holds)).filter(|&s| out[s].is_none()) else {
            continue;
        };
        let hand = rig.hands[side].as_ref().expect("found above");
        let (drawn, step) = (env.held(ctx, *e)?, hand.radius / 8.);
        if drawn.is_empty() {
            continue;
        }
        let places = drawn
            .iter()
            .map(|(of, place)| (*of, settled(place, step).0));
        let key = (w.skeleton.asset, side, places.collect::<Vec<_>>());
        let fingers = if let Some(known) = kept.known.get(&key) {
            known.clone()
        } else {
            let fingers = if let Some(known) = kept.older.get(&key) {
                known.clone()
            } else {
                let at = rig.rest[hand.node as usize];
                let at = Mat4::from_rotation_translation(at.rotation, at.translation);
                let mut things = Vec::new();
                for (of, place) in &drawn {
                    let surface = match kept.surfaces.get(of) {
                        Some(s) => s.clone(),
                        // One still loading is asked for again.
                        None => match env.surface(*of) {
                            Some(s) => (kept.surfaces.entry(*of)).or_insert(Arc::new(s)).clone(),
                            None => break,
                        },
                    };
                    things.push((surface, at * settled(place, step).1));
                }
                if things.len() < drawn.len() {
                    continue;
                }
                let closed = hand.closed_on(asset, &rig.rest, &things);
                Arc::new(closed.unwrap_or_default())
            };
            if kept.known.len() == GRIPS {
                kept.older = std::mem::take(&mut kept.known);
                kept.surfaces.clear();
            }
            kept.known.insert(key, fingers.clone());
            fingers
        };
        if !fingers.is_empty() {
            out[side] = Some((fingers, a.grip.min(1.)));
        }
    }
    Ok(out)
}

fn run(
    ctx: &mut SystemContext<'_>,
    shared: &Mutex<Shared>,
    step: Option<(og_ecs::SchemaId, usize)>,
) -> Result<()> {
    // Scaled time: slow motion plays slower, a hit stop holds the pose;
    // an entity in a time group (og.TimeGroup) by its group's scale too.
    let dt = ctx.scaled_dt();
    let groups = ctx.time_groups();
    // The stepped playback of players without their own (StepDefault).
    let step_default = match step {
        Some((id, at)) => {
            let bytes = ctx.resource_bytes(id)?;
            bytes
                .get(at..at + 4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0)
        }
        None => 0.0,
    };
    let skeletons = entities(ctx, 0)?;
    let with = |q: usize| -> Result<BTreeSet<u64>> {
        Ok(entities(ctx, q)?.iter().map(|e| e.to_bits()).collect())
    };
    let (players, graphs, blends, transforms) = (with(1)?, with(2)?, with(3)?, with(4)?);
    let chains = entities(ctx, 5)?;
    let looks = entities(ctx, 6)?;
    let foot_locks = entities(ctx, 8)?;
    let spring_bones = entities(ctx, 9)?;
    let spring_colliders = entities(ctx, 10)?;
    let hangs = entities(ctx, 11)?;
    let motion_warps = entities(ctx, 12)?;
    let gaits = entities(ctx, 13)?;
    let gait_legs = entities(ctx, 14)?;
    let strokes = entities(ctx, 16)?;
    let fans = entities(ctx, 17)?;
    let mut warps: IdMap<u64, MotionWarp> = IdMap::new();
    for &mw_e in &motion_warps {
        let mw: MotionWarp = ctx.get(mw_e)?;
        if mw.active && mw.end_time > mw.start_time && mw.weight > 0.0 {
            let target_skel = if mw.skeleton == 0 {
                mw_e.to_bits()
            } else {
                mw.skeleton
            };
            warps.insert(target_skel, mw);
        }
    }
    let frames = ctx.parent_frames()?;
    let tick = ctx.time().tick;
    let mut sh = lock(shared);
    let mut spare_states = std::mem::take(&mut sh.spare_states);
    let mut spare_outputs = std::mem::take(&mut sh.spare_outputs);
    let mut spare_scratches = std::mem::take(&mut sh.spare_scratches);
    // Read every skeleton entity in entity order, up to the first one that
    // fails; evaluate them in lanes; then take the results in entity order,
    // so the first error and every write are the ones one thread doing
    // entity after entity would have produced.
    let mut evals: Vec<Eval> = Vec::with_capacity(skeletons.len());
    let mut unread = None;
    for &e in &skeletons {
        match gather(
            ctx,
            &sh,
            (&mut spare_states, &mut spare_outputs),
            tick,
            e,
            &players,
            &graphs,
            &blends,
            &transforms,
            &frames,
        ) {
            Ok(mut ev) => {
                if let Some(sc) = spare_scratches.pop() {
                    ev.scratch = sc;
                }
                ev.step_default = step_default;
                let dt = ctx.group_dt(groups.as_ref(), e, dt);
                ev.work.dt = dt;
                ev.work.step = match ev.work.state.skipped {
                    0.0 => dt,
                    skipped => dt + skipped,
                };
                evals.push(ev)
            }
            Err(err) => {
                unread = Some(err);
                break;
            }
        }
    }
    let mut grips = std::mem::take(&mut sh.grips);
    held(ctx, &mut grips)?;
    let held = std::mem::take(&mut grips.held);
    if !held.is_empty() {
        for ev in &mut evals {
            let e = ev.work.entity.to_bits();
            let from = held.partition_point(|h| h.0 < e);
            let to = from + held[from..].partition_point(|h| h.0 == e);
            if from < to {
                ev.grip = grip(ctx, &sh, &mut grips, &ev.work, &held[from..to])?;
            }
        }
    }
    grips.held = held;
    sh.grips = grips;
    og_lanes::for_each_mut(og_lanes::Site::Anim, &mut evals, GRAIN, |ev| {
        let dt = ev.work.dt;
        ev.out = evaluate(ev, dt)
    });
    let mut work: Vec<Work> = Vec::with_capacity(evals.len());
    let mut fired: Vec<(Entity, Fired)> = Vec::new();
    for ev in evals {
        spare_scratches.push(ev.scratch);
        let (delta, events) = ev.out?;
        let mut w = ev.work;
        w.skeleton.root_delta = Vec3::ZERO;
        w.skeleton.root_yaw_delta = 0.0;
        if ev.root.as_ref().is_some_and(|r| r.mode != ROOT_MOTION_OFF)
            && let Some(t) = w.transform.as_mut()
        {
            let mut local_delta = t.quaternion * (t.scale * delta.translation);
            w.skeleton.root_delta = w.parent_world.transform_vector3(local_delta);
            w.skeleton.root_yaw_delta =
                2.0 * og_core::math::atan2(delta.rotation.y, delta.rotation.w);
            let mut rot_delta = delta.rotation;
            if let Some(mw) = warps.get(&w.entity.to_bits())
                && w.dt > 0.0
            {
                let cur_t = w
                    .player
                    .as_ref()
                    .map(|p| p.time)
                    .or_else(|| w.graph.as_ref().map(|g| g.state_time))
                    .unwrap_or(0.0);
                if cur_t >= mw.start_time && cur_t <= mw.end_time {
                    let remaining = (mw.end_time - cur_t).max(w.dt);
                    let frac = (w.dt / remaining).clamp(0.0, 1.0);
                    let cur_world = w.parent_world.transform_point3(t.position);
                    let mut desired_world = (mw.target - cur_world) * frac;
                    if w.skeleton.root_motion == ROOT_MOTION_PLANAR {
                        desired_world.y = 0.0;
                    }
                    let ww = mw.weight.clamp(0.0, 1.0);
                    w.skeleton.root_delta = w.skeleton.root_delta.lerp(desired_world, ww);
                    local_delta = w
                        .parent_world
                        .inverse()
                        .transform_vector3(w.skeleton.root_delta);
                    if mw.warp_rotation && mw.target_rotation.length_squared() > 1e-8 {
                        let (_, parent_rot, _) = w.parent_world.to_scale_rotation_translation();
                        let cur_q = unit(unit(parent_rot) * t.quaternion);
                        let cur_yaw = 2.0 * og_core::math::atan2(cur_q.y, cur_q.w);
                        let tgt_q = unit(mw.target_rotation);
                        let tgt_yaw = 2.0 * og_core::math::atan2(tgt_q.y, tgt_q.w);
                        let mut diff = tgt_yaw - cur_yaw;
                        while diff > std::f32::consts::PI {
                            diff -= std::f32::consts::TAU;
                        }
                        while diff < -std::f32::consts::PI {
                            diff += std::f32::consts::TAU;
                        }
                        let desired_yaw = diff * frac;
                        let next_yaw = w.skeleton.root_yaw_delta
                            + (desired_yaw - w.skeleton.root_yaw_delta) * ww;
                        w.skeleton.root_yaw_delta = next_yaw;
                        rot_delta = og_core::math::quat_from_axis_angle(Vec3::Y, next_yaw);
                    }
                }
            }
            if w.skeleton.root_motion_mode == ROOT_MOTION_REPORT {
                // The game moves the character by what is written above.
            } else if w.skeleton.root_motion_mode == ROOT_MOTION_CONTROLLER {
                sh.environment
                    .as_ref()
                    .ok_or_else(|| {
                        invalid("controller root motion needs a host environment".into())
                    })?
                    .move_controller(ctx, w.entity, w.skeleton.root_delta)?;
                t.quaternion = unit(
                    t.quaternion
                        * og_core::math::quat_from_axis_angle(Vec3::Y, w.skeleton.root_yaw_delta),
                );
            } else {
                t.position += local_delta;
                t.quaternion = unit(t.quaternion * rot_delta);
            }
        }
        if w.posed
            && let Some(b) = w.blend.as_mut()
        {
            if b.source == BLENDSHAPES_FROM_CLIPS {
                b.set_weights(w.pose.weights);
            }
            w.pose.weights = b.weights();
        }
        w.state.skin = w.skeleton.skin;
        w.state.mesh = ev.mesh;
        for f in events {
            fired.push((w.entity, f));
        }
        work.push(w);
    }
    if let Some(err) = unread {
        return Err(err);
    }

    // Index skeletons by entity bits once so every constraint loop below resolves
    // its target skeleton in O(1) instead of O(C * S) linear scans.
    let mut work_index: IdMap<u64, usize> = IdMap::new();
    for (idx, w) in work.iter().enumerate() {
        work_index.insert(w.entity.to_bits(), idx);
    }

    // Joint limits; a later one for the same joint replaces an earlier one.
    let id = ctx.id::<JointLimit>()?;
    let written: Option<Vec<u64>> = ctx.query(7)?.map(|a| a.written(id)).collect();
    let of = |w: &Work| (w.entity, w.skeleton.asset, w.skeleton.skin);
    let limited = written.map(|written| Limited {
        written,
        skeletons: work.iter().map(of).collect(),
    });
    if limited.is_none() || sh.limited != limited {
        sh.limited = None;
        let mut limits: Limits = BTreeMap::new();
        for l in entities(ctx, 7)? {
            let limit: JointLimit = ctx.get(l)?;
            if let Some(&wi) = work_index.get(&limit.skeleton) {
                let node = joint(&work[wi], limit.joint, "og.JointLimit.joint")?;
                limits
                    .entry(limit.skeleton)
                    .or_default()
                    .insert(node, limit);
            }
        }
        sh.limits = Arc::new(limits);
        sh.limited = limited;
    }
    let limits = sh.limits.clone();

    // Collarbones follow the blended arms before anything reaches from them.
    for w in work.iter_mut().filter(|w| w.posed) {
        w.asset.follow(&mut w.pose.nodes);
    }

    // Reusable scratch for all constraints this tick (zero per-constraint Vec allocs
    // and incremental dirty-subtree FK).
    let mut scratch = AnimScratch::new();

    // Hangs, after root motion and before foot locks and IK chains, in
    // query order: each places its skeleton's Transform on the rope and
    // gives its limbs' chains their targets there.
    let mut hung: Vec<(Entity, Hang)> = Vec::with_capacity(hangs.len());
    let mut reaches: BTreeMap<u64, Vec3> = BTreeMap::new();
    for &h in &hangs {
        let mut hang: Hang = ctx.get(h)?;
        hang.held = false;
        if let Some(&wi) = work_index.get(&hang.skeleton) {
            hold(&mut work[wi], &mut hang, &mut reaches, &mut scratch)?;
        }
        hung.push((h, hang));
    }

    // Gaits, before foot locks and IK chains, each with its legs in query
    // order. A held pose keeps its feet: the next posed tick steps for it.
    let mut stepped: Vec<(Entity, Gait)> = Vec::with_capacity(gaits.len());
    let mut stood: Vec<(Entity, GaitLeg)> = Vec::with_capacity(gait_legs.len());
    let mut steps: IdMap<u64, StepState> = IdMap::new();
    let mut legs: BTreeMap<u64, Vec<(Entity, GaitLeg)>> = BTreeMap::new();
    for &l in &gait_legs {
        let leg: GaitLeg = ctx.get(l)?;
        legs.entry(leg.skeleton).or_default().push((l, leg));
    }
    for &g in &gaits {
        let (Some(&wi), Some(found)) = (work_index.get(&g.to_bits()), legs.get(&g.to_bits()))
        else {
            continue;
        };
        let w = &mut work[wi];
        if !w.posed {
            let kept =
                |(l, _): &(Entity, GaitLeg)| Some((l.to_bits(), *sh.steps.get(&l.to_bits())?));
            steps.extend(found.iter().filter_map(kept));
            continue;
        }
        let Shared { stances, steps, .. } = &mut *sh;
        let gait: Gait = ctx.get(g)?;
        let stance = stances.entry(w.skeleton.asset);
        let stance = stance.or_insert_with(|| gait::Stance::new(&w.asset));
        w.stride = Some(gait::Stride {
            legs: stance.legs(w, found, steps)?,
            neck: stance.neck(w, &gait)?,
            gait,
            rest: stance.rest(),
            body: match &sh.environment {
                Some(env) => env.body(ctx, g)?,
                None => g,
            },
            rate: 0.0,
            lands: Vec::new(),
            failed: None,
        });
    }
    let mut herd: Vec<&mut Work> = work.iter_mut().filter(|w| w.stride.is_some()).collect();
    let last = &sh.states;
    let ground = sh.environment.as_ref().filter(|_| !herd.is_empty());
    let mut step = |rays: Option<&GroundRay<'_>>| {
        og_lanes::for_each_mut(og_lanes::Site::Anim, &mut herd, HERD, |w| {
            let last = last.get(&w.entity.to_bits());
            gait::step(w, rays, &limits, last.map(|s| s.pose.as_slice()));
        });
    };
    match ground {
        Some(env) => env.with_rays(ctx, &mut |rays| step(Some(rays)))?,
        None => step(None),
    }
    let mut footfalls: Vec<Footfall> = Vec::new();
    let walks =
        |g: &Entity| work_index.contains_key(&g.to_bits()) && legs.contains_key(&g.to_bits());
    let walkers: Vec<Entity> = gaits.iter().copied().filter(walks).collect();
    for &g in &gaits {
        let stride = work_index.get(&g.to_bits());
        let Some(stride) = stride.and_then(|&wi| work[wi].stride.take()) else {
            continue;
        };
        if let Some(e) = stride.failed {
            return Err(e);
        }
        stepped.push((g, stride.gait));
        footfalls.extend(stride.lands);
        for l in stride.legs {
            stood.push((l.entity, l.state));
            if let Some(step) = l.step {
                steps.insert(l.entity.to_bits(), step);
            }
        }
    }
    if let Some(env) = &sh.environment
        && !walkers.is_empty()
    {
        env.tell_steps(ctx, &walkers, &footfalls)?;
    }

    // Strokes, after the gaits, in query order, those that lead before those
    // that keep time with them. A held pose waits, as its feet do.
    let mut beaten: Vec<(Entity, Stroke)> = Vec::with_capacity(strokes.len());
    let mut followers: Vec<(Entity, Stroke)> = Vec::new();
    for &e in &strokes {
        let s: Stroke = ctx.get(e)?;
        let Some(&wi) = work_index.get(&s.skeleton) else {
            continue;
        };
        if work[wi].posed {
            let to = if s.leader == 0 {
                &mut beaten
            } else {
                &mut followers
            };
            to.push((e, s));
        }
    }
    let leads = beaten.len();
    let leaders: BTreeMap<u64, usize> = beaten
        .iter()
        .enumerate()
        .map(|(i, (e, _))| (e.to_bits(), i))
        .collect();
    beaten.append(&mut followers);
    for i in 0..beaten.len() {
        let (led, rest) = beaten.split_at_mut(leads.min(i));
        let s = &mut rest[i - led.len()].1;
        let leader = leaders.get(&s.leader).map(|&l| led[l].1);
        if s.leader != 0 && leader.is_none() {
            continue;
        }
        let w = &mut work[work_index[&s.skeleton]];
        let chain = sh.beaten.entry(w.skeleton.asset).or_default().find(w, s)?;
        stroke::step(w, &chain, s, leader.as_ref(), &limits);
    }

    // Fans, once what they lie between is posed.
    for &e in &fans {
        let f: Fan = ctx.get(e)?;
        if let Some(&wi) = work_index.get(&f.skeleton)
            && work[wi].posed
        {
            fan::step(&mut work[wi], &f)?;
        }
    }

    // Foot locks (two-pass per skeleton): pass 1 computes plant/ground and the
    // single maximum pelvis drop across all feet of a skeleton; pass 2 applies
    // that pelvis drop once and solves each leg's 2-bone IK + slope alignment.
    let mut locks: IdMap<u64, LockState> = IdMap::new();
    let mut held: Vec<(Entity, FootLock)> = Vec::with_capacity(foot_locks.len());
    let mut by_skel: BTreeMap<usize, Vec<(u64, FootLock, LockState)>> = BTreeMap::new();
    // The feet that were down as the tick began.
    let mut stand: BTreeSet<u64> = BTreeSet::new();
    for w in &mut work {
        w.output.soles.clear();
    }
    let mut feet: Vec<(u64, FootLock)> = Vec::with_capacity(foot_locks.len());
    for &f in &foot_locks {
        feet.push((f.to_bits(), ctx.get(f)?));
    }
    // The feet of walkers, which their clips keep still: plant.rs.
    let mut own = BTreeSet::new();
    let mut explicit = BTreeSet::new();
    for (_, fl) in &feet {
        if let Some(&wi) = work_index.get(&fl.skeleton) {
            let w = &work[wi];
            if let Ok(node) = constraints::resolve_bone(w, &fl.bone, fl.foot, "og.FootLock.foot") {
                explicit.insert((fl.skeleton, node));
            }
        }
    }
    for w in work.iter().filter(|w| w.stride.is_none()) {
        let e = w.entity.to_bits();
        let step_height = match &sh.environment {
            Some(env) => match env.walks(ctx, w.entity)? {
                Feet::Clips => continue,
                Feet::Held(step_height) => Some(step_height),
                Feet::Alone => None,
            },
            None => None,
        };
        let gait = w
            .graph
            .filter(|g| g.weight > 0.)
            .and_then(|g| sh.graphs.get(&g.asset))
            .is_some_and(|asset| asset.layers[0].states.iter().any(|s| s.gait));
        if !gait
            && (step_height.is_none() || explicit.range((e, 0)..=(e, u32::MAX)).next().is_some())
        {
            continue;
        }
        let nodes = *(sh.feet.entry((w.skeleton.asset, w.skeleton.skin)))
            .or_insert_with(|| constraints::humanoid_feet(&w.asset, w.skeleton.skin));
        for (node, side) in nodes.into_iter().flatten().zip(FEET) {
            if explicit.contains(&(e, node)) {
                continue;
            }
            let bone = Str64::new(&w.asset.nodes[node as usize].name)?;
            let mut fl = constraints::walking(e, bone, step_height.unwrap_or_default());
            own.extend(gait.then_some(e | side));
            fl.planted = sh.locks.get(&(e | side)).is_some_and(|l| l.down);
            feet.push((e | side, fl));
        }
    }
    for (key, mut fl) in feet {
        if fl.planted || fl.locked {
            stand.insert(key);
        }
        fl.planted = false;
        fl.locked = false;
        if let Some(&wi) = work_index.get(&fl.skeleton) {
            let w = &work[wi];
            let prev = sh.locks.get(&key).filter(|l| l.skeleton == fl.skeleton);
            if !w.posed {
                if let Some(&l) = prev {
                    locks.insert(key, l);
                }
                continue;
            }
            let mut prev = prev.copied().unwrap_or_default();
            if let Some(body) = prev.body {
                if let Some(m) = constraints::body_frame(ctx, &frames, body) {
                    prev.transform(m);
                } else {
                    prev = LockState::default();
                }
            }
            by_skel.entry(wi).or_default().push((key, fl, prev));
        } else {
            held.push((Entity::from_bits(key), fl));
        }
    }
    let mut preps: Vec<PreparedFootLock> = Vec::new();
    let (mut treads, mut prints) = (Vec::new(), Vec::new());
    for (wi, feet) in by_skel {
        let w = &mut work[wi];
        let turns = turn::plan(w, &sh, &feet);
        let mut max_drop = 0.0f32;
        let mut pelvis = NONE;
        for (i, (key, fl, prev)) in feet.into_iter().enumerate() {
            let own = own.contains(&key);
            let foot = constraints::resolve_bone(w, &fl.bone, fl.foot, "og.FootLock.foot")?;
            let leg = ik::chain(&w.asset, foot, 2);
            let p = if let Some(leg) = leg.filter(|_| own) {
                let leg = [leg[0], leg[1], leg[2]];
                plant::prepare(ctx, &sh, w, key, fl, prev, foot, leg, &mut scratch)?
            } else {
                prepare_foot_lock(
                    ctx,
                    &frames,
                    &sh,
                    w,
                    key,
                    fl,
                    prev,
                    turns.get(i).copied().flatten(),
                    &mut scratch,
                )?
            };
            if p.fl.weight > 0. {
                let down = p.key != lock_entity(p.key) && (p.fl.planted || p.fl.locked);
                locks.insert(p.key, LockState { down, ..p.state });
            }
            if p.pelvis_drop > max_drop && p.pelvis != NONE {
                max_drop = p.pelvis_drop;
                pelvis = p.pelvis;
            }
            preps.push(p);
        }
        apply_pelvis_drop(w, pelvis, max_drop, &mut scratch);
        for (foot_no, p) in preps.drain(..).enumerate() {
            // Hips lowered for one foot leave the other where it stands.
            if p.moved || max_drop > 0. {
                apply_foot_lock(w, &p, &limits, &mut scratch);
            }
            if let Some(local) = p.local_sole {
                let down = p.fl.planted || p.fl.locked;
                if down && !stand.contains(&p.key) {
                    let (frame, foot) = (w.world_matrix(), gait::model(w, p.foot));
                    let sole = |s| frame.transform_point3(foot.transform_point(s));
                    let [heel, ball] = local.map(sole);
                    prints.push(Footprint {
                        walker: w.entity,
                        foot: foot_no as u32 + 1,
                        point: (heel + ball) * 0.5,
                        ahead: ball - heel,
                    });
                }
                treads.push(w.entity);
                w.output.soles.push((p.key, p.foot, local));
            }
            if p.key == lock_entity(p.key) {
                held.push((Entity::from_bits(p.key), p.fl));
            }
        }
    }

    treads.dedup();
    if let Some(env) = &sh.environment
        && !treads.is_empty()
    {
        env.tell_prints(ctx, &treads, &prints)?;
    }

    // IK, after every skeleton's clips and graph, in chain query order.
    let mut solved: Vec<(Entity, IkChain)> = Vec::with_capacity(chains.len());
    for &c in &chains {
        let mut chain: IkChain = ctx.get(c)?;
        if let Some(&target) = reaches.get(&c.to_bits()) {
            chain.target = target;
            chain.space = IK_WORLD;
        }
        let wi = work_index.get(&chain.skeleton).copied();
        if wi.is_some_and(|wi| !work[wi].posed) {
            continue;
        }
        chain.reached = false;
        chain.error = 0.0;
        if let Some(wi) = wi {
            solve(&mut work[wi], &mut chain, &sh, &mut scratch)?;
        }
        solved.push((c, chain));
    }
    // Look-at constraints, after IK, in query order.
    let mut aimed: Vec<(Entity, LookAt)> = Vec::with_capacity(looks.len());
    for &l in &looks {
        let mut look: LookAt = ctx.get(l)?;
        let wi = work_index.get(&look.skeleton).copied();
        if wi.is_some_and(|wi| !work[wi].posed) {
            continue;
        }
        look.clamped = false;
        if let Some(wi) = wi {
            if look.eyes {
                // Both eyes shift together. Perturb the local sight line rather
                // than the target so fixation jitter is independent of distance.
                let t = ctx.time().elapsed() as f32 + (look.skeleton % 101) as f32;
                let shift = |f| (og_core::math::sin(t * f) * 6.0).clamp(-1.0, 1.0);
                let mut eye = LookAt {
                    bones: 1,
                    max_yaw: look.max_yaw.min(0.55),
                    max_pitch: look.max_pitch.min(0.35),
                    axis: look.axis
                        + look.up_axis.cross(look.axis) * (0.009 * shift(5.1))
                        + look.up_axis * (0.005 * shift(3.7)),
                    ..look
                };
                for name in ["leftEye", "rightEye"] {
                    if work[wi].asset.node(name).is_some() {
                        eye.bone = Str64::new(name)?;
                        aim(&mut work[wi], &mut eye, &sh, &mut scratch)?;
                        look.clamped |= eye.clamped;
                    }
                }
            } else {
                aim(&mut work[wi], &mut look, &sh, &mut scratch)?;
            }
        }
        aimed.push((l, look));
    }
    // Twist bones, after the solvers that turn their segments.
    for w in work.iter_mut().filter(|w| w.posed) {
        distribute_twist(&sh, w)?;
    }
    scratch.invalidate_fk();
    // Spring colliders, in query order, with the node each rides on.
    let mut colliders: Vec<(u32, SpringCollider)> = Vec::with_capacity(spring_colliders.len());
    for &c in &spring_colliders {
        let col: SpringCollider = ctx.get(c)?;
        if let Some(&wi) = work_index.get(&col.skeleton) {
            colliders.push((joint(&work[wi], col.joint, "og.SpringCollider.joint")?, col));
        }
    }
    // Spring bones, last (they follow the final pose of their parents), in
    // query order.
    let mut springs: IdMap<u64, SpringState> = IdMap::new();
    let mut swung: Vec<(Entity, SpringBone)> = Vec::with_capacity(spring_bones.len());
    for &s in &spring_bones {
        let mut sb: SpringBone = ctx.get(s)?;
        let wi = work_index.get(&sb.skeleton).copied();
        let prev = sh
            .springs
            .get(&s.to_bits())
            .filter(|p| p.skeleton == sb.skeleton && p.space == sb.space);
        if wi.is_some_and(|wi| !work[wi].posed) {
            // Held with the pose: the tails and the component as they are.
            if let Some(p) = prev {
                springs.insert(s.to_bits(), p.clone());
            }
            continue;
        }
        sb.lag = 0.0;
        if let Some(wi) = wi {
            let w = &mut work[wi];
            let dt = w.step;
            springs.insert(
                s.to_bits(),
                spring(
                    w,
                    &mut sb,
                    prev,
                    &colliders,
                    &limits,
                    sh.environment.as_deref(),
                    dt,
                    &mut scratch,
                )?,
            );
        }
        swung.push((s, sb));
    }

    // The joint palettes, in lanes; then everything is written back in
    // entity order.
    og_lanes::for_each_mut(og_lanes::Site::Anim, &mut work, GRAIN, |w| {
        if w.posed {
            let Work {
                asset,
                pose,
                output,
                skeleton,
                ..
            } = w;
            asset.apply_node_constraints(&mut pose.nodes);
            asset.model_matrices_into(&pose.nodes, &mut output.nodes);
            asset.palette_from_model(skeleton.skin, &output.nodes, &mut output.palette);
        }
    });
    let mut owners = BTreeMap::new();
    for w in &mut work {
        w.state.drivers.clear();
    }
    for e in entities(ctx, 15)? {
        let d: PoseMorph = ctx.get(e)?;
        if d.disabled {
            continue;
        }
        let Some(&i) = work_index.get(&d.skeleton) else {
            continue;
        };
        let w = &mut work[i];
        let driver = MorphDriver::bind(&d, &w.asset)?;
        if let Some(first) = owners.insert((d.skeleton, d.mesh, d.target), e.to_bits()) {
            return Err(invalid(format!(
                "og.PoseMorph entities {first} and {} both drive skeleton {} mesh {} target {}",
                e.to_bits(),
                d.skeleton,
                d.mesh,
                d.target
            )));
        }
        w.state.drivers.push(driver);
    }
    let mut states = IdMap::new();
    let mut outputs = IdMap::new();
    let every = |w: &Work| w.skeleton.update_every.max(1);
    for mut w in work {
        let key = w.entity.to_bits();
        if w.posed {
            w.output.stepped = w.player.as_ref().is_some_and(|p| {
                let fps = if p.step_fps > 0.0 {
                    p.step_fps
                } else {
                    step_default
                };
                p.clip != 0 && fps > 0.0 && p.weight >= 1.0
            });
            w.state.held = 0;
            w.state.skipped = 0.0;
        } else {
            // [`gather`] poses a skeleton without a last output.
            if let Some(last) = sh.outputs.get(&key) {
                w.output.copy_from(last);
            }
            w.state.held = w.state.held.saturating_add(1);
            w.state.skipped += w.dt;
        }
        w.output.cut = w.posed
            && (std::mem::take(&mut w.state.player.cut) | std::mem::take(&mut w.state.graph.cut));
        w.output.every = every(&w);
        w.output.held = w.state.held;
        w.skeleton.joint_count = w.output.palette.len() as u32;
        if w.skeleton != w.orig_skeleton {
            ctx.set(w.entity, w.skeleton)?;
        }
        if let Some(p) = w.player
            && Some(p) != w.orig_player
        {
            ctx.set(w.entity, p)?;
        }
        if let Some(g) = w.graph
            && Some(g) != w.orig_graph
        {
            ctx.set(w.entity, g)?;
        }
        if let Some(b) = w.blend
            && Some(b) != w.orig_blend
        {
            ctx.set(w.entity, b)?;
        }
        if let Some(t) = w.transform
            && Some(t) != w.orig_transform
        {
            ctx.set(w.entity, t)?;
        }
        if w.posed {
            w.state.pose = w.pose.nodes;
            w.state.weights = w.pose.weights;
            w.state.visible = w.pose.visible;
            w.output.skin = w.state.skin;
            w.output.mesh = w.state.mesh;
            w.output.weights = w.state.weights;
            w.asset.drawn_into(&w.state.visible, &mut w.output.drawn);
        }
        morph::evaluate(
            &w.asset,
            &w.state.drivers,
            &w.state.pose,
            &mut w.output.driven,
        );
        outputs.insert(key, w.output);
        states.insert(key, w.state);
    }
    for (c, chain) in solved {
        ctx.set(c, chain)?;
    }
    for (l, look) in aimed {
        ctx.set(l, look)?;
    }
    for (f, fl) in held {
        ctx.set(f, fl)?;
    }
    for (h, hang) in hung {
        ctx.set(h, hang)?;
    }
    for (g, gait) in stepped {
        ctx.set(g, gait)?;
    }
    for (l, leg) in stood {
        ctx.set(l, leg)?;
    }
    for (e, s) in beaten {
        ctx.set(e, s)?;
    }
    for (s, sb) in swung {
        ctx.set(s, sb)?;
    }
    for (e, f) in fired {
        ctx.send(AnimationEvent {
            entity: e.to_bits(),
            clip: f.clip,
            name: Str64::new(&f.name)?,
            time: f.time,
            weight: f.weight,
            state: f.state,
            layer: f.layer,
            dominant: f.dominant,
        })?;
    }
    sh.spare_states = std::mem::replace(&mut sh.states, states);
    sh.spare_outputs = std::mem::replace(&mut sh.outputs, outputs);
    sh.spare_scratches = spare_scratches;
    sh.locks = locks;
    sh.springs = springs;
    sh.steps = steps;
    sh.serial += 1;
    Ok(())
}
