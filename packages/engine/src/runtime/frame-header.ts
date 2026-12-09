// 256-byte FrameHeader view (`SHARED_BYTES[0x0000..0x0100)`) and 32B local Mulberry32 RngSlot.

import { words } from "./host.ts";
import { rt } from "./state.ts";

// Exact byte/word offsets matching `crates/og-api/src/shared_layout.rs`.
export const SHARED_TOTAL_BYTES = 262_144;
export const FRAME_HEADER_BYTES = 256;
export const SCRATCH_OFFSET = 0x0100;
export const SCRATCH_LEN = 16_384;
export const CMD_BUF_OFFSET = 0x4100;
export const CMD_BUF_CAP = SHARED_TOTAL_BYTES - CMD_BUF_OFFSET;
export const FRAME_HEADER_MAGIC_VERSION = 0x4f47_0200;

// FrameHeader u32 word indices (byte offset >> 2).
export const FH_LOCALE_REV = 0;                 // 0x00
export const FH_VIEWPORT_REV = 1;               // 0x04
export const FH_LAYOUT_REV = 2;                 // 0x08
export const FH_UI_EVENTS_PENDING = 3;          // 0x0C
export const FH_STORE_RESTORED_REV = 4;         // 0x10
export const FH_PENDING_PLATFORM_MSGS = 5;      // 0x14
export const FH_PENDING_RESIDENCY_COMMITS = 6;  // 0x18
export const FH_LAYOUT_EPOCH = 7;               // 0x1C
export const FH_WORLD_TICK_LO = 8;              // 0x20
export const FH_WORLD_TICK_HI = 9;              // 0x24
export const FH_SIM_TIME_OFF = 0x28;            // f64
export const FH_DT_OFF = 0x30;                  // f64
export const FH_TIME_SCALE_OFF = 0x38;          // f64
export const FH_DISPATCH_KIND = 16;             // 0x40
export const FH_SYSTEM_ID = 17;                 // 0x44
export const FH_HOOK_ENTITY_LO = 18;            // 0x48
export const FH_HOOK_ENTITY_HI = 19;            // 0x4C
export const FH_REPLY_STATUS = 20;              // 0x50 (i32)
export const FH_ERROR_CODE = 21;                // 0x54
export const FH_ERROR_LEN = 22;                 // 0x58
export const FH_SCHEMA_HASH_LO = 23;            // 0x5C
export const FH_CMD_WRITE_POS = 24;             // 0x60
export const FH_CMD_COUNT = 25;                 // 0x64
export const FH_DIRTY_MASK_LO = 28;             // 0x70
export const FH_DIRTY_MASK_HI = 29;             // 0x74
export const FH_ACTIVE_QUERY_COUNT = 30;        // 0x78
export const FH_FLAGS = 31;                     // 0x7C
export const FH_RNG_SEED = 32;                  // 0x80
export const FH_RNG_STATE = 33;                 // 0x84
export const FH_RNG_DIRTY = 34;                 // 0x88
export const FH_RNG_EPOCH = 35;                 // 0x8C
export const FH_UI_FLAGS = 40;                  // 0xA0
export const FH_CONTROL_ZONES_REV = 41;         // 0xA4
export const FH_WORLD_CHANGE_REV = 42;          // 0xA8
export const FH_MAGIC_VERSION = 43;             // 0xAC
export const FH_HIT_STOP_TICKS = 44;            // 0xB0
export const FH_SCALED_DT_OFF = 0xB8;           // f64
export const FH_SCALED_ELAPSED_OFF = 0xC0;      // f64

// pending_platform_msgs bit constants (`0x14 / w[5]`).
export const PENDING_PLATFORM = 1 << 0;
export const PENDING_SERVER = 1 << 1;
export const PENDING_ROOM = 1 << 2;
export const PENDING_SHARED = 1 << 3;
export const PENDING_LOG = 1 << 4;
export const PENDING_INSPECTOR = 1 << 5;

// ui_flags bit constants (`0xA0 / w[40]`).
export const UI_FLAG_MOUNTED = 1 << 0;
export const UI_FLAG_TEXT_FOCUSED = 1 << 1;
export const UI_FLAG_HAS_MODAL = 1 << 2;
export const UI_FLAG_HIGH_CONTRAST = 1 << 3;
export const UI_FLAG_REDUCED_MOTION = 1 << 4;
export const UI_FLAG_COARSE_POINTER = 1 << 5;
export const UI_FLAG_POINTER_CAPTURED = 1 << 6;

