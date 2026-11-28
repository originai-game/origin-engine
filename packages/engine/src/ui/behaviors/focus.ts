// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/focus/{roving-focus,grid-focus,focus-recovery,spatial}.ts
// and popups/modal.ts's focus trap. og-ui-next owns focus: it moves it with
// Tab, the arrows, the d-pad and the stick by Android's FocusFinder
// (crates/og-ui-next/src/nav.rs), keeps the modal stack, and checkpoints both.
// These behaviors only declare groups and ask for focus through host props.

import type { UiEvent } from "../types.ts";
import type { HostOut, PartInfo, SlotPiece, Store } from "./primitive.ts";

/** Which arrows move inside a roving group: Up and Down, Left and Right, or all four (a grid, a rating). */
export type Orientation = "vertical" | "horizontal" | "both";

let nonce = 0;

/**
 * A focus request: give the result to a part's `autofocus` and it takes
 * the focus at the next tick boundary, as an `autofocus` node does when it
 * shows. Each call answers a fresh value, so asking again asks again.
 */
export function focusRequest(): string {
  return `f${++nonce}`;
}

/** The state a focus behavior keeps: which part has the stop, and a pending request. */
export interface FocusState {
  /** The key of the part with the tab stop (the one focused last), or null. */
  focused: string | null;
  /** A part asked to take the focus: its key and the request. */
  focusAsk?: { key: string; ask: string } | null | undefined;
}

/** Moves the focus to the part keyed `key` (a request it answers at the next boundary). */
export function focusKey(store: Store<FocusState>, key: string): void {
  store.set({ focused: key, focusAsk: { key, ask: focusRequest() } });
}

const ARROWS: Record<Orientation, readonly string[]> = {
  vertical: ["ArrowUp", "ArrowDown"],
  horizontal: ["ArrowLeft", "ArrowRight"],
  both: ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"],
};

/** Options of `createRovingFocus`. */
export interface RovingFocusOptions {
  /** Which arrows move among the items (`vertical` by default). The others pass to the layout around it. */
  orientation?: (() => Orientation) | undefined;
  /** Moving past an end wraps round (false: it stops, and the d-pad leaves the group). */
  loop?: (() => boolean) | undefined;
  /** The item focused last keeps the stop (true), rather than the preferred one. */
  remember?: boolean | undefined;
  /** Every item's key, in order: what Home, End and typeahead move along. */
  keys: () => readonly string[];
  /** Whether an item takes no focus now (skipped by Home and End, as by the arrows). */
  skip?: ((key: string) => boolean) | undefined;
}

/**
 * One tab stop for a group's items, the arrows, the d-pad and the stick
 * among them, as the WAI-ARIA practices ask of toolbars, listboxes, tab
 * lists and radio groups (ui-sdk's `createRovingFocus`). og-ui-next does
 * the moving (`focusGroup`, `focusRoving`, `focusMemory`): Tab enters the
 * group at its selected, checked or last member; this adds Home and End,
 * keeps the stop in state under `focused`, and can move it (`focus(key)`).
 *
 * ```ts
 * const roving = createRovingFocus(ctx.store, { keys: () => ids(), orientation: () => "horizontal" });
 * // root: use: [roving.group], item: use: [roving.item]
 * ```
 */
