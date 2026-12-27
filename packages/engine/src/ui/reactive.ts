import type { AnyComponent, AnyResource, Entity, Result, UiCollection, UiCollectionDesc, UiReadable, UiScope, UiSource, UiStart, UiStores, UiStoreValues, UiWritable, Value, WireValue, World } from "@origingame/engine";
import type { UiStoreCheckpoint } from "../../types/internal.d.ts";
import { decodeUiPatchReply, decodeUiStoreCheckpoint, encodeUiPatch, encodeUiStoreCheckpoint } from "../generated/ui-wire.ts";
import { FH_FLAGS, FRAME_FLAG_IN_SYSTEM, worldChangeRev } from "../runtime/frame-header.ts";
import { words } from "../runtime/host.ts";
import { rt } from "../runtime/state.ts";
import { isFrameHeaderActive, readStoreRestoredRev } from "../runtime/ui-sync.ts";
import { RendererContext } from "./rt.ts";
import { batch, createContext, createMemo, createRenderEffect, createRoot, createSignal, createWorldRead, untrack, useContext, type Accessor, type Signal } from "./signals.ts";

/** Incremental store delta emitted since the last capture (O(dirty stores)). */
export interface UiStoreDelta {
  readonly epoch: number;
  readonly upserts: readonly { readonly scope: string; readonly id: string; readonly value: WireValue }[];
  readonly removes: readonly { readonly scope: string; readonly id: string }[];
}

type Kind = "writable" | "readable" | "derived" | "collection";
type Registration = Map<Scope, Set<string>>;
const ok = (): Result<void> => ({ ok: true, value: undefined });
const copies = new WeakSet<object>();

/**
 * Copy serializable source data, never a callback, getter or mutable author
 * object. Whatever of it equals `previous` (the copy it replaces) is
 * `previous`'s own object: a value written again unchanged is the same value,
 * and a changed one keeps its unchanged parts, so a reader tells by identity
 * what changed.
 */
function valueCopy(value: unknown, previous?: unknown, ancestors = new Set<object>()): WireValue {
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (typeof value !== "object" || value === null) throw new Error("store values must be serializable data");
  const before = typeof previous === "object" && previous !== null && previous !== value ? previous as Record<string, WireValue> : undefined;
  if (copies.has(value) && !before) return value as WireValue;
  if (ancestors.has(value)) throw new Error("cyclic store value");
  if (!Array.isArray(value) && Object.getPrototypeOf(value) !== Object.prototype && Object.getPrototypeOf(value) !== null) {
    throw new Error("store values must be plain objects or arrays");
  }
  ancestors.add(value);
  try {
    if (Array.isArray(value) && Object.keys(value).length !== value.length) throw new Error("store arrays must be dense");
    const copy: Record<string, WireValue> | WireValue[] = Array.isArray(value) ? [] : {};
    const keys = Object.keys(value).sort();
    let same = before !== undefined && Array.isArray(before) === Array.isArray(value) && Object.keys(before).length === keys.length;
    for (const key of keys) {
      const field = Object.getOwnPropertyDescriptor(value, key)!;
      if (!("value" in field)) throw new Error("accessors are not store values");
      const part = valueCopy(field.value, before?.[key], ancestors);
      Object.defineProperty(copy, key, { value: part, enumerable: true });
      same &&= Object.hasOwn(before!, key) && Object.is(part, before![key]);
    }
    if (same) return before as WireValue;
    copies.add(copy);
    return Object.freeze(copy);
  } finally { ancestors.delete(value); }
}

function valueType(value: unknown): string { return value === null ? "null" : Array.isArray(value) ? "array" : typeof value; }

function sameType(a: unknown, b: unknown): boolean { return a === null || b === null || valueType(a) === valueType(b); }

