//! What a frame shows: the world extracted into the renderer's scene
//! ([`extract`], [`interpolate`], [`presentation`]), the looks, effects
//! and geometry a game declares as data, and game feel (time scale,
//! camera feel, tweens, tilemaps).

pub(crate) mod art;
pub(crate) mod atmosphere;
pub(crate) mod baked;
pub(crate) mod barrier;
pub(crate) mod camera_presentation;
pub(crate) mod display;
pub(crate) mod effect;
pub(crate) mod environment;
pub(crate) mod extract;
pub(crate) mod faces;
pub(crate) mod feel;
pub(crate) mod fx;
pub(crate) mod geometry;
pub(crate) mod hlod;
pub(crate) mod interpolate;
pub(crate) mod key_light;
pub(crate) mod lens;
pub(crate) mod light2d_at;
pub(crate) mod loading;
pub(crate) mod look;
pub(crate) mod opening;
pub(crate) mod pacing;
pub(crate) mod presentation;
pub(crate) mod probes;
pub(crate) mod reveal;
pub(crate) mod seam;
pub(crate) mod ui;
pub(crate) mod ui_draw;
pub(crate) mod vfx;
pub(crate) mod views;
pub(crate) mod windows;
