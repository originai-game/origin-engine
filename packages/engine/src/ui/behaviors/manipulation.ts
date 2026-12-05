// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/drag-and-drop/{reorder,transfer,auto-scroll}.ts,
// direct-manipulation/{move,resize,area,spans,swipe-actions,repeat,hold}.ts,
// number/{steps,scale}.ts and motion/sector.ts. og-ui-next carries a drag
// itself (`draggable`, `dropTarget`, with the keys, `confirm` and `back`
// carrying it too); these turn its facts into the changes a game states.
// The game behaviors (hold to confirm, radial selection, scrubbing, drag and
// drop between containers) are new here, in ui-sdk's shape.

import type { UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import type { SlotPiece } from "./primitive.ts";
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

/** The keys a range value steps by (ui-sdk's `number/keys`): the arrows one step, Page Up and Down a tenth, Home and End the ends. */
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

/**
 * A value along a track (ui-sdk's `createMove` on one axis, the slider's
 * logic): a press or drag sets it from where the pointer is on the track,
 * the arrow keys, Page Up and Down, Home and End step it with hold acceleration
 * when repeated continuously, and the d-pad steps it too (og-ui-next sends
 * Left and Right to a focused slider). Its piece goes on the track; `share()`
 * is where the thumb sits, 0 to 1.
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
  const KEYS = "ArrowLeft ArrowRight ArrowUp ArrowDown PageUp PageDown Home End";
  const track: SlotPiece<object, unknown, unknown> = {
    host: () => ({
      role: "slider",
      tabIndex: 0,
      keys: KEYS,
      valueMin: options.min(),
      valueMax: options.max(),
      valueNow: options.value(),
      disabled: options.disabled?.(),
      "data-orientation": vertical() ? "vertical" : "horizontal",
      "data-dragging": dragging() || undefined,
    }),
    on: {
      pointerDown: (e) => {
        if (options.disabled?.()) return;
        resetStreak();
        dragging.set(true);
        set(fromPointer(e), { reason: "drag", event: e });
      },
      pointerMove: (e) => {
        if (dragging()) set(fromPointer(e), { reason: "drag", event: e });
      },
      pointerUp: (e) => {
        if (!dragging()) return;
        dragging.set(false);
        options.onCommit?.(options.value(), { reason: "drag", event: e });
      },
      blur: () => {
        dragging.set(false);
        resetStreak();
      },
      key: (e) => {
        if (options.disabled?.()) return;
        const effectiveStep = acceleratedStep(e.key);
        const v = stepKey(e.key, options.value(), options.min(), options.max(), effectiveStep, vertical());
        if (v === undefined) return;
        set(v, { reason: "step", event: e });
        options.onCommit?.(options.value(), { reason: "step", event: e });
        return false;
      },
    },
  };
  return {
    track,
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
 * A value in two dimensions (ui-sdk's `createArea`): a colour's saturation
 * and lightness, a stick's calibration, a minimap's look point. A drag sets
 * both from the pointer in the box; the arrows step x and y.
 */
export function createArea(options: {
  value: () => readonly [number, number];
  setValue: (value: [number, number], why: Why) => boolean;
  step?: (() => number) | undefined;
}) {
  let dragging = false;
  const step = () => options.step?.() ?? 0.01;
  const clamp = (v: number) => Math.min(1, Math.max(0, v));
  const at = (e: UiEvent): [number, number] => {
    const [bx, by, bw, bh] = boxOf(e);
    return [clamp((e.x - bx) / (bw || 1)), clamp((e.y - by) / (bh || 1))];
  };
  const area: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "slider", tabIndex: 0, keys: "ArrowLeft ArrowRight ArrowUp ArrowDown", valueText: options.value().map((v) => Math.round(v * 100)).join(", ") }),
    on: {
      pointerDown: (e) => {
        dragging = true;
        options.setValue(at(e), { reason: "drag", event: e });
      },
      pointerMove: (e) => {
        if (dragging) options.setValue(at(e), { reason: "drag", event: e });
      },
      pointerUp: () => {
        dragging = false;
      },
      key: (e) => {
        const [x, y] = options.value();
        const d: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
        const m = d[e.key];
        if (!m) return;
        options.setValue([clamp(x + m[0] * step()), clamp(y + m[1] * step())], { reason: "step", event: e });
        return false;
      },
    },
  };
  return { area };
}

