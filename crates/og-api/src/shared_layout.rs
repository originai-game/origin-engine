//! Canonical 256 KiB shared-memory data plane layout (`SHARED_BYTES`, 256B `FrameHeader`,
//! deterministic 512-slot `EntityPreAllocPool`, scratch / binary `MQP2` page, and
//! 12-opcode 8B-aligned `TickCommandBuffer`).
//!
//! Frozen cross-RFC contract (Seam 2 & Seam 3 — RFC-00 §2.2A/B, RFC-01 §3.2).

use core::mem::{offset_of, size_of};

/// Total shared buffer size in bytes (256 KiB, 16-byte aligned).
pub const SHARED_BYTES: usize = 262_144;

/// Byte offset and size of `FrameHeader` (`[0x0000..0x0100)`).
pub const FRAME_HEADER_OFFSET: usize = 0x0000;
pub const FRAME_HEADER_BYTES: usize = 256;

/// Deterministic pre-allocated entity pool (`[0x0100..0x1100)`, 512 × `u64`).
pub const ENTITY_POOL_OFFSET: usize = 0x0100;
pub const ENTITY_POOL_CAP: usize = 512;
pub const ENTITY_POOL_BYTES: usize = ENTITY_POOL_CAP * size_of::<u64>();

/// Scratch area (`[0x1100..0x5100)`, 16 KiB): packed component/resource I/O,
/// binary `MQP2` query page, and `OGW2`-encoded structured `OgError` payload.
pub const SCRATCH_OFFSET: usize = 0x1100;
pub const SCRATCH_LEN: usize = 16_384;

/// Shared-memory Tick Command Buffer (`[0x5100..0x40000)`, 241,408 bytes).
pub const CMD_BUF_OFFSET: usize = 0x5100;
pub const CMD_BUF_CAP: usize = SHARED_BYTES - CMD_BUF_OFFSET;

/// Fixed magic + protocol version (`"OG\x02\x00"` = `0x4F47_0200`) at `FrameHeader` `0xAC`.
pub const FRAME_HEADER_MAGIC_VERSION: u32 = 0x4F47_0200;

/// Fixed magic (`"MQP2"`) opening a binary `MemoryQueryPage` at `SCRATCH_OFFSET`.
pub const MQP2_MAGIC: u32 = 0x4D51_5032;

/// Fixed magic (`"OGW2"`) for Positional Binary Wire v2 handshakes & packets.
pub const OGW2_MAGIC: [u8; 4] = *b"OGW2";

// ── FrameHeader::ui_flags (0xA0 / w[40]) bit constants ─────────────────────
pub const UI_FLAG_MOUNTED: u32 = 1 << 0;
pub const UI_FLAG_TEXT_FOCUSED: u32 = 1 << 1;
pub const UI_FLAG_HAS_MODAL: u32 = 1 << 2;
pub const UI_FLAG_HIGH_CONTRAST: u32 = 1 << 3;
pub const UI_FLAG_REDUCED_MOTION: u32 = 1 << 4;
pub const UI_FLAG_COARSE_POINTER: u32 = 1 << 5;
pub const UI_FLAG_POINTER_CAPTURED: u32 = 1 << 6;

// ── FrameHeader::flags (0x7C / w[31]) bit constants ────────────────────────
pub const FRAME_FLAG_RNG_WRITABLE: u32 = 1 << 0;
pub const FRAME_FLAG_COMMANDS_ENABLED: u32 = 1 << 1;
pub const FRAME_FLAG_IN_SYSTEM: u32 = 1 << 2;

// ── FrameHeader::dispatch_kind (0x40 / w[16]) canonical values ─────────────
pub const FRAME_DISPATCH_SYSTEM: u32 = 1;
pub const FRAME_DISPATCH_HOOK: u32 = 2;
pub const FRAME_DISPATCH_PLATFORM: u32 = 3;
pub const FRAME_DISPATCH_UI: u32 = 4;
pub const FRAME_DISPATCH_UI_CHECKPOINT_CAPTURE: u32 = 5;

