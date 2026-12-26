import type { Token } from "./declare.ts";
import { abi } from "./host.ts";
import { localRngNextF64 } from "./frame-header.ts";
import { decodeField, encodeField } from "./record-bytes.ts";
import { type Result } from "./result.ts";
import { rt } from "./state.ts";
import { checkAccess } from "./views.ts";
import { decodeWire, encodeWire } from "./wire.ts";
import { type Custom, RngStream, type World, resourceMethods } from "../generated/calls.ts";
import type { PackedLayoutField, ResourceCopy, ResourceLayout } from "../../types/index.d.ts";

// ── resources as live values ──────────────────────────────────────────────
//
// A resource handle is a typed view of the resource's packed record: the
// runtime keeps one copy of each record's bytes per world, shared by every
// handle of it, and a field read or write is a DataView access at the
// field's offset, no wire codec. The copy is fetched again (one engine call
// answering the bytes) only when an engine call or a dispatch happened since
// it was read, the only times the engine can change a resource; writes mark
// it dirty and are flushed in one call before the next engine call, at the
// end of the system or command that made them, and at once outside game
// code. So two handles agree, a read after an engine call sees the engine's
// value, and the engine sees every write before it can read the resource:
// the world (and its hash) is what writing field by field gave.

/** One world's copy of one resource's bytes. */
interface RecordCopy {
  readonly world: number;
  readonly name: string;
  layout: ResourceLayout;
  /** A copy of the packed native memory, without transport metadata. */
  bytes: Uint8Array;
  view: DataView;
  /** `engineCalls` when the bytes were the engine's; -1: never. */
  at: number;
  /** The engine's write clock for the resource when the bytes were its (ResourceCopy.written); 0: none known. */
  written: number;
  dirty: boolean;
  handle: object | null;
}

/** Per world, per resource: its copy, or null for one read through OGWire. */
const records = new Map<number, Map<string, RecordCopy | null>>();
export const dirtyRecords: RecordCopy[] = [];

export function forgetRecords(world: number): void {
  records.delete(world);
  for (let i = dirtyRecords.length - 1; i >= 0; i--) if (dirtyRecords[i]!.world === world) dirtyRecords.splice(i, 1);
}

function writeRecord(r: RecordCopy): void {
  r.dirty = false;
  // The write moves the engine's clock: the next read copies the bytes again.
  r.written = 0;
  const answer = decodeWire<Result<void>>(rt.host!.abi.og_engine_write_resource_bytes(r.world, r.name, encodeWire({ epoch: r.layout.epoch, bytes: r.bytes } satisfies ResourceCopy)));
  rt.engineCalls++;
  if (!answer.ok) {
    r.at = -1;
    throw new Error(`${r.name}: ${answer.reason}`);
  }
  r.at = rt.engineCalls;
}

/** Writes every dirty record back, oldest first; throws the first refusal after writing the rest. */
export function flushRecords(): void {
  let first: unknown = null;
  for (const r of dirtyRecords.splice(0)) {
    try {
      writeRecord(r);
    } catch (e) {
      first ??= e;
    }
  }
  if (first !== null) throw first;
}

function recordLayout(world: number, name: string): ResourceLayout | null {
  const answer = decodeWire<Result<ResourceLayout>>(rt.host!.abi.og_engine_resource_layout(world, name));
  return answer.ok ? answer.value : null;
}

/** The world's copy of a resource with a byte layout, or null for one read through OGWire (og.Time, og.Rng). */
export function recordOf(world: number, name: string): RecordCopy | null {
  let byName = records.get(world);
  if (!byName) records.set(world, (byName = new Map()));
  const known = byName.get(name);
  if (known !== undefined) return known;
  const layout = recordLayout(world, name);
  // An unregistered name is asked again next time (a reload may declare it).
  if (!layout) {
    if (name === "og.Time" || name === "og.Rng") byName.set(name, null);
    return null;
  }
  const bytes = new Uint8Array(layout.size);
  const r: RecordCopy = { world, name, layout, bytes, view: new DataView(bytes.buffer), at: -1, written: 0, dirty: false, handle: null };
  byName.set(name, r);
  return r;
}

