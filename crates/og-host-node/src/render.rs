//! `og render`'s members (docs/design.md §2.9), development only:
//!
//! - `og_node_render_frame`: OGWire Result<NativeRenderFrame>, the frame the
//!   loop drew last with its actual size, read back without drawing it again;
//! - `og_node_settle_pipelines`: waits for every pipeline compile started
//!   so far (og_render::settle_pipelines), for a test that compares
//!   display frames byte for byte.

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::BufferSlice;
use napi_derive::napi;
use og_api::wire::{self, NativeRenderFrame};

/// OGWire Result<NativeRenderFrame>; refused without a renderer or before
/// the first frame. The size includes a resize during the run.
#[napi(js_name = "og_node_render_frame")]
pub fn og_node_render_frame(env: &Env, engine: u32) -> napi::Result<BufferSlice<'_>> {
    let _env = EnvScope::enter(env);
    let bytes = wire::encode_result(og_runtime::render_frame(engine).map(|f| NativeRenderFrame {
        width: f.width,
        height: f.height,
        rgba: f.rgba,
    }));
    // JS owns the copy and Rust frees the readback before returning. An
    // external Buffer defers freeing its Vec to a napi finalizer; Bun queues
    // those until the event loop runs, so og render's synchronous loop keeps
    // one native RGBA allocation per frame even when GC collects the wrappers.
    BufferSlice::copy_from(env, bytes)
}

/// Waits until every pipeline compile the process started has finished
/// (og_render::settle_pipelines): the display frames after it draw with
/// the full pipeline variants.
#[napi(js_name = "og_node_settle_pipelines")]
pub fn og_node_settle_pipelines() {
    og_render::settle_pipelines();
}
