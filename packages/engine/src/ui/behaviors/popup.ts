// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/popups/{create-popup,dismissal,hover,presentation}.ts
// and components/toast. The DOM's portals, top layer and positioning are og-ui's:
// a popup anchors to its trigger by `name` with native Floating UI middleware
// (`anchorPlacement`, `anchorOffset`, `anchorFlip`, `anchorMatchWidth`,
// `anchorConstrainSize`, 4-sided `clampMargin` + `safeArea`), a modal one traps
// focus (`modal`), `spotlight` takes presses outside it, and `exitSound`/`exit:`
// classes run its leaving.

import { RendererContext } from "../rt.ts";
import { createSignal, untrack, useContext } from "../signals.ts";
import type { HostProps, UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import { reactiveProps, type SlotPiece } from "./primitive.ts";

type Why = ChangeOptions<string>;

/**
 * Where a popup opens relative to its trigger.
 * Bare sides (`top`, `bottom`, `left`, `right`, `start`, `end`) center on the
 * cross axis; `-start` and `-end` align to logical inline/block edges (RTL-aware).
 */
export type Placement =
  | "top"
  | "top-start"
  | "top-end"
  | "bottom"
  | "bottom-start"
  | "bottom-end"
  | "left"
  | "left-start"
  | "left-end"
  | "right"
  | "right-start"
  | "right-end"
  | "start"
  | "start-start"
  | "start-end"
  | "end"
  | "end-start"
  | "end-end";

function marginTuple(m: number | readonly [number, number, number, number]): readonly [number, number, number, number] {
  return typeof m === "number" ? [m, m, m, m] : m;
}

/** Options of `createPopup`. */
export interface PopupOptions {
  /** The instance's id: names the trigger and the content for anchoring. */
  id: string;
  /** Whether it is open now. */
  open: () => boolean;
  /** Asks to open or close; the primitive's change: `(v, why) => change("open", v, why)`. */
  setOpen: (open: boolean, why: Why) => boolean;
  /** It takes the focus and traps it while open (a menu, a select, a dialog); a tooltip does not. */
  modal?: (() => boolean) | undefined;
  /** Preferred side and cross-axis alignment relative to trigger (default `"bottom-start"`). */
  placement?: (() => Placement) | undefined;
  /** Main-axis gap between trigger and popup in CSS px (default `4`). */
  offset?: (() => number) | undefined;
  /** Automatically flip to the opposite side when space runs out (default `true`). */
  flip?: (() => boolean) | undefined;
  /** Shift along the cross axis to stay inside the 4-sided safe area (default `true`). */
  shift?: (() => boolean) | undefined;
  /** Match the popup's minimum width to its trigger's drawn width (default `false`). */
  matchWidth?: (() => boolean) | undefined;
  /** Constrain the popup's max width & height to the chosen side's available space so it scrolls instead of covering its trigger (default `true`). */
  constrainSize?: (() => boolean) | undefined;
  /** Extra 1- or 4-sided `[top, right, bottom, left]` margin inside `safeArea` (default `8`). */
  margin?: (() => number | readonly [number, number, number, number]) | undefined;
  /** Which viewport inset band to clamp within (default `"safe"`). */
  safeArea?: (() => "safe" | "hud" | "none") | undefined;
  /** A press outside closes it (true). */
  dismissOutside?: (() => boolean) | undefined;
  /** `back` and Escape close it (true). */
  dismissBack?: (() => boolean) | undefined;
  /** It opens while the pointer rests on the trigger or the focus is on it, after `delay` seconds (a tooltip, a hover card). */
  hover?: { delay: number; closeDelay?: number | undefined } | undefined;
  /** The world's time in seconds, for the hover delays. */
  now?: (() => number) | undefined;
}

/**
 * Anything that opens by a trigger (ui-sdk's `createPopup`): a menu, a
 * select's list, a popover, a tooltip, a context menu. Absorbs 4-sided
 * safe-area `maxWidth`/`maxHeight` clamping from the active viewport so
 * popups never waste space on asymmetric notched displays. Exposes both
 * `SlotPiece` objects (`trigger`, `content`, `outside`) and Direct-TSX prop
 * helpers (`triggerProps()`, `contentProps()`, `outsideProps()`).
 */
export function createPopup(options: PopupOptions) {
  const trigger = `${options.id}-trigger`;
  const content = `${options.id}-content`;
  const placement = () => options.placement?.() ?? "bottom-start";
  const close = (reason: string, e?: UiEvent) => options.setOpen(false, { reason, event: e });
  const renderer = useContext(RendererContext);
  const hoverPending = createSignal(false);
  let hoverAt: number | null = null;
  let leaveAt: number | null = null;
  const now = () => options.now?.() ?? 0;

  const syncPending = () => {
    hoverPending.set(hoverAt !== null || leaveAt !== null);
  };

  const onTriggerPress = (e: UiEvent) => {
    if (options.hover) return;
    options.setOpen(!options.open(), { reason: "trigger-press", event: e });
  };
  const onTriggerEnter = () => {
    if (!options.hover) return;
    hoverAt ??= now();
    leaveAt = null;
    syncPending();
  };
  const onTriggerFocus = (e: UiEvent) => {
    if (options.hover) options.setOpen(true, { reason: "trigger-focus", event: e });
  };
  const onTriggerBlur = (e: UiEvent) => {
    if (options.hover) {
      hoverAt = leaveAt = null;
      syncPending();
      close("focus-out", e);
    }
  };
  const onTriggerLeave = () => {
    if (options.hover) {
      hoverAt = null;
      leaveAt = now();
      syncPending();
    }
  };
  const onContentEnter = () => {
    if (options.hover) {
      leaveAt = null;
      syncPending();
    }
  };
  const onContentLeave = () => {
    if (options.hover) {
      hoverAt = null;
      leaveAt = now();
      syncPending();
    }
  };
  const onContentBack = (e: UiEvent) => {
    if (options.dismissBack?.() === false) return;
    close("back", e);
    return false;
  };
  const onOutsidePress = (e: UiEvent) => {
    if (options.dismissOutside?.() === false) return;
    close("outside-press", e);
  };

  const contentHost = (): Partial<HostProps> => {
    const modal = options.modal?.() ?? true;
    const shift = options.shift?.() ?? true;
    const flip = options.flip?.() ?? true;
    const constrainSize = options.constrainSize?.() ?? true;
    const matchWidth = options.matchWidth?.() ?? false;
    const offset = options.offset?.() ?? 4;
    const [mt, mr, mb, ml] = marginTuple(options.margin?.() ?? 8);
    const safe = options.safeArea?.() ?? "safe";
    const p = placement();
    let style: Record<string, string | number> | undefined;
    const v = constrainSize ? renderer?.viewport() : null;
    if (v) {
      const insetTop = safe === "none" ? 0 : v.safeArea.top;
      const insetRight = safe === "none" ? 0 : v.safeArea.right;
      const insetBottom = safe === "none" ? 0 : v.safeArea.bottom;
      const insetLeft = safe === "none" ? 0 : v.safeArea.left;
      const maxW = Math.max(0, v.width - insetLeft - insetRight - ml - mr);
      const maxH = Math.max(0, v.height - insetTop - insetBottom - mt - mb);
      style = { minWidth: 0, maxWidth: `${maxW}px`, maxHeight: `${maxH}px` };
    }
    return {
      name: content,
      anchor: trigger,
      anchorPlacement: p,
      anchorOffset: offset,
      anchorFlip: flip,
      anchorMatchWidth: matchWidth,
      anchorConstrainSize: constrainSize,
      anchorSafeArea: safe,
      clamp: shift ? "edge" : "none",
      clampMargin: `${mt} ${mr} ${mb} ${ml}`,
      modal,
      focusGroup: modal ? "wrap" : undefined,
      sound: modal ? "open" : undefined,
      exitSound: modal ? "close" : undefined,
      "data-placement": p,
      class: "pointer-events-auto",
      ...(style ? { style } : {}),
    };
  };

  const triggerPiece: SlotPiece<object, unknown, unknown> = {
    host: () => ({ name: trigger, expanded: options.open() }),
    on: {
      press: onTriggerPress,
      pointerEnter: onTriggerEnter,
      focus: onTriggerFocus,
      blur: onTriggerBlur,
      pointerLeave: onTriggerLeave,
    },
  };
  const contentPiece: SlotPiece<object, unknown, unknown> = {
    host: contentHost,
    on: {
      pointerEnter: onContentEnter,
      pointerLeave: onContentLeave,
      action: { back: onContentBack },
    },
  };
  const outsidePiece: SlotPiece<object, unknown, unknown> = {
    host: () => ({ spotlight: content, class: "absolute pointer-events-auto" }),
    on: { press: onOutsidePress },
  };

  /** Direct-TSX host props for the popup trigger element. */
  const triggerProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      name: trigger,
      expanded: options.open(),
      onPress: options.hover ? undefined : onTriggerPress,
      onPointerEnter: options.hover ? onTriggerEnter : undefined,
      onPointerLeave: options.hover ? onTriggerLeave : undefined,
      onFocus: options.hover ? onTriggerFocus : undefined,
      onBlur: options.hover ? onTriggerBlur : undefined,
    }));

  /** Direct-TSX host props for the anchored popup content element. */
  const contentProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      ...contentHost(),
      onPointerEnter: options.hover ? onContentEnter : undefined,
      onPointerLeave: options.hover ? onContentLeave : undefined,
      onAction: { back: (e) => { onContentBack(e); } },
    }));

  /** Direct-TSX host props for the outside-dismissal spotlight scrim. */
  const outsideProps = (): Partial<HostProps> =>
    reactiveProps(() => ({
      spotlight: content,
      class: "absolute pointer-events-auto",
      onPress: onOutsidePress,
    }));

  return {
    trigger: triggerPiece,
    content: contentPiece,
    outside: outsidePiece,
    triggerProps,
    contentProps,
    outsideProps,
    /** Reactive signal: true only while a hover open/close delay timer is running. */
    hoverPending,
    /** The names the trigger and content take. */
    names: { trigger, content },
    open: (why: Why = {}) => options.setOpen(true, why),
    close: (why: Why = {}) => options.setOpen(false, why),
    toggle: (why: Why = {}) => options.setOpen(!options.open(), why),
    /** Advances the hover delays; call it while `hoverPending()` is true. */
    tick() {
      const h = options.hover;
      if (!h) return;
      const t = now();
      if (hoverAt !== null && !options.open() && t - hoverAt >= h.delay) {
        hoverAt = null;
        options.setOpen(true, { reason: "trigger-hover" });
        syncPending();
      }
      if (leaveAt !== null && options.open() && t - leaveAt >= (h.closeDelay ?? 0)) {
        options.setOpen(false, { reason: "trigger-hover" });
        hoverAt = leaveAt = null;
        syncPending();
      }
    },
  };
}

