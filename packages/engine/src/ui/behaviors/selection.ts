// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/selection/{selection-model,lasso}.ts and
// lists/{listbox-behavior,listbox-engine,tree-collection,tree-checked}.ts.

import type { ChangeDetails, ChangeOptions } from "./change.ts";
import type { SlotPiece, Store } from "./primitive.ts";
import { fuzzyFilter, normalize } from "./text.ts";

type Why = ChangeOptions<string>;

/** Options of `createSelection`. */
export interface SelectionOptions {
  /** Asks for a new selection; answers whether it went through. Pass the primitive's change: `(v, why) => change("value", v, why)`. */
  set: (value: string[], why: Why) => boolean;
  /** The selected keys now. */
  get: () => readonly string[];
  /** Every key in list order, for ranges and select all. */
  order: () => readonly string[];
  /** More than one can be selected (false). */
  multiple?: (() => boolean) | undefined;
  /** Whether a key can be chosen, toggled or added to a range (every one). */
  selectable?: ((key: string) => boolean) | undefined;
  /** At most this many (multiple only): a loadout's four slots. */
  max?: (() => number) | undefined;
}

/**
 * The selection rules of a listbox for a `string[]` selection (ui-sdk's
 * `createSelection`): `choose` selects one, `toggle` adds or removes one
 * (Space, Ctrl+press), `extend` selects a Shift range from the anchor,
 * `toggleAll` is Ctrl+A. In single mode `toggle` clears the chosen one
 * and `extend` chooses. `max` caps a multiple selection, so a fifth pick
 * on a four-slot loadout is refused.
 */
export function createSelection(options: SelectionOptions) {
  const multiple = () => options.multiple?.() ?? false;
  const ok = (k: string) => options.selectable?.(k) ?? true;
  const capped = (next: string[]) => (multiple() && options.max ? next.length <= options.max() : true);
  let anchor: string | null = null;
  const put = (next: string[], why: Why) => capped(next) && options.set(next, why);
  return {
    isSelected: (key: string) => options.get().includes(key),
    choose(key: string, why: Why = {}): boolean {
      if (!ok(key)) return false;
      anchor = key;
      return put([key], why);
    },
    toggle(key: string, why: Why = {}): boolean {
      if (!ok(key)) return false;
      anchor = key;
      const now = options.get();
      if (!multiple()) return put(now.length === 1 && now[0] === key ? [] : [key], why);
      return put(now.includes(key) ? now.filter((k) => k !== key) : [...now, key], why);
    },
    extend(key: string, why: Why & { from?: string | null | undefined } = {}): boolean {
      if (!multiple()) return this.choose(key, why);
      const order = options.order();
      const from = anchor ?? why.from ?? key;
      const a = order.indexOf(from);
      const b = order.indexOf(key);
      if (a < 0 || b < 0) return this.choose(key, why);
      const range = order.slice(Math.min(a, b), Math.max(a, b) + 1).filter(ok);
      const kept = options.get().filter((k) => !range.includes(k));
      return put([...kept, ...range], why);
    },
    toggleAll(why: Why = {}): boolean {
      if (!multiple()) return false;
      const all = options.order().filter(ok);
      const now = options.get();
      return put(all.every((k) => now.includes(k)) ? [] : all, why);
    },
    clear: (why: Why = {}) => put([], why),
    anchor: () => anchor,
    setAnchor: (key: string | null) => {
      anchor = key;
    },
  };
}

/** What `createSelection` returns. */
export type Selection = ReturnType<typeof createSelection>;

/** One option of a listbox (ui-sdk's `ListItem`). */
export interface ListItem {
  value: string;
  label: string;
  disabled?: boolean | undefined;
  /** Other names it is found by (`"heal"` for a Potion). */
  keywords?: readonly string[] | undefined;
  /** The group heading it sits under. */
  group?: string | undefined;
}

/** The state `createListbox` keeps. */
export interface ListboxState {
  /** The highlighted option's value (the one Enter picks), or null. */
  highlighted: string | null;
  /** The filter query. */
  query: string;
}

