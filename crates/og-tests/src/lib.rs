//! Origin Engine's gfx scenes (`docs/ci.md` §Reference frames): every scene
//! is declared in [`registry`] beside its builder, the reviewed ones under
//! [`review`] and the timed-only ones in [`perf`], standing in the shared
//! sets of [`stage`]. [`harness`] renders a scene headless at a fixed size
//! and compares it with its frame under `references/<backend-tier>/`;
//! `og-gfx` (src/bin) draws, checks and times them. The scenes compile for
//! wasm32 too, where `crates/og-tests-web` renders them in a browser on
//! WebGPU; those whose content the cook makes are native only.

pub mod contract;
pub mod dev_lighting;
pub mod harness;
pub mod perf;
pub mod registry;
pub mod review;
pub mod stage;

/// The frames a screen-space reflection scene is drawn for before it is
/// read: its rays read the previous frame's lit image, and the denoiser
/// accumulates them (`og_render`'s `ssr.rs`), so the first frame reflects
/// nothing and the reflection settles over the next few.
pub const SSR_FRAMES: u32 = 16;
