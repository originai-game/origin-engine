//! Origin Engine animation: glTF skins and clips, a
//! blend-tree graph asset with layered state machines, root motion,
//! two-bone and FABRIK IK, look-at constraints, joint limits, foot locking,
//! spring bones and blendshapes, evaluated by one deterministic ECS system, `og.anim`.
//!
//! | item | what it is |
//! |---|---|
//! | [`install`] | registers the types, schedules `og.anim` and adds its state block; returns an [`AnimationSystem`] |
//! | [`Skeleton`], [`AnimationPlayer`], [`AnimationGraph`], [`Blendshapes`], [`IkChain`], [`LookAt`], [`JointLimit`], [`FootLock`], [`SpringBone`] | the components (`og.Skeleton`, …) |
//! | [`AnimationEvent`] | a clip marker passed in the last tick |
//! | [`Flipbook`], [`FlipbookEvent`], [`FlipbookSheet`], [`install_flipbook`] | sprite animation: sheets of frames, clips with fps, loop / ping-pong / once and frame events, played by `og.flipbook` |
//! | [`SkeletonAsset`], [`ClipAsset`], [`GraphAsset`] | the assets (the cook's `<model>#anim` blob, a checked TS `file.animgraph`) |
//! | [`Samples`], [`QuantizedKeys`] | a channel's frames in memory: f32, one constant sample, or the cooked quantised keys sampled where they lie (with [`unpack_quat`], [`dequantize`], [`nlerp4`], the decoding arithmetic the cook measures against) |
//! | [`HumanoidMap`], [`RigAsset`], [`retarget`] | humanoid bone maps (detected from Mixamo, VRM, Unity, Rigify, Unreal, Blender or SOMA names, or a checked TS rig declaration) and clips rewritten from one rig to another (rest correction, bone lengths, scaled root travel, foot IK) |
//! | [`Rig2dAsset`], [`Skeleton2D`], [`Skeleton2DEvent`], [`IkTarget2D`], [`install_skeleton2d`] | 2D skeletal animation: native bones, slots, attachments, constraints and clips, played by `og.skeleton2d` and drawn as triangles; authored through checked TS `file.rig2d` |
//! | [`track_move`], [`MoveProbe`], [`MoveTrack`], [`MoveFacts`] | a clip tracked at each 60 Hz tick: a held weapon's blade and edge, the other hand's grip, the feet, the root's travel, and the facts read off them (the speed peak and its window, turn per tick, foot slip, elbow flips) |
//! | [`cooked`] | the cooked assets: [`cooked::BundleAnim`] (the animation, flipbook and rig loaders of og-bundle's `Bundle`), [`cooked::CookedAnimation`] and the sample codec |
//! | [`AnimationSystem`] | asset registration, the final pose, the per-entity [`AnimOutput`] (joint palette, blendshape weights) and [`PaletteSink`], the renderer contract |
//!
//! **Determinism.** f32 with `+ - * /` and `sqrt` (no host trigonometry:
//! rotations blend by normalised lerp, yaw is a swing-twist split, angle
//! limits use og-core's bit-exact `atan2` and `sin_cos`), fixed
//! iteration orders (query order, then entity id), no clocks: the pose at a
//! tick is a function of the world, bit-identical on every host. Player
//! times, graph states, phases and cross-fades, and every entity's final
//! pose, live in the `og.anim` state block, so `snapshot`, `restore` and
//! `world_hash` cover them; a restored world continues exactly as the
//! uninterrupted run.

mod asset;
pub mod cooked;
mod flipbook;
mod graph;
mod graph2d;
#[cfg(test)]
mod graph_tests;
mod ik;
mod machine;
#[cfg(feature = "motion")]
pub mod motion;
mod move_solve;
mod move_track;
mod named_params;
mod node_constraints;
mod pose;
mod pose_shapes;
mod retarget;
mod rig2d;
mod samples;
mod schema;
mod scratch;
mod skeleton2d;
mod system;
mod visibility;
mod xform;

pub use asset::{
    ALL_MESHES, Channel, ChannelPath, ClipAsset, ClipEvent, FramePos, NONE, SkeletonAsset,
    SkeletonNode, Skin, bind,
};
pub use flipbook::{
    FLIPBOOK_SYSTEM, FlipClip, FlipMode, Flipbook, FlipbookEvent, FlipbookSheet, FlipbookSystem,
    SheetFilter, SheetFrame, install_flipbook,
};
pub use graph::{
    ClipBinding, Condition, ConditionInput, GraphAsset, GraphDefinition, GraphSource, Interrupt,
    Layer, LayerInput, LayerMode, MaskEntry, Motion, MotionInput, MotionNode, Op, PointInput,
    State, StateInput, ThresholdInput, Transition, TransitionInput,
};
pub use graph2d::SpriteGraph;
pub use ik::{
    IkResult, chain as ik_chain, fabrik, fabrik_with_scratch, look_at, look_at_with_scratch,
    two_bone, two_bone_with_scratch,
};
pub use move_solve::{Limb, MoveGoal, MoveMiss, MoveRig, MoveTwists, move_clip, solve_move_tick};
pub use move_track::{
    ArmFacts, FootFacts, MOVE_RATE, MoveFacts, MoveProbe, MoveTick, MoveTrack, STILL_PART,
    track_move,
};
pub use named_params::{
    BoneRef, ParamTable, ParamValue, apply_named_params, layer_state_name, orthonormalize_basis,
    resolve_param, state_name,
};
pub use pose::{Pose, sample, stepped};
pub use retarget::{
    FootPlants, HUMAN_BONE_COUNT, HUMAN_BONES, HumanoidMap, PLANT_HEIGHT, PreparedRetarget,
    RetargetOptions, Retargeted, RigAsset, SCHEMES, human_bone, mirror, mirror_name, mirror_pairs,
    mirror_with_foot_ik, retarget,
};
pub use rig2d::{
    Affine2, Armature2d, Attachment2d, AttachmentKind, Bone2d, BoneTimeline, BoundingBox2d, Clip2d,
    DeformTimeline, Ease, Ik2d, IkKey, IkTimeline, Influence, Key, MeshVertex2d, PathConstraint2d,
    PathRotate, PathSpacing, PathUnit, Pose2d, Rig2dAsset, RigSkin, RigVertex, Rotation, Skin2d,
    Slot2d, SlotTimeline, TransformConstraint2d, Turn, check_curve, sincos, turn_delta,
};
pub use samples::{QuantizedKeys, Samples, dequantize, nlerp4, normalize4, unpack_quat};
pub use schema::*;
pub use scratch::AnimScratch;
pub use skeleton2d::{
    IkTarget2D, SKELETON2D_SYSTEM, Skeleton2D, Skeleton2DEvent, Skeleton2dBox, Skeleton2dSystem,
    install_skeleton2d, skeleton_frame, skeleton_pose,
};
pub use system::{
    AnimOutput, AnimationEnvironment, AnimationSystem, DrivenMorph, FootContact, FootRig, Footfall,
    Footprint, GroundRay, JointPalette, MorphDriver, PaletteSink, SYSTEM_NAME, StepDefault,
    SurfaceHit, install, install_with,
};
pub use xform::{Trs, nlerp, rotation_arc, twist_y, unit};
