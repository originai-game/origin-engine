// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/drag-and-drop/reorder.ts,
// direct-manipulation/{move,hold}.ts, number/{steps,scale}.ts and motion/sector.ts.
// og-ui carries drags, holds, and focus natively; these behaviors bridge those
// engine facts into reactive signals and Direct-TSX prop builders.

import type { HostProps, UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import { reactiveProps, type SlotPiece } from "./primitive.ts";
import { RendererContext } from "../rt.ts";
import { createSignal, untrack, useContext } from "../signals.ts";

type Why = ChangeOptions<string>;

/** A pointer/drag event's surface-space box. */
export function boxOf(e: UiEvent): [number, number, number, number] {
  const b = e.bounds;
  return b ? [b.x, b.y, b.width, b.height] : [0, 0, 0, 0];
}

// ── numbers ──────────────────────────────────────────────────────────────

/** `value` clamped to `[min, max]` and snapped to `step` from `min` (ui-sdk's `snapToStep`), without float drift. */
export function snap(value: number, min: number, max: number, step: number): number {
  if (!Number.isFinite(value)) return min;
  const s = step > 0 ? step : 1;
  const decimals = (String(s).split(".")[1] ?? "").length;
  const v = min + Math.round((Math.min(max, Math.max(min, value)) - min) / s) * s;
  return Number(Math.min(max, Math.max(min, v)).toFixed(decimals));
}

/** The keys a range value steps by (ui-sdk's `number/keys`): arrows along its axis one step, Page Up/Down a tenth, Home/End the ends. */
export function stepKey(key: string, value: number, min: number, max: number, step: number, vertical = false): number | undefined {
  const big = Math.max(step, (max - min) / 10);
  switch (key) {
    case "ArrowRight":
      return vertical ? undefined : value + step;
    case "ArrowLeft":
      return vertical ? undefined : value - step;
    case "ArrowUp":
      return vertical ? value + step : undefined;
    case "ArrowDown":
      return vertical ? value - step : undefined;
    case "PageUp":
      return value + big;
    case "PageDown":
      return value - big;
    case "Home":
      return min;
    case "End":
      return max;
    default:
      return undefined;
  }
}

/** Options of a range behavior. */
export interface RangeOptions {
  value: () => number;
  min: () => number;
  max: () => number;
  step: () => number;
  setValue: (value: number, why: Why) => boolean;
  /** The change ended (a drag let go, a key's step): once. */
  onCommit?: ((value: number, why: Why) => void) | undefined;
  /** It refuses every change, by the pointer, the keys or `set`, `increment` and `decrement`. */
  disabled?: (() => boolean) | undefined;
  vertical?: (() => boolean) | undefined;
  /** World time in seconds for hold-accelerated arrow/d-pad stepping. */
  now?: (() => number) | undefined;
  /** Enable hold-accelerated keyboard/d-pad stepping (default true). */
  accelerate?: boolean | undefined;
}

const HORIZ_KEYS = "ArrowLeft ArrowRight PageUp PageDown Home End";
const VERT_KEYS = "ArrowUp ArrowDown PageUp PageDown Home End";

/**
 * A value along a track (ui-sdk's `createMove` on one axis, the slider's
 * logic): a press or drag sets it from where the pointer is on the track,
 * axis-matching arrows, Page Up/Down, Home and End step it with hold
 * acceleration when repeated continuously, leaving perpendicular arrows free
 * for focus navigation. Exposes both `track` (SlotPiece) and `trackProps()`
 * (Direct-TSX).
 */
export function createRange(options: RangeOptions) {
  const vertical = () => options.vertical?.() ?? false;
  const set = (v: number, why: Why) => {
    if (options.disabled?.()) return false;
    const next = snap(v, options.min(), options.max(), options.step());
    return next !== options.value() && options.setValue(next, why);
  };
  const dragging = createSignal(false);
  let lastStepKey = "";
  let lastStepAt = -Infinity;
  let repeatStreak = 0;
  const resetStreak = () => {
    lastStepKey = "";
    lastStepAt = -Infinity;
    repeatStreak = 0;
  };
  const renderer = useContext(RendererContext);
  const readNow = () => {
    if (options.now) return options.now();
    if (!renderer) return undefined;
    const c = untrack(renderer.clock);
    return c.tick * c.dt;
  };
  const acceleratedStep = (key: string): number => {
    const base = options.step();
    if (options.accelerate === false) return base;
    const isArrow = key === "ArrowLeft" || key === "ArrowRight" || key === "ArrowUp" || key === "ArrowDown";
    if (!isArrow) {
      resetStreak();
      return base;
    }
    const now = readNow();
    const withinWindow = now === undefined ? true : now - lastStepAt <= 0.35;
    if (key === lastStepKey && withinWindow) {
      repeatStreak++;
    } else {
      repeatStreak = 1;
    }
    lastStepKey = key;
    if (now !== undefined) lastStepAt = now;
    const mult = repeatStreak >= 16 ? 10 : repeatStreak >= 10 ? 5 : repeatStreak >= 5 ? 2 : 1;
    const span = Math.max(base, options.max() - options.min());
    const maxStep = Math.max(base, span / 4);
    return Math.min(base * mult, maxStep);
  };
  const fromPointer = (e: UiEvent) => {
    const [bx, by, bw, bh] = boxOf(e);
    const t = vertical() ? 1 - (e.y - by) / (bh || 1) : (e.x - bx) / (bw || 1);
    return options.min() + Math.min(1, Math.max(0, t)) * (options.max() - options.min());
  };
  const onPointerDown = (e: UiEvent) => {
    if (options.disabled?.()) return;
    resetStreak();
    dragging.set(true);
    set(fromPointer(e), { reason: "drag", event: e });
  };
  const onPointerMove = (e: UiEvent) => {
    if (dragging()) set(fromPointer(e), { reason: "drag", event: e });
  };
  const onPointerUp = (e: UiEvent) => {
    if (!dragging()) return;
    dragging.set(false);
    options.onCommit?.(options.value(), { reason: "drag", event: e });
  };
  const onBlur = () => {
    dragging.set(false);
    resetStreak();
  };
  const onKey = (e: UiEvent) => {
    if (options.disabled?.()) return;
    const effectiveStep = acceleratedStep(e.key);
    const v = stepKey(e.key, options.value(), options.min(), options.max(), effectiveStep, vertical());
    if (v === undefined) return;
    set(v, { reason: "step", event: e });
    options.onCommit?.(options.value(), { reason: "step", event: e });
    return false;
  };
  const host = (): Partial<HostProps> => ({
    role: "slider",
    tabIndex: 0,
    keys: vertical() ? VERT_KEYS : HORIZ_KEYS,
    valueMin: options.min(),
    valueMax: options.max(),
    valueNow: options.value(),
    disabled: options.disabled?.(),
    "data-orientation": vertical() ? "vertical" : "horizontal",
    "data-dragging": dragging() || undefined,
  });
  const track: SlotPiece<object, unknown, unknown> = {
    host,
    on: {
      pointerDown: onPointerDown,
      pointerMove: onPointerMove,
      pointerUp: onPointerUp,
      blur: onBlur,
      key: onKey,
    },
  };
  /** Direct-TSX host props for the interactive slider track. */
  const trackProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      ...host(),
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onBlur,
      onKey: (e) => { onKey(e); },
    }));
  return {
    track,
    trackProps,
    /** Reactive signal: true while pointer-dragging the track. */
    dragging,
    share: () => {
      const lo = options.min(), hi = options.max();
      return hi > lo ? (Math.min(hi, Math.max(lo, options.value())) - lo) / (hi - lo) : 0;
    },
    set,
    increment: (why: Why = {}) => set(options.value() + options.step(), why),
    decrement: (why: Why = {}) => set(options.value() - options.step(), why),
  };
}

