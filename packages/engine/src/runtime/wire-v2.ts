// Positional Binary Wire v2 (`OGW2`), binary `MQP2` query page reader, and
// structured `OgError` binary decoder (Seam 3 — RFC-00 §2.2A/B, RFC-01 §3.2.2).

import { OgError, errorCodeFromId } from "./error.ts";
import { FH_ERROR_CODE, FH_ERROR_LEN, SCRATCH_OFFSET } from "./frame-header.ts";
import { words } from "./host.ts";
import { rt } from "./state.ts";

export const MQP2_MAGIC = 0x4d51_5032; // "MQP2"
export const OGW2_MAGIC_U32 = 0x3257_474f; // "OGW2" little-endian

const textDecoder = new TextDecoder();
const textEncoder = new TextEncoder();

export interface BinaryArchetypeEntry {
  readonly view: number;
  readonly count: number;
  readonly types: readonly number[];
}

export interface BinaryQueryPage {
  readonly total: number;
  readonly tick: number;
  readonly epoch: number;
  readonly archetypes: readonly BinaryArchetypeEntry[];
}

/**
 * Decodes a binary `MQP2` query page directly from `SHARED_BYTES[SCRATCH_OFFSET..]`
 * using `Uint32Array` loads (zero `TextDecoder`, zero `OGWire` map keys).
 */
export function readMqp2Page(): BinaryQueryPage {
  const w = words();
  const base = SCRATCH_OFFSET >>> 2;
  const magic = w[base]!;
  if (magic !== MQP2_MAGIC) {
    throw new OgError({
      code: "PARSE_FAILED",
      message: `expected MQP2 query page magic 0x${MQP2_MAGIC.toString(16)}, got 0x${magic.toString(16)}`,
    });
  }
  const total = w[base + 1]!;
  const tick = w[base + 2]!;
  const epoch = w[base + 3]!;
  const pageCount = w[base + 4]!;
  let cursor = base + 5;
  const archetypes: BinaryArchetypeEntry[] = new Array(pageCount);
  for (let i = 0; i < pageCount; i++) {
    const view = w[cursor++]!;
    const count = w[cursor++]!;
    const typeCount = w[cursor++]!;
    const types: number[] = new Array(typeCount);
    for (let t = 0; t < typeCount; t++) {
      types[t] = w[cursor++]!;
    }
    archetypes[i] = { view, count, types };
  }
  return { total, tick, epoch, archetypes };
}

/** Little-endian positional binary writer (`OGW2`). */
export class PosWriter {
  #buf: Uint8Array;
  #view: DataView;
  #pos = 0;

  constructor(initialCapacity = 256) {
    this.#buf = new Uint8Array(initialCapacity);
    this.#view = new DataView(this.#buf.buffer);
  }

  #ensure(extra: number): void {
    const need = this.#pos + extra;
    if (need <= this.#buf.length) return;
    let cap = this.#buf.length * 2;
    while (cap < need) cap *= 2;
    const next = new Uint8Array(cap);
    next.set(this.#buf.subarray(0, this.#pos));
    this.#buf = next;
    this.#view = new DataView(next.buffer);
  }

  writeU8(v: number): void {
    this.#ensure(1);
    this.#buf[this.#pos++] = v & 0xff;
  }

  writeU16(v: number): void {
    this.#ensure(2);
    this.#view.setUint16(this.#pos, v, true);
    this.#pos += 2;
  }

  writeU32(v: number): void {
    this.#ensure(4);
    this.#view.setUint32(this.#pos, v >>> 0, true);
    this.#pos += 4;
  }

  writeI32(v: number): void {
    this.#ensure(4);
    this.#view.setInt32(this.#pos, v | 0, true);
    this.#pos += 4;
  }

  writeU64(v: number): void {
    this.#ensure(8);
    const lo = v >>> 0;
    const hi = Math.floor(v / 4_294_967_296) >>> 0;
    this.#view.setUint32(this.#pos, lo, true);
    this.#view.setUint32(this.#pos + 4, hi, true);
    this.#pos += 8;
  }

  writeF32(v: number): void {
    this.#ensure(4);
    this.#view.setFloat32(this.#pos, v, true);
    this.#pos += 4;
  }

  writeF64(v: number): void {
    this.#ensure(8);
    this.#view.setFloat64(this.#pos, v, true);
    this.#pos += 8;
  }

  writeBytes(bytes: Uint8Array): void {
    this.writeU32(bytes.length);
    this.#ensure(bytes.length);
    this.#buf.set(bytes, this.#pos);
    this.#pos += bytes.length;
  }

  writeStr(s: string): void {
    this.writeBytes(textEncoder.encode(s));
  }

  finish(): Uint8Array {
    return this.#buf.slice(0, this.#pos);
  }
}

/** Little-endian positional binary reader (`OGW2`). */
export class PosReader {
  readonly #bytes: Uint8Array;
  readonly #view: DataView;
  #pos: number;

  constructor(bytes: Uint8Array, offset = 0) {
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    this.#pos = offset;
  }

  readU8(): number {
    return this.#bytes[this.#pos++]!;
  }

  readBool(): boolean {
    return this.readU8() !== 0;
  }

  readU32(): number {
    const v = this.#view.getUint32(this.#pos, true);
    this.#pos += 4;
    return v;
  }

  readU64(): number {
    const lo = this.#view.getUint32(this.#pos, true);
    const hi = this.#view.getUint32(this.#pos + 4, true);
    this.#pos += 8;
    return lo + hi * 4_294_967_296;
  }

  readStr(): string {
    const len = this.readU32();
    const slice = this.#bytes.subarray(this.#pos, this.#pos + len);
    this.#pos += len;
    return textDecoder.decode(slice);
  }

  readOptStr(): string | undefined {
    return this.readBool() ? this.readStr() : undefined;
  }

  readOptU64(): number | undefined {
    return this.readBool() ? this.readU64() : undefined;
  }
}

/** Decodes a structured `OgError` written by Rust into `SHARED_BYTES[SCRATCH_OFFSET..]`. */
export function readScratchError(): OgError {
  const w = words();
  const codeId = w[FH_ERROR_CODE]!;
  const len = w[FH_ERROR_LEN]!;
  if (len < 8) {
    return new OgError({ code: errorCodeFromId(codeId), message: "engine refused operation" });
  }
  const slice = rt.sharedBytes.subarray(SCRATCH_OFFSET, SCRATCH_OFFSET + len);
  const r = new PosReader(slice);
  const magic = r.readU32();
  if (magic !== OGW2_MAGIC_U32) {
    return new OgError({ code: errorCodeFromId(codeId), message: "malformed OGW2 error payload" });
  }
  const code = errorCodeFromId(r.readU32());
  const message = r.readStr();
  const hint = r.readOptStr();
  const entity = r.readOptU64();
  const component = r.readOptStr();
  const system = r.readOptStr();
  return new OgError({
    code,
    message,
    ...(hint !== undefined ? { hint } : {}),
    ...(entity !== undefined ? { entity } : {}),
    ...(component !== undefined ? { component } : {}),
    ...(system !== undefined ? { system } : {}),
  });
}