/** What `createPopup` returns. */
export type Popup = ReturnType<typeof createPopup>;

/** One toast (ui-sdk's toast queue). */
export interface ToastItem {
  id: string;
  title: string;
  description?: string | undefined;
  /** `info`, `success`, `warning`, `error`: tone for styling. */
  tone?: string | undefined;
  /** Seconds it stays (5); 0 stays until dismissed. */
  duration?: number | undefined;
  /** A button on it: its label; pressing it calls `onAction`. */
  action?: string | undefined;
  onAction?: (() => void) | undefined;
  /** When it was shown, in world seconds (set by the queue). */
  at?: number | undefined;
}

/**
 * A reactive queue of toasts (ui-sdk's toast manager): `add` shows one, at most
 * `max` (3) at once, oldest first out; each leaves `duration` seconds after
 * it shows, by the deterministic clock, paused globally while `paused()` or
 * per-toast via `pause(id)` / `resume(id)`. `items()` is a reactive signal.
 */
export function createToastQueue(options: { now: () => number; max?: number | undefined; paused?: (() => boolean) | undefined }) {
  const items = createSignal<ToastItem[]>([]);
  let made = 0;
  let pausedAt: number | null = null;
  const pausedIds = new Map<string, number>();
  const listeners = new Set<(list: readonly ToastItem[]) => void>();
  const setItems = (next: ToastItem[]) => {
    items.set(next);
    listeners.forEach((l) => l(next));
  };
  return {
    add(toast: Omit<ToastItem, "id" | "at"> & { id?: string | undefined }): string {
      const id = toast.id ?? `toast-${++made}`;
      let next = [...untrack(items).filter((t) => t.id !== id), { ...toast, id, at: options.now() }];
      const max = options.max ?? 3;
      if (next.length > max) {
        const dropped = next.slice(0, next.length - max);
        for (const d of dropped) pausedIds.delete(d.id);
        next = next.slice(next.length - max);
      }
      setItems(next);
      return id;
    },
    dismiss(id: string) {
      pausedIds.delete(id);
      const cur = untrack(items);
      const next = cur.filter((t) => t.id !== id);
      if (next.length !== cur.length) setItems(next);
    },
    clear() {
      pausedIds.clear();
      setItems([]);
    },
    /** Pauses auto-dismiss countdown for a single toast (e.g. pointer hover). */
    pause(id: string, nowOverride?: number) {
      if (!pausedIds.has(id)) pausedIds.set(id, nowOverride ?? options.now());
    },
    /** Resumes auto-dismiss countdown for a single toast, compensating its start timestamp. */
    resume(id: string, nowOverride?: number) {
      const start = pausedIds.get(id);
      if (start === undefined) return;
      pausedIds.delete(id);
      const gap = Math.max(0, (nowOverride ?? options.now()) - start);
      if (gap <= 0) return;
      const cur = untrack(items);
      setItems(cur.map((i) => (i.id === id ? { ...i, at: (i.at ?? start) + gap } : i)));
    },
    /** Reactive signal accessor for active toasts. */
    items,
    subscribe(run: (list: readonly ToastItem[]) => void) {
      listeners.add(run);
      run(untrack(items));
      return () => listeners.delete(run);
    },
    /** Retires what has run out; call it each tick (optionally passing deterministic `now`). */
    tick(nowOverride?: number) {
      const t = nowOverride ?? options.now();
      const cur = untrack(items);
      if (cur.length === 0) {
        pausedAt = null;
        return;
      }
      if (options.paused?.()) {
        pausedAt ??= t;
        return;
      }
      let list = cur;
      if (pausedAt !== null) {
        const gap = Math.max(0, t - pausedAt);
        list = list.map((i) => ({ ...i, at: (i.at ?? t) + gap }));
        pausedAt = null;
      }
      const next = list.filter((i) => {
        if (pausedIds.has(i.id)) return true;
        const dur = i.duration ?? 5;
        return dur <= 0 || t - (i.at ?? t) < dur;
      });
      if (next.length !== cur.length || list !== cur) {
        for (const old of cur) {
          if (!next.some((n) => n.id === old.id)) pausedIds.delete(old.id);
        }
        setItems(next);
      }
    },
  };
}

/** What `createToastQueue` returns. */
export type ToastQueue = ReturnType<typeof createToastQueue>;
