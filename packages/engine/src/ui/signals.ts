// Solid 1.9's scheduling as NSH's reactive graph ports it (third_party/nsh-reactive,
// Apache-2.0), in TypeScript for the game's own JS engine.
// The UI's reactive graph, Solid 1.9's model:
// signals, memos, render effects and effects, owners that dispose
// what was made under them, batches, untracked reads. A component's body runs
// once; what changes is a function the renderer follows. Nothing here reads the
// simulation: a store reaches it through `useStore`.

/** Reads a value and, inside a computation, subscribes it. */
export type Accessor<T> = () => T;
/** A written value: read it by calling it, write it with `set`. */
export interface Signal<T> extends Accessor<T> {
  /** Writes it; what read it runs again, unless the value is equal. */
  set(value: T): void;
  /** Writes what `fn` makes of its value now. */
  update(fn: (value: T) => T): void;
}

interface Owner {
  owner: Owner | null;
  owned: Computation[] | null;
  cleanups: (() => void)[] | null;
  context: Map<symbol, unknown> | null;
  depth: number;
  /** The computation that made this root, which may dispose it (a `<For>`'s row). */
  maker?: Computation | null;
  onError?: (error: unknown) => void;
}

interface Source {
  observers: Set<Computation>;
}

interface Computation extends Owner, Source {
  fn: (prev: unknown) => unknown;
  value: unknown;
  sources: Set<Source>;
  state: number;
  queued: boolean;
  /** A memo has observers to tell; an effect runs after the render effects. */
  kind: "memo" | "render" | "effect";
  equals: ((a: unknown, b: unknown) => boolean) | false;
  /** A read of the world, which may wait for the boundary that draws it (`deferring`). */
  worldRead: boolean;
}

/** Computations left for the boundary that draws them (`deferring`). */
export type Deferred = Set<object>;

const CLEAN: number = 0, STALE: number = 1, PENDING: number = 2, DISPOSED: number = 3;

let owner: Owner | null = null;
let listener: Computation | null = null;
let batching = 0;
/** O(1) depth-bucketed priority queue indexed by owner depth (shallowest runs first). */
const buckets: Computation[][] = [];
let minDepth = Infinity;
let queuedCount = 0;
/** Deferred user effects with O(1) cursor dequeue (`effectHead`). */
const effects: Computation[] = [];
let effectHead = 0;
let runs = 0;
let deferred: Set<Computation> | null = null;
/** How many computations wait in some `Deferred`. */
let waiting = 0;
let running: Computation | null = null;

function enqueue(c: Computation): void {
  if (c.queued || c.state === DISPOSED) return;
  c.queued = true;
  let bucket = buckets[c.depth];
  if (!bucket) buckets[c.depth] = bucket = [];
  bucket.push(c);
  if (c.depth < minDepth) minDepth = c.depth;
  queuedCount++;
}

function track(source: Source): void {
  if (!listener) return;
  source.observers.add(listener);
  listener.sources.add(source);
}

// A changed source makes its readers stale; a memo among them makes its own
// readers pending: they run only if the memo's value turns out changed.
function mark(source: Source): void {
  for (const c of source.observers) {
    if (c.state !== CLEAN && c.state !== PENDING) continue;
    c.state = STALE;
    enqueue(c);
    if (c.kind === "memo") pend(c);
  }
}

function pend(memo: Computation): void {
  for (const c of memo.observers) {
    if (c.state !== CLEAN) continue;
    c.state = PENDING;
    enqueue(c);
    if (c.kind === "memo") pend(c);
  }
}

function clean(c: Owner): void {
  const errors: unknown[] = [];
  if (c.owned) {
    const children = c.owned;
    c.owned = null;
    for (const child of children) {
      try { dispose(child); } catch (error) { errors.push(error); }
    }
  }
  if (c.cleanups) {
    const cleanups = c.cleanups;
    c.cleanups = null;
    for (const fn of cleanups) {
      try { fn(); } catch (error) { errors.push(error); }
    }
  }
  if ("sources" in c) {
    const comp = c as Computation;
    for (const s of comp.sources) s.observers.delete(comp);
    comp.sources.clear();
  }
  if (errors.length) throw new AggregateError(errors, "og.ui: cleanup failed");
}

function dispose(c: Computation): void {
  c.state = DISPOSED;
  clean(c);
}

// An owner left waiting may be about to dispose `c`: it goes first, as depth
// orders the queue.
function settleOwners(c: Computation): void {
  const above: Owner[] = [];
  for (let o = c.owner; o; o = o.owner) above.push(o);
  for (let i = above.length - 1; i >= 0; i--) {
    const o = above[i]!;
    if (o.maker) run(o.maker);
    if ("fn" in o) run(o as Computation);
  }
}

