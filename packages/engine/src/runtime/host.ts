import bindings from "../../types/bindings.json" with { type: "json" };
import { type HostAbi, SHARED_BYTES, SYMBOLS, checkEntities } from "../generated/abi.ts";
import { forgetComponents } from "./components.ts";
import { dispatch } from "./engine.ts";
import { dirtyRecords, flushRecords } from "./resources.ts";
import { rt } from "./state.ts";
import { encodeWire, encodeWireRefused } from "./wire.ts";
import { consumeRecords } from "../records.ts";

// ── host binding ──────────────────────────────────────────────────────────

/** A typed array of the column kinds' element types. */
export type ColumnArray = Float32Array | Float64Array | Uint32Array | Int32Array | Uint8Array;

/** How a loader hands the runtime its host. */
export interface HostBinding {
  /** The exported binding symbols. */
  readonly abi: HostAbi<unknown>;
  /** The host's name, for messages: `web` or `node`. */
  readonly name: string;
  /**
   * Typed arrays over what `og_engine_view_column` answered, one per
   * field: `kinds[i]` is the field's column kind, `count` the entity count.
   * `null` when the host refused.
   */
  columns(raw: unknown, kinds: readonly ColumnSpec[], count: number): ColumnArray[] | null;
  /**
   * Where the shared buffer (`og_host_shared`) is now: the buffer holding
   * it and its byte offset there. Asked again when the views made over it
   * were detached (a grown wasm memory).
   */
  shared(): { readonly buffer: ArrayBufferLike; readonly offset: number };
  /** Whether arrays made earlier still see engine memory (wasm memory growth detaches them). */
  fresh?(array: ColumnArray): boolean;
}

/** A column kind as the binding table declares it. */
export interface ColumnSpec {
  readonly name: string;
  readonly array: "Float32Array" | "Float64Array" | "Uint32Array" | "Int32Array" | "Uint8Array";
  readonly stride: number;
  /** The stride is each field's capacity (`str(32)`), not the kind's. */
  readonly capacity?: boolean;
  /** The list factory (`list(u32(), 8)`): no kind of its own, a list field's kind is its element's. */
  readonly list?: boolean;
}

export const COLUMNS: ReadonlyMap<string, ColumnSpec> = new Map(
  (bindings.columns as ColumnSpec[]).map((c) => [c.name, c]),
);

export const ARRAYS = {
  Float32Array,
  Float64Array,
  Uint32Array,
  Int32Array,
  Uint8Array,
} as const;

const queue: Array<(abi: HostAbi<unknown>) => void> = [];
const uiRegistrationReads = new Set([
  "og_engine_ui_patch", "og_engine_resource_layout", "og_engine_read_resource",
  "og_engine_component_id", "og_engine_component_layout", "og_engine_read_component",
  "og_world_resource", "og_world_get", "og_world_has", "og_world_find",
  "og_world_name_of", "og_world_alive", "og_world_get_tick", "og_world_children",
  "og_i18n_locale", "og_i18n_t", "og_i18n_has",
  "og_i18n_format_number", "og_i18n_format_compact", "og_i18n_format_currency",
  "og_i18n_format_date", "og_i18n_format_time", "og_i18n_format_duration",
  // What FlowScreen reads as it mounts.
  "og_flow_current", "og_flow_view", "og_timeline_captions",
  // What a quest log reads as it mounts (useRead).
  "og_story_quest", "og_story_quests",
  // The surface and resolved layout ScreenStage and HudStage read as they mount.
  "og_ui_viewport", "og_ui_layout",
  // Render-side asset loads during UI mount (particles, textures, frames): kept by path, never mutate simulation state.
  "og_load_emitter", "og_load_texture", "og_load_texture_array",
]);
const abiReturns = new Map(bindings.calls.filter(call => "symbol" in call)
  .map(call => [call.symbol, call.returns]));

/**
 * `abi` as GameDesc.ui's registration sees it: the reads in
 * `uiRegistrationReads` pass, every other call is refused into
 * `rt.uiRegistrationErrors` (a Result call answers the refusal, any other
 * throws). Installed only while a registration runs (`registeringUi`).
 */
function registrationBoundary(abi: HostAbi<unknown>): HostAbi<unknown> {
  return new Proxy(abi, {
    get(target, property, receiver) {
      if (!rt.uiRegistrationErrors || typeof property !== "string" || uiRegistrationReads.has(property)) {
        return Reflect.get(target, property, receiver);
      }
      return () => {
        const reason = `GameDesc.ui may only register presentation data and read the world: ${property} is not allowed`;
        rt.uiRegistrationErrors?.push(reason);
        if (abiReturns.get(property)?.startsWith("Result<")) return encodeWireRefused(reason);
        // Void/property APIs have no Result to return. The dispatcher catches
        // this and returns the registration failure to both hosts as a value.
        throw new Error(reason);
      };
    },
  });
}

