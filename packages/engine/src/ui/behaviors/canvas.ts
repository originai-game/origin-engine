// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/canvas/{viewport,connect}.ts,
// lists/{virtualizer,stick-to-bottom}.ts, text/input-history.ts and
// shortcuts/create-shortcuts.ts. Shortcuts bind to the engine's input
// actions and key codes, not DOM keys; nothing reads the wall clock.

import type { World } from "@origingame/engine";
import type { UiEvent } from "../types.ts";
import { apiEvent, type ChangeOptions } from "./change.ts";
import { definePrimitive, type SlotPiece } from "./primitive.ts";
import { createSignal } from "../signals.ts";

type Why = ChangeOptions<string>;

/** A pan and zoom: `x`, `y` the offset in px, `zoom` the scale. */
export interface ViewportValue {
  x: number;
  y: number;
  zoom: number;
}

/**
 * Pan and zoom over content larger than its box (ui-sdk's
 * `createViewport`): a world map, a skill tree, a crafting graph. A drag
 * pans, the wheel zooms about the transform origin and a pinch about its
 * focal point; arrows pan and `+`/`-` zoom. `center(x, y)` brings a point (a focused node) to the
 * middle. The content's piece writes its transform as classes-free style.
 */
export function createViewport(options: {
  value: () => ViewportValue;
  setValue: (value: ViewportValue, why: Why) => boolean;
  minZoom?: (() => number) | undefined;
  maxZoom?: (() => number) | undefined;
  /** Px an arrow pans (48). */
  step?: (() => number) | undefined;
  /** The transform origin in UI input units, for a pinch's focal point. */
  origin?: (() => readonly [number, number]) | undefined;
}) {
  const clampZoom = (z: number) => Math.min(options.maxZoom?.() ?? 4, Math.max(options.minZoom?.() ?? 0.25, z));
  const from = createSignal<{ x: number; y: number; at: ViewportValue } | null>(null);
  let pinchStart: { x: number; y: number; at: ViewportValue } | null = null;
  const zoomAt = (z: number, px: number, py: number, why: Why) => {
    const v = options.value();
    const zoom = clampZoom(z);
    const k = zoom / v.zoom;
    return options.setValue({ zoom, x: px - (px - v.x) * k, y: py - (py - v.y) * k }, why);
  };
  const frame: SlotPiece<object, unknown, unknown> = {
    host: () => ({ tabIndex: 0, keys: "ArrowLeft ArrowRight ArrowUp ArrowDown Equal Minus NumpadAdd NumpadSubtract", "data-panning": from() !== null || undefined, class: "overflow-hidden" }),
    on: {
      pointerDown: (e) => {
        from.set({ x: e.x, y: e.y, at: options.value() });
      },
      pointerMove: (e) => {
        const start = from();
        if (start) options.setValue({ ...start.at, x: start.at.x + e.x - start.x, y: start.at.y + e.y - start.y }, { reason: "drag", event: e });
      },
      pointerUp: () => {
        from.set(null);
      },
      wheel: (e) => {
        const v = options.value();
        zoomAt(v.zoom * Math.exp(-e.y * 0.0015), 0, 0, { reason: "scroll", event: e });
        return false;
      },
      pinch: (e) => {
        const [x, y] = options.origin?.() ?? [0, 0];
        if (e.key === "start") {
          from.set(null);
          pinchStart = { at: options.value(), x: e.x - x, y: e.y - y };
        }
        else if (e.key === "move" && pinchStart) {
          const zoom = clampZoom(pinchStart.at.zoom * Number(e.value));
          const k = zoom / pinchStart.at.zoom;
          options.setValue({ zoom, x: e.x - x - (pinchStart.x - pinchStart.at.x) * k, y: e.y - y - (pinchStart.y - pinchStart.at.y) * k }, { reason: "drag", event: e });
        }
        else pinchStart = null;
        return false;
      },
      blur: () => { from.set(null); pinchStart = null; },
      key: (e) => {
        const s = options.step?.() ?? 48;
        const v = options.value();
        const pan: Record<string, [number, number]> = { ArrowLeft: [s, 0], ArrowRight: [-s, 0], ArrowUp: [0, s], ArrowDown: [0, -s] };
        const p = pan[e.key];
        if (p) options.setValue({ ...v, x: v.x + p[0], y: v.y + p[1] }, { reason: "step", event: e });
        else if (e.key === "Equal" || e.key === "NumpadAdd") zoomAt(v.zoom * 1.25, 0, 0, { reason: "step", event: e });
        else if (e.key === "Minus" || e.key === "NumpadSubtract") zoomAt(v.zoom / 1.25, 0, 0, { reason: "step", event: e });
        else return;
        return false;
      },
    },
  };
  /** The content's piece: it moves and scales by the value. */
  const content: SlotPiece<object, unknown, unknown> = {
    host: () => {
      const v = options.value();
      return { style: { transform: `translate(${v.x}px, ${v.y}px) scale(${v.zoom})`, "transform-origin": "0 0" } };
    },
  };
  return {
    frame,
    content,
    zoomAt,
    /** Requests absolute pan offsets in UI px, preserving zoom. */
    pan(x: number, y: number, why: Why = {}) {
      return options.setValue({ ...options.value(), x, y }, why);
    },
    /** Brings content point `x`, `y` to the middle of a `w` × `h` frame. */
    center(x: number, y: number, w: number, h: number, why: Why = {}) {
      const v = options.value();
      return options.setValue({ ...v, x: w / 2 - x * v.zoom, y: h / 2 - y * v.zoom }, why);
    },
  };
}