function run(c: Computation): void {
  if (c.state === DISPOSED || c.state === CLEAN) return;
  if (c.state === PENDING) {
    // Only memos it reads may have changed: bring them up to date, and run
    // only if one did (it then made this one stale).
    for (const s of [...c.sources]) {
      if ("fn" in s) run(s as Computation);
      if ((c.state as number) === STALE) break;
    }
    if ((c.state as number) === PENDING) { c.state = CLEAN; return; }
  }
  c.state = CLEAN;
  const [prevOwner, prevListener, prevRunning] = [owner, listener, running];
  owner = c;
  listener = c;
  running = c;
  let value: unknown;
  try {
    clean(c);
    value = c.fn(c.value);
  } catch (error) {
    let boundary = c.owner;
    while (boundary && !boundary.onError) boundary = boundary.owner;
    if (!boundary?.onError) throw error;
    untrack(() => boundary.onError!(error));
    return;
  } finally {
    owner = prevOwner;
    listener = prevListener;
    running = prevRunning;
  }
  if ((c.state as number) === DISPOSED) return;
  const same = c.kind === "memo" && c.equals !== false && c.equals(c.value, value);
  c.value = value;
  if (c.kind === "memo" && !same) {
    for (const o of c.observers) {
      if (o.state === CLEAN || o.state === PENDING) { o.state = STALE; enqueue(o); }
    }
  }
}

/** O(1) amortized dequeue of the shallowest owner-depth computation so parent branches (<Show>/<For>) dispose stale children before they run. */
function nextQueued(): Computation {
  while (minDepth < buckets.length) {
    const bucket = buckets[minDepth];
    if (bucket && bucket.length > 0) {
      const c = bucket.pop()!;
      c.queued = false;
      queuedCount--;
      if (queuedCount === 0) minDepth = Infinity;
      return c;
    }
    minDepth++;
  }
  queuedCount = 0;
  minDepth = Infinity;
  throw new Error("og.ui: scheduler queue underflow");
}

function flush(): void {
  if (batching > 0) return;
  batching++;
  let ok = false;
  try {
    while (queuedCount > 0 || effectHead < effects.length) {
      while (queuedCount > 0) {
        if (++runs > 1_000_000) throw new Error("og.ui: a computation keeps writing what it reads");
        const c = nextQueued();
        if (c.state === DISPOSED || c.state === CLEAN) continue;
        if (c.kind === "effect") effects.push(c);
        else if (deferred && (c.worldRead || c.state === PENDING)) {
          if (!deferred.has(c)) waiting++;
          deferred.add(c);
        } else {
          if (waiting > 0) settleOwners(c);
          run(c);
        }
      }
      if (effectHead < effects.length) {
        const effect = effects[effectHead++]!;
        if (effectHead >= effects.length) {
          effects.length = 0;
          effectHead = 0;
        }
        if (waiting > 0) settleOwners(effect);
        run(effect);
      }
    }
    ok = true;
  } finally {
    if (!ok) {
      for (const bucket of buckets) {
        if (!bucket) continue;
        for (const c of bucket) {
          c.queued = false;
          if (c.state !== DISPOSED) c.state = CLEAN;
        }
        bucket.length = 0;
      }
      queuedCount = 0;
      minDepth = Infinity;
      for (let i = effectHead; i < effects.length; i++) {
        const c = effects[i]!;
        if (c.state !== DISPOSED) c.state = CLEAN;
      }
      effects.length = 0;
      effectHead = 0;
    }
    batching--;
    runs = 0;
  }
}

function computation(fn: (prev: unknown) => unknown, value: unknown, kind: Computation["kind"], equals: Computation["equals"] = Object.is): Computation {
  const depth = owner ? owner.depth + 1 : 0;
  const c: Computation = { fn, value, kind, equals, sources: new Set(), observers: new Set(), state: STALE, queued: false, owner, owned: null, cleanups: null, context: null, depth, worldRead: false };
  if (owner) (owner.owned ??= []).push(c);
  return c;
}

/** Development component state; nested components get their own slot sequence. */
export interface HotState { slots: { kind: string; value: unknown }[] }
let hotState: { state: HotState; index: number } | null = null;
export function hotSlot<T>(kind: string, make: () => T): T {
  if (!hotState) return make();
  const { state } = hotState;
  const index = hotState.index++;
  if (state.slots[index]?.kind !== kind) state.slots.splice(index);
  const slot = state.slots[index] ?? (state.slots[index] = { kind, value: make() });
  return slot.value as T;
}
export function withHotState<T>(state: HotState, fn: () => T): T {
  const previous = hotState;
  hotState = { state, index: 0 };
  try { return fn(); }
  finally { state.slots.length = hotState.index; hotState = previous; }
}

/** A value that is written: `count()` reads it, `count.set(n)` writes it. */
export function createSignal<T>(value: T, options?: { equals?: false | ((a: T, b: T) => boolean) }): Signal<T> {
  return hotSlot(`signal:${typeof value}`, () => signal(value, options));
}

function signal<T>(value: T, options?: { equals?: false | ((a: T, b: T) => boolean) }): Signal<T> {
  const source: Source = { observers: new Set() };
  const equals = options?.equals === undefined ? Object.is : options.equals;
  const read = (() => { track(source); return value; }) as Signal<T>;
  read.set = (next: T) => {
    if (equals !== false && equals(value, next)) return;
    value = next;
    mark(source);
    flush();
  };
  read.update = (fn) => read.set(fn(untrack(() => value)));
  return read;
}

