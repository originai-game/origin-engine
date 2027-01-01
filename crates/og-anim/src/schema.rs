//! The reflected types animation reads and writes. Their doc comments are
//! what the inspector, the probe, scene text and the TypeScript IDL show.
//!
//! Asset fields (`asset`, `clip`) are handles the host registered with
//! [`crate::AnimationSystem`]; 0 means none. Joint fields index the skin's
//! `joints` list (glTF `skin.joints`), so `0` is the skin's first joint.
//! BoneAttachment instead selects a skeleton node, including socket helpers.

// 3.1416 and 1.5708 are the IDL's angle bounds (og.LookAt, og.JointLimit), a
// hair above pi and pi/2 so the default ranges hold nothing; the derive
// writes them into generated code an item attribute does not reach.
#![allow(clippy::approx_constant)]

use og_core::glam::{Quat, Vec3};
use og_core::{Reflect, Str64};

/// `og.Transform`, og-ecs's: root motion moves it.
pub use og_ecs::transform::Transform;

/// `Skeleton.rootMotion`: the root joint animates in place (its horizontal
/// travel held at its rest place); the entity does not move.
pub const ROOT_MOTION_OFF: u32 = 0;
/// `Skeleton.rootMotion`: the root's horizontal (xz) travel and yaw move the entity's Transform.
pub const ROOT_MOTION_PLANAR: u32 = 1;
/// `Skeleton.rootMotion`: the root's whole translation and rotation move the entity's Transform.
pub const ROOT_MOTION_FULL: u32 = 2;
/// `rootMotionMode`: extracted motion goes to the CharacterController.
pub const ROOT_MOTION_CONTROLLER: u32 = 1;
/// `rootMotionMode`: extracted motion is only written to `rootDelta`.
pub const ROOT_MOTION_REPORT: u32 = 2;

/// A posed skeleton: the entity is drawn skinned by the joint palette the
/// animation system writes each tick. The pose itself (every node's local
/// transform) is world state kept by the `og.anim` state block.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Skeleton")]
pub struct Skeleton {
    /// The skeleton asset (the rig of a loaded glTF); 0 is none.
    pub asset: u64,
    /// Which of the asset's skins the joint palette is for (glTF skin index).
    #[reflect(min = 0)]
    pub skin: u32,
    /// Root motion extraction: off (the root's xz travel is held in place and the entity stays), planar (xz travel and yaw move the Transform) or full.
    #[reflect(name = "rootMotion", variants = ["off", "planar", "full"])]
    pub root_motion: u32,
    /// Transform writes motion directly; controller hands it to the character sweep; report only writes `rootDelta` and `rootYawDelta`.
    #[reflect(name = "rootMotionMode", variants = ["transform", "controller", "report"])]
    pub root_motion_mode: u32,
    /// Written: this tick's extracted world-space displacement.
    #[reflect(name = "rootDelta")]
    pub root_delta: Vec3,
    /// Written: this tick's extracted yaw in radians.
    #[reflect(name = "rootYawDelta", unit = "rad")]
    pub root_yaw_delta: f32,
    /// The joint whose motion is extracted (an index into the skin's joints; 0 is its first joint, usually the hips).
    #[reflect(name = "rootJoint", min = 0)]
    pub root_joint: u32,
    /// Written: the number of joints in the palette (0 until the first tick).
    #[reflect(name = "jointCount")]
    pub joint_count: u32,
    /// Poses the skeleton every this many ticks (1: every tick; 0 counts
    /// as 1). Between those ticks clip times, markers and root motion still
    /// advance every tick and an og.Hang still places the Transform, while
    /// the pose, palette, blendshape weights, IK, look-at, foot lock and
    /// spring bone results hold what the last posed tick left; spring
    /// bones and foot-lock releases then step by the time since it. Which
    /// ticks pose is fixed by the tick and the entity, spread across the
    /// period, and a new skeleton, skin or blendshape mesh poses at once.
    #[reflect(name = "updateEvery", min = 1, default = 1)]
    pub update_every: u32,
}

impl Default for Skeleton {
    fn default() -> Self {
        Skeleton {
            asset: 0,
            skin: 0,
            root_motion: 0,
            root_motion_mode: 0,
            root_delta: Vec3::ZERO,
            root_yaw_delta: 0.0,
            root_joint: 0,
            joint_count: 0,
            update_every: 1,
        }
    }
}

/// Selects the posed node frame between og.Parent and og.Transform.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.BoneAttachment")]
pub struct BoneAttachment {
    /// A node index in Animation.nodes (used when `bone` is empty). Non-joint
    /// glTF socket helpers can be selected too.
    #[reflect(min = 0)]
    pub node: u32,
    /// Unified bone/node name in Animation.nodes (takes precedence over `node`
    /// when non-empty).
    pub bone: Str64,
    /// Whether to inherit the bone's scale; defaults to false (orthonormalizes
    /// the bone basis to strip Mixamo/FBX 0.01 cm rig scale).
    #[reflect(name = "inheritScale")]
    pub inherit_scale: bool,
    /// On a person's hand: how far its fingers close on this, from where the
    /// clip has them (0) until they meet it (1).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub grip: f32,
}

impl Default for BoneAttachment {
    fn default() -> Self {
        BoneAttachment {
            node: 0,
            bone: Str64::default(),
            inherit_scale: false,
            grip: 1.0,
        }
    }
}

/// Plays one clip on a skeleton. Alone it poses the skeleton from its rest
/// pose; with an `og.AnimationGraph` it plays over the graph's result with
/// `weight`. Changing `clip` cross-fades from the previous one over `fade`.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.AnimationPlayer")]
pub struct AnimationPlayer {
    /// The clip asset; 0 plays nothing.
    pub clip: u64,
    /// The playback position in seconds; written every tick, set it to seek.
    #[reflect(unit = "s", min = 0)]
    pub time: f32,
    /// Playback rate (1 = as authored, negative plays backwards).
    #[reflect(min = -10, max = 10, default = 1, tunable)]
    pub speed: f32,
    /// Wrap at the end of the clip; otherwise hold the last frame and set `finished`.
    #[reflect(name = "loop", default = 1)]
    pub looping: bool,
    /// How much of the pose this player decides (0 = none, 1 = all).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// Cross-fade duration in seconds when `clip` changes.
    #[reflect(unit = "s", min = 0, max = 10, default = 0.2, tunable)]
    pub fade: f32,
    /// Stepped playback: the pose is held for 1/stepFps seconds, sampled at
    /// the clip time floored to that step (stop motion "on twos" at 12);
    /// 0 samples every tick. Time, markers and root motion stay continuous.
    #[reflect(name = "stepFps", min = 0, max = 60, tunable)]
    pub step_fps: f32,
    /// Written: a non-looping clip reached its end.
    pub finished: bool,
}

