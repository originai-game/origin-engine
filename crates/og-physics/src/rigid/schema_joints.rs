//! The reflected types of joints: og.Joint and the event of one breaking.

use og_core::Reflect;
use og_core::glam::Vec3;
use serde::{Deserialize, Serialize};

/// `Joint.kind`: the two bodies move as one.
pub const JOINT_FIXED: u32 = 0;
/// `Joint.kind`: a hinge about `axis` (2D: about z), with optional limits and a motor.
pub const JOINT_REVOLUTE: u32 = 1;
/// `Joint.kind`: a slider along `axis`, with optional limits and a motor.
pub const JOINT_PRISMATIC: u32 = 2;
/// `Joint.kind`: a damped spring pulling the anchors to `restLength` apart.
pub const JOINT_SPRING: u32 = 3;
/// `Joint.kind`: a rope: the anchors stay at most `length` apart, free inside it.
pub const JOINT_ROPE: u32 = 4;
/// `Joint.kind`: a ball and socket (3D; the 2D profile treats it as a hinge).
pub const JOINT_BALL: u32 = 5;
/// `Joint.kind`: a generic 6-DOF joint whose locked axes are `lockAxes`.
pub const JOINT_GENERIC: u32 = 6;

/// `Joint.motor`: no motor.
pub const MOTOR_NONE: u32 = 0;
/// `Joint.motor`: drive towards `motorTarget` speed (rad/s or m/s).
pub const MOTOR_VELOCITY: u32 = 1;
/// `Joint.motor`: spring towards `motorTarget` angle or position (a servo).
pub const MOTOR_POSITION: u32 = 2;

/// `Joint.motorModel`: stiffness/damping act as acceleration (mass-independent).
pub const MOTOR_MODEL_ACCELERATION: u32 = 0;
/// `Joint.motorModel`: stiffness/damping act as force/torque (N/m or N·m/rad).
pub const MOTOR_MODEL_FORCE: u32 = 1;

/// A joint between two bodies (or a body and a point of the world). The
/// component may sit on one of the bodies (`body` 0) or on an entity of its
/// own, so one body can have several joints. Anchors are in each body's
/// frame (rotated and moved with it, not scaled); without `other` the
/// second anchor is a world point. A joint whose bodies are not both
/// `og.RigidBody` entities does nothing until they are.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.Joint")]
pub struct Joint {
    /// fixed, revolute (a hinge), prismatic (a slider), spring, rope, ball or generic (6-DOF): the `JOINT_*` codes.
    #[reflect(
        variants = ["fixed", "revolute", "prismatic", "spring", "rope", "ball", "generic"],
        label = "Kind"
    )]
    pub kind: u32,
    /// The first body; 0 is this entity.
    pub body: u64,
    /// The second body; 0 joins the first one to the world at `otherAnchor`.
    pub other: u64,
    /// Where the joint sits on the first body, in its frame.
    #[reflect(unit = "m")]
    pub anchor: Vec3,
    /// Where it sits on the second body, in its frame (a world point without `other`).
    #[reflect(name = "otherAnchor", unit = "m")]
    pub other_anchor: Vec3,
    /// The hinge or slide axis in the first body's frame (a hinge in 2D turns about z).
    #[reflect(default = [1, 0, 0])]
    pub axis: Vec3,
    /// Whether `min`..`max` bound the hinge angle (rad) or the slide (m).
    pub limits: bool,
    /// The lower limit: radians for a hinge, metres for a slider.
    pub min: f32,
    /// The upper limit.
    pub max: f32,
    /// none, velocity (drive at motorTarget speed) or position (spring to motorTarget): the `MOTOR_*` codes.
    #[reflect(variants = ["none", "velocity", "position"])]
    pub motor: u32,
    /// The motor's target speed (rad/s, m/s) or angle or position (rad, m).
    #[reflect(name = "motorTarget", tunable)]
    pub motor_target: f32,
    /// A position motor's stiffness; a velocity motor's strength.
    #[reflect(name = "motorStiffness", min = 0, default = 50, tunable)]
    pub motor_stiffness: f32,
    /// A position motor's damping.
    #[reflect(name = "motorDamping", min = 0, default = 5, tunable)]
    pub motor_damping: f32,
    /// The most force (or torque) the motor applies; 0 is unbounded.
    #[reflect(name = "motorMaxForce", min = 0, tunable)]
    pub motor_max_force: f32,
    /// A spring's rest length.
    #[reflect(name = "restLength", min = 0, unit = "m", default = 1, tunable)]
    pub rest_length: f32,
    /// A spring's stiffness (N/m).
    #[reflect(min = 0, default = 40, tunable)]
    pub stiffness: f32,
    /// A spring's damping (N·s/m).
    #[reflect(min = 0, default = 2, tunable)]
    pub damping: f32,
    /// A rope's longest distance between the anchors.
    #[reflect(min = 0, unit = "m", default = 2, tunable)]
    pub length: f32,
    /// Whether the two bodies still collide with each other.
    pub collide: bool,
    /// Written: the hinge angle (rad) or the slide (m) after the step; the anchors' distance for springs and ropes.
    pub value: f32,
    /// The force (N) the joint holds before it breaks, from the solver's
    /// impulse over a step; 0 never breaks.
    #[reflect(name = "breakForce", min = 0, unit = "N", tunable)]
    pub break_force: f32,
    /// The torque (N·m) it holds before it breaks; 0 never breaks.
    #[reflect(name = "breakTorque", min = 0, unit = "N*m", tunable)]
    pub break_torque: f32,
    /// Written: true once the joint broke (og.JointBroken); a broken joint
    /// holds nothing. Write false to mend it, rebuilt where its bodies are.
    pub broken: bool,
    /// Locked axes for a `generic` joint, using the same `LOCK_*` bits as `og.RigidBody.lock`.
    #[reflect(name = "lockAxes", min = 0, max = 63)]
    pub lock_axes: u32,
    /// How motor stiffness and damping are interpreted: acceleration (mass-independent) or force.
    #[reflect(name = "motorModel", variants = ["acceleration", "force"])]
    pub motor_model: u32,
    /// Use reduced-coordinate multibody articulation solver when supported by the joined bodies.
    pub multibody: bool,
    /// The og.Joint entity this hinge or slider moves with; 0 moves by itself.
    pub follow: u64,
    /// This joint's radians or metres for each of `follow`'s.
    #[reflect(default = 1)]
    pub ratio: f32,
}