/** What `createRange` returns. */
export type Range = ReturnType<typeof createRange>;

/**
 * Hold to confirm (ui-sdk's `bindHold`, with a game's commitment): a
 * destructive action (sell all, delete save, skip cutscene) completes only
 * after the press, Space, Enter, `confirm`, or optional `action` (`holdAction`)
 * is held `seconds`. `progress()` is a reactive signal in `0..1`.
 */
export function createHoldConfirm(options: {
  seconds: () => number;
  onConfirm: (why: Why) => void;
  disabled?: (() => boolean) | undefined;
  /** Optional input action name that drives this hold via native `holdAction`. */
  action?: (() => string | undefined) | undefined;
}) {
  const progress = createSignal(0);
  const listeners = new Set<(p: number) => void>();
  const setProgress = (p: number) => {
    progress.set(p);
    listeners.forEach((l) => l(p));
  };
  const onHold = (e: UiEvent) => {
    const p = Number(e.value) || 0;
    setProgress(p);
    if (p >= 1) {
      setProgress(0);
      if (!options.disabled?.()) options.onConfirm({ reason: "hold", event: e });
    }
    return false;
  };
  const host = (): Partial<HostProps> => {
    const p = progress();
    const disabled = options.disabled?.();
    return {
      hold: disabled ? 0 : options.seconds(),
      holdAction: disabled ? undefined : options.action?.(),
      "data-holding": p > 0 || undefined,
      valueNow: Math.round(p * 100),
      valueMin: 0,
      valueMax: 100,
    };
  };
  const button: SlotPiece<object, unknown, unknown> = {
    host,
    on: {
      hold: onHold,
      // A held control presses when it completes; the confirm above is its press.
      press: () => false,
    },
  };
  /** Direct-TSX host props for a hold-to-confirm button. */
  const buttonProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      ...host(),
      onHold: (e) => { onHold(e); },
      onPress: () => {},
    }));
  return {
    button,
    buttonProps,
    /** Reactive signal accessor for hold progress (`0..1`). */
    progress,
    /** Hears the progress as it moves. */
    subscribe: (run: (p: number) => void) => {
      listeners.add(run);
      return () => listeners.delete(run);
    },
  };
}