/// 256-byte, 64-byte-aligned shared frame header residing at `SHARED_BYTES[0x0000..0x0100)`.
///
/// Exact cross-RFC layout (RFC-00 §2.2A):
/// - Cache line 0 (`0x00..0x40`): Seam 2 revision/dirty gates & deterministic sim clock
/// - Cache line 1 (`0x40..0x80`): Seam 3 zero-alloc system dispatch, error & command cursors
/// - Cache line 2 (`0x80..0xA0`): Seam 3 32B local deterministic Mulberry32 `RngSlot`
/// - Tail (`0xA0..0x100`): Seam 2 `ui_flags`, `control_zones_rev`, `world_change_rev`, `magic_version`
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameHeader {
    // ── Cache Line 0 [0x00..0x40) ───────────────────────────────────────────
    pub locale_rev: u32,                // 0x00 (w[0])
    pub viewport_rev: u32,              // 0x04 (w[1])
    pub layout_rev: u32,                // 0x08 (w[2])
    pub ui_events_pending: u32,         // 0x0C (w[3])
    pub store_restored_rev: u32,        // 0x10 (w[4])
    pub pending_platform_msgs: u32,     // 0x14 (w[5])
    pub pending_residency_commits: u32, // 0x18 (w[6])
    pub layout_epoch: u32,              // 0x1C (w[7])
    pub world_tick: u64,                // 0x20 (w[8..10])
    pub sim_time_sec: f64,              // 0x28
    pub dt_sec: f64,                    // 0x30
    pub time_scale: f64,                // 0x38

    // ── Cache Line 1 [0x40..0x80) ───────────────────────────────────────────
    pub dispatch_kind: u32,       // 0x40 (w[16])
    pub system_id: u32,           // 0x44 (w[17])
    pub hook_entity_lo: u32,      // 0x48 (w[18])
    pub hook_entity_hi: u32,      // 0x4C (w[19])
    pub reply_status: i32,        // 0x50 (w[20])
    pub error_code: u32,          // 0x54 (w[21])
    pub error_len: u32,           // 0x58 (w[22])
    pub schema_hash_lo: u32,      // 0x5C (w[23])
    pub cmd_write_pos: u32,       // 0x60 (w[24])
    pub cmd_count: u32,           // 0x64 (w[25])
    pub entity_pool_head: u32,    // 0x68 (w[26])
    pub entity_pool_len: u32,     // 0x6C (w[27])
    pub dirty_field_mask_lo: u32, // 0x70 (w[28])
    pub dirty_field_mask_hi: u32, // 0x74 (w[29])
    pub active_query_count: u32,  // 0x78 (w[30])
    pub flags: u32,               // 0x7C (w[31])

    // ── Cache Line 2 [0x80..0xA0): 32B RngSlot ──────────────────────────────
    pub rng_seed: u32,          // 0x80 (w[32])
    pub rng_state: u32,         // 0x84 (w[33])
    pub rng_dirty: u32,         // 0x88 (w[34])
    pub rng_epoch: u32,         // 0x8C (w[35])
    pub rng_reserved: [u32; 4], // 0x90..0xA0 (w[36..40])

    // ── [0xA0..0x100): UI Flags, World Change Rev & Version ─────────────────
    pub ui_flags: u32,          // 0xA0 (w[40])
    pub control_zones_rev: u32, // 0xA4 (w[41])
    pub world_change_rev: u32,  // 0xA8 (w[42])
    pub magic_version: u32,     // 0xAC (w[43])
    pub _reserved: [u32; 20],   // 0xB0..0x100 (w[44..64])
}