/** Named stores and TSX share signals.ts. Rust retains only an opaque checkpoint. */
export class UiReactor {
  readonly scopes = new Map<string, Scope>();
  readonly handles = new WeakMap<object, Store>();
  private registration: Registration | undefined;
  private managed: Registration = new Map();
  private registrationErrors: string[] | undefined;
  private computing: Set<Store> | undefined;
  private computationFailed = false;
  private notifying = false;
  private dirty = false;
  private readonly dirtyStores = new Set<Store>();
  private readonly removedStores: { readonly scope: string; readonly id: string }[] = [];
  private deltaEpoch = 0;
  private lastRestoredRev = -1;
  private saved = new Map<string, Map<string, unknown>>();
  private readonly transport: (bytes: Uint8Array) => Uint8Array;

  constructor(transport: (bytes: Uint8Array) => Uint8Array) { this.transport = transport; }

  registerPresentation(run: () => void): Result<void> {
    if (this.registration) return { ok: false, reason: "UI registration is already running" };
    this.flush();
    const current: Registration = new Map();
    this.registration = current;
    this.registrationErrors = [];
    try { run(); } catch (error) { this.registrationErrors.push(String(error)); }
    this.registration = undefined;
    if (!this.registrationErrors.length) {
      for (const [scope, previous] of this.managed) {
        for (const name of previous) {
          if (!current.get(scope)?.has(name)) {
            scope.stores.get(name)?.dispose();
            scope.stores.delete(name);
          }
        }
      }
      this.managed = current;
      this.changed();
    }
    const errors = this.registrationErrors;
    this.registrationErrors = undefined;
    this.flush();
    return errors.length ? { ok: false, reason: errors.join("\n") } : ok();
  }

  note(scope: Scope, id: string): boolean {
    if (!this.registration) return true;
    let seen = this.registration.get(scope);
    if (!seen) this.registration.set(scope, seen = new Set());
    if (seen.has(id)) { this.error({ scope: scope.id, id }, "duplicate ID within GameDesc.ui registration"); return false; }
    seen.add(id);
    return true;
  }

  scope(id: string, desc?: { readonly session?: boolean }): UiScope {
    let scope = this.scopes.get(id);
    if (!scope) {
      this.scopes.set(id, scope = new Scope(this, id, desc?.session === true));
    } else if (desc?.session !== undefined && desc.session !== scope.session) {
      this.error({ scope: id, id: "$scope" }, "scope was already declared with a different session setting");
    }
    return scope;
  }

  error<T>(source: UiSource, reason: string): Result<T> {
    const message = `og.ui scope '${source.scope}' store '${source.id}': ${reason}`;
    if (this.computing) this.computationFailed = true;
    this.scopes.get(source.scope)?.errors.push(message);
    this.registrationErrors?.push(message);
    return { ok: false, reason: message };
  }

  changed(store?: Store): void {
    if (store && this.scopes.get(store.source.scope)?.session) return;
    this.dirty = true;
    if (store && store.kind !== "derived") this.dirtyStores.add(store);
  }

  /** Whether any reactive UI store has been written since the last checkpoint capture. */
  get isDirty(): boolean { return this.dirty; }

  /** Captures only the stores modified or removed since the last delta capture (O(dirty)). */
  captureDelta(): UiStoreDelta | null {
    if (this.dirtyStores.size === 0 && this.removedStores.length === 0) return null;
    const upserts = [...this.dirtyStores]
      .filter((s) => !s.disposed && s.kind !== "derived" && !this.scopes.get(s.source.scope)?.session)
      .sort((a, b) =>
        a.source.scope !== b.source.scope
          ? (a.source.scope < b.source.scope ? -1 : 1)
          : (a.source.id < b.source.id ? -1 : a.source.id > b.source.id ? 1 : 0),
      )
      .map((store) => ({ ...store.source, value: valueCopy(untrack(store.read)) }));
    const removes = this.removedStores.splice(0);
    this.dirtyStores.clear();
    return { epoch: ++this.deltaEpoch, upserts, removes };
  }