/** Options of `createListbox`. */
export interface ListboxOptions {
  items: () => readonly ListItem[];
  /** Picks the highlighted option (Enter, confirm, a press). */
  onPick: (value: string, why: Why) => void;
  /** How the query filters: `fuzzy` (the default, ranked), `prefix`, `contains`, or a scorer (0 drops it). */
  filter?: "fuzzy" | "prefix" | "contains" | ((item: ListItem, query: string) => number) | undefined;
  /** Arrows wrap at the ends (true). */
  loop?: (() => boolean) | undefined;
}

/**
 * A highlight that moves through options and filters them as the player
 * types (ui-sdk's `createListbox`): a searchable item list, a command
 * palette, a combobox. The focus stays in the search `Input`; Up and Down
 * (and the d-pad) move the highlight, Enter or `confirm` picks it, Home and
 * End jump. `visible()` is the filtered, ranked list to render.
 */
export function createListbox<S extends ListboxState>(store: Store<S>, options: ListboxOptions) {
  const st = store as unknown as Store<ListboxState>;
  const score = (item: ListItem, q: string): number => {
    const f = options.filter ?? "fuzzy";
    if (typeof f === "function") return f(item, q);
    if (!normalize(q)) return 1;
    if (f === "fuzzy") return fuzzyFilter(item, q);
    const label = normalize(item.label);
    const n = normalize(q);
    return (f === "prefix" ? label.startsWith(n) : label.includes(n)) ? 1 : 0;
  };
  const visible = (): ListItem[] => {
    const q = st().query;
    return options.items()
      .map((item, i) => ({ item, i, s: score(item, q) }))
      .filter((r) => r.s > 0)
      .sort((a, b) => (options.filter === "fuzzy" || options.filter === undefined ? b.s - a.s : 0) || a.i - b.i)
      .map((r) => r.item);
  };
  const live = () => visible().filter((i) => !i.disabled);
  const highlighted = (): string | null => {
    const h = st().highlighted;
    const list = live();
    return h !== null && list.some((i) => i.value === h) ? h : (list[0]?.value ?? null);
  };
  const move = (by: number) => {
    const list = live();
    if (!list.length) return;
    const at = list.findIndex((i) => i.value === highlighted());
    let next = at + by;
    if (options.loop?.() ?? true) next = (next + list.length) % list.length;
    else next = Math.max(0, Math.min(list.length - 1, next));
    st.set({ highlighted: list[next]!.value });
  };
  const pick = (why: Why) => {
    const h = highlighted();
    if (h !== null) options.onPick(h, why);
  };
  const KEYS = "ArrowUp ArrowDown Home End Enter NumpadEnter PageUp PageDown";
  /** On the search Input: it keeps the focus while the arrows move the highlight. */
  const input: SlotPiece<S, unknown, unknown> = {
    host: (s) => ({ value: (s as ListboxState).query, keys: KEYS, role: "combobox", expanded: true }),
    on: {
      change: (e) => {
        st.set({ query: e.value, highlighted: null });
      },
      key: (e) => {
        const list = live();
        if (e.key === "ArrowDown") move(1);
        else if (e.key === "ArrowUp") move(-1);
        else if (e.key === "PageDown") move(5);
        else if (e.key === "PageUp") move(-5);
        else if (e.key === "Home" && list[0]) st.set({ highlighted: list[0].value });
        else if (e.key === "End" && list.length) st.set({ highlighted: list[list.length - 1]!.value });
        else if (e.key === "Enter" || e.key === "NumpadEnter") pick({ reason: "item-press", event: e });
        else return;
        return false;
      },
      action: {
        confirm: (e) => {
          pick({ reason: "item-press", event: e });
          return false;
        },
      },
    },
  };
  /** On each option (keyed by its value): `data-highlighted`, a press picks it, the pointer over it highlights it. */
  const option: SlotPiece<S, unknown, unknown> = {
    host: (_s, part) => {
      const item = options.items().find((i) => i.value === part.key);
      return { role: "option", selected: highlighted() === part.key, disabled: item?.disabled, "data-highlighted": highlighted() === part.key || undefined, tabIndex: -1 };
    },
    on: {
      press: (e, c) => {
        st.set({ highlighted: c.key });
        options.onPick(c.key, { reason: "item-press", event: e });
      },
      pointerMove: (_e, c) => {
        if (st.peek().highlighted !== c.key) st.set({ highlighted: c.key });
      },
    },
  };
  return {
    input,
    option,
    visible,
    highlighted,
    move,
    pick: () => pick({ reason: "imperative" }),
    setQuery: (query: string) => st.set({ query, highlighted: null }),
    highlight: (value: string) => st.set({ highlighted: value }),
  };
}