/** Brings the copy up to the engine's value when an engine call happened since; false when the engine refused. */
export function refresh(r: RecordCopy): boolean {
  if (r.dirty || r.at === rt.engineCalls) return true;
  // The clock the copy was read at: the engine answers no bytes while nothing has written the resource since.
  const answer = decodeWire<Result<ResourceCopy>>(rt.host!.abi.og_engine_read_resource(r.world, r.name, r.written));
  if (!answer.ok) return false;
  const { epoch, written = 0, bytes: fetched } = answer.value;
  if (written !== 0 && written === r.written && epoch === r.layout.epoch) {
    r.at = rt.engineCalls;
    return true;
  }
  // Unchanged under a layout declared again (a reload): read the bytes whole.
  if (fetched.length === 0 && r.written !== 0) {
    r.written = 0;
    return refresh(r);
  }
  if (epoch !== r.layout.epoch || fetched.length !== r.layout.size) {
    // A reload or a new engine declared the layouts again.
    const layout = recordLayout(r.world, r.name);
    if (!layout || fetched.length !== layout.size) return false;
    r.layout = layout;
    // The next world.resource hands out a handle with the new fields.
    r.handle = null;
  }
  // Into the copy's own buffer: no allocation from one read to the next, and
  // what is written back is memory the runtime made (a host's external
  // buffer crosses back slower).
  if (r.bytes.length !== fetched.length) {
    r.bytes = new Uint8Array(fetched.length);
    r.view = new DataView(r.bytes.buffer);
  }
  r.bytes.set(fetched);
  r.at = rt.engineCalls;
  r.written = written;
  return true;
}

/** The handle of a resource read through its packed bytes, shared by every `world.resource` of it. */
export function recordHandle(world: World, r: RecordCopy): object {
  if (r.handle) return r.handle;
  const id = world.id;
  const name = r.name;
  const out: Record<string, unknown> = {};
  const fields = r.layout.fields;
  for (let i = 0; i < fields.length; i++) {
    const key = fields[i]!.name;
    // The field by name in the copy's current layout (a reload may move it).
    const field = (): PackedLayoutField => {
      const f = r.layout.fields[i];
      return f && f.name === key ? f : (r.layout.fields.find((x) => x.name === key) ?? fields[i]!);
    };
    let lastValue: unknown;
    const get = (): unknown => {
      // Parameterized timing is serialized by the shared Rust parser/codec.
      // abi() flushes pending packed writes before reading the same record.
      if (field().kind === "ease") {
        if (!checkAccess("read", name)) {
          void abi().og_world_resource(id, name);
          return lastValue;
        }
        const answer = decodeWire<Result<Record<string, unknown>>>(abi().og_world_resource(id, name));
        if (!answer.ok) throw new Error(`${name}: ${answer.reason}`);
        return (lastValue = answer.value[key]);
      }
      if (r.at !== rt.engineCalls && !r.dirty) {
        // Undeclared in a publish build: the engine refuses and logs it once;
        // the handle answers what it last read and the game keeps running.
        if (!checkAccess("read", name)) {
          void abi().og_world_resource(id, name);
          return lastValue;
        }
        if (!refresh(r)) {
          const answer = decodeWire<Result<Record<string, unknown>>>(rt.host!.abi.og_world_resource(id, name));
          if (!answer.ok) throw new Error(`${name}: ${answer.reason}`);
          const value = answer.value[key];
          // A list reads as a frozen copy on this path too.
          return (lastValue = Array.isArray(value) ? Object.freeze(value) : value);
        }
      }
      return (lastValue = decodeField(r.view, r.bytes, field()));
    };
    const refuse = (): never => {
      throw new Error(`${name}.${key} is read only`);
    };
    const set = (value: unknown): void => {
      // Undeclared in a publish build: the engine refuses and logs it once; the game keeps running.
      if (!checkAccess("write", name)) return void abi().og_engine_write_resource(id, name, encodeWire({ [key]: value }));
      if (field().kind === "ease" || !refresh(r)) {
        const answer = decodeWire<Result<void>>(abi().og_engine_write_resource(id, name, encodeWire({ [key]: value })));
        if (!answer.ok) throw new Error(`${name}.${key}: ${answer.reason}`);
        return;
      }
      try {
        // Every check comes before the first byte is written: a refused value leaves the copy as it was.
        encodeField(r.view, r.bytes, field(), value);
      } catch (e) {
        throw new Error(`${name}.${key}: ${(e as Error).message}`);
      }
      if (rt.inGame === 0) return writeRecord(r);
      if (!r.dirty) {
        r.dirty = true;
        dirtyRecords.push(r);
      }
    };
    Object.defineProperty(out, key, { enumerable: true, get, set: fields[i]!.readonly ? refuse : set });
  }
  methods(id, name, out);
  return (r.handle = Object.seal(out));
}