  /**
   * On-demand full checkpoint capture (invoked for `DISPATCH_UI_CHECKPOINT_CAPTURE = 5`,
   * save/snapshot, or explicit rollback capture). Never runs on idle or normal ticks.
   */
  captureCheckpoint(): Uint8Array {
    const values = [...this.scopes.values()]
      .filter((scope) => !scope.session)
      .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
      .flatMap((scope) =>
        [...scope.stores.values()]
          .filter((store) => store.kind !== "derived")
          .sort((a, b) => (a.source.id < b.source.id ? -1 : a.source.id > b.source.id ? 1 : 0))
          .map((store) => ({ ...store.source, value: valueCopy(untrack(store.read)) })),
      );
    const bytes = encodeUiStoreCheckpoint({ values });
    this.dirty = false;
    this.dirtyStores.clear();
    this.removedStores.length = 0;
    return bytes;
  }

  /**
   * Pushes an on-demand full checkpoint to the host (`DISPATCH_UI_CHECKPOINT_CAPTURE = 5`).
   */
  pushCheckpoint(): void {
    const written = decodeUiPatchReply(
      this.transport(encodeUiPatch({ ops: [], checkpoint: this.captureCheckpoint(), stores: true })),
    );
    if (written.refusal) throw new Error(written.refusal);
  }

  /**
   * Host-boundary sync:
   * - When `FrameHeader` is active: **0 FFI calls** on normal and idle ticks!
   *   Pulls restored checkpoints ONLY when `FrameHeader.store_restored_rev` advances;
   *   full checkpoints are captured strictly on demand via `pushCheckpoint()` /
   *   `DISPATCH_UI_CHECKPOINT_CAPTURE = 5`.
   * - When no `FrameHeader` is active (standalone unit tests): retains immediate exchange.
   */
  flush(): void {
    if (isFrameHeaderActive()) {
      const rev = readStoreRestoredRev();
      if (this.lastRestoredRev === -1) {
        this.lastRestoredRev = rev;
        if (rev > 0) this.pull();
      } else if (rev !== this.lastRestoredRev) {
        this.lastRestoredRev = rev;
        this.pull();
      }
      return;
    }
    if (this.scopes.size === 0 && !this.dirty) return;
    this.pull();
    if (!this.dirty) return;
    this.pushCheckpoint();
  }

  /** Ensures any pending restored checkpoint is pulled and any dirty stores are pushed before a snapshot. */
  syncCheckpoint(): void {
    this.flush();
    if (this.dirty) this.pushCheckpoint();
  }

  /** Whether no scope exists yet: a flush exchanges nothing then, so the first stores start from what `pull` last took. */
  get empty(): boolean { return this.scopes.size === 0; }

  /** The checkpoint the host holds since the last exchange (a restore, a rollback), taken into the stores: a host boundary's, like `flush`. */
  pull(): void {
    if (isFrameHeaderActive()) this.lastRestoredRev = readStoreRestoredRev();
    const reply = decodeUiPatchReply(this.transport(encodeUiPatch({ ops: [], checkpoint: null, stores: true })));
    if (reply.refusal) throw new Error(reply.refusal);
    if (reply.checkpoint) this.restore(decodeUiStoreCheckpoint(reply.checkpoint));
  }

  private restore(checkpoint: UiStoreCheckpoint): void {
    const saved = new Map<string, Map<string, unknown>>();
    // Validate all values before notifying anyone.
    for (const entry of checkpoint.values) {
      let scope = saved.get(entry.scope);
      if (!scope) saved.set(entry.scope, scope = new Map());
      if (scope.has(entry.id)) throw new Error("duplicate UI checkpoint identity");
      scope.set(entry.id, valueCopy(entry.value));
    }
    for (const scope of this.scopes.values()) {
      if (scope.session) continue;
      for (const store of scope.stores.values()) {
        const values = saved.get(scope.id);
        if (store.kind !== "derived" && values?.has(store.source.id)) store.validate(values.get(store.source.id));
      }
    }
    this.saved = saved;
    batch(() => {
      for (const scope of this.scopes.values()) {
        if (scope.session) continue;
        for (const store of scope.stores.values()) {
          if (store.kind === "derived") continue;
          const value = saved.get(scope.id);
          const next = value?.has(store.source.id) ? value.get(store.source.id) : store.initial;
          store.value.set(next === undefined ? next : valueCopy(next, untrack(store.value)));
        }
      }
    });
    this.dirty = false;
  }