impl FrameHeader {
    /// Initializes a zeroed `FrameHeader` stamped with [`FRAME_HEADER_MAGIC_VERSION`].
    #[inline]
    pub const fn initialized() -> Self {
        Self {
            locale_rev: 0,
            viewport_rev: 0,
            layout_rev: 0,
            ui_events_pending: 0,
            store_restored_rev: 0,
            pending_platform_msgs: 0,
            pending_residency_commits: 0,
            layout_epoch: 0,
            world_tick: 0,
            sim_time_sec: 0.0,
            dt_sec: 0.0,
            time_scale: 1.0,
            dispatch_kind: 0,
            system_id: 0,
            hook_entity_lo: 0,
            hook_entity_hi: 0,
            reply_status: 0,
            error_code: 0,
            error_len: 0,
            schema_hash_lo: 0,
            cmd_write_pos: 0,
            cmd_count: 0,
            entity_pool_head: 0,
            entity_pool_len: 0,
            dirty_field_mask_lo: 0,
            dirty_field_mask_hi: 0,
            active_query_count: 0,
            flags: 0,
            rng_seed: 0,
            rng_state: 0,
            rng_dirty: 0,
            rng_epoch: 0,
            rng_reserved: [0; 4],
            ui_flags: 0,
            control_zones_rev: 0,
            world_change_rev: 0,
            magic_version: FRAME_HEADER_MAGIC_VERSION,
            _reserved: [0; 20],
        }
    }

    #[inline]
    pub const fn dirty_field_mask(&self) -> u64 {
        (self.dirty_field_mask_lo as u64) | ((self.dirty_field_mask_hi as u64) << 32)
    }

    #[inline]
    pub fn set_dirty_field_mask(&mut self, mask: u64) {
        self.dirty_field_mask_lo = mask as u32;
        self.dirty_field_mask_hi = (mask >> 32) as u32;
    }

    #[inline]
    pub const fn has_pending_boundary_work(&self) -> bool {
        self.pending_platform_msgs != 0
            || self.pending_residency_commits != 0
            || self.ui_events_pending != 0
    }
}

/// 8-byte aligned command header in `TickCommandBuffer` (`[0x5100..0x40000)`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CmdHeader {
    pub opcode: u16,
    pub flags: u16,
    pub payload_len: u32,
}

impl CmdHeader {
    /// Total 8-byte-aligned stride consumed by this command (header + padded payload).
    #[inline]
    pub const fn aligned_stride(payload_len: u32) -> usize {
        (size_of::<Self>() + payload_len as usize).next_multiple_of(8)
    }
}

/// Frozen 12-opcode `TickCommandBuffer` instruction set (Seam 3).
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CmdOpcode {
    Spawn = 0x0001,
    InsertComp = 0x0002,
    SetCompMask = 0x0003,
    RemoveComp = 0x0004,
    Despawn = 0x0005,
    EmitEvent = 0x0006,
    SetResourceMask = 0x0007,
    AudioOp = 0x0008,
    RenderImmediate = 0x0009,
    PhysicsOp = 0x000A,
    UiPatchSlice = 0x000B,
    TagOp = 0x000C,
}

impl CmdOpcode {
    #[inline]
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0x0001 => Some(Self::Spawn),
            0x0002 => Some(Self::InsertComp),
            0x0003 => Some(Self::SetCompMask),
            0x0004 => Some(Self::RemoveComp),
            0x0005 => Some(Self::Despawn),
            0x0006 => Some(Self::EmitEvent),
            0x0007 => Some(Self::SetResourceMask),
            0x0008 => Some(Self::AudioOp),
            0x0009 => Some(Self::RenderImmediate),
            0x000A => Some(Self::PhysicsOp),
            0x000B => Some(Self::UiPatchSlice),
            0x000C => Some(Self::TagOp),
            _ => None,
        }
    }
}

/// Flag bits on [`CmdHeader::flags`].
pub const CMD_FLAG_HAS_SPAWN_SITE: u16 = 1 << 0;
pub const CMD_FLAG_DEFERRED: u16 = 1 << 1;