impl Default for AnimationPlayer {
    fn default() -> Self {
        AnimationPlayer {
            clip: 0,
            time: 0.0,
            speed: 1.0,
            looping: true,
            weight: 1.0,
            fade: 0.2,
            step_fps: 0.0,
            finished: false,
        }
    }
}

impl AnimationPlayer {
    /// A looping player of `clip`.
    pub fn new(clip: u64) -> AnimationPlayer {
        AnimationPlayer {
            clip,
            ..AnimationPlayer::default()
        }
    }
}

/// The maximum number of graph parameters (`AnimationGraph.params` slots 0..32).
pub const MAX_GRAPH_PARAMS: usize = 32;

/// Runs a blend-tree asset (`file.animgraph`) on a skeleton: its
/// layers' state machines pick motions by the 32 named parameter slots in
/// `params` and one-shot `triggers` bitmask, mapped by the graph's `params`
/// list (set by name with `og.anim.setParams`).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.AnimationGraph")]
pub struct AnimationGraph {
    /// The graph asset; 0 is none.
    pub asset: u64,
    /// How much of the pose the graph decides over the rest pose.
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// A playback-rate multiplier for every layer.
    #[reflect(min = 0, max = 10, default = 1, tunable)]
    pub speed: f32,
    /// Up to 32 named parameter values in the graph's declared `params` order.
    pub params: og_core::List<f32, MAX_GRAPH_PARAMS>,
    /// Bitmask of pending one-shot trigger parameters (bit i = slot i);
    /// automatically consumed (cleared to 0) after each evaluation tick.
    pub triggers: u32,
    /// Written: the base layer's current state (its index in the graph file).
    pub state: u32,
    /// Written: seconds since the base layer entered `state`.
    #[reflect(name = "stateTime", unit = "s")]
    pub state_time: f32,
}

impl Default for AnimationGraph {
    fn default() -> Self {
        AnimationGraph {
            asset: 0,
            weight: 1.0,
            speed: 1.0,
            params: og_core::List::default(),
            triggers: 0,
            state: 0,
            state_time: 0.0,
        }
    }
}

impl AnimationGraph {
    /// A graph of `asset` with every parameter 0.
    pub fn new(asset: u64) -> AnimationGraph {
        AnimationGraph {
            asset,
            ..AnimationGraph::default()
        }
    }

    /// Returns all 32 parameter slots as a dense array, with any pending
    /// trigger bit (`triggers & (1 << i) != 0`) reading as `1.0`.
    pub fn params(&self) -> [f32; MAX_GRAPH_PARAMS] {
        let mut out = [0.0f32; MAX_GRAPH_PARAMS];
        let slice = self.params.as_slice();
        out[..slice.len()].copy_from_slice(slice);
        if self.triggers != 0 {
            for (i, slot) in out.iter_mut().enumerate() {
                if (self.triggers & (1u32 << i)) != 0 {
                    *slot = 1.0;
                }
            }
        }
        out
    }

    /// Reads raw parameter slot `slot` (without trigger overlay), or `0.0` if unset.
    pub fn param(&self, slot: usize) -> f32 {
        self.params.as_slice().get(slot).copied().unwrap_or(0.0)
    }

    /// Writes parameter `slot` (`0..MAX_GRAPH_PARAMS`), expanding the stored list
    /// as needed.
    pub fn set_param(&mut self, slot: usize, value: f32) {
        if slot >= MAX_GRAPH_PARAMS {
            return;
        }
        let mut buf = [0.0f32; MAX_GRAPH_PARAMS];
        let old = self.params.as_slice();
        let len = old.len().max(slot + 1);
        buf[..old.len()].copy_from_slice(old);
        buf[slot] = value;
        self.params = og_core::List::from_slice(&buf[..len]).unwrap_or_default();
    }

    /// Arms one-shot trigger at parameter `slot` (`0..MAX_GRAPH_PARAMS`).
    pub fn fire_trigger(&mut self, slot: usize) {
        if slot < MAX_GRAPH_PARAMS {
            self.triggers |= 1u32 << slot;
        }
    }

    /// Clears all pending trigger bits after a tick has evaluated transitions.
    pub fn clear_triggers(&mut self) {
        self.triggers = 0;
    }
}

/// The number of blendshape weights (`Blendshapes.w0` … `w7`, then
/// `influences`): og-render's `MAX_MORPH_TARGETS`.
pub const BLENDSHAPES: usize = 128;

/// The weights `Blendshapes` names one by one (`w0` … `w7`); the rest are
/// `influences`.
pub const NAMED_BLENDSHAPES: usize = 8;

/// One explicit post-constraint morph slot, independent of clip and component weights.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.PoseMorph")]
pub struct PoseMorph {
    pub skeleton: u64,
    pub mesh: u32,
    #[reflect(max = 127)]
    pub target: u32,
    pub joint: u32,
    pub bone: Str64,
    #[reflect(default = [1, 0, 0])]
    pub axis: Vec3,
    pub direction: Vec3,
    #[reflect(unit = "rad")]
    pub start: f32,
    #[reflect(unit = "rad", default = 1)]
    pub full: f32,
    pub disabled: bool,
}

/// Morph-target weights of the skeleton entity's mesh, in the order of the
/// glTF mesh's targets. With `source` clips the playing clips' weight
/// channels write them; with `component` game code does. The renderer reads
/// the result from the animation system's output every frame.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Blendshapes")]
pub struct Blendshapes {
    #[reflect(name = "autoBlink", default = 1)]
    pub auto_blink: bool,
    #[reflect(min = -1, max = 1)]
    pub emotion: f32,
    #[reflect(min = 0, max = 1)]
    pub speech: f32,
    /// Who decides the weights: component (game code writes w0…w7) or clips (the animation writes them).
    #[reflect(variants = ["component", "clips"])]
    pub source: u32,
    /// The glTF mesh index whose targets the weights drive (0 is the first mesh; -1 broadcasts to all morph meshes).
    #[reflect(min = -1)]
    pub mesh: i32,
    /// Weight of target 0.
    #[reflect(min = -1, max = 2, tunable)]
    pub w0: f32,
    /// Weight of target 1.
    #[reflect(min = -1, max = 2, tunable)]
    pub w1: f32,
    /// Weight of target 2.
    #[reflect(min = -1, max = 2, tunable)]
    pub w2: f32,
    /// Weight of target 3.
    #[reflect(min = -1, max = 2, tunable)]
    pub w3: f32,
    /// Weight of target 4.
    #[reflect(min = -1, max = 2, tunable)]
    pub w4: f32,
    /// Weight of target 5.
    #[reflect(min = -1, max = 2, tunable)]
    pub w5: f32,
    /// Weight of target 6.
    #[reflect(min = -1, max = 2, tunable)]
    pub w6: f32,
    /// Weight of target 7.
    #[reflect(min = -1, max = 2, tunable)]
    pub w7: f32,
    /// Weights of targets 8 to 127, as three.js morphTargetInfluences past
    /// the first eight (w0…w7): influences[k] drives target 8 + k; past the
    /// list's length 0.
    pub influences: og_core::List<f32, { BLENDSHAPES - NAMED_BLENDSHAPES }>,
}

