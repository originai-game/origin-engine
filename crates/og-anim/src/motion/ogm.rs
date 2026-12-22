//! og-motion-train's rig-generic files and the runtime that plays them: any
//! skeleton family (the SOMA humanoid, the Quaternius quadrupeds, ...) with
//! its own joints, feet and styles, as og-motion-train's `ogm/rig.py`
//! describes it.
//!
//! Three safetensors formats share one contract. The metadata entry
//! `config` is JSON with `format`, `rig` (`Rig::runtime_config()`: the
//! joints, the feature feet, the contact joints, the legs FootLock solves,
//! the style channels) and `family`; every file carries the skeleton
//! (`skeleton.parents` I32 `[J]` with -1 at the root, `skeleton.offsets`
//! `[J,3]`, `skeleton.rotations` `[J,3,3]` parent-local rest rotations).
//! Right handed, Y up, +Z forward, metres. Other metadata is allowed.
//!
//! | Format | What it adds | Module |
//! |---|---|---|
//! | `og-rig/1` | nothing: a skeleton family alone | [`file`] |
//! | `og-motion-clip/1` | `name`, `fps`, `category`; `motion.root` `[T,3]` world metres, `motion.local` `[T,J,4]` absolute local xyzw quaternions (the root's in the world), `motion.contacts` `[T,C]`, `motion.styles` `[T,S]` | [`file`] |
//! | `og-lmm/1` | a Learned Motion Matching model stepped at 30 Hz | [`lmm`] |
//!
//! [`embodied`] reads `og-embodied/2`, a physics policy of another layout
//! (metadata `format` and `family`, no `config`), and runs it on the CPU.
//!
//! [`retarget`] draws any of them on a character's own skeleton by its bone
//! names, and puts a clip on another family skeleton by its joint names;
//! [`compose`] layers clips over part of the body, carries a change of
//! source through without a jump and fits the feet to the ground. The
//! specification of [`lmm`] is og-motion-train's `ogm/lmm_reference.py` (pure NumPy); `examples/ogm_case.rs` checks it
//! against cases that file wrote.

pub mod compose;
pub mod embodied;
pub mod file;
pub mod handoff;
pub mod live;
pub mod lmm;
pub mod onnx;
pub mod reference;
pub mod retarget;
pub mod skill;
pub mod track;

pub use compose::{Footing, Inertia, Mask, Pose};
pub use embodied::{Gait, Observation, Policy};
pub use file::{Clip, File, Leg, RigConfig, RigFile, Skeleton};
pub use handoff::Handoff;
pub use lmm::{Lmm, State, Step};
pub use onnx::Onnx;
pub use reference::Reference;
pub use retarget::Retarget;
pub use skill::Skill;
pub use track::Tracker;

/// A row-major 3×3 matrix, `m[row][col]` (the files' `[...,3,3]`).
pub type Mat3 = [[f32; 3]; 3];

/// The rate every og-motion-train file runs at.
pub const FPS: f32 = 30.0;
