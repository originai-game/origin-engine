//! What is read at a place in the world. The wind ([`wind`]) and the
//! ground ([`ground`]: the height field the terrain draws and what grows
//! on it reads), what covers the ground as the terrain reads it
//! ([`cover_field`]: the picture the cover system writes), and what every
//! camera-centred map shares: where its
//! window sits in the world ([`window`]: the wind field, the grass
//! trample, the sea's foam, wakes and caustics, the weather's shelter)
//! and which ticks a frame steps it through ([`catch_up`]: the wind
//! field, the trample, the visual bodies and fluids). The scene's
//! colliders as a compute kernel reads them ([`scene_colliders`]) are
//! shared by every GPU visual simulation: particles, debris, visual
//! bodies and fluids. A fluid itself ([`fluid`]) is described here by what
//! pours it and read here by the water it falls into. Two maps keep a
//! schedule of their own because their steps are not the world's ticks:
//! the water's foam field steps the tick's time at fixed steps and holds
//! on a step back (`systems/water/foam/schedule.rs`), and its disturbance
//! steps the ticks the world recorded cuts for
//! (`systems/water/disturbance.rs`).
//!
//! A map of this kind is presentation state: stepped once per tick on the
//! GPU, never read by the tick and never read back. Its window is snapped
//! to whole cells of the absolute world, so its texels stay on fixed
//! world points while the camera and the scene's origin move, and a step
//! that follows a move shifts the map by whole cells.

pub(crate) mod catch_up;
pub(crate) mod cover_field;
pub(crate) mod cover_ground;
pub(crate) mod fluid;
pub(crate) mod ground;
pub(crate) mod scene_colliders;
pub mod trample;
pub(crate) mod wind;
pub mod wind_field;
pub(crate) mod window;

pub use catch_up::MAX_CATCH_UP;