  initial(source: UiSource, fallback: unknown): unknown {
    if (this.scopes.get(source.scope)?.session) return fallback;
    const scope = this.saved.get(source.scope);
    return scope?.has(source.id) ? scope.get(source.id) : fallback;
  }

  read(store: Store): unknown {
    if (this.computing && !this.computing.has(store)) {
      throw new Error(`undeclared derived input '${store.source.scope}/${store.source.id}'`);
    }
    return store.read();
  }

  compute(store: Store, inputs: readonly Store[], run: () => unknown): unknown {
    const previous = this.computing;
    const previousFailed = this.computationFailed;
    this.computing = new Set(inputs);
    this.computationFailed = false;
    try {
      // Upstream memos enter their own explicit input set when refreshed.
      for (const input of inputs) input.read();
      const value = valueCopy(untrack(run), store.last);
      return this.computationFailed ? store.last : value;
    } catch (error) {
      this.error(store.source, String(error));
      return store.last;
    } finally {
      this.computing = previous;
      this.computationFailed = !!previous && (previousFailed || this.computationFailed);
    }
  }

  write(store: Store, value: unknown): Result<void> {
    if (store.disposed) return this.error(store.source, "store has been disposed");
    if (this.computing || this.notifying) return this.error(store.source, "reentrant store writes are not allowed");
    try {
      store.validate(value);
      const current = untrack(store.value);
      const next = valueCopy(value, current);
      if (Object.is(next, current)) return ok();
      this.changed(store);
      store.value.set(next);
      return ok();
    } catch (error) { return this.error(store.source, String(error)); }
  }

  readable<T>(store: Store): UiReadable<T> {
    const handle: UiReadable<T> = {
      source: store.source,
      subscribe: (run, invalidate = () => {}) => {
        store.retain();
        let first = true;
        const dispose = createRoot(stop => {
          createRenderEffect(() => {
            const value = this.read(store);
            untrack(() => {
              const previous = this.notifying;
              this.notifying = true;
              try { if (!first) invalidate(); first = false; run(value as T); }
              catch (error) { this.error(store.source, String(error)); }
              finally { this.notifying = previous; }
            });
          });
          return stop;
        });
        let active = true;
        const stop = () => {
          if (!active) return;
          active = false;
          dispose(); store.subscriptions.delete(stop); store.release();
        };
        store.subscriptions.add(stop);
        return stop;
      },
    };
    this.handles.set(handle, store);
    return handle;
  }

  get<T>(store: UiReadable<T>): T {
    const own = this.handles.get(store);
    if (own && (this.computing || own.kind === "writable" || own.kind === "collection")) return this.read(own) as T;
    let value!: T;
    const stop = store.subscribe(next => { value = next; });
    stop();
    return value;
  }

  dispose(scope: Scope): Result<void> {
    if (this.computing || this.notifying) return this.error({ scope: scope.id, id: "dispose" }, "cannot dispose during a store callback");
    for (const store of scope.stores.values()) {
      if (!scope.session && store.kind !== "derived") this.removedStores.push({ ...store.source });
      this.dirtyStores.delete(store);
      store.dispose();
    }
    this.scopes.delete(scope.id);
    this.saved.delete(scope.id);
    this.managed.delete(scope);
    if (!scope.session) this.changed();
    return ok();
  }
}

