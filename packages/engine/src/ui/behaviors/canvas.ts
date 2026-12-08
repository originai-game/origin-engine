// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/canvas/viewport.ts and lists/virtualizer.ts.
// Nothing reads the wall clock; inertia and scrolling run on deterministic
// engine ticks and native `<Scroll scrollTop>` positioning.

import type { HostProps, UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import { reactiveProps, type SlotPiece } from "./primitive.ts";
import { batch, createMemo, createSignal, untrack } from "../signals.ts";

type Why = ChangeOptions<string>;

/** A pan and zoom: `x`, `y` the offset in px, `zoom` the scale. */
export interface PanViewportValue {
  x: number;
  y: number;
  zoom: number;
}

/** Optional content bounds for clamping viewport pan offsets. */
export interface PanViewportBounds {
  /** Content width in content-space px (origin at 0). */
  width: number;
  /** Content height in content-space px (origin at 0). */
  height: number;
  /** Optional viewport width override before `onLayout` fires. */
  viewportWidth?: number | undefined;
  /** Optional viewport height override before `onLayout` fires. */
  viewportHeight?: number | undefined;
  /** Optional overscroll margin in UI px (default 0). */
  padding?: number | undefined;
}

/**
 * Pan and zoom over content larger than its box (ui-sdk's
 * `createPanViewport`): a world map, a skill tree, a crafting graph. A drag
 * pans with optional deterministic inertial coasting, the wheel zooms toward
 * the pointer coordinates, a pinch zooms about its focal point, and arrows
 * pan while `+`/`-` zoom about the viewport centre. Exposes both `SlotPiece`
 * (`frame`, `content`) and Direct-TSX (`frameProps()`, `contentProps()`).
 */
export function createPanViewport(options: {
  value: () => PanViewportValue;
  setValue: (value: PanViewportValue, why: Why) => boolean;
  minZoom?: (() => number) | undefined;
  maxZoom?: (() => number) | undefined;
  /** Px an arrow pans (48). */
  step?: (() => number) | undefined;
  /** The transform origin in UI input units, for pointer/pinch focal points. */
  origin?: (() => readonly [number, number]) | undefined;
  /** Optional content bounds to clamp pan within the viewport. */
  bounds?: (() => PanViewportBounds | null | undefined) | undefined;
  /** World time in seconds for velocity estimation during drags. */
  now?: (() => number) | undefined;
  /** Optional exponential inertial damping rate in 1/s (0/omitted disables inertia; e.g. `8` enables smooth coasting). */
  damping?: number | (() => number | undefined) | undefined;
}) {
  const clampZoom = (z: number) => Math.min(options.maxZoom?.() ?? 4, Math.max(options.minZoom?.() ?? 0.25, z));
  const from = createSignal<{ x: number; y: number; at: PanViewportValue } | null>(null);
  let pinchStart: { x: number; y: number; at: PanViewportValue } | null = null;
  let lastPointer: { x: number; y: number } | null = null;
  let frameSize: { width: number; height: number } | null = null;
  let lastDragPos: { x: number; y: number; t: number } | null = null;
  const coasting = createSignal(false);
  let vx = 0;
  let vy = 0;
  const damping = () => {
    const raw = typeof options.damping === "function" ? options.damping() : options.damping;
    const d = raw ?? 0;
    return Number.isFinite(d) && d > 0 ? d : 0;
  };
  const stopInertia = () => {
    vx = 0;
    vy = 0;
    coasting.set(false);
  };
  const clampValue = (next: PanViewportValue): PanViewportValue => {
    const zoom = clampZoom(next.zoom);
    const b = options.bounds?.();
    if (!b || !Number.isFinite(b.width) || !Number.isFinite(b.height)) {
      return { x: next.x, y: next.y, zoom };
    }
    const vw = b.viewportWidth ?? frameSize?.width ?? 0;
    const vh = b.viewportHeight ?? frameSize?.height ?? 0;
    if (vw <= 0 || vh <= 0) return { x: next.x, y: next.y, zoom };
    const pad = b.padding ?? 0;
    const sw = b.width * zoom;
    const sh = b.height * zoom;
    const minX = Math.min(0, vw - sw) - pad;
    const maxX = Math.max(0, vw - sw) + pad;
    const minY = Math.min(0, vh - sh) - pad;
    const maxY = Math.max(0, vh - sh) + pad;
    return {
      x: Math.min(maxX, Math.max(minX, next.x)),
      y: Math.min(maxY, Math.max(minY, next.y)),
      zoom,
    };
  };
  const commit = (next: PanViewportValue, why: Why) => options.setValue(clampValue(next), why);
  const recordPointer = (e: UiEvent) => {
    if (e.bounds) {
      frameSize = { width: e.bounds.width, height: e.bounds.height };
      lastPointer = { x: e.x - e.bounds.x, y: e.y - e.bounds.y };
    } else if (options.origin) {
      const [ox, oy] = options.origin();
      lastPointer = { x: e.x - ox, y: e.y - oy };
    } else {
      lastPointer = { x: e.x, y: e.y };
    }
  };
  const centerPoint = (): readonly [number, number] =>
    frameSize ? [frameSize.width / 2, frameSize.height / 2] : [0, 0];
  const focalPoint = (): readonly [number, number] => {
    if (lastPointer) return [lastPointer.x, lastPointer.y];
    return centerPoint();
  };
  const zoomAt = (z: number, px: number, py: number, why: Why = {}) => {
    stopInertia();
    const v = options.value();
    const zoom = clampZoom(z);
    const k = zoom / (v.zoom || 1);
    return commit({ zoom, x: px - (px - v.x) * k, y: py - (py - v.y) * k }, why);
  };
  const zoomBy = (factor: number, px?: number, py?: number, why: Why = {}) => {
    const [cx, cy] = centerPoint();
    return zoomAt(options.value().zoom * factor, px ?? cx, py ?? cy, why);
  };
  const panBy = (dx: number, dy: number, why: Why = {}) => {
    stopInertia();
    const v = options.value();
    return commit({ ...v, x: v.x + dx, y: v.y + dy }, why);
  };
  const reset = (why: Why = { reason: "reset" }) => {
    stopInertia();
    return commit({ x: 0, y: 0, zoom: 1 }, why);
  };
  const tick = (dt: number) => {
    const rate = damping();
    if (rate <= 0 || from() !== null || pinchStart !== null || dt <= 0) return;
    if (Math.hypot(vx, vy) <= 4) {
      stopInertia();
      return;
    }
    const v = options.value();
    const desiredX = v.x + vx * dt;
    const desiredY = v.y + vy * dt;
    const clamped = clampValue({ ...v, x: desiredX, y: desiredY });
    if (Math.abs(clamped.x - desiredX) > 0.5) vx = 0;
    if (Math.abs(clamped.y - desiredY) > 0.5) vy = 0;
    const decay = Math.exp(-rate * dt);
    vx *= decay;
    vy *= decay;
    if (Math.hypot(vx, vy) <= 4) stopInertia();
    if (clamped.x !== v.x || clamped.y !== v.y) {
      options.setValue(clamped, { reason: "inertia" });
    }
  };
  const onLayout = (e: UiEvent) => {
    if (e.bounds) frameSize = { width: e.bounds.width, height: e.bounds.height };
  };
  const onPointerEnter = (e: UiEvent) => {
    if (e.bounds) recordPointer(e);
  };
  const onPointerDown = (e: UiEvent) => {
    stopInertia();
    recordPointer(e);
    const t = options.now?.() ?? 0;
    lastDragPos = { x: e.x, y: e.y, t };
    from.set({ x: e.x, y: e.y, at: options.value() });
  };
  const onPointerMove = (e: UiEvent) => {
    recordPointer(e);
    const start = from();
    if (!start) return;
    const t = options.now?.() ?? (lastDragPos ? lastDragPos.t + 1 / 60 : 0);
    if (lastDragPos) {
      const dt = Math.max(1 / 240, t - lastDragPos.t);
      const ivx = (e.x - lastDragPos.x) / dt;
      const ivy = (e.y - lastDragPos.y) / dt;
      vx = vx * 0.5 + ivx * 0.5;
      vy = vy * 0.5 + ivy * 0.5;
    }
    lastDragPos = { x: e.x, y: e.y, t };
    commit({ ...start.at, x: start.at.x + e.x - start.x, y: start.at.y + e.y - start.y }, { reason: "drag", event: e });
  };
  const onPointerUp = () => {
    const rate = damping();
    if (lastDragPos && options.now) {
      const elapsed = Math.max(0, options.now() - lastDragPos.t);
      if (elapsed > 0.1) {
        stopInertia();
      } else if (elapsed > 0 && rate > 0) {
        const decay = Math.exp(-rate * elapsed);
        vx *= decay;
        vy *= decay;
      }
    }
    if (Math.hypot(vx, vy) <= 24 || rate <= 0) stopInertia();
    else coasting.set(true);
    lastDragPos = null;
    from.set(null);
  };
  const onWheel = (e: UiEvent) => {
    const v = options.value();
    const [px, py] = focalPoint();
    zoomAt(v.zoom * Math.exp(-e.y * 0.0015), px, py, { reason: "scroll", event: e });
    return false;
  };
  const onPinch = (e: UiEvent) => {
    stopInertia();
    const [x, y] = options.origin?.() ?? [0, 0];
    if (e.key === "start") {
      from.set(null);
      lastDragPos = null;
      pinchStart = { at: options.value(), x: e.x - x, y: e.y - y };
    } else if (e.key === "move" && pinchStart) {
      const zoom = clampZoom(pinchStart.at.zoom * Number(e.value));
      const k = zoom / (pinchStart.at.zoom || 1);
      commit({ zoom, x: e.x - x - (pinchStart.x - pinchStart.at.x) * k, y: e.y - y - (pinchStart.y - pinchStart.at.y) * k }, { reason: "drag", event: e });
    } else {
      pinchStart = null;
    }
    return false;
  };
  const onBlur = () => {
    stopInertia();
    lastDragPos = null;
    from.set(null);
    pinchStart = null;
  };
  const onKey = (e: UiEvent) => {
    stopInertia();
    const s = options.step?.() ?? 48;
    const v = options.value();
    const pan: Record<string, [number, number]> = { ArrowLeft: [s, 0], ArrowRight: [-s, 0], ArrowUp: [0, s], ArrowDown: [0, -s] };
    const p = pan[e.key];
    const [cx, cy] = centerPoint();
    if (p) commit({ ...v, x: v.x + p[0], y: v.y + p[1] }, { reason: "step", event: e });
    else if (e.key === "Equal" || e.key === "NumpadAdd") zoomAt(v.zoom * 1.25, cx, cy, { reason: "step", event: e });
    else if (e.key === "Minus" || e.key === "NumpadSubtract") zoomAt(v.zoom / 1.25, cx, cy, { reason: "step", event: e });
    else if (e.key === "Digit0" || e.key === "Home") reset({ reason: "reset", event: e });
    else return;
    return false;
  };

  const frameHost = (): Partial<HostProps> => ({
    tabIndex: 0,
    keys: "ArrowLeft ArrowRight ArrowUp ArrowDown Equal Minus NumpadAdd NumpadSubtract Digit0 Home",
    "data-panning": from() !== null || undefined,
    class: "overflow-hidden",
  });
  const frame: SlotPiece<object, unknown, unknown> = {
    host: frameHost,
    on: {
      layout: onLayout,
      pointerEnter: onPointerEnter,
      pointerDown: onPointerDown,
      pointerMove: onPointerMove,
      pointerUp: onPointerUp,
      wheel: onWheel,
      pinch: onPinch,
      blur: onBlur,
      key: onKey,
    },
  };
  const contentHost = (): Partial<HostProps> => {
    const v = options.value();
    return {
      style: { transform: `translate(${v.x}px, ${v.y}px) scale(${v.zoom})`, "transform-origin": "0 0" },
    };
  };
  /** The content's piece: it moves and scales by the value. */
  const content: SlotPiece<object, unknown, unknown> = { host: contentHost };
  /** Direct-TSX host props for the viewport frame container. */
  const frameProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      ...frameHost(),
      onLayout,
      onPointerEnter,
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onWheel: (e) => { onWheel(e); },
      onPinch: (e) => { onPinch(e); },
      onBlur,
      onKey: (e) => { onKey(e); },
    }));
  /** Direct-TSX host props for the transformed inner content container. */
  const contentProps = (): Partial<HostProps> => reactiveProps(contentHost);

  return {
    frame,
    content,
    frameProps,
    contentProps,
    zoomAt,
    zoomBy,
    panBy,
    reset,
    /** Reactive signal: true while inertial coasting is active. */
    coasting,
    /** Advances inertial coasting by `dt` seconds on the deterministic world clock. */
    tick,
    /** Requests absolute pan offsets in UI px, preserving zoom (clamped to `bounds` when set). */
    pan(x: number, y: number, why: Why = {}) {
      stopInertia();
      return commit({ ...options.value(), x, y }, why);
    },
    /** Brings content point `x`, `y` to the middle of the frame (`w × h`, or last measured layout box). */
    center(x: number, y: number, w?: number, h?: number, why: Why = {}) {
      stopInertia();
      const v = options.value();
      const fw = w ?? frameSize?.width ?? 0;
      const fh = h ?? frameSize?.height ?? 0;
      return commit({ ...v, x: fw / 2 - x * v.zoom, y: fh / 2 - y * v.zoom }, why);
    },
  };
}

