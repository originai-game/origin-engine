//! The gfx reference harness: scenes rendered headless and compared with
//! the committed frames under `references/<backend-tier>/` ([`run`]), the
//! comparison and its tolerances ([`compare`]; the browser's harness,
//! og-tests-web, uses it too), and pixel helpers for tests ([`pixels`]).

pub mod compare;
#[cfg(not(target_arch = "wasm32"))]
pub mod pixels;
#[cfg(not(target_arch = "wasm32"))]
mod run;

#[cfg(not(target_arch = "wasm32"))]
pub use run::*;