impl Default for Blendshapes {
    fn default() -> Self {
        Blendshapes {
            auto_blink: true,
            emotion: 0.0,
            speech: 0.0,
            source: BLENDSHAPES_FROM_COMPONENT,
            mesh: 0,
            w0: 0.0,
            w1: 0.0,
            w2: 0.0,
            w3: 0.0,
            w4: 0.0,
            w5: 0.0,
            w6: 0.0,
            w7: 0.0,
            influences: Default::default(),
        }
    }
}

/// `Blendshapes.source`: game code writes the weights.
pub const BLENDSHAPES_FROM_COMPONENT: u32 = 0;
/// `Blendshapes.source`: the playing clips' weight channels write them.
pub const BLENDSHAPES_FROM_CLIPS: u32 = 1;

impl Blendshapes {
    pub fn weights(&self) -> [f32; BLENDSHAPES] {
        let mut w = [0.0; BLENDSHAPES];
        w[..NAMED_BLENDSHAPES].copy_from_slice(&[
            self.w0, self.w1, self.w2, self.w3, self.w4, self.w5, self.w6, self.w7,
        ]);
        let rest = self.influences.as_slice();
        w[NAMED_BLENDSHAPES..NAMED_BLENDSHAPES + rest.len()].copy_from_slice(rest);
        w
    }

    /// Sets every weight; `influences` holds up to the last non-zero one, so
    /// eight targets save as they did before it existed.
    pub fn set_weights(&mut self, w: [f32; BLENDSHAPES]) {
        let named: [f32; NAMED_BLENDSHAPES] = w[..NAMED_BLENDSHAPES].try_into().unwrap_or_default();
        [
            self.w0, self.w1, self.w2, self.w3, self.w4, self.w5, self.w6, self.w7,
        ] = named;
        let rest = &w[NAMED_BLENDSHAPES..];
        let len = rest.iter().rposition(|&x| x != 0.0).map_or(0, |i| i + 1);
        self.influences = og_core::List::from_slice(&rest[..len]).unwrap_or_default();
    }
}

/// `IkChain.solver`: analytic two-bone (thigh, shin, foot), bending towards `pole`.
pub const IK_TWO_BONE: u32 = 0;
/// `IkChain.solver`: FABRIK over `bones` bones.
pub const IK_FABRIK: u32 = 1;
/// `IkChain.space`: `target` and `pole` are in true world space (including all
/// `og.Parent` transforms, matching `FootLock`, `Hang` and `SpringBone`).
pub const IK_WORLD: u32 = 0;
/// `IkChain.space`: `target` and `pole` are in the skeleton's model space.
pub const IK_MODEL: u32 = 1;

/// An inverse-kinematics constraint on a skeleton, applied after its clips
/// and graph: the chain of `bones` bones ending at joint `tip` (or `bone`)
/// turns so the tip reaches `target`. Put it on its own entity (a skeleton can
/// have many chains); chains apply in query order.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.IkChain")]
pub struct IkChain {
    /// The entity with the og.Skeleton this chain bends.
    pub skeleton: u64,
    /// The end joint (an index into the skin's joints, used when `bone` is empty): the foot or the hand.
    #[reflect(min = 0)]
    pub tip: u32,
    /// Unified end bone/node name in Animation.nodes (takes precedence over `tip` when non-empty).
    pub bone: Str64,
    /// How many bones above the tip turn (two-bone always uses 2).
    #[reflect(min = 1, max = 32, default = 2)]
    pub bones: u32,
    /// twoBone (analytic, with a pole) or fabrik (iterative, any length).
    #[reflect(variants = ["twoBone", "fabrik"])]
    pub solver: u32,
    /// In model space, offset target and nonzero pole from this posed bone's position without inheriting its rotation or scale.
    #[reflect(name = "originBone")]
    pub origin_bone: Str64,
    /// Point the model-space frame's horizontal +X from its origin towards this bone.
    #[reflect(name = "axisBone")]
    pub axis_bone: Str64,
    /// Where the tip should be, in `space` (true world space for `world`, including all `og.Parent` transforms).
    #[reflect(unit = "m")]
    pub target: Vec3,
    /// A point the middle joint bends towards (two-bone); the zero vector keeps the animated bend.
    #[reflect(unit = "m")]
    pub pole: Vec3,
    /// What `target` and `pole` are relative to: world (true world space including all `og.Parent` transforms) or model.
    #[reflect(variants = ["world", "model"])]
    pub space: u32,
    /// How much of the solved rotation is applied (0 = the animated pose, 1 = fully solved).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// FABRIK iterations at most.
    #[reflect(min = 1, max = 64, default = 10)]
    pub iterations: u32,
    /// The tip distance (model units) at which the target counts as reached.
    #[reflect(min = 0, default = 0.001, unit = "m")]
    pub tolerance: f32,
    /// Written: the tip is within `tolerance` of the target after solving.
    pub reached: bool,
    /// Written: the tip's distance from the target after solving, in model units.
    #[reflect(unit = "m")]
    pub error: f32,
    /// Optional target orientation for the tip bone in `space`; zero quaternion leaves tip orientation unchanged.
    #[reflect(name = "targetQuaternion")]
    pub target_rotation: Quat,
    /// How much of `targetQuaternion` is blended onto the tip bone, multiplied by `weight` (0 = unused, 1 = full orientation match when `weight` is 1 too, as far as the tip's joint limit lets it turn). At `weight` 0 the tip does not turn.
    #[reflect(name = "rotationWeight", min = 0, max = 1, tunable)]
    pub rotation_weight: f32,
}