/** What `createHoldConfirm` returns. */
export type HoldConfirm = ReturnType<typeof createHoldConfirm>;

/**
 * Radial selection (a weapon wheel, an emote wheel, a quick-chat ring):
 * `count` sectors round a centre, the first at `start` radians (0 up),
 * clockwise. Stick deflection past `deadZone` (0.35) picks a sector with
 * exit hysteresis (`deadZone * 0.7`) to prevent threshold chatter; pointer
 * angle from the wheel's centre selects too; arrows/d-pad step round; letting
 * the stick go, `confirm`, or a press picks.
 */
export function createRadial(options: {
  count: () => number;
  highlighted: () => number | null;
  setHighlighted: (index: number | null, why: Why) => void;
  onPick: (index: number, why: Why) => void;
  start?: number | undefined;
  deadZone?: number | undefined;
  /** Let go of the stick picks the sector it last pointed at (true). */
  pickOnRelease?: boolean | undefined;
}) {
  const start = options.start ?? 0;
  const sector = (angle: number) => {
    const n = Math.max(1, options.count());
    const span = (Math.PI * 2) / n;
    const a = (((angle - start + span / 2) % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
    return Math.floor(a / span) % n;
  };
  let wasOut = false;
  /** The angle of a stick or offset `x`, `y` (y up), clockwise from up. */
  const angleOf = (x: number, y: number) => Math.atan2(x, y);
  const stick = (x: number, y: number, why: Why = {}) => {
    const enter = options.deadZone ?? 0.35;
    const exit = enter * 0.7;
    const mag = Math.hypot(x, y);
    const out = wasOut ? mag >= exit : mag >= enter;
    if (out) {
      const s = sector(angleOf(x, y));
      if (s !== options.highlighted()) options.setHighlighted(s, { reason: "list-navigation", ...why });
    } else if (wasOut && (options.pickOnRelease ?? true)) {
      const h = options.highlighted();
      if (h !== null) options.onPick(h, { reason: "item-press", ...why });
    }
    wasOut = out;
  };
  const onWheelMove = (e: UiEvent) => {
    const [bx, by, bw, bh] = boxOf(e);
    const dx = e.x - (bx + bw / 2), dy = by + bh / 2 - e.y;
    if (Math.hypot(dx, dy) < Math.min(bw, bh) * 0.15) return;
    const s = sector(angleOf(dx, dy));
    if (s !== options.highlighted()) options.setHighlighted(s, { reason: "item-hover", event: e });
  };
  const onWheelPress = (e: UiEvent) => {
    const h = options.highlighted();
    if (h !== null) options.onPick(h, { reason: "item-press", event: e });
  };
  const onWheelKey = (e: UiEvent) => {
    const n = Math.max(1, options.count());
    const h = options.highlighted() ?? -1;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") options.setHighlighted((h + 1 + n) % n, { reason: "list-navigation", event: e });
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") options.setHighlighted((h - 1 + n) % n, { reason: "list-navigation", event: e });
    else if (e.key === "Enter" && h >= 0) options.onPick(h, { reason: "item-press", event: e });
    else return;
    return false;
  };
  const wheelHost = (): Partial<HostProps> => ({
    role: "listbox",
    keys: "ArrowLeft ArrowRight ArrowUp ArrowDown Enter",
    tabIndex: 0,
    "data-highlighted": options.highlighted() ?? undefined,
  });
  const wheel: SlotPiece<object, unknown, unknown> = {
    host: wheelHost,
    on: { pointerMove: onWheelMove, press: onWheelPress, key: onWheelKey },
  };
  const itemHost = (i: number): Partial<HostProps> => ({
    role: "option",
    selected: options.highlighted() === i,
    "data-highlighted": options.highlighted() === i || undefined,
    "data-angle": Math.round(((start + (i * Math.PI * 2) / Math.max(1, options.count())) * 180) / Math.PI),
  });
  /** Each sector's piece, keyed by its index: `data-highlighted`, and its place round the wheel as `data-angle` (degrees). */
  const item: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => itemHost(Number(part.key)),
    on: {
      pointerMove: (e, c) => {
        const i = Number(c.key);
        if (options.highlighted() !== i) options.setHighlighted(i, { reason: "item-hover", event: e });
        return false;
      },
      press: (e, c) => {
        options.onPick(Number(c.key), { reason: "item-press", event: e });
        return false;
      },
    },
  };
  /** Direct-TSX host props for the radial wheel container. */
  const wheelProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      ...wheelHost(),
      onPointerMove: onWheelMove,
      onPress: onWheelPress,
      onKey: (e) => { onWheelKey(e); },
    }));
  /** Direct-TSX host props for sector `index`. */
  const itemProps = (index: number): Partial<HostProps> =>
    reactiveProps(() => ({
      ...itemHost(index),
      onPointerMove: (e) => {
        if (options.highlighted() !== index) options.setHighlighted(index, { reason: "item-hover", event: e });
      },
      onPress: (e) => {
        options.onPick(index, { reason: "item-press", event: e });
      },
    }));
  /** Where sector `i`'s centre sits on a circle of `radius` px, from the wheel's centre (x right, y down). */
  const place = (i: number, radius: number): [number, number] => {
    const a = start + (i * Math.PI * 2) / Math.max(1, options.count());
    return [Math.sin(a) * radius, -Math.cos(a) * radius];
  };
  return { wheel, item, wheelProps, itemProps, stick, sector, place };
}

