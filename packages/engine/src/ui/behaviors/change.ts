// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/kernel/{details,change,controller,undo-stack}.ts.
// Rewritten for og.ui: no DOM events, the event is the engine's UiEvent.

import type { World } from "@origingame/engine";
import type { UiEvent } from "../types.ts";
import type { PrimitiveContext } from "./primitive.ts";

/**
 * Who caused a change: `input` (the player, by pointer, touch, keys or
 * gamepad), `agent` (a semantic UI action from the probe or a screen
 * reader's request, which a callback may refuse), or `imperative` (the
 * game's own call of an api or controller method).
 */
export type ChangeSource = "input" | "agent" | "imperative";

/**
 * Why a change happened, ui-sdk's shared reason vocabulary. A primitive
 * reports a subset and may add its own (`"equip"`, `"swap"`).
 *
 * `trigger-press` (the part that opens or toggles was pressed),
 * `item-press` (a member of a collection was chosen), `close-press`,
 * `press` (a one-part control: a checkbox, a switch), `list-navigation`
 * (arrows, Home and End, typeahead), `item-hover`, `outside-press` (a
 * press outside a layer), `back` (Escape or the `back` action),
 * `focus-out`, `drag` (a drag moved it), `drop`, `swipe`, `scroll`,
 * `hold` (a hold completed), `repeat` (a held step repeated), `step` (a
 * key or a button stepped a value), `item-removed` (the chosen one left,
 * and another was picked), `reset`, `restore` and `imperative`.
 */
export type ChangeReason =
  | "trigger-press" | "item-press" | "close-press" | "press" | "list-navigation" | "item-hover" | "outside-press"
  | "back" | "focus-out" | "drag" | "drop" | "swipe" | "scroll" | "hold" | "repeat" | "step" | "item-removed"
  | "reset" | "restore" | "imperative";

/** What every `on<Key>Change(value, details)` callback receives. */
export interface ChangeDetails<Reason extends string = ChangeReason> {
  /** Why it changed. */
  readonly reason: Reason;
  /** Who caused it. */
  readonly source: ChangeSource;
  /** The engine event behind it, when an input caused it. */
  readonly event: UiEvent | undefined;
  /** Refuses the change: an uncontrolled value stays as it was. */
  cancel(): void;
  /** Whether a callback refused it. */
  readonly canceled: boolean;
}

/** What a change is asked with. */
export interface ChangeOptions<Reason extends string = ChangeReason> {
  reason?: Reason | undefined;
  event?: UiEvent | undefined;
  source?: ChangeSource | undefined;
}

let current: ChangeSource | undefined;

/**
 * Runs `run` with every change it asks counted as from `source`: how a
 * slot's event handler marks its changes as the player's, and the semantic
 * UI actions mark theirs as an agent's.
 */
export function withSource<T>(source: ChangeSource, run: () => T): T {
  const outer = current;
  current = source;
  try {
    return run();
  } finally {
    current = outer;
  }
}

/**
 * The event an api method hands a callback that takes one, when no input
 * caused it (the game's own call, or an agent's semantic action): type
 * `action`, `key` the method's name, at no point.
 */
export function apiEvent(world: World, key: string): UiEvent {
  return { world, type: "action", x: 0, y: 0, key, value: "", bounds: null, scroll: null };
}

/** Builds the details a callback receives. */
export function createDetails<Reason extends string>(reason: Reason, options?: ChangeOptions<Reason>): ChangeDetails<Reason> {
  let canceled = false;
  return {
    reason,
    source: options?.source ?? current ?? "imperative",
    event: options?.event,
    cancel() {
      canceled = true;
    },
    get canceled() {
      return canceled;
    },
  };
}

const callbackName = (key: string) => `on${key[0]!.toUpperCase()}${key.slice(1)}Change`;