/**
 * Ranges on one track (ui-sdk's `createSpans`): a level range filter, a
 * day-night schedule, a timeline's clips. Each thumb is one end; a thumb
 * cannot pass its neighbour, and `minGap` keeps them apart.
 */
export function createSpans(options: {
  values: () => readonly number[];
  setValues: (values: number[], why: Why) => boolean;
  min: () => number;
  max: () => number;
  step: () => number;
  minGap?: (() => number) | undefined;
}) {
  const setAt = (i: number, v: number, why: Why) => {
    const vals = [...options.values()];
    const gap = options.minGap?.() ?? 0;
    const lo = i > 0 ? vals[i - 1]! + gap : options.min();
    const hi = i < vals.length - 1 ? vals[i + 1]! - gap : options.max();
    const next = snap(Math.min(hi, Math.max(lo, v)), options.min(), options.max(), options.step());
    if (next === vals[i]) return false;
    vals[i] = next;
    return options.setValues(vals, why);
  };
  /** One thumb's piece, keyed by its index (`id={String(i)}`). */
  const thumb: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => {
      const i = Number(part.key);
      return { role: "slider", tabIndex: 0, keys: "ArrowLeft ArrowRight PageUp PageDown Home End", valueMin: options.min(), valueMax: options.max(), valueNow: options.values()[i] };
    },
    on: {
      key: (e, c) => {
        const i = Number(c.key);
        const v = stepKey(e.key, options.values()[i] ?? 0, options.min(), options.max(), options.step());
        if (v === undefined) return;
        setAt(i, v, { reason: "step", event: e });
        return false;
      },
    },
  };
  return { thumb, setAt };
}

/**
 * Repeat on hold (ui-sdk's `bindRepeat`): a held stepper, a held shop
 * "+1", a scroll arrow. It acts once on press, again after `delay` (0.4
 * s), then every `interval` (0.05 s), by the world's clock: call `tick`
 * each tick with the time. A held `confirm` repeats as a held press does.
 */
export function createRepeat(options: { run: (why: Why) => void; now: () => number; delay?: number | undefined; interval?: number | undefined; disabled?: (() => boolean) | undefined }) {
  const since = createSignal<number | null>(null);
  let next = 0;
  let count = 0;
  const begin = (e: UiEvent) => {
    if (options.disabled?.()) return;
    since.set(options.now());
    next = since()! + (options.delay ?? 0.4);
    count = 0;
    options.run({ reason: "press", event: e });
  };
  const end = () => {
    since.set(null);
  };
  const button: SlotPiece<object, unknown, unknown> = {
    host: () => ({ "data-repeating": since() !== null || undefined }),
    on: { pointerDown: (e) => begin(e), pointerUp: () => end(), blur: () => end() },
  };
  return {
    button,
    /** Starts and stops a repeat by hand (a held gamepad button the game reads). */
    begin,
    end,
    tick() {
      if (since() === null || options.disabled?.()) return;
      const t = options.now();
      const iv = options.interval ?? 0.05;
      // Count up to the time now without looping on a long frame.
      let n = 0;
      while (t >= next && n++ < 8) {
        count++;
        next += Math.max(0.016, iv * Math.max(0.25, 1 - count * 0.02));
        options.run({ reason: "repeat" });
      }
    },
    held: () => since() !== null,
  };
}

/** What `createRepeat` returns. */
export type Repeat = ReturnType<typeof createRepeat>;

/**
 * Hold to confirm (ui-sdk's `bindHold`, with a game's commitment): a
 * destructive action (sell all, delete save, skip cutscene) completes only
 * after the press, Space, Enter or `confirm` is held `seconds`. og-ui-next
 * runs the hold (`hold`, `onHold`): `progress()` is 0 to 1 for a ring or
 * a fill, it falls back to 0 when let go early, and the change reports
 * `reason: "hold"`.
 */