impl Default for IkChain {
    fn default() -> Self {
        IkChain {
            skeleton: 0,
            tip: 0,
            bone: Str64::default(),
            bones: 2,
            solver: IK_TWO_BONE,
            origin_bone: Str64::default(),
            axis_bone: Str64::default(),
            target: Vec3::ZERO,
            pole: Vec3::ZERO,
            space: IK_WORLD,
            weight: 1.0,
            iterations: 10,
            tolerance: 0.001,
            reached: false,
            error: 0.0,
            target_rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
            rotation_weight: 0.0,
        }
    }
}

/// An aim constraint on a skeleton, applied after its clips, graph and IK
/// chains: `joint` (or `bone`) turns so its `axis` points at `target`
/// (three.js Object3D.lookAt: +Z at the target, +Y towards `up`). Put it on
/// its own entity (a head, the eyes, a turret's barrel); constraints apply in
/// query order.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.LookAt")]
pub struct LookAt {
    pub eyes: bool,
    /// The entity with the og.Skeleton this constraint turns.
    pub skeleton: u64,
    /// The joint that aims (an index into the skin's joints, used when `bone` is empty): the head, an eye.
    #[reflect(min = 0)]
    pub joint: u32,
    /// Unified aiming bone/node name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: Str64,
    /// How many joints share the turn: `joint` and its parents (3 spreads a look over neck, chest and spine), each parent taking an even share and `joint` the rest.
    #[reflect(min = 1, max = 8, default = 1)]
    pub bones: u32,
    /// The point to look at, in `space`.
    #[reflect(unit = "m")]
    pub target: Vec3,
    /// What `target` and `up` are relative to: world (true world space including all `og.Parent` transforms) or model.
    #[reflect(variants = ["world", "model"])]
    pub space: u32,
    /// The joint's forward, in its own frame: the axis turned onto the target.
    #[reflect(default = [0, 0, 1])]
    pub axis: Vec3,
    /// The joint's up, in its own frame: yaw turns about it, pitch towards it, and it rolls towards `up`.
    #[reflect(name = "upAxis", default = [0, 1, 0])]
    pub up_axis: Vec3,
    /// The up hint, a direction in `space` the joint's `upAxis` leans to (three.js Object3D.up); the zero vector keeps the animated roll.
    #[reflect(default = [0, 1, 0])]
    pub up: Vec3,
    /// The largest turn about `upAxis`, left or right of the animated forward.
    #[reflect(
        name = "maxYaw",
        unit = "rad",
        min = 0,
        max = 3.1416,
        default = 3.1416,
        tunable
    )]
    pub max_yaw: f32,
    /// The largest turn towards or away from `upAxis`, from the animated forward.
    #[reflect(
        name = "maxPitch",
        unit = "rad",
        min = 0,
        max = 1.5708,
        default = 1.5708,
        tunable
    )]
    pub max_pitch: f32,
    /// How much of the turn is applied (0 = the animated pose, 1 = aimed).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// Written: the target lay outside maxYaw or maxPitch, so the joint aims at the nearest direction inside them.
    pub clamped: bool,
    /// Rear seam dead band in radians; zero disables hysteresis.
    #[reflect(name = "flipHysteresis", min = 0, unit = "rad", tunable)]
    pub flip_hysteresis: f32,
    /// Written: retained side of the rear seam (-1 or 1; zero uninitialised).
    #[reflect(name = "yawSide")]
    pub yaw_side: f32,
}

impl Default for LookAt {
    fn default() -> Self {
        LookAt {
            eyes: false,
            skeleton: 0,
            joint: 0,
            bone: Str64::default(),
            bones: 1,
            target: Vec3::ZERO,
            space: IK_WORLD,
            axis: og_core::facing::FORWARD,
            up_axis: Vec3::Y,
            up: Vec3::Y,
            max_yaw: 3.1416,
            max_pitch: 1.5708,
            weight: 1.0,
            clamped: false,
            flip_hysteresis: 0.0,
            yaw_side: 0.0,
        }
    }
}

/// How far a joint may turn from its rest rotation when og.anim's solvers
/// (og.IkChain, og.LookAt, og.FootLock) turn it: a swing of the `axis`
/// within a cone and a twist about it within a range. A hinge (a knee, an
/// elbow) is `axis` along the hinge, `swing` 0 and the bend range as
/// `twistMin`…`twistMax`. Put it on its own entity, one per joint; the
/// animated pose itself is never clamped.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.JointLimit")]
pub struct JointLimit {
    /// The entity with the og.Skeleton whose joint this limits.
    pub skeleton: u64,
    /// The limited joint (an index into the skin's joints).
    #[reflect(min = 0)]
    pub joint: u32,
    /// The twist axis in the joint's rest frame: along the bone for a ball joint, along the hinge for a hinge.
    #[reflect(default = [0, 1, 0])]
    pub axis: Vec3,
    /// The cone half-angle the axis may swing away from its rest direction (0 locks it: a hinge; pi is free).
    #[reflect(unit = "rad", min = 0, max = 3.1416, default = 3.1416, tunable)]
    pub swing: f32,
    /// The least twist about `axis` from rest (a hinge's bend one way).
    #[reflect(name = "twistMin", unit = "rad", min = -3.1416, max = 3.1416, default = -3.1416, tunable)]
    pub twist_min: f32,
    /// The most twist about `axis` from rest (a hinge's bend the other way).
    #[reflect(name = "twistMax", unit = "rad", min = -3.1416, max = 3.1416, default = 3.1416, tunable)]
    pub twist_max: f32,
}

impl Default for JointLimit {
    fn default() -> Self {
        JointLimit {
            skeleton: 0,
            joint: 0,
            axis: Vec3::Y,
            swing: 3.1416,
            twist_min: -3.1416,
            twist_max: 3.1416,
        }
    }
}