/** What `createPanViewport` returns. */
export type PanViewport = ReturnType<typeof createPanViewport>;

/**
 * Only the rows that show (ui-sdk's `createVirtualizer`): a long item
 * list, a leaderboard, an inventory grid. Feed it the scroller's `onScroll`
 * (or spread `scrollerProps()` on `<Scroll>`) and `range()` answers the items
 * to make, with `overscan` rows either side and `padStart`/`padEnd` spacer
 * heights.
 *
 * Uses a Fenwick tree (Binary Indexed Tree) for O(log N) `rowStart` and
 * `rowAt` lookups even with variable measured row heights. Pass `datasetKey`
 * (or call `reset()`) when replacing the backing dataset so stale heights are
 * cleanly invalidated. Call `scrollToIndex(index, align)` to jump to any item.
 */
export function createVirtualizer(options: {
  count: () => number;
  size: number;
  overscan?: number | undefined;
  /** Reactive key identifying the current dataset; changing it clears cached row heights. */
  datasetKey?: (() => unknown) | undefined;
}) {
  const offset = createSignal(0);
  const viewport = createSignal(0);
  const scrollTarget = createSignal<number | undefined>(undefined);
  const measured = createSignal(0);
  const boxes = new Map<number, { y: number; height: number }>();
  const heights = new Map<number, number>();
  const offsets = new Map<string, number>();
  let lanes = 1;
  let gap = 0;
  let top = 0;
  let mean: number | undefined;
  let made = { start: 0, end: 0 };
  let lastDatasetKey: unknown = options.datasetKey ? options.datasetKey() : undefined;
  let lastRowCount = 0;

  let bit: number[] = [0];
  let bitCap = 0;

  const estimate = () => mean ?? options.size;
  const rowCount = () => Math.ceil(options.count() / lanes);
  const moved = (a: number | undefined, b: number) => a === undefined || Math.abs(a - b) > 0.01;
  const LANE_EPSILON = 0.5;

  const nextPow2 = (n: number) => {
    let p = 1;
    while (p < n) p <<= 1;
    return p;
  };

  const bitAdd = (row: number, delta: number) => {
    for (let i = row + 1; i <= bitCap; i += i & -i) {
      bit[i] = (bit[i] ?? 0) + delta;
    }
  };

  const rebuildBit = (minCap = 0) => {
    const each = estimate();
    let maxRow = Math.max(minCap, rowCount());
    for (const r of heights.keys()) if (r + 1 > maxRow) maxRow = r + 1;
    bitCap = maxRow > 0 ? nextPow2(maxRow) : 0;
    bit = new Array<number>(bitCap + 1).fill(0);
    for (const [r, h] of heights) {
      if (r < bitCap) bitAdd(r, h - each);
    }
  };

  const setRowHeight = (row: number, height: number) => {
    const each = estimate();
    const prev = heights.get(row);
    heights.set(row, height);
    if (row >= bitCap) {
      rebuildBit(row + 1);
    } else {
      const oldDelta = prev === undefined ? 0 : prev - each;
      const newDelta = height - each;
      if (newDelta !== oldDelta) bitAdd(row, newDelta - oldDelta);
    }
  };

  const bitSum = (count: number) => {
    let sum = 0;
    let i = Math.min(count, bitCap);
    while (i > 0) {
      sum += bit[i] ?? 0;
      i -= i & -i;
    }
    return sum;
  };

  const clearHeights = () => {
    heights.clear();
    boxes.clear();
    mean = undefined;
    bit = [0];
    bitCap = 0;
  };

  const rowStart = (row: number) => {
    if (row <= 0) return 0;
    const each = estimate();
    return row * (each + gap) + bitSum(row);
  };

  const rowAt = (y: number) => {
    const count = rowCount();
    if (y <= 0 || count <= 0) return 0;
    const step = estimate() + gap;
    let pos = 0;
    let acc = 0;
    let stepBit = 1;
    while ((stepBit << 1) <= count) stepBit <<= 1;
    for (let k = stepBit; k > 0; k >>= 1) {
      const next = pos + k;
      if (next <= count) {
        const block = k * step + (next <= bitCap ? (bit[next] ?? 0) : 0);
        if (acc + block <= y) {
          pos = next;
          acc += block;
        }
      }
    }
    return pos;
  };

  const settle = () => {
    let changed = false;
    if (options.datasetKey) {
      const nextKey = options.datasetKey();
      if (!Object.is(nextKey, lastDatasetKey)) {
        lastDatasetKey = nextKey;
        clearHeights();
        changed = true;
      }
    }
    const curRows = rowCount();
    if (curRows < lastRowCount) {
      let pruned = false;
      for (const r of heights.keys()) {
        if (r >= curRows) {
          heights.delete(r);
          pruned = true;
        }
      }
      if (pruned) {
        rebuildBit(curRows);
        changed = true;
      }
    } else if (heights.size > 0 && curRows > bitCap) {
      rebuildBit(curRows);
    }
    lastRowCount = curRows;

    const { start, end } = made;
    for (const i of boxes.keys()) if (i < start || i >= end) boxes.delete(i);
    const first = boxes.get(start);
    if (!first) return changed;
    let across = 1;
    while (start + across < end) {
      const b = boxes.get(start + across);
      if (!b || Math.abs(b.y - first.y) > LANE_EPSILON) break;
      across++;
    }
    const whole = boxes.has(start + across);
    if ((start === 0 || start + across < options.count()) && (whole ? across !== lanes : across > lanes)) {
      lanes = across;
      heights.clear();
      mean = undefined;
      bit = [0];
      bitCap = 0;
      changed = true;
    }
    if (start === 0 && moved(top, first.y)) { top = first.y; changed = true; }
    const firstRow = Math.floor(start / lanes);
    for (let i = start; i < end; i += lanes) {
      const box = boxes.get(i);
      if (!box) continue;
      let height = box.height;
      for (let k = 1; k < lanes; k++) height = Math.max(height, boxes.get(i + k)?.height ?? 0);
      const row = firstRow + (i - start) / lanes;
      if (moved(heights.get(row), height)) { setRowHeight(row, height); changed = true; }
      const next = boxes.get(i + lanes);
      if (next && next.y > box.y && moved(gap, next.y - box.y - height)) { gap = next.y - box.y - height; changed = true; }
    }
    if (mean === undefined && heights.size) {
      let sum = 0;
      for (const h of heights.values()) sum += h;
      mean = sum / heights.size;
      rebuildBit();
      changed = true;
    }
    return changed;
  };
  const rows = createMemo<number>((n) => {
    measured();
    options.count();
    options.datasetKey?.();
    return settle() ? n! + 1 : n!;
  }, 0);
  const startOf = (i: number) => { rows(); return rowStart(Math.floor(i / lanes)); };
  const total = () => {
    rows();
    const count = rowCount();
    return count > 0 ? Math.max(0, rowStart(count) - gap) : 0;
  };
  const range = createMemo(() => {
    rows();
    const count = rowCount();
    const over = options.overscan ?? 3;
    let listTop = top;
    for (const y of offsets.values()) listTop += y;
    const from = offset() - listTop;
    const s = Math.max(0, Math.min(count, rowAt(from)) - over);
    const e = Math.min(count, rowAt(from + viewport()) + 1 + over);
    made = { start: s * lanes, end: Math.min(options.count(), e * lanes) };
    const totalHeight = count > 0 ? Math.max(0, rowStart(count) - gap) : 0;
    const hasMade = made.end > made.start;
    const padStart = s > 0 ? Math.max(0, rowStart(s) - gap) : 0;
    const padEnd =
      e < count
        ? Math.max(0, totalHeight - (hasMade || padStart > 0 ? rowStart(e) : Math.max(0, rowStart(e) - gap)))
        : 0;
    return { ...made, padStart, padEnd };
  }, undefined, { equals: (a, b) => a !== undefined && a.start === b.start && a.end === b.end && a.padStart === b.padStart && a.padEnd === b.padEnd });
  const listeners = new Set<() => void>();
  const onScroll = (e: UiEvent) => {
    batch(() => {
      offset.set(e.y);
      viewport.set(e.scroll?.height ?? viewport());
      scrollTarget.set(undefined);
    });
    listeners.forEach((l) => l());
  };
  const scrollToIndex = (index: number, align: "start" | "center" | "end" | "nearest" = "nearest"): number => {
    rows();
    const totalItems = options.count();
    if (totalItems <= 0) return 0;
    const clamped = Math.max(0, Math.min(totalItems - 1, Math.floor(index)));
    const row = Math.floor(clamped / lanes);
    let listTop = top;
    for (const y of offsets.values()) listTop += y;
    const itemTop = listTop + rowStart(row);
    const itemHeight = heights.get(row) ?? estimate();
    const itemBottom = itemTop + itemHeight;
    const view = viewport();
    const cur = offset();
    let target = cur;
    if (align === "start") {
      target = itemTop;
    } else if (align === "end") {
      target = Math.max(0, itemBottom - view);
    } else if (align === "center") {
      target = Math.max(0, itemTop - Math.max(0, (view - itemHeight) * 0.5));
    } else {
      if (itemTop < cur) target = itemTop;
      else if (itemBottom > cur + view) target = Math.max(0, itemBottom - view);
    }
    const maxScroll = Math.max(0, listTop + total() - view);
    target = Math.max(0, Math.min(maxScroll, target));
    batch(() => {
      offset.set(target);
      scrollTarget.set(target);
    });
    listeners.forEach((l) => l());
    return target;
  };
  const reset = () => {
    clearHeights();
    measured.update((n) => n + 1);
  };
  const scroller: SlotPiece<object, unknown, unknown> = {
    host: () => {
      const target = scrollTarget();
      return target !== undefined ? { scrollTop: target } : {};
    },
    on: { scroll: onScroll },
  };
  /** Direct-TSX host props for a `<Scroll>` container wired to native `scrollTop`. */
  const scrollerProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      onScroll,
      scrollTop: scrollTarget(),
      onLayout: (e) => {
        if (e.bounds && e.bounds.height > 0 && untrack(viewport) === 0) {
          viewport.set(e.bounds.height);
        }
      },
    }));
  return {
    scroller,
    scrollerProps,
    onScroll,
    range,
    total,
    startOf,
    scrollToIndex,
    scrollTarget,
    reset,
    /** How many items share a row: 1 until a measured grid's first row is laid out. */
    lanes: () => { rows(); return lanes; },
    /** Whether the list has scrolled: rows made after it are made by scrolling, not with the list. */
    scrolled: () => offset() > 0,
    /** The `onLayout` of item `index`'s root (an accessor where the index may change under a key). */
    measure: (index: number | (() => number)) => (e: UiEvent) => {
      if (!e.bounds) return;
      boxes.set(typeof index === "number" ? index : index(), { y: e.bounds.y, height: e.bounds.height });
      measured.update((n) => n + 1);
    },
    /** The `onLayout` of the space left before the made items: where the first row would start. */
    lead: (e: UiEvent) => {
      if (!e.bounds || made.start === 0 || !moved(top, e.bounds.y)) return;
      top = e.bounds.y;
      measured.update((n) => n + 1);
    },
    /** The `onLayout` of an element between the scroller and the items' parent. */
    offset: (name: string) => (e: UiEvent) => {
      if (!e.bounds || !moved(offsets.get(name), e.bounds.y)) return;
      offsets.set(name, e.bounds.y);
      measured.update((n) => n + 1);
    },
    /** Hears scroll changes. */
    subscribe: (run: () => void) => {
      listeners.add(run);
      return () => listeners.delete(run);
    },
  };
}

/** What `createVirtualizer` returns. */
export type Virtualizer = ReturnType<typeof createVirtualizer>;
