//! The web host's side of the `og_api::host` traits: its wire types and
//! what it does differently (`HostWire`); every binding is the shared one of
//! `og_runtime::host_impl`, so a member the IDL gains and the shared
//! bindings lack is a build error here. Views and the dispatcher
//! are where the web differs.

use crate::{WebHooks, WebHost};
use og_api::host::Wire;
use og_runtime as rt;
use og_runtime::host_impl::HostWire;
use std::rc::Rc;

impl Wire for WebHost {
    /// OGWire Result<List<MemoryColumn>> describing columns in `memory.buffer`.
    type Views = Vec<u8>;
    type Function = js_sys::Function;
    /// Copied by wasm-bindgen: a fresh `Uint8Array` out, a copy of one in.
    type Bytes = Vec<u8>;
    /// The buffer's byte offset in `memory.buffer`.
    type Shared = u32;
}

impl HostWire for WebHost {
    fn install(dispatcher: Self::Function) {
        rt::set_hooks(Rc::new(WebHooks { dispatcher }));
        rt::set_physics_clock(crate::clock_ms);
        og_lanes::set_trace_clock(crate::epoch_ms);
    }
    fn views(columns: Result<Vec<rt::ColumnPtr>, String>) -> Self::Views {
        match columns {
            Ok(cols) => {
                let mut out = Vec::with_capacity(cols.len() * 12);
                for c in cols {
                    let Ok(addr) = u32::try_from(c.ptr as usize) else {
                        return vec![0];
                    };
                    let Ok(len) = u32::try_from(c.len) else {
                        return vec![0];
                    };
                    out.extend_from_slice(&addr.to_le_bytes());
                    out.extend_from_slice(&len.to_le_bytes());
                    out.extend_from_slice(&u32::from(c.writable).to_le_bytes());
                }
                out
            }
            Err(_) => vec![0],
        }
    }
    fn shared() -> Self::Shared {
        // The runtime's own buffer, in the module's memory like the columns.
        rt::shared::address() as usize as u32
    }
    fn bytes_out(bytes: Vec<u8>) -> Self::Bytes {
        bytes
    }
    fn bytes_in(bytes: Self::Bytes) -> Vec<u8> {
        bytes
    }
    fn destroyed(engine: u32) {
        crate::audio::og_web_audio_close(engine);
        crate::forget_engine(engine);
    }
}

og_runtime::host_bindings!(WebHost);
