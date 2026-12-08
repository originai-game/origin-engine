// Zero-FFI FrameHeader UI sync, binary PatchOp encoding (`CMD_UI_PATCH_SLICE 0x000B`),
// and on-demand `DISPATCH_UI_CHECKPOINT_CAPTURE = 5` helpers (RFC-04 §3.1-3.3).

import type { UiEventKind, UiHostTag, UiOp } from "../../types/internal.d.ts";

export const CMD_UI_PATCH_SLICE = 0x000b;
import {
  CMD_BUF_CAP,
  CMD_BUF_OFFSET,
  FH_CMD_COUNT,
  FH_CMD_WRITE_POS,
  FH_CONTROL_ZONES_REV,
  FH_FLAGS,
  FH_LAYOUT_REV,
  FH_LOCALE_REV,
  FH_MAGIC_VERSION,
  FH_STORE_RESTORED_REV,
  FH_UI_EVENTS_PENDING,
  FH_UI_FLAGS,
  FH_VIEWPORT_REV,
  FRAME_FLAG_COMMANDS_ENABLED,
  FRAME_FLAG_IN_SYSTEM,
  FRAME_HEADER_MAGIC_VERSION,
} from "./frame-header.ts";
import { words } from "./host.ts";
import { rt } from "./state.ts";

/** Canonical `FrameHeader.dispatch_kind` value for on-demand UI store checkpoint capture. */
export const FRAME_DISPATCH_UI_CHECKPOINT_CAPTURE = 5;

const textEncoder = new TextEncoder();

/** Returns true when a host is bound and the shared 256-byte FrameHeader is active. */
export function isFrameHeaderActive(): boolean {
  if (!rt.host) return false;
  return words()[FH_MAGIC_VERSION] === FRAME_HEADER_MAGIC_VERSION;
}

/** O(1) zero-FFI check for pending retained-tree UI events (`FrameHeader.ui_events_pending`). */
export function hasPendingUiEvents(): boolean {
  return (words()[FH_UI_EVENTS_PENDING]! >>> 0) !== 0;
}

/** O(1) zero-FFI read of `FrameHeader.store_restored_rev`. */
export function readStoreRestoredRev(): number {
  return words()[FH_STORE_RESTORED_REV]! >>> 0;
}

/** O(1) zero-FFI snapshot of UI revision counters and flags from `FrameHeader`. */
export function readUiHeaderRevs(): {
  readonly localeRev: number;
  readonly viewportRev: number;
  readonly layoutRev: number;
  readonly uiEventsPending: number;
  readonly storeRestoredRev: number;
  readonly uiFlags: number;
  readonly controlZonesRev: number;
} {
  const w = words();
  return {
    localeRev: w[FH_LOCALE_REV]! >>> 0,
    viewportRev: w[FH_VIEWPORT_REV]! >>> 0,
    layoutRev: w[FH_LAYOUT_REV]! >>> 0,
    uiEventsPending: w[FH_UI_EVENTS_PENDING]! >>> 0,
    storeRestoredRev: w[FH_STORE_RESTORED_REV]! >>> 0,
    uiFlags: w[FH_UI_FLAGS]! >>> 0,
    controlZonesRev: w[FH_CONTROL_ZONES_REV]! >>> 0,
  };
}

// ── Binary PatchOp codec (matches `crates/og-ui/src/ops_codec.rs`) ────────

const TAG_CODE: Readonly<Record<UiHostTag, number>> = {
  view: 0,
  text: 1,
  image: 2,
  scroll: 3,
  input: 4,
  icon: 5,
  line: 6,
  effect: 7,
  path: 8,
};

const EVENT_CODE: Readonly<Record<UiEventKind, number>> = {
  press: 0,
  tap: 1,
  pointerDown: 2,
  pointerMove: 3,
  pointerEnter: 4,
  pointerLeave: 5,
  pointerUp: 6,
  wheel: 7,
  focus: 8,
  blur: 9,
  key: 10,
  change: 11,
  action: 12,
  longPress: 13,
  hold: 14,
  dragStart: 15,
  dragMove: 16,
  dragEnd: 17,
  drop: 18,
  pinch: 19,
  rotate: 20,
  swipe: 21,
  contextMenu: 22,
  scroll: 23,
  agent: 24,
  layout: 25,
  arrive: 26,
  cue: 27,
};