/** What `createListbox` returns. */
export type Listbox = ReturnType<typeof createListbox>;

/** One node of a tree (ui-sdk's `TreeItemData`): a skill tree's branch, a quest log's chapter, a file. */
export interface TreeNode {
  value: string;
  label: string;
  children?: readonly TreeNode[] | undefined;
  disabled?: boolean | undefined;
}

/** A visible row of a tree, flattened in order. */
export interface TreeRow {
  node: TreeNode;
  depth: number;
  parent: string | null;
  /** It has children. */
  branch: boolean;
  expanded: boolean;
  /** Its place among its siblings, from 1, and their count (for screen readers). */
  position: number;
  size: number;
}

/**
 * The rows a tree shows, in order (ui-sdk's `visibleTreeRows`): each
 * node, then its children while it is `expanded`.
 */
export function visibleTreeRows(nodes: readonly TreeNode[], expanded: readonly string[]): TreeRow[] {
  const out: TreeRow[] = [];
  const walk = (list: readonly TreeNode[], depth: number, parent: string | null) => {
    list.forEach((node, i) => {
      const branch = (node.children?.length ?? 0) > 0;
      const open = branch && expanded.includes(node.value);
      out.push({ node, depth, parent, branch, expanded: open, position: i + 1, size: list.length });
      if (open) walk(node.children!, depth + 1, node.value);
    });
  };
  walk(nodes, 0, null);
  return out;
}

/** A tree's check states (ui-sdk's `treeCheckedStates`): a branch is checked when all its leaves are, `"mixed"` when some are. */
export function treeCheckedStates(nodes: readonly TreeNode[], checked: readonly string[]): Map<string, boolean | "mixed"> {
  const out = new Map<string, boolean | "mixed">();
  const visit = (node: TreeNode): boolean | "mixed" => {
    if (!node.children?.length) {
      const on = checked.includes(node.value);
      out.set(node.value, on);
      return on;
    }
    const kids = node.children.map(visit);
    const state = kids.every((k) => k === true) ? true : kids.some((k) => k !== false) ? "mixed" : false;
    out.set(node.value, state);
    return state;
  };
  nodes.forEach(visit);
  return out;
}

/** The leaves checked after toggling `value` (ui-sdk's `toggleTreeChecked`): a branch checks or clears every leaf under it. */
export function toggleTreeChecked(nodes: readonly TreeNode[], checked: readonly string[], value: string): string[] {
  const find = (list: readonly TreeNode[]): TreeNode | undefined => {
    for (const n of list) {
      if (n.value === value) return n;
      const f = n.children && find(n.children);
      if (f) return f;
    }
    return undefined;
  };
  const node = find(nodes);
  if (!node) return [...checked];
  const leaves: string[] = [];
  const collect = (n: TreeNode) => (n.children?.length ? n.children.forEach(collect) : leaves.push(n.value));
  collect(node);
  const all = leaves.every((l) => checked.includes(l));
  return all ? checked.filter((c) => !leaves.includes(c)) : [...new Set([...checked, ...leaves])];
}

/** The state `createTree` keeps. */
export interface TreeState {
  expanded: string[];
  focused: string | null;
}

/**
 * A tree's keys (the WAI-ARIA tree pattern, ui-sdk's tree): Up and Down
 * move along the visible rows, Right opens a closed branch or steps into
 * it, Left closes an open one or steps to the parent, Home and End to the
 * ends, `*` opens every sibling. `expand(value, open)` changes the open set
 * through `setExpanded` (the primitive's change).
 */