class Store {
  readonly value: Signal<unknown>;
  private reader: Accessor<unknown>;
  private readonly revision = createSignal(0);
  readonly read = () => { this.revision(); return this.reader(); };
  last: unknown;
  inputs: readonly Store[] = [];
  key: string | undefined;
  validate: (value: unknown) => void;
  start: () => void | (() => void) = () => {};
  readonly subscriptions = new Set<() => void>();
  private references = 0;
  private stopCallback: (() => void) | undefined;
  disposed = false;
  readonly reactor: UiReactor;
  readonly source: UiSource;
  readonly kind: Kind;
  readonly initial: unknown;
  constructor(reactor: UiReactor, source: UiSource, kind: Kind, initial: unknown) {
    this.reactor = reactor; this.source = source; this.kind = kind; this.initial = initial;
    this.value = createSignal(reactor.initial(source, initial));
    this.reader = this.value;
    this.validate = value => { if (!sameType(value, initial)) throw new Error("value has a different store type"); };
    this.last = initial;
  }
  setReader(read: Accessor<unknown>): void { this.reader = read; this.revision.update(n => n + 1); }
  retain(): void { if (this.references++ === 0) this.begin(); }
  release(): void { if (--this.references === 0) this.stop(); }
  private begin(): void {
    if (this.disposed) return;
    try { this.stopCallback = this.start() ?? undefined; }
    catch (error) { this.reactor.error(this.source, String(error)); }
  }
  stop(): void {
    const stop = this.stopCallback;
    this.stopCallback = undefined;
    try { stop?.(); } catch (error) { this.reactor.error(this.source, String(error)); }
  }
  restart(): void { if (this.references > 0) batch(() => { this.stop(); this.begin(); }); }
  dispose(): void { this.disposed = true; for (const stop of [...this.subscriptions]) stop(); this.stop(); }
}

class Scope implements UiScope {
  readonly errors: string[] = [];
  readonly stores = new Map<string, Store>();
  private readonly reactor: UiReactor;
  readonly id: string;
  readonly session: boolean;
  constructor(reactor: UiReactor, id: string, session = false) { this.reactor = reactor; this.id = id; this.session = session; }

  private declare(id: string, kind: Kind, initial: unknown): Store {
    const source = Object.freeze({ scope: this.id, id });
    const existing = this.stores.get(id);
    if (!this.reactor.note(this, id)) return existing ?? new Store(this.reactor, source, kind, initial);
    if (!id || !this.id || id.startsWith("$")) this.reactor.error(source, "scope and store IDs must be nonempty; $ is reserved");
    if (existing) {
      if (existing.kind !== kind || valueType(existing.initial) !== valueType(initial)) this.reactor.error(source, "store was already declared with a different kind or value type");
      return existing;
    }
    let value: unknown = initial;
    try { if (initial !== undefined) value = valueCopy(initial); } catch (error) { this.reactor.error(source, String(error)); value = null; }
    const store = new Store(this.reactor, source, kind, value);
    this.stores.set(id, store);
    this.reactor.changed(store);
    return store;
  }

  writable<T>(id: string, initial: T): UiWritable<T> {
    const store = this.declare(id, "writable", initial);
    const handle: UiWritable<T> = {
      ...this.reactor.readable<T>(store),
      set: value => this.reactor.write(store, value),
      update: updater => {
        try { return this.reactor.write(store, updater(this.reactor.read(store) as T)); }
        catch (error) { return this.reactor.error(store.source, String(error)); }
      },
    };
    this.reactor.handles.set(handle, store);
    return handle;
  }

  readable<T>(id: string, initial: T, start: UiStart<T> = () => {}): UiReadable<T> {
    const store = this.declare(id, "readable", initial);
    store.start = () => start(value => { this.reactor.write(store, value); }, update => { this.reactor.write(store, update(this.reactor.read(store) as T)); });
    store.restart();
    return this.reactor.readable<T>(store);
  }

  derived<S extends UiStores, T>(id: string, stores: S, compute: (values: UiStoreValues<S>) => T, initial?: T): UiReadable<T> {
    const store = this.declare(id, "derived", initial);
    const sources: readonly UiReadable<unknown>[] = "subscribe" in stores ? [stores] : stores;
    const inputs = sources.map(input => this.reactor.handles.get(input));
    const reaches = (input: Store, seen = new Set<Store>()): boolean => {
      if (input === store) return true;
      if (seen.has(input)) return false;
      seen.add(input);
      return input.inputs.some(next => reaches(next, seen));
    };
    if (inputs.some(input => !input || reaches(input))) {
      this.reactor.error(store.source, "derived inputs must be acyclic named stores from this world");
      return this.reactor.readable<T>(store);
    }
    store.inputs = inputs as Store[];
    store.start = () => {
      const owned = inputs as Store[];
      for (const input of owned) input.retain();
      const dispose = createRoot(stop => {
        store.setReader(createMemo(() => {
          const next = this.reactor.compute(store, owned, () => {
            const values = owned.map(input => this.reactor.read(input));
            return compute(("subscribe" in stores ? values[0] : values) as UiStoreValues<S>);
          });
          store.last = next;
          return next;
        }, store.last));
        return stop;
      });
      return () => { dispose(); store.setReader(() => store.last); for (const input of owned) input.release(); };
    };
    store.restart();
    return this.reactor.readable<T>(store);
  }

