// The Hermes host loader: the engine's C ABI host (crates/og-host-c) as a
// native shell registers it with Hermes (crates/og-host-c/hermes/shell.cpp),
// `globalThis.__og_host`, every binding symbol. A store package's game runs
// on it (shell.ts), as does the game-frame benchmark (bench/game-frame/hermes.ts).

import type { HostAbi } from "../generated/abi.ts";
import { ARRAYS, type ColumnArray, type HostBinding } from "../runtime.ts";
import type { MemoryColumn } from "../../types/internal.d.ts";
import type { Result } from "../runtime/result.ts";
import { decodeWire } from "../runtime/wire.ts";

declare const __og_host: HostAbi<unknown>;
declare const __og_now: () => number;
declare const __og_column: (address: number, length: number) => ArrayBuffer;

/** The shell's host as the runtime binds it; Hermes has no `performance`, so the shell's clock stands in. */
export function hermesBinding(): HostBinding {
  const g = globalThis as unknown as { performance?: { now(): number } };
  g.performance ??= { now: __og_now };
  const abi = __og_host;
  let shared: ArrayBuffer | null = null;
  const arrays = new Map<number, ColumnArray>();
  return {
    abi,
    name: "hermes",
    shared: () => ({ buffer: (shared ??= abi.og_host_shared() as ArrayBuffer), offset: 0 }),
    // Only the metadata crosses OGWire. The scalar bridge borrows each
    // column's memory and the shell detaches it before that memory moves.
    columns(raw, kinds, count) {
      const answer = decodeWire<Result<MemoryColumn[]>>(raw as Uint8Array);
      if (!answer.ok) return null;
      const columns = answer.value;
      if (columns.length !== kinds.length) throw new Error("column metadata does not match the reflected fields");
      if (arrays.size > 4096) arrays.clear();
      return columns.map((column, i) => {
        const kind = kinds[i]!;
        const ctor = ARRAYS[kind.array];
        const length = count * kind.stride;
        if (!Number.isSafeInteger(column.address) || column.address < 0 ||
            column.length !== length * ctor.BYTES_PER_ELEMENT) {
          throw new Error("column metadata does not match the reflected byte length");
        }
        const known = arrays.get(column.address);
        if (known && known.buffer.byteLength === column.length &&
            known.length === length && known.constructor === ctor) return known;
        const made = new ctor(__og_column(column.address, column.length));
        arrays.set(column.address, made);
        return made;
      });
    },
  };
}
