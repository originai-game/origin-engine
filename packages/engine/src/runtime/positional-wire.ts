// Binary `MQP2` query page reader (`SHARED_BYTES[SCRATCH_OFFSET..]`).

import { OgError } from "./error.ts";
import { SCRATCH_OFFSET } from "./frame-header.ts";
import { words } from "./host.ts";

export const MQP2_MAGIC = 0x4d51_5032; // "MQP2"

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
