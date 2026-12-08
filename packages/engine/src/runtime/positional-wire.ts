// Positional Binary Wire v2 (`OGW2`), binary `MQP2` query page reader, and
// structured `OgError` binary decoder (Seam 3 — RFC-00 §2.2A/B, RFC-01 §3.2.2).

import { OgError, errorCodeFromId } from "./error.ts";
import { FH_ERROR_CODE, FH_ERROR_LEN, SCRATCH_OFFSET } from "./frame-header.ts";
import { words } from "./host.ts";
import { rt } from "./state.ts";

export const MQP2_MAGIC = 0x4d51_5032; // "MQP2"
export const OGW2_MAGIC_U32 = 0x3257_474f; // "OGW2" little-endian

const textDecoder = new TextDecoder();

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
export function readMqpPage(): BinaryQueryPage {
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
