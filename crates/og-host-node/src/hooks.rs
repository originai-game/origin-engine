//! The runtime's hooks on this host: the JavaScript dispatcher, the
//! retirement of handed-out column buffers, and files.

use crate::wire::{LIVE, NodeBytes, NodeFunction, env, ok};
use napi::bindgen_prelude::{FromNapiValue, ToNapiValue};
use napi::sys;
use og_runtime::{Dispatch, Fetch, Hooks};
use std::ptr;

/// Shared origin for the host's timings and the work it hands to the
/// renderer. The render thread has no N-API environment or runtime hooks.
fn monotonic_ms() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

/// Calls the installed JavaScript dispatcher and retires handed-out buffers.
pub(crate) struct NodeHooks {
    pub dispatcher: NodeFunction,
}

impl Drop for NodeHooks {
    fn drop(&mut self) {
        let env = env();
        if !env.is_null() && !self.dispatcher.0.is_null() {
            // SAFETY: `env` is the active napi_env on this thread and `dispatcher.0`
            // was created with `napi_create_reference` with refcount 1.
            unsafe {
                sys::napi_delete_reference(env, self.dispatcher.0);
            }
            self.dispatcher.0 = ptr::null_mut();
        }
    }
}

unsafe fn js_string(env: sys::napi_env, value: sys::napi_value) -> String {
    // SAFETY: Caller passes the active `napi_env` and a valid JS `napi_value` on this thread.
    unsafe {
        let mut s = ptr::null_mut();
        if !ok(sys::napi_coerce_to_string(env, value, &mut s)) {
            return String::new();
        }
        let mut len = 0;
        sys::napi_get_value_string_utf8(env, s, ptr::null_mut(), 0, &mut len);
        let mut buf = vec![0u8; len + 1];
        sys::napi_get_value_string_utf8(env, s, buf.as_mut_ptr().cast(), len + 1, &mut len);
        buf.truncate(len);
        String::from_utf8_lossy(&buf).into_owned()
    }
}

impl Hooks for NodeHooks {
    fn pump_platform(&self, pump: &Dispatch) -> Result<(), String> {
        self.dispatch(pump).map(|_| ())
    }

    fn dispatch(&self, call: &Dispatch) -> Result<serde_json::Value, String> {
        let env = env();
        if env.is_null() {
            return Err("the dispatcher was called outside a napi call".into());
        }
        // SAFETY: `env` is the env of the napi call on this thread's stack.
        unsafe {
            let mut scope = ptr::null_mut();
            sys::napi_open_handle_scope(env, &mut scope);
            let result = (|| {
                let mut f = ptr::null_mut();
                sys::napi_get_reference_value(env, self.dispatcher.0, &mut f);
                let mut args = [ptr::null_mut(); 8];
                for (slot, v) in args.iter_mut().zip([
                    f64::from(call.kind),
                    f64::from(call.engine),
                    f64::from(call.id),
                    f64::from(call.query),
                    call.tick,
                    call.dt,
                    call.elapsed,
                ]) {
                    sys::napi_create_double(env, v, slot);
                }
                args[7] = NodeBytes::to_napi_value(env, NodeBytes(call.payload.clone()))
                    .map_err(|e| e.to_string())?;
                let mut recv = ptr::null_mut();
                sys::napi_get_undefined(env, &mut recv);
                let mut answer = ptr::null_mut();
                let status = sys::napi_call_function(env, recv, f, 8, args.as_ptr(), &mut answer);
                if !ok(status) {
                    let mut e = ptr::null_mut();
                    sys::napi_get_and_clear_last_exception(env, &mut e);
                    return Err(if e.is_null() {
                        "the dispatcher failed".to_string()
                    } else {
                        js_string(env, e)
                    });
                }
                let bytes = NodeBytes::from_napi_value(env, answer).map_err(|e| e.to_string())?;
                Dispatch::answer(&bytes)
            })();
            sys::napi_close_handle_scope(env, scope);
            result
        }
    }

    fn invalidate_views(&self, moving: bool) {
        let env = env();
        LIVE.with(|l| {
            let mut l = l.borrow_mut();
            for k in l.values_mut() {
                if let (Some(js), true) = (k.copy, k.write_back) {
                    // SAFETY: the column has not moved yet (the runtime calls
                    // this before anything moves it), and the reference keeps
                    // the JavaScript buffer alive.
                    unsafe { ptr::copy_nonoverlapping(js, k.column, k.len) };
                }
                k.write_back = false;
            }
            if !moving || env.is_null() {
                return;
            }
            for k in std::mem::take(&mut *l).into_values() {
                // SAFETY: `env` is the env of the napi call on this stack.
                unsafe {
                    if k.copy.is_none() {
                        // A kept typed array now reads as empty instead of
                        // reaching memory that is about to move.
                        let mut buffer = ptr::null_mut();
                        sys::napi_get_reference_value(env, k.buffer, &mut buffer);
                        if !buffer.is_null() {
                            sys::napi_detach_arraybuffer(env, buffer);
                        }
                    }
                    sys::napi_delete_reference(env, k.buffer);
                }
            }
        });
    }

    fn now_ms(&self) -> f64 {
        monotonic_ms()
    }

    fn render_clock(&self) -> Option<fn() -> f64> {
        Some(monotonic_ms)
    }

    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(e.to_string()),
        }
    }

    /// A read here completes at once: nothing is ever on its way.
    fn fetching(&self, _path: &str) -> bool {
        false
    }
}