/**
 * A change function for a primitive's api (ui-sdk's `createChange`): every
 * change a player sees goes through it. `change(key, value, { reason })`
 * calls the option `on<Key>Change(value, details)`; unless that cancels
 * it, an uncontrolled key (its option left out) takes the value in state,
 * and a controlled one waits for the game to pass it back. Answers whether
 * the change went through. A value equal to the current one is no change.
 * Its details always carry an event: the input's, else `apiEvent`'s.
 */
export function createChange<O extends object, S extends object>(context: PrimitiveContext<O, S>) {
  return function change<K extends keyof S & string>(
    key: K,
    value: S[K],
    options?: ChangeOptions<string>,
  ): boolean {
    const state = context.store.peek();
    if (Object.is(state[key], value)) return false;
    // A change no input caused still hands its callback an event, for the world it writes to.
    const details = createDetails(options?.reason ?? "imperative", { ...options, event: options?.event ?? apiEvent(context.world, key) });
    const opts = context.options() as Record<string, unknown>;
    const callback = opts[callbackName(key)];
    if (typeof callback === "function") (callback as (v: unknown, d: ChangeDetails<string>) => void)(value, details);
    if (details.canceled) return false;
    if (opts[key] === undefined) context.store.set({ [key]: value } as unknown as Partial<S>);
    return true;
  };
}

/** The change function `createChange` returns. */
export type Change<S extends object> = <K extends keyof S & string>(key: K, value: S[K], options?: ChangeOptions<string>) => boolean;

/**
 * A handle the game passes as a primitive's `controller` option, to call
 * its api from outside it (ui-sdk's `createController`): `ctrl.call` runs
 * once the primitive mounts, and is a no-op before.
 */
export function createController<A extends object>() {
  let api: A | undefined;
  return {
    /** @internal The primitive connects its api here. */
    connect(next: A | undefined) {
      api = next;
    },
    /** The mounted primitive's api, or undefined before it mounts. */
    get api(): A | undefined {
      return api;
    },
  };
}

/** A controller from `createController`. */
export type Controller<A extends object> = ReturnType<typeof createController<A>>;

/**
 * An undo history of values (ui-sdk's `createUndoStack`): `push` records
 * one, `undo` and `redo` step through them, `limit` (100) caps it. For an
 * editor's Ctrl+Z: a loadout, a level editor's palette, a key binding.
 */
export function createUndoStack<T>(initial: T, options?: { limit?: number }) {
  const limit = options?.limit ?? 100;
  let past: T[] = [];
  let future: T[] = [];
  let present = initial;
  return {
    get value() {
      return present;
    },
    push(value: T) {
      if (Object.is(value, present)) return;
      past.push(present);
      if (past.length > limit) past = past.slice(past.length - limit);
      present = value;
      future = [];
    },
    undo(): T | undefined {
      const prev = past.pop();
      if (prev === undefined) return undefined;
      future.push(present);
      present = prev;
      return present;
    },
    redo(): T | undefined {
      const next = future.pop();
      if (next === undefined) return undefined;
      past.push(present);
      present = next;
      return present;
    },
    get canUndo() {
      return past.length > 0;
    },
    get canRedo() {
      return future.length > 0;
    },
    clear() {
      past = [];
      future = [];
    },
  };
}

/**
 * A draft that commits on confirm and reverts on back (ui-sdk's
 * `createCommit`): an inline edit, a key rebinding, a slider with
 * Apply. `edit` changes the draft, `commit` hands it to `onCommit` and
 * `revert` drops it.
 */
export function createCommit<T>(read: () => T, onCommit: (value: T, details: ChangeDetails<"commit" | "imperative">) => void) {
  let draft: { value: T } | undefined;
  return {
    get value(): T {
      return draft ? draft.value : read();
    },
    get dirty() {
      return draft !== undefined && !Object.is(draft.value, read());
    },
    edit(value: T) {
      draft = { value };
    },
    commit(options?: ChangeOptions<"commit" | "imperative">): boolean {
      if (!draft) return false;
      const value = draft.value;
      draft = undefined;
      const details = createDetails(options?.reason ?? "commit", options);
      onCommit(value, details);
      return !details.canceled;
    },
    revert() {
      draft = undefined;
    },
  };
}