  get<T>(store: UiReadable<T>): T { return this.reactor.get(store); }

  collection<T>(id: string, items: readonly T[], desc?: UiCollectionDesc): UiCollection<T> {
    const store = this.declare(id, "collection", items);
    const requested = desc?.key || "id";
    const field = store.key ??= requested;
    if (field !== requested) this.reactor.error(store.source, "collection was already declared with a different key field");
    const rows = () => this.reactor.read(store) as readonly T[];
    const keyOf = (row: T): string => {
      const key = (row as Record<string, unknown> | null)?.[field];
      if (typeof key !== "string" || !key) throw new Error(`collection rows need a nonempty '${field}' key`);
      return key;
    };
    const validate = (values: readonly T[]) => {
      const keys = values.map(keyOf);
      if (new Set(keys).size !== keys.length) throw new Error("duplicate collection key");
    };
    store.validate = value => { if (!Array.isArray(value)) throw new Error("collection values must be arrays"); validate(value as T[]); };
    try { validate(rows()); } catch (error) { this.reactor.error(store.source, String(error)); }
    const index = (values: readonly T[], key: string): number => {
      const at = values.findIndex(row => keyOf(row) === key);
      if (at < 0) throw new Error(`unknown collection key '${key}'`);
      return at;
    };
    const edit = (run: (values: T[]) => void): Result<void> => {
      try { const values = [...rows()]; run(values); return this.reactor.write(store, values); }
      catch (error) { return this.reactor.error(store.source, String(error)); }
    };
    const patchRow = (row: T, key: string, fields: Partial<T>): T => {
      const next = { ...row, ...fields };
      if (keyOf(next) !== key) throw new Error("a patch cannot change a collection key");
      for (const [name, value] of Object.entries(fields as object)) {
        if (name in (row as object) && !sameType((row as Record<string, unknown>)[name], value)) throw new Error(`field '${name}' has a different type`);
      }
      return next;
    };
    const handle: UiCollection<T> = {
      ...this.reactor.readable<readonly T[]>(store),
      keys: () => Object.freeze(rows().map(keyOf)),
      row: key => { try { const values = rows(); return { ok: true, value: values[index(values, key)]! }; } catch (error) { return this.reactor.error(store.source, String(error)); } },
      insert: (row, before) => edit(values => { values.splice(before === undefined ? values.length : index(values, before), 0, row); }),
      remove: key => edit(values => { values.splice(index(values, key), 1); }),
      move: (key, before) => edit(values => {
        if (key === before) { index(values, key); return; }
        const [row] = values.splice(index(values, key), 1);
        values.splice(before === undefined ? values.length : index(values, before), 0, row!);
      }),
      patch: (key, fields) => edit(values => {
        const at = index(values, key);
        values[at] = patchRow(values[at]!, key, fields);
      }),
      patchAll: patches => edit(values => {
        const positions = new Map(values.map((row, at) => [keyOf(row), at]));
        for (const { key, fields } of patches) {
          const at = positions.get(key);
          if (at === undefined) throw new Error(`unknown collection key '${key}'`);
          values[at] = patchRow(values[at]!, key, fields);
        }
      }),
    };
    this.reactor.handles.set(handle, store);
    return handle;
  }

  takeErrors(): readonly string[] { return this.errors.splice(0); }
  dispose(): Result<void> { return this.reactor.dispose(this); }
}

// ── World-read hooks (useRead / useRecord / useResource v2) ───────────────

export const WorldContext = createContext<World | null>(null);