// flags bit constants (`0x7C / w[31]`).
export const FRAME_FLAG_RNG_WRITABLE = 1 << 0;
export const FRAME_FLAG_COMMANDS_ENABLED = 1 << 1;
export const FRAME_FLAG_IN_SYSTEM = 1 << 2;

export interface FrameRevs {
  readonly localeRev: number;
  readonly viewportRev: number;
  readonly layoutRev: number;
  readonly uiEventsPending: number;
  readonly storeRestoredRev: number;
  readonly pendingPlatformMsgs: number;
  readonly pendingResidencyCommits: number;
  readonly uiFlags: number;
  readonly worldChangeRev: number;
}

/** O(1) zero-FFI snapshot of Seam 2 revision & dirty counters from `FrameHeader`. */
export function readFrameRevs(): FrameRevs {
  const w = words();
  return {
    localeRev: w[FH_LOCALE_REV]!,
    viewportRev: w[FH_VIEWPORT_REV]!,
    layoutRev: w[FH_LAYOUT_REV]!,
    uiEventsPending: w[FH_UI_EVENTS_PENDING]!,
    storeRestoredRev: w[FH_STORE_RESTORED_REV]!,
    pendingPlatformMsgs: w[FH_PENDING_PLATFORM_MSGS]!,
    pendingResidencyCommits: w[FH_PENDING_RESIDENCY_COMMITS]!,
    uiFlags: w[FH_UI_FLAGS]!,
    worldChangeRev: w[FH_WORLD_CHANGE_REV]!,
  };
}

/** O(1) check for RFC-06 `useRecord` / `useResource` idle skipping. */
export function worldChangeRev(): number {
  return words()[FH_WORLD_CHANGE_REV]!;
}

/** O(1) bitmask of non-empty host queues (`PENDING_*`). */
export function pendingBits(): number {
  return words()[FH_PENDING_PLATFORM_MSGS]!;
}

/** Zero-OGWire read of `SystemTimeScale` packed in `FrameHeader` (`0x38`, `0xB0..0xC8`). */
export function readSystemTimeScale(): {
  scale: number;
  hitStopTicks: number;
  scaledDt: number;
  scaledElapsed: number;
} {
  const w = words();
  const dv = rt.sharedView;
  return {
    scale: dv.getFloat64(FH_TIME_SCALE_OFF, true),
    hitStopTicks: w[FH_HIT_STOP_TICKS]!,
    scaledDt: dv.getFloat64(FH_SCALED_DT_OFF, true),
    scaledElapsed: dv.getFloat64(FH_SCALED_ELAPSED_OFF, true),
  };
}

/** Writes the 64-bit component dirty field mask (`0x70..0x78`) for in-place component writes. */
export function setDirtyFieldMask(lo: number, hi: number): void {
  const w = words();
  w[FH_DIRTY_MASK_LO] = lo >>> 0;
  w[FH_DIRTY_MASK_HI] = hi >>> 0;
}

/**
 * Local deterministic Mulberry32 step operating directly on `FrameHeader::rng_state` (`0x84`).
 * Bit-for-bit identical to `crates/og-core/src/rng.rs:77-83` (`og_core::Rng::next_u32`).
 * Returns `null` if the slot is not currently published as writable.
 */
export function localRngNextU32(): number | null {
  const w = words();
  if ((w[FH_FLAGS]! & FRAME_FLAG_RNG_WRITABLE) === 0) return null;
  const nextState = (w[FH_RNG_STATE]! + 0x9e37_79b9) >>> 0;
  w[FH_RNG_STATE] = nextState;
  w[FH_RNG_DIRTY] = 1;
  let value = nextState;
  value = Math.imul(value ^ (value >>> 15), value | 1) >>> 0;
  value = (value ^ ((value + Math.imul(value ^ (value >>> 7), value | 61)) >>> 0)) >>> 0;
  return (value ^ (value >>> 14)) >>> 0;
}

/** Uniform `[0, 1)` draw from the local 32B `RngSlot`, bit-identical to Rust `Rng::next_f64`. */
export function localRngNextF64(): number | null {
  const u = localRngNextU32();
  return u === null ? null : u / 4_294_967_296;
}