/** Bind the runtime to a host and flush the declarations made so far. */
export function bindHost(binding: HostBinding): void {
  const missing = SYMBOLS.filter((s) => typeof (binding.abi as unknown as Record<string, unknown>)[s] !== "function");
  if (missing.length > 0) {
    throw new Error(`the ${binding.name} host lacks ${missing.length} binding symbol(s): ${missing.join(", ")}; rebuild it from the same api/<module>.rs`);
  }
  // Entity arguments are checked here, so null or undefined is refused
  // naming the call on both hosts alike (generated/abi.ts).
  rt.host = { ...binding, abi: checkEntities(binding.abi) };
  rt.publishBuild = null;
  // Another host's shared buffer and component numbers are not this one's.
  rt.sharedWords = new Uint32Array(0);
  forgetComponents();
  binding.abi.og_host_set_dispatcher(dispatch);
  for (const declare of queue.splice(0)) declare(binding.abi);
}

/**
 * Bind a host that answers only the calls it implements (the UI preview
 * module, which has no world): any other call throws naming itself.
 */
export function bindUiHost(name: string, calls: Partial<HostAbi<unknown>>): void {
  const abi = new Proxy(calls as HostAbi<unknown>, {
    get(target, property, receiver) {
      if (typeof property !== "string" || property in target) return Reflect.get(target, property, receiver);
      return () => { throw new Error(`${property} needs the engine: the ${name} host has no world`); };
    },
  });
  rt.host = { name, abi, columns: () => null, shared: () => ({ buffer: new ArrayBuffer(SHARED_BYTES), offset: 0 }) };
  rt.publishBuild = null;
  rt.sharedWords = new Uint32Array(0);
  forgetComponents();
}

/**
 * Runs GameDesc.ui's registration `register`: its refusals go to `errors`,
 * and the bound host's ABI is the registration's restricted one
 * (`registrationBoundary`) until it returns. A registration inside another
 * keeps the outer one's ABI, refusing into its own `errors`.
 */
export function registeringUi<T>(errors: string[], register: () => T): T {
  const outer = rt.uiRegistrationErrors;
  const host = rt.host;
  const restricted = host && outer === null ? { ...host, abi: registrationBoundary(host.abi) } : null;
  rt.uiRegistrationErrors = errors;
  if (restricted) rt.host = restricted;
  try {
    return register();
  } finally {
    rt.uiRegistrationErrors = outer;
    // A host bound during the registration stays bound.
    if (restricted && rt.host === restricted) rt.host = host;
  }
}

/** The bound host, for loaders. */
export function boundHost(): HostBinding | null {
  return rt.host;
}


export function abi(): HostAbi<unknown> {
  if (!rt.host) throw new Error("no engine host is loaded: start the game through @origingame/engine's web or node loader");
  // A resource handle's writes reach the engine before anything else does.
  if (dirtyRecords.length > 0) flushRecords();
  rt.engineCalls++;
  return rt.host.abi;
}

// ── the shared buffer ─────────────────────────────────────────────────────

// Its size and layout are the host ABI's constants (../generated/abi.ts).



/** The buffer as words (and its other views with it), made again once a grown wasm memory detached them. */
export function words(): Uint32Array {
  if (rt.sharedWords.length === 0) {
    const { buffer, offset } = rt.host!.shared();
    rt.sharedWords = new Uint32Array(buffer, offset, SHARED_BYTES / 4);
    rt.sharedBytes = new Uint8Array(buffer, offset, SHARED_BYTES);
    rt.sharedView = new DataView(buffer, offset, SHARED_BYTES);
    rt.scratchBytes = new Uint8Array(buffer, offset + 0x1100, 16_384);
    rt.scratchView = new DataView(buffer, offset + 0x1100, 16_384);
  }
  return rt.sharedWords;
}

/** Run now if a host is bound, else when one is. */
export function declare(call: (abi: HostAbi<unknown>) => void): void {
  if (rt.host) call(rt.host.abi);
  else queue.push(call);
}

// Subscribe only after the host queue is initialized: a schema may have been
// imported before the runtime, including through its cyclic module graph.
consumeRecords(({ kind, name, fields }) => {
  declare((a) => {
    const wire = encodeWire(Object.entries(fields!).map(([name, spec]) => ({
      name,
      kind: spec?.kind,
      default: spec?.default,
      options: spec?.options ?? {},
      ...(spec?.capacity === undefined ? {} : { capacity: spec.capacity }),
      ...(spec?.list === undefined ? {} : { list: spec.list }),
    })));
    if (kind === "component") a.og_reflect_define_component(name, wire);
    else if (kind === "resource") a.og_reflect_define_resource(name, wire);
    else a.og_reflect_define_event(name, wire);
  });
});