export function createRovingFocus<S extends FocusState>(store: Store<S>, options: RovingFocusOptions) {
  const st = store as unknown as Store<FocusState>;
  const orientation = () => options.orientation?.() ?? "vertical";
  const live = () => options.keys().filter((k) => !options.skip?.(k));
  const focus = (key: string) => focusKey(st, key);
  const step = (from: string, by: number): string | undefined => {
    const keys = live();
    if (!keys.length) return undefined;
    const at = keys.indexOf(from);
    if (at < 0) return keys[0];
    const next = at + by;
    if (options.loop?.()) return keys[(next + keys.length) % keys.length];
    return keys[Math.max(0, Math.min(keys.length - 1, next))];
  };
  const group: SlotPiece<S, unknown, unknown> = {
    host: () => ({
      focusGroup: options.loop?.() ? "wrap" : "stop",
      focusRoving: true,
      focusMemory: options.remember ?? true,
      "data-orientation": orientation(),
    }),
  };
  const item: SlotPiece<S, unknown, unknown> = {
    host: (s, part) => {
      const ask = (s as FocusState).focusAsk;
      const own = orientation() === "both" || options.loop?.() ? [] : ARROWS[orientation()];
      return { tabIndex: 0, keys: ["Home", "End", ...own].join(" "), autofocus: ask && ask.key === part.key ? ask.ask : undefined } as HostOut;
    },
    on: {
      focus: (_e, c) => {
        if (st.peek().focused !== c.key) st.set({ focused: c.key });
      },
      key: (e, c) => {
        const keys = live();
        if (e.key === "Home" && keys[0]) focus(keys[0]);
        else if (e.key === "End" && keys.length) focus(keys[keys.length - 1]!);
        else if (ARROWS[orientation()].includes(e.key) && !(options.loop?.() ?? false) && orientation() !== "both") {
          // A list's ends stop, rather than leaving the list as the layout would.
          const prev = e.key === "ArrowUp" || e.key === "ArrowLeft";
          const to = step(c.key, prev ? -1 : 1);
          if (to && to !== c.key) focus(to);
        } else return;
        return false;
      },
    },
  };
  return {
    /** The group's piece: put it on the slot around the items. */
    group,
    /** Each item's piece. */
    item,
    /** The key with the stop now. */
    current: () => st.peek().focused,
    /** Moves the stop and the focus to `key`. */
    focus,
    /** The key `by` items from `from` along the group, or undefined. */
    step,
    /** The arrows this group moves with. */
    keys: () => ARROWS[orientation()],
  };
}

/** What `createRovingFocus` returns. */
export type RovingFocus = ReturnType<typeof createRovingFocus>;

const GRID_KEYS = "ArrowUp ArrowDown ArrowLeft ArrowRight Home End PageUp PageDown";

/** Options of `createGridFocus`. */
export interface GridFocusOptions {
  /** The cells' keys by row: `rows()[r][c]`. A hole is undefined (an empty slot is still a key). */
  rows: () => readonly (readonly (string | undefined)[])[];
  /** Arrows past an edge wrap to the other side of the row or column. */
  wrap?: (() => boolean) | undefined;
  /** Whether a cell takes no focus now (a locked slot). */
  skip?: ((key: string) => boolean) | undefined;
}

/**
 * Focus over a grid of cells by row and column (ui-sdk's
 * `createGridFocus`): an inventory, a level select, a skill grid, a
 * calendar. The arrows and the d-pad move one cell, skipping holes and
 * locked cells; Home and End go to the row's ends, Ctrl+Home and Ctrl+End
 * (and PageUp, PageDown) to the grid's. One tab stop, kept under `focused`.
 * og-ui-next's spatial moves leave the grid at an edge without `wrap`.
 */
export function createGridFocus<S extends FocusState>(store: Store<S>, options: GridFocusOptions) {
  const st = store as unknown as Store<FocusState>;
  const where = (key: string): [number, number] | undefined => {
    const rows = options.rows();
    for (let r = 0; r < rows.length; r++) {
      const c = rows[r]!.indexOf(key);
      if (c >= 0) return [r, c];
    }
    return undefined;
  };
  const ok = (k: string | undefined): k is string => k !== undefined && !options.skip?.(k);
  const move = (key: string, dr: number, dc: number): string | undefined => {
    const rows = options.rows();
    const at = where(key);
    if (!at) return undefined;
    let [r, c] = at;
    const width = Math.max(...rows.map((row) => row.length));
    for (let i = 0; i < Math.max(rows.length, width); i++) {
      r += dr;
      c += dc;
      if (options.wrap?.()) {
        r = (r + rows.length) % rows.length;
        c = (c + width) % width;
      } else if (r < 0 || r >= rows.length || c < 0 || c >= width) return undefined;
      const k = rows[r]?.[c];
      if (ok(k)) return k;
    }
    return undefined;
  };
  const edge = (key: string, code: string, ctrl: boolean): string | undefined => {
    const rows = options.rows();
    const at = where(key);
    if (!at) return undefined;
    const flat = (list: readonly (string | undefined)[]) => list.filter(ok);
    if (code === "Home") return ctrl ? flat(rows.flat())[0] : flat(rows[at[0]]!)[0];
    if (code === "End") {
      const list = ctrl ? flat(rows.flat()) : flat(rows[at[0]]!);
      return list[list.length - 1];
    }
    if (code === "PageUp") return flat(rows.map((row) => row[at[1]]))[0];
    if (code === "PageDown") {
      const list = flat(rows.map((row) => row[at[1]]));
      return list[list.length - 1];
    }
    return undefined;
  };
  const DIRS: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
  const focus = (key: string) => focusKey(st, key);
  const group: SlotPiece<S, unknown, unknown> = {
    host: () => ({ focusGroup: options.wrap?.() ? "wrap" : "stop", focusRoving: true, focusMemory: true }),
  };
  const cell: SlotPiece<S, unknown, unknown> = {
    host: (s, part) => {
      const ask = (s as FocusState).focusAsk;
      return { tabIndex: 0, keys: GRID_KEYS, autofocus: ask && ask.key === part.key ? ask.ask : undefined } as HostOut;
    },
    on: {
      focus: (_e, c) => {
        if (st.peek().focused !== c.key) st.set({ focused: c.key });
      },
      key: (e, c) => {
        const d = DIRS[e.key];
        const to = d ? move(c.key, d[0], d[1]) : edge(c.key, e.key, false);
        if (d && !to) return; // the layout takes it on, out of the grid
        if (to) focus(to);
        return to ? false : undefined;
      },
    },
  };
  return { group, cell, focus, move, where, current: () => st.peek().focused };
}

