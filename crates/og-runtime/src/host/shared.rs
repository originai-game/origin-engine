//! The shared buffer: fixed memory the engine and the JavaScript runtime
//! both see, for what crosses the host boundary on every system call and
//! every component read or write. The engine writes an answer there and
//! the runtime reads it before its next engine call (and the other way
//! for a component's bytes), so neither side allocates and nothing is
//! turned into text.
//!
//! A host installs the memory once ([`install`]): the native host a buffer
//! JavaScript owns, the web host one in the module's memory. Without a host
//! (Rust tests) the buffer is the runtime's own.
//!
//! What is in it is only ever valid until the next engine call; nothing of
//! the world lives there, so it is in no snapshot and no hash.

use std::cell::Cell;

// The buffer's size in bytes is the canonical 256 KiB data-plane layout (`og_api::shared_layout::SHARED_BYTES`).
pub use og_api::shared_layout::SHARED_BYTES;

thread_local! {
    static SHARED: Cell<*mut u8> = const { Cell::new(std::ptr::null_mut()) };
}

/// Installs the buffer both sides use from now on and stamps `FrameHeader::initialized()`.
///
/// # Safety
/// `ptr` is valid for reads and writes of [`SHARED_BYTES`] bytes for as
/// long as the thread lives (or until the next `install`), and only touched
/// by the JavaScript the engine runs on this thread.
pub unsafe fn install(ptr: *mut u8) {
    SHARED.with(|s| s.set(ptr));
    if !ptr.is_null() {
        let header = og_api::shared_layout::FrameHeader::initialized();
        // SAFETY: `ptr` is valid for `SHARED_BYTES >= 256` bytes.
        unsafe {
            std::ptr::write_unaligned(ptr.cast::<og_api::shared_layout::FrameHeader>(), header)
        };
    }
}

/// The buffer's address, made as the runtime's own when no host installed
/// one (the web host hands this to its loader).
pub fn address() -> *mut u8 {
    SHARED.with(|s| {
        if s.get().is_null() {
            let own = vec![0u64; SHARED_BYTES / 8].into_boxed_slice();
            let ptr: *mut u8 = Box::leak(own).as_mut_ptr().cast();
            let header = og_api::shared_layout::FrameHeader::initialized();
            // SAFETY: freshly allocated `SHARED_BYTES` buffer.
            unsafe {
                std::ptr::write_unaligned(ptr.cast::<og_api::shared_layout::FrameHeader>(), header)
            };
            s.set(ptr);
        }
        s.get()
    })
}

/// Runs `f` on the buffer. `f` never calls into game code.
pub(crate) fn with<T>(f: impl FnOnce(&mut [u8]) -> T) -> T {
    // SAFETY: `install`'s contract; the engine is single-threaded here and
    // JavaScript does not run while `f` does.
    f(unsafe { std::slice::from_raw_parts_mut(address(), SHARED_BYTES) })
}
