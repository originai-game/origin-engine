//! Retained UI observations shared with the web host; no frame capture.
#![cfg_attr(test, allow(dead_code))]
use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;

/// OGWire Result<NativeUiFrame> for the engine's last laid-out UI frame.
#[napi(js_name = "og_node_ui_frame")]
pub fn og_node_ui_frame(env: Env, engine: u32) -> Uint8Array {
    let _env = EnvScope::enter(&env);
    og_api::wire::encode_result(og_runtime::ui_frame(engine)).into()
}