/** A value computed from others, cached until one of them changes. */
export function createMemo<T>(fn: (prev: T | undefined) => T, initial?: T, options?: { equals?: false | ((a: T, b: T) => boolean) }): Accessor<T> {
  return memo(fn, initial, false, options?.equals);
}

/** A memo over the world, whose drawing `deferring` may leave for later. */
export function createWorldRead<T>(fn: (prev: T | undefined) => T): Accessor<T> {
  return memo(fn, undefined, true);
}

function memo<T>(fn: (prev: T | undefined) => T, initial: T | undefined, worldRead: boolean, equals?: false | ((a: T, b: T) => boolean)): Accessor<T> {
  const c = computation(fn as (p: unknown) => unknown, initial, "memo", (equals ?? Object.is) as Computation["equals"]);
  c.worldRead = worldRead;
  run(c);
  return () => {
    if (c.state === STALE || c.state === PENDING) run(c);
    track(c);
    return c.value as T;
  };
}

/** Runs `fn` now and again whenever what it read changes, before effects. */
export function createRenderEffect<T>(fn: (prev: T | undefined) => T, initial?: T): void {
  run(computation(fn as (p: unknown) => unknown, initial, "render"));
}

/** Runs `fn` after the render effects, and again whenever what it read changes. */
export function createEffect<T>(fn: (prev: T | undefined) => T, initial?: T): void {
  const c = computation(fn as (p: unknown) => unknown, initial, "effect");
  if (batching > 0) effects.push(c);
  else run(c);
}

/** Reads without subscribing. */
export function untrack<T>(fn: () => T): T {
  const prev = listener;
  listener = null;
  try { return fn(); } finally { listener = prev; }
}

/** Writes inside `fn` notify once, when it returns. */
export function batch<T>(fn: () => T): T {
  batching++;
  try { return fn(); } finally { batching--; flush(); }
}

/**
 * `batch`, but a world read and what only draws it are left in `into` rather
 * than run. An effect still runs, and it or anything else that reads one of
 * them meanwhile brings that one up to date.
 */
export function deferring(into: Deferred, fn: () => void): void {
  const outer = deferred;
  deferred = into as Set<Computation>;
  try { batch(fn); } finally { deferred = outer; }
}

/** Queues what `deferring` left in `from`: inside a `batch`, it runs with the rest. */
export function resume(from: Deferred): void {
  waiting -= from.size;
  for (const c of from as Set<Computation>) enqueue(c);
  from.clear();
}

/** An owner nothing disposes but the `dispose` it is handed. */
export function createRoot<T>(fn: (dispose: () => void) => T): T {
  const root: Owner = { owner, owned: null, cleanups: null, context: null, depth: owner ? owner.depth + 1 : 0, maker: running };
  const [prevOwner, prevListener] = [owner, listener];
  owner = root;
  listener = null;
  try { return fn(() => clean(root)); } finally { owner = prevOwner; listener = prevListener; }
}

/** Runs `fn` when the current owner is disposed or runs again. */
export function onCleanup(fn: () => void): void {
  if (owner) (owner.cleanups ??= []).push(fn);
}

export function getOwner(): unknown { return owner; }

/** Runs `fn` under `o` (from `getOwner`), so what it makes belongs there. */
export function runWithOwner<T>(o: unknown, fn: () => T): T {
  const [prevOwner, prevListener] = [owner, listener];
  owner = o as Owner | null;
  listener = null;
  try { return fn(); } finally { owner = prevOwner; listener = prevListener; }
}

/** A value components below a provider read with `useContext`. */
export interface Context<T> {
  /** Its identity. */
  readonly id: symbol;
  /** What `useContext` gives where no provider is above. */
  readonly defaultValue: T;
}

/** A context: `provide` gives it a value for the components made inside a function, `useContext` reads it, `defaultValue` where none is given. */
export function createContext<T>(defaultValue: T): Context<T> {
  return { id: Symbol("context"), defaultValue };
}

/** The value the nearest `provide` above gave `context`, else its default. */
export function useContext<T>(context: Context<T>): T {
  for (let o = owner; o; o = o.owner) {
    if (o.context?.has(context.id)) return o.context.get(context.id) as T;
  }
  return context.defaultValue;
}

/** Runs `fn` with `context` set to `value` for everything made under it. */
export function provide<T, R>(context: Context<T>, value: T, fn: () => R): R {
  if (!owner) throw new Error("og.ui: provide requires an owner");
  const o: Owner = { owner, owned: null, cleanups: null, context: new Map([[context.id, value]]), depth: owner ? owner.depth + 1 : 0 };
  if (owner) (owner.cleanups ??= []).push(() => clean(o));
  const prev = owner;
  owner = o;
  try { return fn(); } finally { owner = prev; }
}

/** Owns the subtree's computations and catches errors on later updates too. */
export function catchError<T>(fn: () => T, onError: (error: unknown) => void): T | undefined {
  const scope = computation(() => undefined, undefined, "render");
  scope.state = CLEAN;
  scope.onError = onError;
  return runWithOwner(scope, () => {
    try { return fn(); }
    catch (error) { clean(scope); onError(error); return undefined; }
  });
}