/// Foot locking: after root motion, hold a sole point under the ankle or
/// ball if it is within 5 mm of the clip's lowest sole height across blends
/// and travels at most 0.3 m/s relative to its support. With ground projection,
/// measure horizontal travel and reject lifts above 0.6 m/s. A turn can pivot around the
/// ball. On lift-off fade the correction over `release`. One entity per foot.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.FootLock")]
pub struct FootLock {
    /// The entity with the og.Skeleton whose foot this holds.
    pub skeleton: u64,
    /// The foot joint (an index into the skin's joints, used when `bone` is empty); the two bones above it are the leg that bends.
    #[reflect(min = 0)]
    pub foot: u32,
    /// Unified foot bone/node name in Animation.nodes (takes precedence over `foot` when non-empty).
    pub bone: Str64,
    /// How much of the lock is applied (0 = the animated foot, 1 = held).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// Seconds the foot takes to rejoin its animation once lifted (0: at once).
    #[reflect(unit = "s", min = 0, max = 2, default = 0.15, tunable)]
    pub release: f32,
    /// Farther than this from where the animation puts the foot, the lock lets go (a leg cannot stretch).
    #[reflect(name = "maxDistance", unit = "m", min = 0, default = 0.5, tunable)]
    pub max_distance: f32,
    /// Maximum support-relative sole drift during a clip's contact phase.
    #[reflect(name = "maxPlantSpeed", unit = "m/s", min = 0, default = 0.3, tunable)]
    pub max_plant_speed: f32,
    /// Ray reach above and below the animated foot; zero disables grounding.
    #[reflect(name = "groundReach", min = 0, unit = "m", default = 0.35, tunable)]
    pub ground_reach: f32,
    /// Maximum tread rise to check under the heel and toe. Zero uses the pivot alone.
    #[reflect(name = "stepHeight", min = 0, unit = "m", tunable)]
    pub step_height: f32,
    /// Maximum pelvis lowering to reach the ground; zero disables it.
    #[reflect(name = "pelvisDrop", min = 0, unit = "m", default = 0.12, tunable)]
    pub pelvis_drop: f32,
    /// Ankle-to-sole distance in metres. Zero uses the humanoid rig's rest height.
    #[reflect(name = "ankleHeight", min = 0, unit = "m", tunable)]
    pub ankle_height: f32,
    /// Always ground the foot onto terrain even when the clip does not report a plant.
    #[reflect(name = "alwaysGround")]
    pub always_ground: bool,
    /// Written: the playing clips plant the foot this tick.
    pub planted: bool,
    /// Written: the foot is held at its lock this tick.
    pub locked: bool,
}

impl Default for FootLock {
    fn default() -> Self {
        FootLock {
            skeleton: 0,
            foot: 0,
            bone: Str64::default(),
            weight: 1.0,
            release: 0.15,
            max_distance: 0.5,
            max_plant_speed: 0.3,
            ground_reach: 0.35,
            step_height: 0.0,
            pelvis_drop: 0.12,
            ankle_height: 0.0,
            always_ground: false,
            planted: false,
            locked: false,
        }
    }
}

/// A legged skeleton that steps as its entity moves: walk, trot and gallop
/// chosen by speed over leg length, feet planted on the ground and legs bent
/// down to them within their og.JointLimit. The game moves the entity. Its
/// legs are og.GaitLeg entities. Known limits: trotting up stairs a long leg
/// may pass a stair's edge up to 0.04 leg lengths inside it; and between the
/// ticks og.Skeleton.updateEvery poses, standing feet are carried along with
/// the entity.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Gait")]
pub struct Gait {
    /// Its head's bone name in Animation.nodes. Its neck then makes up for the trunk's pitch and nods with its stride, and the head goes along with less than half of that; empty, both are carried along with the trunk.
    pub head: Str64,
    /// How many bones above the head are its neck.
    #[reflect(max = 16)]
    pub neck: u32,
    /// How much of all this replaces the pose: a bird gives its legs up as it takes off and takes them back to land. From 0 it starts afresh.
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// Written: where in the cycle it is (0..1); 0 as the hindmost left foot lands.
    pub phase: f32,
    /// Written: the pattern its feet fall in, blended: 0 walk, 1 trot, 2 gallop.
    pub pattern: f32,
    /// Written: the share of a cycle each foot stands.
    pub stand: f32,
    /// Written: the entity's world velocity, settled over a tenth of a second.
    #[reflect(unit = "m/s", worldspace = "none")]
    pub velocity: Vec3,
    /// Written: how fast it turns about up.
    #[reflect(unit = "rad/s")]
    pub turn: f32,
    /// Written: the ground's slope ahead (rad), its height off the entity's origin (model units) and its slope to the left (rad).
    #[reflect(worldspace = "none")]
    pub lean: Vec3,
    /// Written: how far its body hangs below its rest height for its legs to reach, or, negative, above it for legs not to fold up (model units).
    pub sink: f32,
    /// Written: how fast that grows (model units a second).
    pub sinks: f32,
    /// Written: how fast its body comes to its height over the ground under it, beside going up and down with its slope (model units a second).
    pub climbs: f32,
    /// Written: where the entity was last posed.
    #[reflect(unit = "m", worldspace = "world")]
    pub place: Vec3,
    /// Written: the way it faced there.
    #[reflect(unit = "rad")]
    pub heading: f32,
    /// Written: it has been posed since it was placed.
    pub started: bool,
}

impl Default for Gait {
    fn default() -> Self {
        Gait {
            head: Str64::default(),
            neck: 0,
            weight: 1.0,
            phase: 0.0,
            pattern: 0.0,
            stand: 0.0,
            velocity: Vec3::ZERO,
            turn: 0.0,
            lean: Vec3::ZERO,
            sink: 0.0,
            sinks: 0.0,
            climbs: 0.0,
            place: Vec3::ZERO,
            heading: 0.0,
            started: false,
        }
    }
}

/// One leg of an og.Gait skeleton.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.GaitLeg")]
pub struct GaitLeg {
    /// The entity with the og.Skeleton and og.Gait it carries.
    pub skeleton: u64,
    /// The joint that stands (an index into the skin's joints, used when `bone` is empty).
    #[reflect(min = 0)]
    pub foot: u32,
    /// Its bone name in Animation.nodes (takes precedence over `foot` when non-empty).
    pub bone: Str64,
    /// How many bones above it turn.
    #[reflect(min = 2, max = 16, default = 2)]
    pub bones: u32,
    /// The lowest point under the standing bone at rest, in model space; zero is straight below its joint at height 0.
    #[reflect(unit = "m", worldspace = "none")]
    pub sole: Vec3,
    /// Written: it stands.
    pub planted: bool,
    /// Written: where it stands, or stood before this step.
    #[reflect(unit = "m", worldspace = "world")]
    pub at: Vec3,
    /// Written: how far through its step it is (0..1).
    pub swing: f32,
    /// Written: the way the body faced as it was put down.
    #[reflect(unit = "rad")]
    pub heading: f32,
    /// Written: how far the leg falls short of its foot's place.
    #[reflect(unit = "m")]
    pub error: f32,
}