impl Default for Joint {
    fn default() -> Self {
        Joint {
            kind: JOINT_FIXED,
            body: 0,
            other: 0,
            anchor: Vec3::ZERO,
            other_anchor: Vec3::ZERO,
            axis: Vec3::X,
            limits: false,
            min: 0.0,
            max: 0.0,
            motor: MOTOR_NONE,
            motor_target: 0.0,
            motor_stiffness: 50.0,
            motor_damping: 5.0,
            motor_max_force: 0.0,
            rest_length: 1.0,
            stiffness: 40.0,
            damping: 2.0,
            length: 2.0,
            collide: false,
            value: 0.0,
            break_force: 0.0,
            break_torque: 0.0,
            broken: false,
            lock_axes: 0,
            motor_model: MOTOR_MODEL_ACCELERATION,
            multibody: false,
            follow: 0,
            ratio: 1.0,
        }
    }
}

impl Joint {
    /// A joint of `kind` from this entity's body to `other` (0: the world).
    pub fn new(kind: u32, other: u64) -> Joint {
        Joint {
            kind,
            other,
            ..Joint::default()
        }
    }
}

/// Limits and motors of a `generic` og.Joint's free axes, each its own, on the
/// joint's entity: the joint's own `limits` and `motor` then count for
/// nothing. The axes are the joint's: x along its `axis`, so with the default
/// one they are those the first body had when the joint was made. Vectors hold
/// one number for each axis; 2D reads x and y, and z of the angular ones. An
/// axis has a motor where its stiffness or damping is above 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(name = "og.JointAxes")]
pub struct JointAxes {
    /// The axes with limits, a sum of the `LOCK_*` bits.
    #[reflect(min = 0, max = 63)]
    pub limits: u32,
    /// The least each limited axis slides.
    #[reflect(unit = "m")]
    pub min: Vec3,
    /// The most each limited axis slides.
    #[reflect(unit = "m")]
    pub max: Vec3,
    /// The least each limited axis turns.
    #[reflect(name = "angularMin", unit = "rad")]
    pub angular_min: Vec3,
    /// The most each limited axis turns.
    #[reflect(name = "angularMax", unit = "rad")]
    pub angular_max: Vec3,
    /// Where each sliding motor's stiffness pulls to.
    #[reflect(unit = "m", tunable)]
    pub target: Vec3,
    /// The speed each sliding motor's damping holds.
    #[reflect(unit = "m/s", tunable)]
    pub velocity: Vec3,
    /// Each sliding motor's pull to `target` (`motorModel` of the joint says in what).
    #[reflect(min = 0, tunable)]
    pub stiffness: Vec3,
    /// Each sliding motor's pull to `velocity`.
    #[reflect(min = 0, tunable)]
    pub damping: Vec3,
    /// The most force each sliding motor applies; 0 is unbounded.
    #[reflect(name = "maxForce", min = 0, unit = "N", tunable)]
    pub max_force: Vec3,
    /// The angle each turning motor's stiffness pulls to.
    #[reflect(name = "angularTarget", unit = "rad", tunable)]
    pub angular_target: Vec3,
    /// The speed each turning motor's damping holds.
    #[reflect(name = "angularVelocity", unit = "rad/s", tunable)]
    pub angular_velocity: Vec3,
    /// Each turning motor's pull to `angularTarget`.
    #[reflect(name = "angularStiffness", min = 0, tunable)]
    pub angular_stiffness: Vec3,
    /// Each turning motor's pull to `angularVelocity`.
    #[reflect(name = "angularDamping", min = 0, tunable)]
    pub angular_damping: Vec3,
    /// The most torque each turning motor applies; 0 is unbounded.
    #[reflect(name = "maxTorque", min = 0, unit = "N*m", tunable)]
    pub max_torque: Vec3,
    /// Written: how far the first body's anchor stands along each axis.
    #[reflect(unit = "m")]
    pub position: Vec3,
    /// Written: how far the first body is turned about each axis.
    #[reflect(unit = "rad")]
    pub angle: Vec3,
}

/// A joint broke during the tick: the solver's force or torque on it passed
/// its breakForce or breakTorque. Sent in joint entity order; the joint's
/// `broken` is set.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.JointBroken")]
pub struct JointBroken {
    /// The og.Joint's entity.
    pub joint: u64,
    /// Its first body.
    pub body: u64,
    /// Its second body (0: the world).
    pub other: u64,
    /// The force it carried when it broke.
    #[reflect(unit = "N")]
    pub force: f32,
    /// The torque it carried when it broke.
    #[reflect(unit = "N*m")]
    pub torque: f32,
}
