//! Retained UI observations shared with the web host; no frame capture.
#![cfg_attr(test, allow(dead_code))]
use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;

/// OGWire Result<NativeUiFrame> for the engine's last laid-out UI frame.
#[napi(js_name = "og_node_ui_frame")]
pub fn og_node_ui_frame(engine: u32) -> Uint8Array {
    og_api::wire::encode_result(og_runtime::ui_frame(engine)).into()
}
