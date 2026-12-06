//! Web host bridge for explicit async modular WASM capabilities (`CapabilityVTable`).
//!
//! The engine Worker streams and instantiates each declared `og-cap-*.wasm`
//! sidecar concurrently during the 4-track Parallel DAG Web Boot, verifies its
//! ABI version + `SIM_ABI_ID` + `HOST_BUILD_ID` handshake, and registers a
//! non-blocking JS invoker callback here before tick 0.

use og_api::wire;
use og_runtime::capability::{
    CAPABILITY_ABI_VERSION, CapabilityId, CapabilityInvoker, CapabilityVTable, invoke_capability,
    is_capability_loaded, loaded_capability_names, lock_capabilities_for_simulation,
    register_capability, unregister_capability,
};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// JS bridge wrapping one instantiated `og-cap-*.wasm` module's linear-memory
/// call entrypoint `(op: number, payload: Uint8Array) => Uint8Array | number`.
struct JsCapabilityInvoker {
    call_fn: js_sys::Function,
}

impl CapabilityInvoker for JsCapabilityInvoker {
    fn call(&self, op: u32, payload: &[u8]) -> Result<Vec<u8>, i32> {
        let input = js_sys::Uint8Array::from(payload);
        let result = self
            .call_fn
            .call2(&JsValue::NULL, &JsValue::from(op), &input)
            .map_err(|_| -100)?;
        if result.is_instance_of::<js_sys::Uint8Array>() {
            return Ok(js_sys::Uint8Array::new(&result).to_vec());
        }
        if let Some(code) = result.as_f64() {
            let status = code as i32;
            if status == 0 {
                return Ok(Vec::new());
            }
            return Err(status);
        }
        Err(-101)
    }
}

/// Capabilities compiled directly into this WASM binary (empty in `--no-default-features --features core`).
pub(crate) fn compiled_in_capabilities() -> Vec<&'static str> {
    let mut caps = Vec::new();
    if cfg!(feature = "cap-physics3d") {
        caps.push(CapabilityId::Physics3d.as_str());
    }
    if cfg!(feature = "cap-nav") {
        caps.push(CapabilityId::Nav.as_str());
    }
    if cfg!(feature = "cap-procgen") {
        caps.push(CapabilityId::Procgen.as_str());
    }
    if cfg!(feature = "cap-story") {
        caps.push(CapabilityId::Story.as_str());
    }
    if cfg!(feature = "cap-motion") {
        caps.push(CapabilityId::Motion.as_str());
    }
    caps
}

/// Wire ABI version expected from every `og-cap-*.wasm` sidecar.
#[wasm_bindgen]
pub fn og_web_capability_abi_version() -> u32 {
    CAPABILITY_ABI_VERSION
}

/// Exact `SIM_ABI_ID` of this core WASM build for capability handshake checks.
#[wasm_bindgen]
pub fn og_web_sim_abi_id() -> String {
    og_build_id::SIM_ABI.to_string()
}

/// Exact `HOST_BUILD_ID` of this core WASM build for capability handshake checks.
#[wasm_bindgen]
pub fn og_web_host_build_id() -> String {
    og_build_id::HOST_BUILD.to_string()
}

/// Capabilities statically compiled into this core WASM build (OGWire `Vec<String>`).
#[wasm_bindgen]
pub fn og_web_compiled_capabilities() -> Vec<u8> {
    let names: Vec<String> = compiled_in_capabilities()
        .into_iter()
        .map(str::to_string)
        .collect();
    wire::encode_value(&names)
}

/// Capabilities registered into the runtime `CapabilityVTable` (OGWire `Vec<String>`).
#[wasm_bindgen]
pub fn og_web_loaded_capabilities() -> Vec<u8> {
    let names: Vec<String> = loaded_capability_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    wire::encode_value(&names)
}

/// Returns true if capability `name` is loaded (either compiled in or registered via vtable).
#[wasm_bindgen]
pub fn og_web_capability_loaded(name: &str) -> bool {
    let Some(id) = CapabilityId::from_name(name) else {
        return false;
    };
    is_capability_loaded(id) || compiled_in_capabilities().contains(&id.as_str())
}

/// Registers an asynchronously instantiated `og-cap-*.wasm` sidecar into
/// `og_runtime::capability::CapabilityRegistry`. Returns OGWire `Result<()>`.
#[wasm_bindgen]
pub fn og_web_register_capability(
    name: &str,
    abi_version: u32,
    sim_abi_id: &str,
    host_build_id: &str,
    invoker: js_sys::Function,
) -> Vec<u8> {
    let Some(id) = CapabilityId::from_name(name) else {
        return wire::encode_result::<()>(Err(format!("unknown capability '{name}'")));
    };
    let vtable = CapabilityVTable::new(
        id,
        abi_version,
        sim_abi_id,
        host_build_id,
        Rc::new(JsCapabilityInvoker { call_fn: invoker }),
    );
    wire::encode_result(register_capability(vtable).map_err(|e| e.to_string()))
}

/// Unregisters a previously registered capability vtable.
#[wasm_bindgen]
pub fn og_web_unregister_capability(name: &str) -> bool {
    CapabilityId::from_name(name).is_some_and(unregister_capability)
}

/// Invokes a registered capability opcode synchronously without ever blocking
/// on network I/O. Returns OGWire `Result<Vec<u8>>`.
#[wasm_bindgen]
pub fn og_web_invoke_capability(name: &str, op: u32, payload: &[u8]) -> Vec<u8> {
    let Some(id) = CapabilityId::from_name(name) else {
        return wire::encode_result::<Vec<u8>>(Err(format!("unknown capability '{name}'")));
    };
    wire::encode_result(invoke_capability(id, op, payload).map_err(|e| e.to_string()))
}

/// Marks that tick 0 is starting; all boot capabilities are settled and no
/// blocking loads may happen during simulation ticks.
#[wasm_bindgen]
pub fn og_web_lock_capabilities() {
    lock_capabilities_for_simulation();
}
