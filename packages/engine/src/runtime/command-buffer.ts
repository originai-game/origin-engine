// Shared-memory 12-opcode 8B-aligned TickCommandBuffer encoder (`SHARED_BYTES[0x5100..0x40000)`).
// Matches `crates/og-api/src/shared_layout.rs` and `crates/og-runtime/src/data_plane/command_buffer.rs`.

import {
  CMD_BUF_CAP,
  CMD_BUF_OFFSET,
  FH_CMD_COUNT,
  FH_CMD_WRITE_POS,
} from "./frame-header.ts";
import { words } from "./host.ts";
import { rt } from "./state.ts";
import { readScratchError } from "./positional-wire.ts";

export const CMD_SPAWN = 0x0001;
export const CMD_INSERT_COMP = 0x0002;
export const CMD_SET_COMP_MASK = 0x0003;
export const CMD_REMOVE_COMP = 0x0004;
export const CMD_DESPAWN = 0x0005;
export const CMD_EMIT_EVENT = 0x0006;
export const CMD_SET_RESOURCE_MASK = 0x0007;
export const CMD_AUDIO_OP = 0x0008;
export const CMD_RENDER_IMMEDIATE = 0x0009;
export const CMD_PHYSICS_OP = 0x000a;
export const CMD_UI_PATCH_SLICE = 0x000b;
export const CMD_TAG_OP = 0x000c;

const textEncoder = new TextEncoder();

export type FlushFn = () => number;

/**
 * Encodes batched ECS/audio/render/physics/UI commands directly into `SHARED_BYTES[0x5100..]`,
 * auto-flushing when remaining capacity is insufficient for the next command.
 */
export class TickCommandEncoder {
  readonly #flush: FlushFn;

  constructor(flush: FlushFn) {
    this.#flush = flush;
  }

  get pendingCount(): number {
    return words()[FH_CMD_COUNT]!;
  }

  /** Flushes all queued commands to Rust; throws structured `OgError` on failure. */
  flush(): void {
    const w = words();
    if (w[FH_CMD_COUNT]! === 0 || w[FH_CMD_WRITE_POS]! === 0) return;
    const status = this.#flush();
    if (status < 0) {
      throw readScratchError();
    }
  }