export function createHoldConfirm(options: { seconds: () => number; onConfirm: (why: Why) => void; disabled?: (() => boolean) | undefined }) {
  let progress = 0;
  const listeners = new Set<(p: number) => void>();
  const button: SlotPiece<object, unknown, unknown> = {
    host: () => ({ hold: options.disabled?.() ? 0 : options.seconds(), "data-holding": progress > 0 || undefined, valueNow: Math.round(progress * 100), valueMin: 0, valueMax: 100 }),
    on: {
      hold: (e) => {
        progress = Number(e.value) || 0;
        listeners.forEach((l) => l(progress));
        if (progress >= 1) {
          progress = 0;
          listeners.forEach((l) => l(0));
          if (!options.disabled?.()) options.onConfirm({ reason: "hold", event: e });
        }
        return false;
      },
      // A held control presses when it completes; the confirm above is its press.
      press: () => false,
    },
  };
  return {
    button,
    progress: () => progress,
    /** Hears the progress as it moves (a component keeps it in a signal). */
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
 * clockwise. The stick's angle past `deadZone` (0.35) picks a sector; the
 * pointer's angle from the wheel's centre does too; the arrows and the
 * d-pad step round it; letting the stick go, `confirm` or a press picks.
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
    const out = Math.hypot(x, y) >= (options.deadZone ?? 0.35);
    if (out) {
      const s = sector(angleOf(x, y));
      if (s !== options.highlighted()) options.setHighlighted(s, { reason: "list-navigation", ...why });
    } else if (wasOut && (options.pickOnRelease ?? true)) {
      const h = options.highlighted();
      if (h !== null) options.onPick(h, { reason: "item-press", ...why });
    }
    wasOut = out;
  };
  const wheel: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "listbox", label: undefined, keys: "ArrowLeft ArrowRight ArrowUp ArrowDown Enter", tabIndex: 0, "data-highlighted": options.highlighted() ?? undefined }),
    on: {
      pointerMove: (e) => {
        const [bx, by, bw, bh] = boxOf(e);
        const dx = e.x - (bx + bw / 2), dy = by + bh / 2 - e.y;
        if (Math.hypot(dx, dy) < Math.min(bw, bh) * 0.15) return;
        const s = sector(angleOf(dx, dy));
        if (s !== options.highlighted()) options.setHighlighted(s, { reason: "item-hover", event: e });
      },
      press: (e) => {
        const h = options.highlighted();
        if (h !== null) options.onPick(h, { reason: "item-press", event: e });
      },
      key: (e) => {
        const n = Math.max(1, options.count());
        const h = options.highlighted() ?? -1;
        if (e.key === "ArrowRight" || e.key === "ArrowDown") options.setHighlighted((h + 1 + n) % n, { reason: "list-navigation", event: e });
        else if (e.key === "ArrowLeft" || e.key === "ArrowUp") options.setHighlighted((h - 1 + n) % n, { reason: "list-navigation", event: e });
        else if (e.key === "Enter" && h >= 0) options.onPick(h, { reason: "item-press", event: e });
        else return;
        return false;
      },
    },
  };
  /** Each sector's piece, keyed by its index: `data-highlighted`, and its place round the wheel as `data-angle` (degrees). */
  const item: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => {
      const i = Number(part.key);
      return { role: "option", selected: options.highlighted() === i, "data-highlighted": options.highlighted() === i || undefined, "data-angle": Math.round(((start + (i * Math.PI * 2) / Math.max(1, options.count())) * 180) / Math.PI) };
    },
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
  /** Where sector `i`'s centre sits on a circle of `radius` px, from the wheel's centre (x right, y down). */
  const place = (i: number, radius: number): [number, number] => {
    const a = start + (i * Math.PI * 2) / Math.max(1, options.count());
    return [Math.sin(a) * radius, -Math.cos(a) * radius];
  };
  return { wheel, item, stick, sector, place };
}

/** What `createRadial` returns. */
export type Radial = ReturnType<typeof createRadial>;

/**
 * Scrubbing a value (a replay's timeline, a photo mode's time of day, a
 * map's zoom): a horizontal drag anywhere on the part moves the value by
 * its distance, `perPixel` a px; a stick or held arrow moves it faster the
 * longer it is held (`accel`). Unlike a slider there is no track to hit:
 * the drag is relative.
 */