impl Default for GaitLeg {
    fn default() -> Self {
        GaitLeg {
            skeleton: 0,
            foot: 0,
            bone: Str64::default(),
            bones: 2,
            sole: Vec3::ZERO,
            planted: false,
            at: Vec3::ZERO,
            swing: 0.0,
            heading: 0.0,
            error: 0.0,
        }
    }
}

/// Beats a chain of bones to and fro as its entity moves: a fish's spine, a
/// wing, a fin, a fluke. The game moves the entity; og.anim measures how fast
/// it goes, speeds up and turns, and beats as often as a tail or wing sweeping
/// so far has to at that speed (`strouhal`). No clip is played: it adds to the
/// pose. One entity per chain, several on one skeleton; chains that keep time
/// together name one of them as `leader`. After clips and og.Gait, before
/// og.FootLock and og.IkChain, within each joint's og.JointLimit.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Stroke")]
pub struct Stroke {
    /// The entity with the og.Skeleton whose joints this turns.
    pub skeleton: u64,
    /// The chain's last joint (an index into the skin's joints, used when `bone` is empty).
    #[reflect(min = 0)]
    pub joint: u32,
    /// Its bone name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: Str64,
    /// How many joints turn: that one and its parents (1 is the joint alone).
    #[reflect(min = 1, max = 64, default = 1)]
    pub bones: u32,
    /// Where what it moves ends, the edge of a tail fin or a wing's tip, in the last joint's frame; zero uses its child.
    #[reflect(name = "tailOffset", unit = "m")]
    pub tail_offset: Vec3,
    /// What the joints turn about, in the skeleton's model space at rest: up for a fish, across for a dolphin, along the body for a wing. A beat starts the way a positive turn about it goes.
    #[reflect(default = [0, 1, 0])]
    pub axis: Vec3,
    /// How far its last bone turns either way from rest in a full beat.
    #[reflect(unit = "rad", min = 0, default = 0.4, tunable)]
    pub swing: f32,
    /// The first bone's share of that; those between lie evenly between. Unused by one bone.
    #[reflect(min = 0, default = 0.2, tunable)]
    pub root: f32,
    /// How many waves lie along it, each bone turning later than the one before: 0 beats stiffly as an oar, 0.6 a trout, 1.5 an eel.
    #[reflect(tunable)]
    pub waves: f32,
    /// How far its end sweeps from side to side in a beat, times beats a second, over its speed: 0.2 to 0.4 in most that swim or fly. 0 beats at `idle` alone.
    #[reflect(min = 0, default = 0.3, tunable)]
    pub strouhal: f32,
    /// Beats a second at rest: a hovering bird, a fin that holds its place.
    #[reflect(unit = "hz", min = 0, tunable)]
    pub idle: f32,
    /// The most beats a second; 0 for no limit.
    #[reflect(unit = "hz", min = 0, tunable)]
    pub most: f32,
    /// The share of `swing` it beats with at rest, growing (or, above 1, shrinking) to all of it at `cruise`.
    #[reflect(min = 0, tunable)]
    pub quiet: f32,
    /// The speed from which it swings in full; 0 for one and a half of its own lengths a second.
    #[reflect(unit = "m/s", min = 0, tunable)]
    pub cruise: f32,
    /// It beats for the speed it will have so much later: harder as it speeds up, and it coasts as it slows down.
    #[reflect(unit = "s", min = 0, default = 0.3, tunable)]
    pub surge: f32,
    /// The most its end bends round into the curve the entity goes along; 0 stays straight.
    #[reflect(unit = "rad", min = 0, tunable)]
    pub steer: f32,
    /// A bend held all the time, shared evenly by its joints: a folded wing, a fin laid flat.
    #[reflect(unit = "rad", tunable)]
    pub bend: f32,
    /// A bend it takes on only as it swings back, most halfway: a wing drawn in on its way up.
    #[reflect(unit = "rad", tunable)]
    pub fold: f32,
    /// Another og.Stroke entity, itself without one, whose beat and effort this keeps; 0 beats on its own.
    pub leader: u64,
    /// How much of a beat it comes after its leader.
    #[reflect(tunable)]
    pub lag: f32,
    /// How fast the water or air itself goes by: a fish that holds its place in a stream beats against it.
    #[reflect(unit = "m/s")]
    pub flow: Vec3,
    /// A move in one tick that is a placement and not its speed; zero counts every move.
    #[reflect(name = "teleportDistance", unit = "m", min = 0)]
    pub teleport_distance: f32,
    /// How much of all this is added to the pose.
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// Where in its beat it is (0..1), written. Set it as you spawn it, or a school beats as one.
    pub phase: f32,
    /// Written: beats a second.
    #[reflect(unit = "hz")]
    pub rate: f32,
    /// Written: the share of `swing` it beats with.
    pub effort: f32,
    /// Written: the speed it beats for.
    #[reflect(unit = "m/s")]
    pub speed: f32,
    /// Written: the entity's world velocity, settled over a tenth of a second.
    #[reflect(unit = "m/s", worldspace = "none")]
    pub velocity: Vec3,
    /// Written: how fast the entity turns about `axis`.
    #[reflect(unit = "rad/s")]
    pub turn: f32,
    /// Written: where the entity was last posed.
    #[reflect(unit = "m", worldspace = "world")]
    pub place: Vec3,
    /// Written: how it was turned there.
    #[reflect(name = "lastQuaternion")]
    pub last_quaternion: Quat,
    /// Written: it has been posed since it was placed.
    pub started: bool,
}

impl Default for Stroke {
    fn default() -> Self {
        Stroke {
            skeleton: 0,
            joint: 0,
            bone: Str64::default(),
            bones: 1,
            tail_offset: Vec3::ZERO,
            axis: Vec3::Y,
            swing: 0.4,
            root: 0.2,
            waves: 0.0,
            strouhal: 0.3,
            idle: 0.0,
            most: 0.0,
            quiet: 0.0,
            cruise: 0.0,
            surge: 0.3,
            steer: 0.0,
            bend: 0.0,
            fold: 0.0,
            leader: 0,
            lag: 0.0,
            flow: Vec3::ZERO,
            teleport_distance: 0.0,
            weight: 1.0,
            phase: 0.0,
            rate: 0.0,
            effort: 0.0,
            speed: 0.0,
            velocity: Vec3::ZERO,
            turn: 0.0,
            place: Vec3::ZERO,
            last_quaternion: Quat::IDENTITY,
            started: false,
        }
    }
}