const SCALAR_PROP_CODE: Readonly<Record<string, number>> = {
  directOpacity: 0,
  scaleX: 1,
  scaleY: 2,
  translateX: 3,
  translateY: 4,
  rotateRad: 5,
  wipe: 6,
  hold: 7,
  scrollLeft: 8,
  scrollTop: 9,
  delay: 10,
};

const BOOL_PROP_CODE: Readonly<Record<string, number>> = {
  disabled: 0,
  selected: 1,
  checked: 2,
  expanded: 3,
  busy: 4,
  invalid: 5,
  modal: 6,
};

// Tri-state ARIA props distinguish explicit `"false"` (e.g. collapsed/unchecked) from unset `""`.
const TRISTATE_ARIA_PROPS = new Set(["selected", "checked", "expanded"]);

class ByteWriter {
  private buf: Uint8Array;
  private view: DataView;
  private len = 0;

  constructor(initialCapacity = 256) {
    this.buf = new Uint8Array(initialCapacity);
    this.view = new DataView(this.buf.buffer);
  }

  private ensure(extra: number): void {
    const need = this.len + extra;
    if (need <= this.buf.byteLength) return;
    let cap = this.buf.byteLength;
    while (cap < need) cap *= 2;
    const next = new Uint8Array(cap);
    next.set(this.buf.subarray(0, this.len), 0);
    this.buf = next;
    this.view = new DataView(next.buffer);
  }

  u8(v: number): void {
    this.ensure(1);
    this.buf[this.len++] = v & 0xff;
  }

  u32(v: number): void {
    this.ensure(4);
    this.view.setUint32(this.len, v >>> 0, true);
    this.len += 4;
  }

  f32(v: number): void {
    this.ensure(4);
    this.view.setFloat32(this.len, v, true);
    this.len += 4;
  }

  str(s: string): void {
    const encoded = s.length > 0 ? textEncoder.encode(s) : new Uint8Array(0);
    this.u32(encoded.byteLength);
    if (encoded.byteLength > 0) {
      this.ensure(encoded.byteLength);
      this.buf.set(encoded, this.len);
      this.len += encoded.byteLength;
    }
  }

  finish(): Uint8Array {
    return this.buf.subarray(0, this.len);
  }
}

/**
 * Encodes retained UI ops into compact binary `PatchOp` bytes (`crates/og-ui/src/ops_codec.rs`).
 * Returns `null` if the batch contains ops requiring the full OGWire `og_engine_ui_patch` path
 * (e.g. `setMaterial` or `control`).
 */