/** What `createRadial` returns. */
export type Radial = ReturnType<typeof createRadial>;

/** Where a drop lands: the container's id and the slot in it. */
export interface DropPlace {
  container: string;
  slot: string;
}

/** What a game's `accept` sees of a drag. */
export interface DragFacts {
  item: string;
  from: DropPlace;
  to: DropPlace;
}

/** What a drop does with what is already there. */
export type DropMode = "swap" | "stack" | "replace" | "refuse";

/** Live drag ghost geometry for rendering a floating dragged-item preview. */
export interface DragGhost {
  item: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * Drag and drop between containers (an inventory grid, a stash, equip
 * slots, a hotbar, a loot window), by pointer, touch, keys and gamepad.
 * `carried()`, `over()`, and `ghost()` are reactive signals; `slotProps(id)`
 * works directly in TSX while `slot` supports `definePrimitive`.
 */
export function createDragDrop(options: {
  /** The slot holding `item`, or undefined. */
  placeOf: (item: string) => DropPlace | undefined;
  /** What the slot holds now, or undefined when it is empty. */
  occupant: (place: DropPlace) => string | undefined;
  /** May `facts.item` go to `facts.to`? Default: yes. */
  accept?: ((facts: DragFacts) => boolean) | undefined;
  /** What happens to what is there: swap (the default), stack, replace, or refuse. */
  mode?: ((facts: DragFacts & { occupant: string }) => DropMode) | undefined;
  /** The move the game makes: `swapped` is what went the other way. */
  onMove: (facts: DragFacts & { swapped?: string | undefined; mode: DropMode | "empty" }, why: Why) => void;
  /** The item being carried changed (null when none). */
  onCarry?: ((item: string | null) => void) | undefined;
}) {
  const carried = createSignal<string | null>(null);
  const over = createSignal<string | null>(null);
  const ghost = createSignal<DragGhost | null>(null);
  const parse = (id: string): DropPlace | undefined => {
    const at = id.indexOf("/");
    return at > 0 ? { container: id.slice(0, at), slot: id.slice(at + 1) } : undefined;
  };
  const idOf = (p: DropPlace) => `${p.container}/${p.slot}`;
  const allowed = (item: string, to: DropPlace) => {
    const from = options.placeOf(item);
    if (!from) return false;
    if (idOf(from) === idOf(to)) return true;
    const facts = { item, from, to };
    if (options.accept && !options.accept(facts)) return false;
    const occ = options.occupant(to);
    if (occ !== undefined && occ !== item) {
      const mode = options.mode?.({ ...facts, occupant: occ }) ?? "swap";
      if (mode === "refuse") return false;
      // A swap sends what is there back: it must fit where the item came from.
      if (mode === "swap" && options.accept && !options.accept({ item: occ, from: to, to: from })) return false;
    }
    return true;
  };
  const drop = (item: string, to: DropPlace, why: Why): boolean => {
    const from = options.placeOf(item);
    if (!from || !allowed(item, to) || idOf(from) === idOf(to)) return false;
    const occ = options.occupant(to);
    if (occ === undefined || occ === item) options.onMove({ item, from, to, mode: "empty" }, why);
    else {
      const mode = options.mode?.({ item, from, to, occupant: occ }) ?? "swap";
      options.onMove({ item, from, to, mode, swapped: mode === "swap" ? occ : undefined }, why);
    }
    return true;
  };
  const listeners = new Set<() => void>();
  const changed = () => listeners.forEach((l) => l());
  const onDragStart = (e: UiEvent) => {
    carried.set(e.key);
    const [, , bw, bh] = boxOf(e);
    ghost.set({ item: e.key, x: e.x, y: e.y, width: bw, height: bh });
    options.onCarry?.(e.key);
    changed();
  };
  const onDragMove = (e: UiEvent) => {
    const g = untrack(ghost);
    if (g) ghost.set({ ...g, x: e.x, y: e.y });
    const nextOver = e.value || null;
    if (untrack(over) !== nextOver) {
      over.set(nextOver);
      changed();
    }
  };
  const onDragEnd = (e: UiEvent) => {
    const item = e.key;
    const to = parse(e.value);
    carried.set(null);
    over.set(null);
    ghost.set(null);
    options.onCarry?.(null);
    if (to) drop(item, to, { reason: "drop", event: e });
    changed();
  };
  const slotHost = (key: string): Partial<HostProps> => {
    const place = parse(key);
    const item = place ? options.occupant(place) : undefined;
    const c = carried();
    const verdict = c !== null && place ? allowed(c, place) : undefined;
    return {
      dropTarget: key,
      draggable: item,
      tabIndex: 0,
      "data-filled": item !== undefined || undefined,
      "data-carried": (item !== undefined && item === c) || undefined,
      "data-over": over() === key || undefined,
      "data-accepts": verdict === true || undefined,
      "data-refuses": verdict === false || undefined,
    };
  };
  /** A slot's piece, keyed `container/slot` (its `id`): a drop target, and its item draggable. */
  const slot: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => slotHost(part.key),
    on: { dragStart: onDragStart, dragMove: onDragMove, dragEnd: onDragEnd },
  };
  /** Direct-TSX host props for slot `id` (`"container/slot"`). */
  const slotProps = (id: string): Partial<HostProps> =>
    reactiveProps(() => ({
      ...slotHost(id),
      onDragStart,
      onDragMove,
      onDragEnd,
    }));
  return {
    slot,
    slotProps,
    /** Moves `item` to `container/slot` as a drop would (the probe's `drag`, a game's auto-sort). */
    drop: (item: string, to: string, why: Why = {}) => {
      const place = parse(to);
      return place ? drop(item, place, { reason: "drop", ...why }) : false;
    },
    allowed: (item: string, to: string) => {
      const place = parse(to);
      return place ? allowed(item, place) : false;
    },
    /** Reactive signal accessor for the carried item id, or null. */
    carried,
    /** Reactive signal accessor for the hovered drop target id, or null. */
    over,
    /** Reactive signal accessor for the floating drag ghost bounds, or null. */
    ghost,
    /** Hears carry and hover changes. */
    subscribe: (run: () => void) => {
      listeners.add(run);
      return () => listeners.delete(run);
    },
  };
}