/** What `createViewport` returns. */
export type Viewport = ReturnType<typeof createViewport>;

/** Game-owned viewport options shared by graph and world-map surfaces. */
export interface ViewportOptions {
  /** Stable probe target for the viewport group. */
  id?: string | undefined;
  /** Zoom factor; default 1. */
  zoom?: number | undefined;
  /** Absolute offset across and down in UI px; default 0. */
  panX?: number | undefined;
  panY?: number | undefined;
  /** Zoom bounds; defaults 0.25 and 4, as in createViewport. */
  minZoom?: number | undefined;
  maxZoom?: number | undefined;
  /** One arrow key's pan in UI px; default 48. */
  panStep?: number | undefined;
  /** Pointer, keys and agent actions request one viewport. The game passes it back as panX, panY and zoom. No callback makes the viewport read-only, not its children. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
}

const viewportValue = (o: ViewportOptions): ViewportValue => ({ x: o.panX ?? 0, y: o.panY ?? 0, zoom: o.zoom || 1 });

/** A named, focusable group composed with createViewport. Agent pan takes absolute `x y` UI px; zoom takes an absolute scale. Children remain semantic targets even without a viewport callback. */
export const ViewportPrimitive = definePrimitive({
  name: "Viewport",
  options: { panX: "number", panY: "number", zoom: "number", minZoom: "number", maxZoom: "number", panStep: "number", origin: "callback", onViewportChange: "callback" },
  state: (o: ViewportOptions & { origin?: ((world: World) => readonly [number, number]) | undefined }) => viewportValue(o),
  sync: (o) => viewportValue(o),
  api: (ctx) => {
    const viewport = createViewport({
      value: () => ctx.store(),
      setValue: (value, why) => {
        const callback = ctx.options().onViewportChange;
        if (!callback || !Number.isFinite(value.x) || !Number.isFinite(value.y) || !Number.isFinite(value.zoom)) return false;
        callback(why.event ?? apiEvent(ctx.world, "viewport"), value);
        return true;
      },
      minZoom: () => ctx.options().minZoom ?? 0.25,
      maxZoom: () => ctx.options().maxZoom ?? 4,
      step: () => ctx.options().panStep ?? 48,
      origin: () => ctx.options().origin?.(ctx.world) ?? [0, 0],
    });
    return {
      frame: viewport.frame,
      available: (): ("pan" | "zoom")[] => ctx.options().onViewportChange ? ["pan", "zoom"] : [],
      pan: ([x, y]: [number, number]) => viewport.pan(x, y),
      zoom: (scale: number) => viewport.zoomAt(scale, 0, 0, {}),
    };
  },
  slots: (slot) => ({ root: slot({
    role: "group", focus: "self", pack: "frame",
    use: (api) => [api.frame],
    attrs: (_s, p) => ({ readOnly: !p.api.available().length }),
  }) }),
  agent: { actions: (api) => api.available(), args: { pan: "point", zoom: "number" } },
});

/** An edge between two nodes. */
export interface Edge {
  from: string;
  to: string;
}

/**
 * Edges between nodes (ui-sdk's `createConnect`): a skill tree's
 * prerequisites, a crafting graph, a tech tree. It answers each edge's
 * polyline from the nodes' centres (for a `Line`), which nodes a node
 * leads to and comes from, and whether a node is reachable given the
 * unlocked set (the game still decides what unlocking costs).
 */
export function createConnect(options: { edges: () => readonly Edge[]; center: (node: string) => readonly [number, number] | undefined }) {
  const out = (node: string) => options.edges().filter((e) => e.from === node).map((e) => e.to);
  const into = (node: string) => options.edges().filter((e) => e.to === node).map((e) => e.from);
  return {
    out,
    into,
    /** Every prerequisite of `node` is in `unlocked` (a root has none). */
    reachable: (node: string, unlocked: readonly string[]) => into(node).every((n) => unlocked.includes(n)),
    /** Each edge's points, `[x0, y0, x1, y1]`, with an elbow when `elbow` (a right-angled tree). */
    lines(elbow = false): { edge: Edge; points: number[] }[] {
      return options.edges().flatMap((edge) => {
        const a = options.center(edge.from);
        const b = options.center(edge.to);
        if (!a || !b) return [];
        const points = elbow ? [a[0], a[1], a[0], (a[1] + b[1]) / 2, b[0], (a[1] + b[1]) / 2, b[0], b[1]] : [a[0], a[1], b[0], b[1]];
        return [{ edge, points }];
      });
    },
  };
}

/**
 * Only the rows that show (ui-sdk's `createVirtualizer`): a long item
 * list, a leaderboard, a chat log. Feed it the scroller's `onScroll`
 * (`offset`, `viewport`), and `range()` answers the first and last row to
 * render with `overscan` rows either side; `padStart` and `padEnd` are the
 * px to leave above and below them. Rows have a fixed `size`, or
 * `measure(i)` for each.
 */
export function createVirtualizer(options: { count: () => number; size: number | ((index: number) => number); overscan?: number | undefined }) {
  const offset = createSignal(0);
  const viewport = createSignal(0);
  const sizeOf = (i: number) => (typeof options.size === "number" ? options.size : options.size(i));
  const startOf = (i: number) => {
    if (typeof options.size === "number") return i * options.size;
    let s = 0;
    for (let k = 0; k < i; k++) s += sizeOf(k);
    return s;
  };
  const total = () => startOf(options.count());
  const range = (): { start: number; end: number; padStart: number; padEnd: number } => {
    const n = options.count();
    const over = options.overscan ?? 3;
    let start = 0;
    let at = 0;
    while (start < n && at + sizeOf(start) <= offset()) at += sizeOf(start++);
    let end = start;
    let y = at;
    while (end < n && y < offset() + viewport()) y += sizeOf(end++);
    const s = Math.max(0, start - over);
    const e = Math.min(n, end + over);
    return { start: s, end: e, padStart: startOf(s), padEnd: total() - startOf(e) };
  };
  const listeners = new Set<() => void>();
  const onScroll = (e: UiEvent) => {
    offset.set(e.y);
    viewport.set(e.scroll?.height ?? viewport());
    listeners.forEach((l) => l());
  };
  const scroller: SlotPiece<object, unknown, unknown> = {
    on: { scroll: onScroll },
  };
  return {
    scroller,
    onScroll,
    range,
    total,
    startOf,
    /** Hears scroll changes, so a component re-reads `range`. */
    subscribe: (run: () => void) => {
      listeners.add(run);
      return () => listeners.delete(run);
    },
  };
}

/** What `createVirtualizer` returns. */
export type Virtualizer = ReturnType<typeof createVirtualizer>;

/**
 * A log that stays at its bottom as lines arrive (ui-sdk's
 * `createStickToBottom`): a chat, a combat log, a console. While the
 * player is at the bottom, new lines keep it there; once they scroll up it
 * stays put and `away()` is true (show a "new messages" button that calls
 * `toBottom`).
 */
export function createStickToBottom() {
  const away = createSignal(false);
  const scroller: SlotPiece<object, unknown, unknown> = {
    host: () => ({ "data-stuck": !away() || undefined, class: away() ? "" : "scroll-end" }),
    on: {
      scroll: (e) => {
        const { height: vh = 0, contentHeight: ch = 0 } = e.scroll ?? {};
        away.set(e.y + vh < ch - 4);
      },
    },
  };
  return { scroller, away, toBottom: () => away.set(false) };
}

/**
 * Up and Down through what was entered before (ui-sdk's
 * `createInputHistory`): a chat box, a console's commands. `push` records
 * an entry; `back` and `forward` answer the text to show, keeping the draft
 * the player was writing.
 */
export function createInputHistory(options?: { limit?: number | undefined }) {
  const entries: string[] = [];
  let at = -1;
  let draft = "";
  return {
    push(text: string) {
      if (text && entries[entries.length - 1] !== text) entries.push(text);
      if (entries.length > (options?.limit ?? 50)) entries.shift();
      at = -1;
    },
    back(current: string): string | undefined {
      if (!entries.length) return undefined;
      if (at === -1) {
        draft = current;
        at = entries.length;
      }
      at = Math.max(0, at - 1);
      return entries[at];
    },
    forward(): string | undefined {
      if (at === -1) return undefined;
      at++;
      if (at >= entries.length) {
        at = -1;
        return draft;
      }
      return entries[at];
    },
  };
}

/** A shortcut: an input action (`inventory`, `map`) or a key code with modifiers (`Ctrl+KeyZ`). */
export type Shortcut = { action: string } | { key: string };

/**
 * Shortcuts where the focus is (ui-sdk's `createShortcuts`): `I` opens the
 * inventory, `back` closes a panel, Ctrl+Z undoes. Action shortcuts follow
 * the game's input map (so they rebind and work on a pad); key shortcuts
 * name a key code. Put the piece on the slot whose subtree owns them.
 */
export function createShortcuts(map: () => Record<string, { on: Shortcut; run: (e: UiEvent) => void; when?: (() => boolean) | undefined }>) {
  const scope: SlotPiece<object, unknown, unknown> = {
    host: () => {
      const keys = Object.values(map()).flatMap((s) => ("key" in s.on ? [s.on.key] : []));
      return keys.length ? { keys: keys.join(" ") } : {};
    },
    on: {
      key: (e) => {
        for (const s of Object.values(map())) {
          if ("key" in s.on && s.on.key === e.key && (s.when?.() ?? true)) {
            s.run(e);
            return false;
          }
        }
        return;
      },
    },
  };
  /** The action handlers for the slot's `on.action`: spread them in. */
  const actions = (): Record<string, (e: UiEvent) => boolean | void> =>
    Object.fromEntries(
      Object.values(map())
        .filter((s): s is { on: { action: string }; run: (e: UiEvent) => void; when?: () => boolean } => "action" in s.on)
        .map((s) => [s.on.action, (e: UiEvent) => ((s.when?.() ?? true) ? (s.run(e), false) : undefined)]),
    );
  return { scope, actions };
}