/// Turns a row of bones (a wing's flight feathers, a tail's, a fin's rays, a
/// bat's fingers) together with two others: the first keeps to `from` as it
/// was at rest, the last to `to`, and those between share the turn, so a row
/// spread at rest stacks as the wing folds. Each stays on its own parent.
/// After og.Stroke and before og.FootLock, og.IkChain and og.SpringBone.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Fan")]
pub struct Fan {
    /// The entity with the og.Skeleton whose joints this turns.
    pub skeleton: u64,
    /// The row's first joint (an index into the skin's joints, used when `bone` is empty).
    #[reflect(min = 0)]
    pub joint: u32,
    /// Its bone name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: Str64,
    /// How many: that one and those after it among the skin's joints.
    #[reflect(min = 1, max = 256, default = 1)]
    pub bones: u32,
    /// The bone the first keeps to; empty is the skin's first joint.
    pub from: Str64,
    /// The bone the last keeps to; empty is `from`.
    pub to: Str64,
    /// What `spread` turns about, in the skeleton's model space at rest.
    #[reflect(default = [0, 1, 0])]
    pub axis: Vec3,
    /// How much farther the last is turned than the first, half of it each way: a tail opened to land.
    #[reflect(unit = "rad", tunable)]
    pub spread: f32,
    /// How much of this replaces the pose.
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
}

impl Default for Fan {
    fn default() -> Self {
        Fan {
            skeleton: 0,
            joint: 0,
            bone: Str64::default(),
            bones: 1,
            from: Str64::default(),
            to: Str64::default(),
            axis: Vec3::Y,
            spread: 0.0,
            weight: 1.0,
        }
    }
}

/// Root-motion warping window: while `active` and playback time lies within
/// `[startTime, endTime]`, scales and steers extracted root motion toward
/// `target` (and optionally `targetQuaternion`).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.MotionWarp")]
pub struct MotionWarp {
    /// The entity with the og.Skeleton whose root motion is warped.
    pub skeleton: u64,
    /// Target world position to reach by `endTime`.
    #[reflect(unit = "m")]
    pub target: Vec3,
    /// Target world orientation (used when `warpRotation` is true).
    #[reflect(name = "targetQuaternion")]
    pub target_rotation: Quat,
    /// Clip/state playback time in seconds where warping begins.
    #[reflect(name = "startTime", unit = "s", min = 0)]
    pub start_time: f32,
    /// Clip/state playback time in seconds where warping finishes.
    #[reflect(name = "endTime", unit = "s", min = 0)]
    pub end_time: f32,
    /// Whether this warp window is currently active.
    pub active: bool,
    /// Whether to also warp yaw rotation toward `targetQuaternion`.
    #[reflect(name = "warpRotation")]
    pub warp_rotation: bool,
    /// Blend weight of the warp (0 = unwarped, 1 = full warp).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
}

impl Default for MotionWarp {
    fn default() -> Self {
        MotionWarp {
            skeleton: 0,
            target: Vec3::ZERO,
            target_rotation: Quat::IDENTITY,
            start_time: 0.0,
            end_time: 0.0,
            active: false,
            warp_rotation: false,
            weight: 1.0,
        }
    }
}

/// A hang on a rope: the skeleton entity's og.Transform is placed so the
/// grip joint sits at `point` and the body lies along the rope from
/// `anchor` through `point`, by `lay`; then each of `limbs` (og.IkChain
/// entities) reaches for the rope `reach` metres from the grip. Applied
/// after root motion and before foot locks and IK chains. Put it on its
/// own entity; the rope's points (og.physics.ropePoints, a joint's anchor)
/// are the game's to copy in each tick.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Hang")]
pub struct Hang {
    /// The entity with the og.Skeleton that hangs (it needs an og.Transform).
    pub skeleton: u64,
    /// The gripping joint (an index into the skin's joints): the hand on the rope.
    #[reflect(min = 0)]
    pub grip: u32,
    /// Where the grip is held, in true world space (including all `og.Parent` transforms).
    #[reflect(unit = "m")]
    pub point: Vec3,
    /// Where the rope is tied, in true world space: the body lies along anchor to point.
    #[reflect(unit = "m")]
    pub anchor: Vec3,
    /// The way the body's front (+Z) turns, in true world space; the zero vector keeps the entity's.
    pub facing: Vec3,
    /// How far the body lies along the rope: 0 upright (+Y up), 1 its +Y along the rope.
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub lay: f32,
    /// How much of the hang is applied (0 = the entity's own Transform, 1 = hung).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// og.IkChain entities on the same skeleton whose targets the hang sets on the rope.
    pub limbs: og_core::List<u64, 4>,
    /// Per limb, its target's distance along the rope from the grip (towards the anchor above 0); past the list's length 0.
    pub reach: og_core::List<f32, 4>,
    /// Written: the hang placed the skeleton this tick.
    pub held: bool,
}

impl Default for Hang {
    fn default() -> Self {
        Hang {
            skeleton: 0,
            grip: 0,
            point: Vec3::ZERO,
            anchor: Vec3::ZERO,
            facing: Vec3::ZERO,
            lay: 1.0,
            weight: 1.0,
            limbs: og_core::List::default(),
            reach: og_core::List::default(),
            held: false,
        }
    }
}

/// `SpringBone.space`: the springs move in true world space (including all
/// `og.Parent` transforms), so the chain lags behind the entity's and its
/// parents' motion.
pub const SPRING_WORLD: u32 = 0;
/// `SpringBone.space`: the springs move in the skeleton's model space, so
/// only the animation moves them (a teleport or a vehicle's motion does not).
pub const SPRING_MODEL: u32 = 1;