/** The world of the mount being built or run. */
export function useWorld(): World {
  const world = useContext(WorldContext);
  if (!world) throw new Error("og.ui: useWorld is read inside a mount");
  return world;
}

/**
 * The world's tick and its length in seconds (`dt`), as of the last tick
 * boundary: what a component paces itself by (a typewriter's characters per
 * second), never the wall clock. What follows it runs on every tick, however
 * many a frame takes. Read inside a mount.
 */
export function useClock(): Accessor<{ tick: number; dt: number }> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: useClock is read inside a mount");
  return ui.clock;
}

function useWorldMoved(): Accessor<number> {
  const ui = useContext(RendererContext);
  if (!ui) throw new Error("og.ui: the world is read inside a mount");
  return ui.worldMoved;
}

/** True when currently executing inside an ECS system, run condition, or hook. */
function isInSystem(): boolean {
  if (rt.running !== null) return true;
  return isFrameHeaderActive() && (words()[FH_FLAGS]! & FRAME_FLAG_IN_SYSTEM) !== 0;
}

/** `next`, or `prev` wherever the two hold the same plain data: a read that changed nothing gives the value it gave before without allocating. */
function kept<T>(next: T, prev: unknown): T {
  if (Object.is(next, prev) || typeof next !== "object" || next === null || typeof prev !== "object" || prev === null) return next;
  if (Array.isArray(next)) {
    if (!Array.isArray(prev)) return next;
    const len = next.length;
    let same = len === prev.length;
    let out: unknown[] | null = null;
    for (let i = 0; i < len; i++) {
      const nv = next[i];
      const pv = i < prev.length ? prev[i] : undefined;
      const part = kept(nv, pv);
      if (out) {
        out[i] = part;
      } else if (i >= prev.length || !Object.is(part, pv)) {
        same = false;
        out = new Array(len);
        for (let j = 0; j < i; j++) out[j] = prev[j];
        out[i] = part;
      }
    }
    return (same ? prev : (out ?? next)) as T;
  }
  if (Array.isArray(prev)) return next;
  const proto = Object.getPrototypeOf(next);
  if (proto !== Object.prototype && proto !== null) return next;
  const from = next as Record<string, unknown>, before = prev as Record<string, unknown>;
  const keys = Object.keys(from);
  const sameLen = keys.length === Object.keys(before).length;
  let same = sameLen;
  let out: Record<string, unknown> | null = null;
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i]!;
    const has = Object.hasOwn(before, key);
    const pv = has ? before[key] : undefined;
    const part = has ? kept(from[key], pv) : from[key];
    if (out) {
      out[key] = part;
    } else if (!has || !Object.is(part, pv)) {
      same = false;
      out = {};
      for (let j = 0; j < i; j++) {
        const prevKey = keys[j]!;
        out[prevKey] = before[prevKey];
      }
      out[key] = part;
    }
  }
  if (same) return prev as T;
  if (out) return out as T;
  // All keys of `from` matched `before`, but `before` has extra keys.
  const trimmed: Record<string, unknown> = {};
  for (let i = 0; i < keys.length; i++) {
    const k = keys[i]!;
    trimmed[k] = before[k];
  }
  return trimmed as T;
}

/** Unwraps either a `Result<T>` (`{ ok, value }`) or a direct `T | null | undefined` read. */
function unwrapRead<T>(raw: Result<T> | T | null | undefined): T | undefined {
  if (raw == null) return undefined;
  if (typeof raw === "object" && "ok" in raw && typeof (raw as { ok: unknown }).ok === "boolean") {
    const res = raw as Result<T>;
    return res.ok ? res.value : undefined;
  }
  return raw as T;
}

/** Entity handle or unique entity name accepted by `useRecord`. */
export type RecordTarget = Entity | string | null | undefined;

const UNSET_TARGET = Symbol("unset-target");

