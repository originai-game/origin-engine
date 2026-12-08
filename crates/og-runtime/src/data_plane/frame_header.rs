//! Safe accessors over the 256-byte [`FrameHeader`] residing at `SHARED_BYTES[0x0000..0x0100)`.
//!
//! All reads/writes go through `crate::host::shared::with`, which guarantees
//! single-threaded exclusive access while Rust executes on the host thread.

use crate::host::shared;
use core::mem::offset_of;
use og_api::shared_layout::{
    FRAME_HEADER_BYTES, FRAME_HEADER_MAGIC_VERSION, FrameHeader, UI_FLAG_COARSE_POINTER,
    UI_FLAG_HAS_MODAL, UI_FLAG_HIGH_CONTRAST, UI_FLAG_MOUNTED, UI_FLAG_POINTER_CAPTURED,
    UI_FLAG_REDUCED_MOTION, UI_FLAG_TEXT_FOCUSED,
};

#[inline]
fn read_u32_at(buf: &[u8], off: usize) -> u32 {
    debug_assert!(off + 4 <= buf.len());
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn write_u32_at(buf: &mut [u8], off: usize, v: u32) {
    debug_assert!(off + 4 <= buf.len());
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn stamp_magic(buf: &mut [u8]) {
    write_u32_at(
        buf,
        offset_of!(FrameHeader, magic_version),
        FRAME_HEADER_MAGIC_VERSION,
    );
}

#[inline]
fn header_mut(buf: &mut [u8]) -> &mut FrameHeader {
    debug_assert!(buf.len() >= FRAME_HEADER_BYTES);
    debug_assert_eq!(buf.as_ptr().align_offset(64), 0);
    // SAFETY: `shared::address()` is 64-byte aligned (allocated via u64/aligned buffer >= 256 KiB)
    // or installed by hosts at an ArrayBuffer base; when external buffers have <64B alignment we
    // read/write via `ptr::read_unaligned` / `ptr::write_unaligned` in `read()`/`update()`.
    unsafe { &mut *buf.as_mut_ptr().cast::<FrameHeader>() }
}

/// Reads a copy of the current [`FrameHeader`] (safe regardless of external buffer alignment).
#[inline]
pub fn read() -> FrameHeader {
    shared::with(|buf| {
        debug_assert!(buf.len() >= FRAME_HEADER_BYTES);
        // SAFETY: `FrameHeader` is `#[repr(C)] Copy` of 256 bytes and `buf.len() >= 256`.
        unsafe { core::ptr::read_unaligned(buf.as_ptr().cast::<FrameHeader>()) }
    })
}

/// Writes `header` back to `SHARED_BYTES[0x0000..0x0100)` with [`FRAME_HEADER_MAGIC_VERSION`].
#[inline]
pub fn write(mut header: FrameHeader) {
    header.magic_version = FRAME_HEADER_MAGIC_VERSION;
    shared::with(|buf| {
        debug_assert!(buf.len() >= FRAME_HEADER_BYTES);
        // SAFETY: `FrameHeader` is `#[repr(C)] Copy` of 256 bytes and `buf.len() >= 256`.
        unsafe { core::ptr::write_unaligned(buf.as_mut_ptr().cast::<FrameHeader>(), header) };
    });
}

/// Mutates the [`FrameHeader`] in place and stamps [`FRAME_HEADER_MAGIC_VERSION`].
#[inline]
pub fn update<R>(f: impl FnOnce(&mut FrameHeader) -> R) -> R {
    shared::with(|buf| {
        debug_assert!(buf.len() >= FRAME_HEADER_BYTES);
        if buf.as_ptr().align_offset(64) == 0 {
            let h = header_mut(buf);
            h.magic_version = FRAME_HEADER_MAGIC_VERSION;
            f(h)
        } else {
            // SAFETY: `buf.len() >= FRAME_HEADER_BYTES == size_of::<FrameHeader>()` and `FrameHeader` is `Pod`.
            let mut h = unsafe { core::ptr::read_unaligned(buf.as_ptr().cast::<FrameHeader>()) };
            h.magic_version = FRAME_HEADER_MAGIC_VERSION;
            let r = f(&mut h);
            // SAFETY: `buf.len() >= FRAME_HEADER_BYTES` and `buf` is exclusively borrowed.
            unsafe { core::ptr::write_unaligned(buf.as_mut_ptr().cast::<FrameHeader>(), h) };
            r
        }
    })
}

/// Initializes `SHARED_BYTES[0x0000..0x0100)` with a clean [`FrameHeader`].
pub fn init(schema_hash_lo: u32, layout_epoch: u32) {
    let mut h = FrameHeader::initialized();
    h.schema_hash_lo = schema_hash_lo;
    h.layout_epoch = layout_epoch;
    write(h);
}

/// Updates Seam 2 simulation clock & world change revision fields before dispatch.
pub fn publish_tick_state(
    world_tick: u64,
    sim_time_sec: f64,
    dt_sec: f64,
    time_scale: f64,
    layout_epoch: u32,
    world_change_rev: u32,
) {
    update(|h| {
        h.world_tick = world_tick;
        h.sim_time_sec = sim_time_sec;
        h.dt_sec = dt_sec;
        h.time_scale = time_scale;
        h.layout_epoch = layout_epoch;
        h.world_change_rev = world_change_rev;
    });
}

/// Updates Seam 2 UI flags (`0xA0 / w[40]`) and control zone revision (`0xA4 / w[41]`).
#[allow(clippy::too_many_arguments)]
pub fn publish_ui_flags(
    mounted: bool,
    text_focused: bool,
    has_modal: bool,
    high_contrast: bool,
    reduced_motion: bool,
    coarse_pointer: bool,
    pointer_captured: bool,
    control_zones_rev: u32,
) {
    let mut flags = 0u32;
    if mounted {
        flags |= UI_FLAG_MOUNTED;
    }
    if text_focused {
        flags |= UI_FLAG_TEXT_FOCUSED;
    }
    if has_modal {
        flags |= UI_FLAG_HAS_MODAL;
    }
    if high_contrast {
        flags |= UI_FLAG_HIGH_CONTRAST;
    }
    if reduced_motion {
        flags |= UI_FLAG_REDUCED_MOTION;
    }
    if coarse_pointer {
        flags |= UI_FLAG_COARSE_POINTER;
    }
    if pointer_captured {
        flags |= UI_FLAG_POINTER_CAPTURED;
    }
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(buf, offset_of!(FrameHeader, ui_flags), flags);
        write_u32_at(
            buf,
            offset_of!(FrameHeader, control_zones_rev),
            control_zones_rev,
        );
    });
}