export function encodePatchOpSlice(ops: readonly UiOp[]): Uint8Array | null {
  const w = new ByteWriter(4 + ops.length * 16);
  w.u32(ops.length);
  for (const op of ops) {
    switch (op.op) {
      case "create":
        w.u8(0x01);
        w.u32(op.id);
        w.u8(TAG_CODE[op.tag]);
        break;
      case "createText":
        w.u8(0x02);
        w.u32(op.id);
        w.str(op.text);
        break;
      case "setText":
        w.u8(0x03);
        w.u32(op.id);
        w.str(op.text);
        break;
      case "setClass":
        w.u8(0x04);
        w.u32(op.id);
        w.str(op.text);
        break;
      case "setStyle":
        w.u8(0x05);
        w.u32(op.id);
        w.str(op.text);
        break;
      case "setProp": {
        if (op.name === "contentClass") {
          w.u8(0x06);
          w.u32(op.id);
          w.str(op.value);
          break;
        }
        const scalarCode = SCALAR_PROP_CODE[op.name];
        if (scalarCode !== undefined && op.value.length > 0) {
          const num = Number(op.value);
          if (Number.isFinite(num)) {
            w.u8(0x07);
            w.u32(op.id);
            w.u8(scalarCode);
            w.f32(num);
            break;
          }
        }
        const boolCode = BOOL_PROP_CODE[op.name];
        if (
          boolCode !== undefined &&
          (op.value === "true" || op.value === "" || (op.value === "false" && !TRISTATE_ARIA_PROPS.has(op.name)))
        ) {
          w.u8(0x08);
          w.u32(op.id);
          w.u8(boolCode);
          w.u8(op.value === "true" ? 1 : 0);
          break;
        }
        w.u8(0x09);
        w.u32(op.id);
        w.str(op.name);
        w.str(op.value);
        break;
      }
      case "listen":
        w.u8(0x0a);
        w.u32(op.id);
        w.u8(EVENT_CODE[op.event]);
        w.u8(op.on ? 1 : 0);
        break;
      case "insert":
        w.u8(0x0b);
        w.u32(op.parent);
        w.u32(op.child);
        w.u32(op.before);
        break;
      case "remove":
        w.u8(0x0c);
        w.u32(op.parent);
        w.u32(op.child);
        break;
      case "release":
        w.u8(0x0d);
        w.u32(op.id);
        break;
      case "placeholder":
        w.u8(0x0e);
        w.u32(op.id);
        break;
      case "strings":
        w.u8(0x0f);
        w.str(op.id);
        break;
      case "refresh":
        w.u8(0x10);
        w.u8(op.begin ? 1 : 0);
        break;
      case "setPoints":
        w.u8(0x11);
        w.u32(op.id);
        w.u32(op.points.length);
        for (const p of op.points) {
          w.f32(p.x);
          w.f32(p.y);
        }
        break;
      case "setViewBox":
        w.u8(0x12);
        w.u32(op.id);
        if (op.bounds) {
          w.u8(1);
          w.f32(op.bounds.x);
          w.f32(op.bounds.y);
          w.f32(op.bounds.width);
          w.f32(op.bounds.height);
        } else {
          w.u8(0);
        }
        break;
      default:
        // `setMaterial` and `control` use the full OGWire `og_engine_ui_patch` path.
        return null;
    }
  }
  return w.finish();
}

/**
 * Attempts to append `ops` as a `CMD_UI_PATCH_SLICE (0x000B)` command directly into
 * `SHARED_BYTES[0x5100..]` (`TickCommandBuffer`) with zero FFI calls.
 * Returns `true` if queued into the command buffer, or `false` if the caller should
 * flush synchronously via `og_engine_ui_patch`.
 */
export function pushUiPatchToCommandBuffer(ops: readonly UiOp[]): boolean {
  if (ops.length === 0 || !isFrameHeaderActive()) return false;
  const w = words();
  const mask = FRAME_FLAG_COMMANDS_ENABLED | FRAME_FLAG_IN_SYSTEM;
  if ((w[FH_FLAGS]! & mask) !== mask) return false;
  const encoded = encodePatchOpSlice(ops);
  if (!encoded) return false;
  const payloadLen = 4 + encoded.byteLength;
  const stride = ((8 + payloadLen + 7) & ~7) >>> 0;
  const pos = w[FH_CMD_WRITE_POS]!;
  if (pos + stride > CMD_BUF_CAP) return false;
  const base = CMD_BUF_OFFSET + pos;
  rt.sharedView.setUint16(base, CMD_UI_PATCH_SLICE, true);
  rt.sharedView.setUint16(base + 2, 0, true);
  rt.sharedView.setUint32(base + 4, payloadLen >>> 0, true);
  rt.sharedView.setUint32(base + 8, encoded.byteLength >>> 0, true);
  rt.sharedBytes.set(encoded, base + 12);
  const end = base + 8 + payloadLen;
  const alignedEnd = base + stride;
  for (let i = end; i < alignedEnd; i++) rt.sharedBytes[i] = 0;
  w[FH_CMD_WRITE_POS] = (pos + stride) >>> 0;
  w[FH_CMD_COUNT] = (w[FH_CMD_COUNT]! + 1) >>> 0;
  return true;
}