export function createTree<S extends TreeState>(store: Store<S>, options: {
  nodes: () => readonly TreeNode[];
  setExpanded: (value: string[], why: Why) => boolean;
  focus: (value: string) => void;
}) {
  const st = store as unknown as Store<TreeState>;
  const rows = () => visibleTreeRows(options.nodes(), st().expanded);
  const expand = (value: string, open: boolean, why: Why = {}) => {
    const now = st.peek().expanded;
    if (open === now.includes(value)) return false;
    return options.setExpanded(open ? [...now, value] : now.filter((v) => v !== value), why);
  };
  const item: SlotPiece<S, unknown, unknown> = {
    host: (s, part) => {
      const row = rows().find((r) => r.node.value === part.key);
      return {
        role: "treeitem",
        expanded: row?.branch ? row.expanded : undefined,
        level: row ? row.depth + 1 : undefined,
        keys: "ArrowUp ArrowDown ArrowLeft ArrowRight Home End *",
        tabIndex: (s as TreeState).focused === part.key || ((s as TreeState).focused === null && rows()[0]?.node.value === part.key) ? 0 : -1,
      };
    },
    on: {
      key: (e, c) => {
        const list = rows();
        const at = list.findIndex((r) => r.node.value === c.key);
        const row = list[at];
        if (!row) return;
        const why: Why = { reason: "list-navigation", event: e };
        const go = (r: TreeRow | undefined) => r && options.focus(r.node.value);
        if (e.key === "ArrowDown") go(list[at + 1]);
        else if (e.key === "ArrowUp") go(list[at - 1]);
        else if (e.key === "Home") go(list[0]);
        else if (e.key === "End") go(list[list.length - 1]);
        else if (e.key === "ArrowRight") {
          if (row.branch && !row.expanded) expand(row.node.value, true, why);
          else if (row.branch) go(list[at + 1]);
        } else if (e.key === "ArrowLeft") {
          if (row.branch && row.expanded) expand(row.node.value, false, why);
          else if (row.parent) go(list.find((r) => r.node.value === row.parent));
        } else if (e.key === "*") {
          const sibs = list.filter((r) => r.parent === row.parent && r.branch).map((r) => r.node.value);
          options.setExpanded([...new Set([...st.peek().expanded, ...sibs])], why);
        } else return;
        return false;
      },
      focus: (_e, c) => {
        if (st.peek().focused !== c.key) st.set({ focused: c.key });
      },
    },
  };
  return { item, rows, expand };
}

/**
 * A lasso: dragging a box over a grid selects what it covers (ui-sdk's
 * `createLasso`), for selecting many units, cells or tiles at once. Give
 * it each candidate's box (`x y w h` in surface px, as `UiEvent.value`
 * reports them) and it answers the keys inside the drag's rectangle.
 */
export function createLasso() {
  let start: [number, number] | null = null;
  let end: [number, number] | null = null;
  return {
    begin(x: number, y: number) {
      start = [x, y];
      end = [x, y];
    },
    move(x: number, y: number) {
      if (start) end = [x, y];
    },
    end() {
      start = end = null;
    },
    /** The rectangle now, `[x, y, w, h]`, or null outside a drag. */
    rect(): [number, number, number, number] | null {
      if (!start || !end) return null;
      return [Math.min(start[0], end[0]), Math.min(start[1], end[1]), Math.abs(end[0] - start[0]), Math.abs(end[1] - start[1])];
    },
    /** The keys whose boxes the rectangle touches. */
    hits(boxes: ReadonlyMap<string, readonly [number, number, number, number]>): string[] {
      const r = this.rect();
      if (!r) return [];
      const [x, y, w, h] = r;
      return [...boxes].filter(([, [bx, by, bw, bh]]) => bx < x + w && bx + bw > x && by < y + h && by + bh > y).map(([k]) => k);
    },
  };
}

/** Details a selection callback receives, re-exported for primitives' option types. */
export type { ChangeDetails };