/**
 * What `read` makes of the world, read again for each frame drawn: how a
 * component shows the simulation's own state (a record, a resource, an engine
 * fact such as `og.abilities.view` or `og.story.quests`) without copying it
 * into a store each tick.
 *
 * - Once a frame: a frame that catches up on several ticks reads the world
 *   once, before its last. Calling the accessor in a handler reads it as of the
 *   last tick boundary, and a `createEffect` that follows it has every tick:
 *   follow it with `createRenderEffect` when only drawing comes of it.
 * - Deferred first read: `undefined` until the first tick boundary when it is
 *   mounted inside a system, as what a screen shows is when a system opens it:
 *   `read()?.hp ?? 0`, or a `Show` around what needs it.
 * - O(1) idle skip: when `FrameHeader` is active, checks `world_change_rev`
 *   (`0xA8`) so idle ticks perform 0 FFI reads and 0 allocations.
 * - Structural deduplication: unchanged plain data preserves referential
 *   identity so only changed bindings redraw.
 */
export function useRead<T>(read: (world: World) => T): Accessor<T | undefined> {
  const world = useWorld(), moved = useWorldMoved();
  let hasRead = false;
  let lastRev = -1;
  return createWorldRead<T | undefined>((prev) => {
    moved();
    if (isInSystem()) return prev;
    const gated = isFrameHeaderActive();
    const rev = gated ? worldChangeRev() >>> 0 : -1;
    if (gated && hasRead && rev === lastRev) return prev;
    const next = untrack(() => read(world));
    hasRead = true;
    lastRev = rev;
    return kept(next, prev);
  });
}

/**
 * An entity's component as the simulation last left it, read again for each
 * frame drawn, as `useRead` is:
 *   `const health = useRecord("player", og.Health);`
 *   `const health = useRecord(heroEntity, og.Health);`
 *   `const health = useRecord(() => selectedId(), og.Health);`
 *
 * Accepts an `Entity`, a string entity name (resolved via `world.find`),
 * `null`/`undefined`, or a reactive accessor. Returns `undefined` cleanly
 * before the entity spawns, if it is dead, or if it lacks the component, with
 * 0 FFI reads on idle ticks (`FrameHeader.world_change_rev@0xA8`) and zero
 * system permission pollution when mounted inside a system.
 */
export function useRecord<C extends AnyComponent>(
  entity: RecordTarget | Accessor<RecordTarget>,
  component: C,
): Accessor<Value<C> | undefined> {
  const world = useWorld(), moved = useWorldMoved();
  let hasRead = false;
  let lastRev = -1;
  let lastTarget: RecordTarget | typeof UNSET_TARGET = UNSET_TARGET;
  return createWorldRead<Value<C> | undefined>((prev) => {
    moved();
    const target = typeof entity === "function" ? entity() : entity;
    if (isInSystem()) return prev;
    if (target == null || target === "") {
      lastTarget = target;
      return undefined;
    }
    const gated = isFrameHeaderActive();
    const rev = gated ? worldChangeRev() >>> 0 : -1;
    if (gated && hasRead && rev === lastRev && Object.is(target, lastTarget)) {
      return prev;
    }
    const next = untrack(() => {
      const resolved = typeof target === "string" ? world.find(target) : target;
      if (resolved == null) return undefined;
      return unwrapRead(world.get(resolved, component));
    });
    hasRead = true;
    lastRev = rev;
    lastTarget = target;
    return kept(next, prev);
  });
}

/**
 * A resource's fields as the simulation last left them, read again for each
 * frame drawn (`useRead`): `const score = useResource(Score)`, then
 * `<Text>{score()?.value}</Text>`. A copy of its fields, never the live
 * handle, so nothing here writes it; `undefined` when the world does not have
 * the resource or while waiting for the first tick boundary after a mount
 * inside a system. Skips idle ticks in O(1) via `FrameHeader.world_change_rev`
 * (`0xA8`) with 0 FFI reads.
 */
export function useResource<R extends AnyResource>(resource: R): Accessor<Value<R> | undefined> {
  return useRead((world) => {
    const handle = unwrapRead(world.resource(resource)) as Record<string, unknown> | undefined;
    if (!handle) return undefined;
    const fields: Record<string, unknown> = {};
    for (const key of Object.keys(handle)) {
      const value = handle[key];
      if (typeof value !== "function") fields[key] = value;
    }
    return fields as Value<R>;
  });
}