export function createScrub(options: {
  value: () => number;
  setValue: (value: number, why: Why) => boolean;
  min: () => number;
  max: () => number;
  perPixel?: (() => number) | undefined;
  /** Units a second a held arrow or stick moves it at first; it doubles each second held. */
  speed?: (() => number) | undefined;
  now: () => number;
}) {
  const from = createSignal<{ x: number; value: number } | null>(null);
  let held: { dir: number; since: number; last: number } | null = null;
  const clamp = (v: number) => Math.min(options.max(), Math.max(options.min(), v));
  const set = (v: number, why: Why) => {
    const next = clamp(v);
    return next !== options.value() && options.setValue(next, why);
  };
  const scrubber: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "slider", tabIndex: 0, keys: "ArrowLeft ArrowRight", valueMin: options.min(), valueMax: options.max(), valueNow: options.value(), "data-scrubbing": from() !== null || undefined }),
    on: {
      pointerDown: (e) => {
        from.set({ x: e.x, value: options.value() });
      },
      pointerMove: (e) => {
        const start = from();
        if (start) set(start.value + (e.x - start.x) * (options.perPixel?.() ?? 1), { reason: "drag", event: e });
      },
      pointerUp: () => {
        from.set(null);
      },
      blur: () => { from.set(null); held = null; },
      key: (e) => {
        const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
        if (!dir) return;
        const t = options.now();
        if (!held || held.dir !== dir || t - held.last > 0.25) held = { dir, since: t, last: t };
        const elapsed = t - held.since;
        const rate = (options.speed?.() ?? 1) * 2 ** Math.min(6, elapsed);
        const dt = Math.max(1 / 30, t - held.last);
        held.last = t;
        set(options.value() + dir * rate * dt, { reason: "step", event: e });
        return false;
      },
    },
  };
  return {
    scrubber,
    /** Moves it by a stick's deflection `x` (-1 to 1) for `dt` seconds. */
    stick(x: number, dt: number) {
      if (Math.abs(x) < 0.2) return;
      set(options.value() + x * (options.speed?.() ?? 1) * dt * 4, { reason: "drag" });
    },
  };
}

/** What `createScrub` returns. */
export type Scrub = ReturnType<typeof createScrub>;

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

/**
 * Drag and drop between containers (an inventory grid, a stash, equip
 * slots, a hotbar, a loot window), by pointer, touch, keys and gamepad:
 * og-ui-next carries the item (a press past the slop, or Enter, Space or
 * `confirm` on a focused one; Escape or `back` puts it back) and reports
 * the target it is let go on. The game states the rule: `accept` says
 * whether the item may go there (a helmet in the head slot), and `occupied`
 * what the target holds; the drop then calls `onMove` with what moved and
 * whether it swapped. Slots carry `data-accepts` while a drag would be
 * accepted there, `data-refuses` while not, so the pack lights them.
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
  let carried: string | null = null;
  let over: string | null = null;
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
  /** A slot's piece, keyed `container/slot` (its `id`): a drop target, and its item draggable. */
  const slot: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => {
      const place = parse(part.key);
      const item = place ? options.occupant(place) : undefined;
      const verdict = carried !== null && place ? allowed(carried, place) : undefined;
      return {
        dropTarget: part.key,
        draggable: item,
        tabIndex: 0,
        "data-filled": item !== undefined || undefined,
        "data-carried": (item !== undefined && item === carried) || undefined,
        "data-over": over === part.key || undefined,
        "data-accepts": verdict === true || undefined,
        "data-refuses": verdict === false || undefined,
      };
    },
    on: {
      dragStart: (e) => {
        carried = e.key;
        options.onCarry?.(carried);
        changed();
      },
      dragMove: (e) => {
        if (over !== (e.value || null)) {
          over = e.value || null;
          changed();
        }
      },
      dragEnd: (e) => {
        const item = e.key;
        const to = parse(e.value);
        carried = null;
        over = null;
        options.onCarry?.(null);
        if (to) drop(item, to, { reason: "drop", event: e });
        changed();
      },
    },
  };
  return {
    slot,
    /** Moves `item` to `container/slot` as a drop would (the probe's `drag`, a game's auto-sort). */
    drop: (item: string, to: string, why: Why = {}) => {
      const place = parse(to);
      return place ? drop(item, place, { reason: "drop", ...why }) : false;
    },
    allowed: (item: string, to: string) => {
      const place = parse(to);
      return place ? allowed(item, place) : false;
    },
    carried: () => carried,
    /** Hears carry and hover changes, so a component redraws `data-accepts`. */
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
 * loadout's order, a party's marching order, a playlist. A drag of an item
 * onto another puts it in that one's place. By keys and the gamepad,
 * og-ui-next carries it: Enter, Space or `confirm` picks the focused one
 * up, the arrows move among the places, and the same puts it down. Each
 * move reports the new
 * order with `reason: "drag"` or `"step"`, and `message` says where it went
 * for screen readers ("Bow moved to 2 of 4").
 */
export function createReorder(options: {
  order: () => readonly string[];
  setOrder: (order: string[], why: Why) => boolean;
  label?: ((key: string) => string) | undefined;
}) {
  let lastMessage = "";
  const move = (key: string, to: number, why: Why) => {
    const order = [...options.order()];
    const from = order.indexOf(key);
    if (from < 0) return false;
    const at = Math.max(0, Math.min(order.length - 1, to));
    if (at === from) return false;
    order.splice(from, 1);
    order.splice(at, 0, key);
    const done = options.setOrder(order, why);
    if (done) lastMessage = `${options.label?.(key) ?? key} moved to ${at + 1} of ${order.length}`;
    return done;
  };
  const item: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => ({ draggable: part.key, dropTarget: `reorder/${part.key}`, tabIndex: 0, description: "sortable" }),
    on: {
      dragEnd: (e) => {
        const target = e.value.startsWith("reorder/") ? e.value.slice(8) : "";
        if (!target || target === e.key) return;
        move(e.key, options.order().indexOf(target), { reason: "drag", event: e });
      },
    },
  };
  return {
    item,
    move: (key: string, to: number, why: Why = {}) => move(key, to, why),
    moveBefore: (key: string, before: string, why: Why = {}) => move(key, options.order().indexOf(before), why),
    message: () => lastMessage,
  };
}