/** What `createGridFocus` returns. */
export type GridFocus = ReturnType<typeof createGridFocus>;

/** Options of `createSpatialNav`. */
export interface SpatialNavOptions {
  /** At its edge: `stop` leaves for the control beyond (the default), `wrap` goes round inside it. */
  edge?: (() => "stop" | "wrap") | undefined;
  /** Coming back in lands on the member it last had (true). */
  remember?: boolean | undefined;
  /** It is one Tab stop (a toolbar, a skill tree), not one per member. */
  oneStop?: boolean | undefined;
}

/**
 * D-pad, stick and arrow navigation across a free 2D layout: a skill tree,
 * a world map's nodes, a crafting bench, a HUD's radial of panels; not
 * only a list or a grid. og-ui-next picks the nearest control in the
 * pressed direction by its laid-out box (Android's FocusFinder), so any
 * arrangement works with no keys listed: this declares the region, its
 * edge rule and its memory. Regions nest: a move tries the inner region,
 * then the one around it.
 */
export function createSpatialNav(options?: SpatialNavOptions) {
  const region: SlotPiece<object, unknown, unknown> = {
    host: () => ({
      focusGroup: options?.edge?.() ?? "stop",
      focusMemory: options?.remember ?? true,
      focusRoving: options?.oneStop ?? false,
    }),
  };
  const node: SlotPiece<object, unknown, unknown> = { host: () => ({ tabIndex: 0 }) };
  return { region, node };
}

/**
 * A modal focus trap (ui-sdk's modal layer): while `active`, the focus
 * stays inside the slot (Tab, the arrows and the d-pad go round in it),
 * screen readers see only it, `back` and Escape reach `onBack`, and when
 * it goes the focus returns where it was. og-ui-next keeps the stack of
 * modals, so traps nest (a confirm over a settings sheet over a pause
 * menu) and a snapshot restores them.
 */
export function createFocusTrap(options: { active: () => boolean; onBack?: ((e: UiEvent) => void) | undefined }) {
  const trap: SlotPiece<object, unknown, unknown> = {
    host: () => ({ modal: options.active(), focusGroup: "wrap" }),
    on: {
      action: {
        back: (e) => {
          if (!options.active() || !options.onBack) return;
          options.onBack(e);
          return false;
        },
      },
    },
  };
  return { trap };
}

/**
 * Where the focus goes when the part that has it leaves (ui-sdk's
 * `createFocusRecovery`): a slot sold out of a shop, an item dropped from
 * a list, a toast dismissed. Call `removed(key, keys)` with the key that
 * left and the keys before it left; the focus moves to the next one, else
 * the previous, else `fallback`.
 */
export function createFocusRecovery<S extends FocusState>(store: Store<S>, options?: { fallback?: (() => string | undefined) | undefined }) {
  const st = store as unknown as Store<FocusState>;
  return {
    removed(key: string, before: readonly string[], after: readonly string[]) {
      if (st.peek().focused !== key) return;
      const at = before.indexOf(key);
      const next = before.slice(at + 1).find((k) => after.includes(k)) ?? before.slice(0, Math.max(0, at)).reverse().find((k) => after.includes(k)) ?? options?.fallback?.();
      if (next) focusKey(st, next);
      else st.set({ focused: null });
    },
  };
}

/** The `PartInfo` key helper, re-exported for slots that compare keys. */
export type { PartInfo };