/// Updates `O(1)` tick-boundary pending counters (`0x0C`, `0x14`, `0x18`).
pub fn publish_pending_counts(
    ui_events_pending: u32,
    pending_platform_msgs: u32,
    pending_residency_commits: u32,
) {
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(
            buf,
            offset_of!(FrameHeader, ui_events_pending),
            ui_events_pending,
        );
        write_u32_at(
            buf,
            offset_of!(FrameHeader, pending_platform_msgs),
            pending_platform_msgs,
        );
        write_u32_at(
            buf,
            offset_of!(FrameHeader, pending_residency_commits),
            pending_residency_commits,
        );
    });
}

/// Updates `pending_residency_commits` (`0x18 / w[6]`) so tick boundaries and
/// host schedulers can see completed background asset decodes in `O(1)` without FFI.
#[inline]
pub fn set_pending_residency_commits(count: u32) {
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(
            buf,
            offset_of!(FrameHeader, pending_residency_commits),
            count,
        );
    });
}

/// Bumps `world_change_rev` (`0xA8 / w[42]`) so `useRecord` can skip idle FFI.
#[inline]
pub fn bump_world_change_rev(rev: u32) {
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(buf, offset_of!(FrameHeader, world_change_rev), rev);
    });
}

/// Reads `(cmd_write_pos, cmd_count)` directly by field offset without copying 256 bytes.
#[inline]
pub fn read_cmd_cursors() -> (u32, u32) {
    shared::with(|buf| {
        (
            read_u32_at(buf, offset_of!(FrameHeader, cmd_write_pos)),
            read_u32_at(buf, offset_of!(FrameHeader, cmd_count)),
        )
    })
}

/// Resets `(cmd_write_pos, cmd_count)` to `(0, 0)` directly by field offset.
#[inline]
pub fn reset_cmd_cursors() {
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(buf, offset_of!(FrameHeader, cmd_write_pos), 0);
        write_u32_at(buf, offset_of!(FrameHeader, cmd_count), 0);
    });
}

/// Reads the 64-bit component field dirty mask (`0x70..0x78`).
#[inline]
pub fn dirty_field_mask() -> u64 {
    shared::with(|buf| {
        let lo = read_u32_at(buf, offset_of!(FrameHeader, dirty_field_mask_lo)) as u64;
        let hi = read_u32_at(buf, offset_of!(FrameHeader, dirty_field_mask_hi)) as u64;
        lo | (hi << 32)
    })
}

/// Sets the 64-bit component field dirty mask (`0x70..0x78`).
#[inline]
pub fn set_dirty_field_mask(mask: u64) {
    shared::with(|buf| {
        stamp_magic(buf);
        write_u32_at(
            buf,
            offset_of!(FrameHeader, dirty_field_mask_lo),
            mask as u32,
        );
        write_u32_at(
            buf,
            offset_of!(FrameHeader, dirty_field_mask_hi),
            (mask >> 32) as u32,
        );
    });
}