/// A spring (jiggle) bone chain (three-vrm's VRMSpringBone): `joint` and
/// its `bones` − 1 parents swing after their parents' motion. Each joint's
/// tail (the next joint of the chain, the last joint's first child, or, for
/// a joint without one, its parent bone continued at the same length) is a
/// point mass pulled towards where the animated pose puts it by a damped
/// spring, under `gravity`, held at the bone's length; the joint turns to
/// point at it. Applied after og.IkChain and og.LookAt, top joint first.
/// Put it on its own entity (a tail, an ear, a strand of hair, a single
/// jiggling node); chains apply in query order. The tails' positions and
/// velocities are world state (the `og.anim` state block).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.SpringBone")]
pub struct SpringBone {
    /// The entity with the og.Skeleton whose joints this swings.
    pub skeleton: u64,
    /// The chain's last joint (an index into the skin's joints, used when `bone` is empty): the tip of a tail, an ear.
    #[reflect(min = 0)]
    pub joint: u32,
    /// Unified chain-tip bone/node name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: Str64,
    /// How many joints swing: `joint` and its parents (1 is the joint alone).
    #[reflect(min = 1, max = 16, default = 1)]
    pub bones: u32,
    /// Restoring acceleration per metre of displacement; zero disables it.
    #[reflect(min = 0, tunable)]
    pub stiffness: f32,
    /// Linear velocity decay per second, independent of stiffness.
    #[reflect(min = 0, tunable)]
    pub drag: f32,
    /// Explicit last joint tail in its local frame; zero uses its child.
    #[reflect(name = "tailOffset", unit = "m")]
    pub tail_offset: Vec3,
    /// Root displacement that resets the chain; zero disables teleport detection.
    #[reflect(name = "teleportDistance", min = 0, unit = "m")]
    pub teleport_distance: f32,
    /// Maximum tail velocity; zero disables the cap.
    #[reflect(name = "maxSpeed", min = 0, unit = "m/s", tunable)]
    pub max_speed: f32,
    /// Coupling to the world's wind velocity; zero disables wind.
    #[reflect(min = 0, tunable)]
    pub wind: f32,
    /// An acceleration on every tail, in `space` (three-vrm's gravityDir times gravityPower): (0, -9.8, 0) makes a chain droop.
    #[reflect(unit = "m/s2")]
    pub gravity: Vec3,
    /// Where the tails move: world (true world space including all `og.Parent` transforms) or model (only the animation moves it).
    #[reflect(variants = ["world", "model"])]
    pub space: u32,
    /// How much of the swing is applied (0 = the animated pose, 1 = the spring's).
    #[reflect(min = 0, max = 1, default = 1, tunable)]
    pub weight: f32,
    /// The tails' radius against og.SpringCollider (three-vrm's hitRadius): a tail stays this far outside every collider it meets (0: a point).
    #[reflect(unit = "m", min = 0, tunable)]
    pub radius: f32,
    /// The og.SpringCollider layers the tails are pushed out of, as bits: a collider on the same skeleton counts when its `layers` meet these.
    #[reflect(default = 4294967295)]
    pub colliders: u32,
    /// World collider layers to test against each bone segment; zero disables world collision.
    #[reflect(name = "worldColliders")]
    pub world_colliders: u32,
    /// Written: the farthest a tail is from its animated place this tick.
    #[reflect(unit = "m")]
    pub lag: f32,
}

impl Default for SpringBone {
    fn default() -> Self {
        SpringBone {
            skeleton: 0,
            joint: 0,
            bone: Str64::default(),
            bones: 1,
            stiffness: 0.0,
            drag: 0.0,
            tail_offset: Vec3::ZERO,
            teleport_distance: 0.0,
            max_speed: 0.0,
            wind: 0.0,
            gravity: Vec3::ZERO,
            space: SPRING_WORLD,
            weight: 1.0,
            radius: 0.0,
            colliders: u32::MAX,
            world_colliders: 0,
            lag: 0.0,
        }
    }
}

/// `SpringCollider.shape`: a ball of `radius` about `offset`.
pub const SPRING_SPHERE: u32 = 0;
/// `SpringCollider.shape`: a capsule of `radius` about the segment from
/// `offset` to `tail`.
pub const SPRING_CAPSULE: u32 = 1;
/// A plane through offset, with tail as its local normal.
pub const SPRING_PLANE: u32 = 2;

/// A collider spring bones are kept out of (three-vrm's
/// VRMSpringBoneCollider): a sphere or a capsule riding on a joint of a
/// skeleton (a head, a chest, an upper arm), so hair, ears and tails do not
/// swing through the body. Each tick, after a tail of an og.SpringBone of
/// the same skeleton has stepped and before its joint turns, the tail is
/// pushed out of every collider whose `layers` meet the spring's
/// `colliders` (in query order) by `radius` plus the spring's `radius`, and
/// put back at its bone's length. Put it on its own entity, one per shape;
/// colliders follow the pose at the moment a chain is swung, so a collider
/// on a joint an earlier chain swung follows that swing.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.SpringCollider")]
pub struct SpringCollider {
    /// The entity with the og.Skeleton whose spring bones this keeps out.
    pub skeleton: u64,
    /// The joint the collider rides on (an index into the skin's joints).
    #[reflect(min = 0)]
    pub joint: u32,
    /// A sphere about `offset`, or a capsule from `offset` to `tail`.
    #[reflect(variants = ["sphere", "capsule", "plane"])]
    pub shape: u32,
    /// The sphere's centre, or the capsule's first end, in the joint's frame.
    #[reflect(unit = "m")]
    pub offset: Vec3,
    /// The capsule's other end, in the joint's frame (a sphere ignores it).
    #[reflect(unit = "m")]
    pub tail: Vec3,
    /// The radius in the joint's local frame, scaled with the joint and skeleton.
    #[reflect(unit = "m", min = 0, default = 0.1, tunable)]
    pub radius: f32,
    /// The layers this collider is on, as bits (a spring bone's `colliders` picks them).
    #[reflect(default = 1)]
    pub layers: u32,
}

impl Default for SpringCollider {
    fn default() -> Self {
        SpringCollider {
            skeleton: 0,
            joint: 0,
            shape: SPRING_SPHERE,
            offset: Vec3::ZERO,
            tail: Vec3::ZERO,
            radius: 0.1,
            layers: 1,
        }
    }
}

/// A named marker of a clip that playback passed in the last tick (read in
/// the tick after it fired, like every event), with where it came from.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.AnimationEvent")]
pub struct AnimationEvent {
    /// The skeleton entity.
    pub entity: u64,
    /// The clip asset the marker belongs to.
    pub clip: u64,
    /// The marker's name.
    pub name: Str64,
    /// The marker's time in the clip, in seconds.
    #[reflect(unit = "s")]
    pub time: f32,
    /// The clip's blend weight when it fired (cross-fades and blends fire every contributing clip's markers).
    pub weight: f32,
    /// The graph state that played the clip, its index in its layer; 0 for an og.AnimationPlayer's clip.
    pub state: u32,
    /// The graph layer, in file order (0 the base); 0 for a player's clip.
    pub layer: u32,
    /// The clip weighed most of its layer this tick (a tie goes to the state faded to, then to the later clip of a blend).
    pub dominant: bool,
}