/** What `createReorder` returns. */
export type Reorder = ReturnType<typeof createReorder>;

/**
 * Moving items between two lists (ui-sdk's `createTransfer`): a party
 * picker's bench and squad, a crafting queue. `transfer(keys, to)` moves
 * them, `canTransfer` checks a cap.
 */
export function createTransfer(options: {
  lists: () => Record<string, readonly string[]>;
  setLists: (lists: Record<string, string[]>, why: Why) => boolean;
  max?: ((list: string) => number | undefined) | undefined;
}) {
  const canTransfer = (keys: readonly string[], to: string) => {
    const cap = options.max?.(to);
    const now = options.lists()[to] ?? [];
    return cap === undefined || now.length + keys.filter((k) => !now.includes(k)).length <= cap;
  };
  return {
    canTransfer,
    transfer(keys: readonly string[], to: string, why: Why = {}) {
      if (!canTransfer(keys, to)) return false;
      const next: Record<string, string[]> = {};
      for (const [name, list] of Object.entries(options.lists())) next[name] = list.filter((k) => !keys.includes(k));
      next[to] = [...(next[to] ?? []), ...keys];
      return options.setLists(next, why);
    },
  };
}

/**
 * Swipe actions on a row (ui-sdk's `createSwipeActions`): a mail row's
 * archive, a quest's abandon. A swipe left or right past `threshold` px
 * runs that side's action; the keys run them from the row's buttons.
 */
export function createSwipeActions(options: { onSwipe: (side: "left" | "right", why: Why) => void; sides?: readonly ("left" | "right")[] | undefined }) {
  const row: SlotPiece<object, unknown, unknown> = {
    on: {
      swipe: (e) => {
        const side = e.key === "left" || e.key === "right" ? e.key : undefined;
        if (side && (options.sides ?? ["left", "right"]).includes(side)) {
          options.onSwipe(side, { reason: "swipe", event: e });
          return false;
        }
        return;
      },
    },
  };
  return { row };
}

/**
 * Resizing a panel by its handle (ui-sdk's `createResize`): a splitter
 * between a map and its sidebar, a chat window's edge. A drag of the handle
 * moves the size by its distance, clamped; the arrows step it.
 */
export function createResize(options: { size: () => number; setSize: (size: number, why: Why) => boolean; min: () => number; max: () => number; step?: (() => number) | undefined; vertical?: (() => boolean) | undefined }) {
  let from: { at: number; size: number } | null = null;
  const clamp = (v: number) => Math.min(options.max(), Math.max(options.min(), v));
  const handle: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "separator", tabIndex: 0, keys: "ArrowLeft ArrowRight ArrowUp ArrowDown Home End", valueMin: options.min(), valueMax: options.max(), valueNow: options.size(), "data-orientation": options.vertical?.() ? "horizontal" : "vertical" }),
    on: {
      pointerDown: (e) => {
        from = { at: options.vertical?.() ? e.y : e.x, size: options.size() };
      },
      pointerMove: (e) => {
        if (from) options.setSize(clamp(from.size + (options.vertical?.() ? e.y : e.x) - from.at), { reason: "drag", event: e });
      },
      pointerUp: () => {
        from = null;
      },
      key: (e) => {
        const s = options.step?.() ?? 16;
        const v = stepKey(e.key, options.size(), options.min(), options.max(), s, options.vertical?.() ?? false);
        if (v === undefined) return;
        options.setSize(clamp(v), { reason: "step", event: e });
        return false;
      },
    },
  };
  return { handle };
}