  #begin(opcode: number, flags: number, payloadLen: number): number {
    const stride = ((8 + payloadLen + 7) & ~7) >>> 0;
    const w = words();
    if (w[FH_CMD_WRITE_POS]! + stride > CMD_BUF_CAP) {
      this.flush();
    }
    const pos = w[FH_CMD_WRITE_POS]!;
    const base = CMD_BUF_OFFSET + pos;
    rt.sharedView.setUint16(base, opcode, true);
    rt.sharedView.setUint16(base + 2, flags, true);
    rt.sharedView.setUint32(base + 4, payloadLen >>> 0, true);
    // Zero alignment padding tail for determinism.
    const end = base + 8 + payloadLen;
    const alignedEnd = base + stride;
    for (let i = end; i < alignedEnd; i++) rt.sharedBytes[i] = 0;
    w[FH_CMD_WRITE_POS] = (pos + stride) >>> 0;
    w[FH_CMD_COUNT] = (w[FH_CMD_COUNT]! + 1) >>> 0;
    return base + 8;
  }

  #writeU64(off: number, value: number): void {
    const lo = value >>> 0;
    const hi = Math.floor(value / 4_294_967_296) >>> 0;
    rt.sharedView.setUint32(off, lo, true);
    rt.sharedView.setUint32(off + 4, hi, true);
  }

  pushSpawn(
    preEntity: number,
    name: string,
    components: readonly { readonly schemaId: number; readonly bytes: Uint8Array }[],
  ): void {
    const nameBytes = name.length > 0 ? textEncoder.encode(name) : new Uint8Array(0);
    let payloadLen = 8 + 2 + 2 + nameBytes.length;
    for (const c of components) payloadLen += 8 + c.bytes.length;
    let off = this.#begin(CMD_SPAWN, 0, payloadLen);
    this.#writeU64(off, preEntity);
    off += 8;
    rt.sharedView.setUint16(off, components.length, true);
    off += 2;
    rt.sharedView.setUint16(off, nameBytes.length, true);
    off += 2;
    if (nameBytes.length > 0) {
      rt.sharedBytes.set(nameBytes, off);
      off += nameBytes.length;
    }
    for (const c of components) {
      rt.sharedView.setUint32(off, c.schemaId >>> 0, true);
      rt.sharedView.setUint32(off + 4, c.bytes.length >>> 0, true);
      off += 8;
      rt.sharedBytes.set(c.bytes, off);
      off += c.bytes.length;
    }
  }

  pushInsertComp(entity: number, schemaId: number, packedBytes: Uint8Array): void {
    const off = this.#begin(CMD_INSERT_COMP, 0, 16 + packedBytes.length);
    this.#writeU64(off, entity);
    rt.sharedView.setUint32(off + 8, schemaId >>> 0, true);
    rt.sharedView.setUint32(off + 12, packedBytes.length >>> 0, true);
    rt.sharedBytes.set(packedBytes, off + 16);
  }

  pushSetCompMask(
    entity: number,
    schemaId: number,
    maskLo: number,
    maskHi: number,
    packedBytes: Uint8Array,
  ): void {
    const off = this.#begin(CMD_SET_COMP_MASK, 0, 24 + packedBytes.length);
    this.#writeU64(off, entity);
    rt.sharedView.setUint32(off + 8, schemaId >>> 0, true);
    rt.sharedView.setUint32(off + 12, maskLo >>> 0, true);
    rt.sharedView.setUint32(off + 16, maskHi >>> 0, true);
    rt.sharedView.setUint32(off + 20, packedBytes.length >>> 0, true);
    rt.sharedBytes.set(packedBytes, off + 24);
  }

  pushRemoveComp(entity: number, schemaId: number): void {
    const off = this.#begin(CMD_REMOVE_COMP, 0, 12);
    this.#writeU64(off, entity);
    rt.sharedView.setUint32(off + 8, schemaId >>> 0, true);
  }

  pushDespawn(entity: number, recursive = true): void {
    const off = this.#begin(CMD_DESPAWN, 0, 16);
    this.#writeU64(off, entity);
    rt.sharedView.setUint32(off + 8, recursive ? 1 : 0, true);
    rt.sharedView.setUint32(off + 12, 0, true);
  }

  pushEmitEvent(eventSchemaId: number, packedBytes: Uint8Array): void {
    const off = this.#begin(CMD_EMIT_EVENT, 0, 8 + packedBytes.length);
    rt.sharedView.setUint32(off, eventSchemaId >>> 0, true);
    rt.sharedView.setUint32(off + 4, packedBytes.length >>> 0, true);
    rt.sharedBytes.set(packedBytes, off + 8);
  }

  pushSetResourceMask(
    resSchemaId: number,
    maskLo: number,
    maskHi: number,
    packedBytes: Uint8Array,
  ): void {
    const off = this.#begin(CMD_SET_RESOURCE_MASK, 0, 20 + packedBytes.length);
    rt.sharedView.setUint32(off, resSchemaId >>> 0, true);
    rt.sharedView.setUint32(off + 4, 0, true);
    rt.sharedView.setUint32(off + 8, maskLo >>> 0, true);
    rt.sharedView.setUint32(off + 12, maskHi >>> 0, true);
    rt.sharedView.setUint32(off + 16, packedBytes.length >>> 0, true);
    rt.sharedBytes.set(packedBytes, off + 20);
  }

  pushTagOp(entity: number, tagSchemaId: number, set: boolean): void {
    const off = this.#begin(CMD_TAG_OP, 0, 16);
    this.#writeU64(off, entity);
    rt.sharedView.setUint32(off + 8, tagSchemaId >>> 0, true);
    rt.sharedView.setUint32(off + 12, set ? 1 : 0, true);
  }

  pushUiPatchSlice(patchBytes: Uint8Array): void {
    const off = this.#begin(CMD_UI_PATCH_SLICE, 0, 4 + patchBytes.length);
    rt.sharedView.setUint32(off, patchBytes.length >>> 0, true);
    rt.sharedBytes.set(patchBytes, off + 4);
  }
}
