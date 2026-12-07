//! Explicit async WASM capability sidecar for 3D physics (`og-cap-physics3d.wasm`).
//!
//! Loaded asynchronously during the 4-track Parallel DAG Web Boot when a game's
//! `manifest.json` declares `"physics3d"`. Communicates over linear memory via
//! `cap_alloc` / `cap_free` / `cap_call` / `cap_result_*` after an explicit
//! `SIM_ABI_ID` + `HOST_BUILD_ID` handshake.

use og_core::hash::StableHasher;
use std::cell::RefCell;

/// Canonical capability identifier matching `manifest.json` and `CapabilityId::Physics3d`.
pub const CAPABILITY_ID: &str = "physics3d";

/// Shared capability wire ABI version (`og_runtime::capability::CAPABILITY_ABI_VERSION`).
pub const CAPABILITY_ABI_VERSION: u32 = 1;

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_CAPABILITY_INFO: u32 = 1;
pub const OP_DOMAIN_HASH: u32 = 2;

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn write_result(bytes: Vec<u8>) {
    RESULT_BUF.with(|b| *b.borrow_mut() = bytes);
}

fn domain_digest(payload: &[u8]) -> u64 {
    let mut h = StableHasher::new();
    h.write_str(CAPABILITY_ID);
    h.write_str(og_physics::SYSTEM_NAME);
    h.write_u64(og_physics::GENERATED_MESH);
    h.write_str(og_build_id::SIM_ABI);
    h.write(payload);
    h.finish()
}

/// Dispatches a capability opcode in pure Rust (shared by WASM exports and tests).
pub fn dispatch(op: u32, payload: &[u8]) -> Result<Vec<u8>, i32> {
    match op {
        OP_HANDSHAKE => {
            og_build_id::init();
            let mut out = Vec::with_capacity(4 + 64 + 64);
            out.extend_from_slice(&CAPABILITY_ABI_VERSION.to_le_bytes());
            out.extend_from_slice(og_build_id::SIM_ABI.as_bytes());
            out.extend_from_slice(og_build_id::HOST_BUILD.as_bytes());
            Ok(out)
        }
        OP_CAPABILITY_INFO => {
            let info = format!(
                "{CAPABILITY_ID}|abi={CAPABILITY_ABI_VERSION}|system={}|sim={}|host={}",
                og_physics::SYSTEM_NAME,
                og_build_id::SIM_ABI,
                og_build_id::HOST_BUILD,
            );
            Ok(info.into_bytes())
        }
        OP_DOMAIN_HASH => Ok(domain_digest(payload).to_le_bytes().to_vec()),
        _ => Err(-1),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_abi_version() -> u32 {
    CAPABILITY_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_id_ptr() -> *const u8 {
    CAPABILITY_ID.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_id_len() -> usize {
    CAPABILITY_ID.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_sim_abi_ptr() -> *const u8 {
    og_build_id::SIM_ABI.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_sim_abi_len() -> usize {
    og_build_id::SIM_ABI.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_host_build_ptr() -> *const u8 {
    og_build_id::HOST_BUILD.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_host_build_len() -> usize {
    og_build_id::HOST_BUILD.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::NonNull::dangling().as_ptr();
    }
    let mut buf = vec![0u8; len].into_boxed_slice();
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` and `len` must match an earlier `cap_alloc(len)` call and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cap_free(ptr: *mut u8, len: usize) {
    if len == 0 || ptr.is_null() {
        return;
    }
    // SAFETY: Caller guarantees `ptr` and `len` came from `cap_alloc(len)` and are freed once.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_result_ptr() -> *const u8 {
    RESULT_BUF.with(|b| b.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn cap_result_len() -> usize {
    RESULT_BUF.with(|b| b.borrow().len())
}

/// # Safety
/// When `len > 0`, `ptr` must point to `len` readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cap_call(op: u32, ptr: *const u8, len: usize) -> i32 {
    let payload = if len == 0 {
        &[][..]
    } else if ptr.is_null() {
        return -2;
    } else {
        // SAFETY: Caller guarantees `ptr` points to `len` readable bytes in linear memory.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    };
    match dispatch(op, payload) {
        Ok(out) => {
            write_result(out);
            0
        }
        Err(code) => {
            write_result(Vec::new());
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_and_domain_hash_are_deterministic() {
        assert_eq!(cap_abi_version(), CAPABILITY_ABI_VERSION);
        assert_eq!(cap_id_len(), CAPABILITY_ID.len());
        assert_eq!(cap_sim_abi_len(), 64);
        assert_eq!(cap_host_build_len(), 64);

        let hs = dispatch(OP_HANDSHAKE, &[]).expect("handshake");
        assert_eq!(hs.len(), 4 + 64 + 64);
        assert_eq!(&hs[..4], &CAPABILITY_ABI_VERSION.to_le_bytes());

        let h1 = dispatch(OP_DOMAIN_HASH, b"dim3").expect("hash 1");
        let h2 = dispatch(OP_DOMAIN_HASH, b"dim3").expect("hash 2");
        assert_eq!(h1, h2);
        assert_eq!(dispatch(999, &[]), Err(-1));
    }
}