/** What `createDragDrop` returns. */
export type DragDrop = ReturnType<typeof createDragDrop>;

/**
 * Reordering a list by drag and by keys (ui-sdk's `createReorder`): a
 * loadout's order, a party's marching order, a playlist. Exposes both `item`
 * (SlotPiece) and `itemProps(key)` (Direct-TSX).
 */
export function createReorder(options: {
  order: () => readonly string[];
  setOrder: (order: string[], why: Why) => boolean;
  label?: ((key: string) => string) | undefined;
}) {
  const lastMessage = createSignal("");
  const move = (key: string, to: number, why: Why) => {
    const order = [...options.order()];
    const from = order.indexOf(key);
    if (from < 0) return false;
    const at = Math.max(0, Math.min(order.length - 1, to));
    if (at === from) return false;
    order.splice(from, 1);
    order.splice(at, 0, key);
    const done = options.setOrder(order, why);
    if (done) lastMessage.set(`${options.label?.(key) ?? key} moved to ${at + 1} of ${order.length}`);
    return done;
  };
  const onDragEnd = (e: UiEvent) => {
    const target = e.value.startsWith("reorder/") ? e.value.slice(8) : "";
    if (!target || target === e.key) return;
    move(e.key, options.order().indexOf(target), { reason: "drag", event: e });
  };
  const itemHost = (key: string): Partial<HostProps> => ({
    draggable: key,
    dropTarget: `reorder/${key}`,
    tabIndex: 0,
    description: "sortable",
  });
  const item: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => itemHost(part.key),
    on: { dragEnd: onDragEnd },
  };
  /** Direct-TSX host props for sortable item `key`. */
  const itemProps = (key: string): Partial<HostProps> =>
    reactiveProps(() => ({
      ...itemHost(key),
      onDragEnd,
    }));
  return {
    item,
    itemProps,
    move: (key: string, to: number, why: Why = {}) => move(key, to, why),
    moveBefore: (key: string, before: string, why: Why = {}) => move(key, options.order().indexOf(before), why),
    /** Reactive signal accessor for the last screen-reader reorder announcement. */
    message: lastMessage,
  };
}

/** What `createReorder` returns. */
export type Reorder = ReturnType<typeof createReorder>;