// ── Compile-time byte-offset & size proofs (RFC-00 §2.2A/B) ────────────────
const _: () = {
    assert!(SHARED_BYTES == 262_144);
    assert!(ENTITY_POOL_OFFSET == 0x0100);
    assert!(ENTITY_POOL_OFFSET + ENTITY_POOL_BYTES == SCRATCH_OFFSET);
    assert!(SCRATCH_OFFSET == 0x1100);
    assert!(SCRATCH_OFFSET + SCRATCH_LEN == CMD_BUF_OFFSET);
    assert!(CMD_BUF_OFFSET == 0x5100);
    assert!(CMD_BUF_CAP == 241_408);

    assert!(size_of::<FrameHeader>() == 256);
    assert!(offset_of!(FrameHeader, locale_rev) == 0x00);
    assert!(offset_of!(FrameHeader, viewport_rev) == 0x04);
    assert!(offset_of!(FrameHeader, layout_rev) == 0x08);
    assert!(offset_of!(FrameHeader, ui_events_pending) == 0x0C);
    assert!(offset_of!(FrameHeader, store_restored_rev) == 0x10);
    assert!(offset_of!(FrameHeader, pending_platform_msgs) == 0x14);
    assert!(offset_of!(FrameHeader, pending_residency_commits) == 0x18);
    assert!(offset_of!(FrameHeader, layout_epoch) == 0x1C);
    assert!(offset_of!(FrameHeader, world_tick) == 0x20);
    assert!(offset_of!(FrameHeader, sim_time_sec) == 0x28);
    assert!(offset_of!(FrameHeader, dt_sec) == 0x30);
    assert!(offset_of!(FrameHeader, time_scale) == 0x38);
    assert!(offset_of!(FrameHeader, dispatch_kind) == 0x40);
    assert!(offset_of!(FrameHeader, system_id) == 0x44);
    assert!(offset_of!(FrameHeader, hook_entity_lo) == 0x48);
    assert!(offset_of!(FrameHeader, hook_entity_hi) == 0x4C);
    assert!(offset_of!(FrameHeader, reply_status) == 0x50);
    assert!(offset_of!(FrameHeader, error_code) == 0x54);
    assert!(offset_of!(FrameHeader, error_len) == 0x58);
    assert!(offset_of!(FrameHeader, schema_hash_lo) == 0x5C);
    assert!(offset_of!(FrameHeader, cmd_write_pos) == 0x60);
    assert!(offset_of!(FrameHeader, cmd_count) == 0x64);
    assert!(offset_of!(FrameHeader, entity_pool_head) == 0x68);
    assert!(offset_of!(FrameHeader, entity_pool_len) == 0x6C);
    assert!(offset_of!(FrameHeader, dirty_field_mask_lo) == 0x70);
    assert!(offset_of!(FrameHeader, dirty_field_mask_hi) == 0x74);
    assert!(offset_of!(FrameHeader, active_query_count) == 0x78);
    assert!(offset_of!(FrameHeader, flags) == 0x7C);
    assert!(offset_of!(FrameHeader, rng_seed) == 0x80);
    assert!(offset_of!(FrameHeader, rng_state) == 0x84);
    assert!(offset_of!(FrameHeader, rng_dirty) == 0x88);
    assert!(offset_of!(FrameHeader, rng_epoch) == 0x8C);
    assert!(offset_of!(FrameHeader, rng_reserved) == 0x90);
    assert!(offset_of!(FrameHeader, ui_flags) == 0xA0);
    assert!(offset_of!(FrameHeader, control_zones_rev) == 0xA4);
    assert!(offset_of!(FrameHeader, world_change_rev) == 0xA8);
    assert!(offset_of!(FrameHeader, magic_version) == 0xAC);
    assert!(offset_of!(FrameHeader, _reserved) == 0xB0);

    assert!(size_of::<CmdHeader>() == 8);
};