/** The methods a built-in resource's handle carries beside its fields (generated). */
function methods(id: number, name: string, out: Record<string, unknown>): void {
  const made = resourceMethods[name];
  if (made) Object.assign(out, made(id));
}

/** og.Rng's draws (IDL `custom`): hot scalar draws step the 32B local Mulberry32 RngSlot in SHARED_BYTES with 0 FFI inside systems. */
export const rngCustom: Custom["Rng"] = {
  next: (world) => {
    checkAccess("write", "og.Rng");
    const local = localRngNextF64();
    return local !== null ? local : abi().og_rng_next(world);
  },
  range: (world, low, high) => {
    checkAccess("write", "og.Rng");
    const local = localRngNextF64();
    return local !== null ? low + local * (high - low) : abi().og_rng_range(world, low, high);
  },
  integer: (world, low, high) => {
    checkAccess("write", "og.Rng");
    const local = localRngNextF64();
    return local !== null ? low + Math.floor(local * (high - low + 1)) : abi().og_rng_integer(world, low, high);
  },
  chance: (world, p) => {
    checkAccess("write", "og.Rng");
    const local = localRngNextF64();
    return local !== null ? local < p : abi().og_rng_chance(world, p);
  },
  weighted: (world, weights) => (checkAccess("write", "og.Rng"), abi().og_rng_weighted(world, encodeWire(weights))),
  permutation: (world, n) => (checkAccess("write", "og.Rng"), decodeWire<number[]>(abi().og_rng_permutation(world, n))),
  fork: (world, label) => (checkAccess("read", "og.Rng"), new RngStream(abi().og_rng_fork(world, label))),
  reset: (world) => (checkAccess("write", "og.Rng"), abi().og_rng_reset(world)),
};

/** A resource read through OGWire (og.Time, og.Rng): computed by the engine, read only. */
export function jsonResource(world: World, token: Token, value: Record<string, unknown>): object {
  const id = world.id;
  if (token.name === "og.Rng") {
    return Object.freeze({
      get seed() { return decodeWire<{ ok: boolean; value?: { seed: number } }>(abi().og_world_resource(id, "og.Rng")).value?.seed ?? 0; },
      get state() { return decodeWire<{ ok: boolean; value?: { state: number } }>(abi().og_world_resource(id, "og.Rng")).value?.state ?? 0; },
      ...resourceMethods["og.Rng"]!(id),
    });
  }
  // Every getter reads through to the store, kept while no other engine
  // call or dispatch happened since (`engineCalls`).
  const name = token.name;
  let last = value;
  let at = rt.engineCalls;
  const read = (): Record<string, unknown> => {
    if (at === rt.engineCalls) return last;
    if (name !== "og.Time" && !checkAccess("read", name)) return last;
    const answer = decodeWire<Result<Record<string, unknown>>>(rt.host!.abi.og_world_resource(id, name));
    if (answer.ok) {
      last = answer.value;
      at = rt.engineCalls;
    }
    return last;
  };
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(value)) Object.defineProperty(out, key, { enumerable: true, get: () => read()[key] });
  methods(id, name, out);
  return Object.seal(out);
}
