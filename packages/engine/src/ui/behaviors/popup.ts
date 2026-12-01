// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/popups/{create-popup,dismissal,hover,presentation,sheet}.ts,
// disclosure/disclosure.ts and components/toast. The DOM's portals, top layer
// and positioning are og-ui-next's: a popup anchors to its trigger by `name`
// with native Floating UI middleware (`anchorPlacement`, `anchorOffset`,
// `anchorFlip`, `anchorMatchWidth`, `anchorConstrainSize`, 4-sided `clampMargin`
// + `safe_insets`), a modal one traps focus (`modal`), `spotlight` takes presses
// outside it, and `exitSound`/`exit:` classes run its leaving.

import type { HostProps, UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import type { SlotPiece } from "./primitive.ts";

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

function formatMargin(m: number | readonly [number, number, number, number]): string {
  return typeof m === "number" ? String(m) : `${m[0]} ${m[1]} ${m[2]} ${m[3]}`;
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
  /** Extra 1- or 4-sided `[top, right, bottom, left]` margin inside `safe_insets` (default `8`). */
  margin?: (() => number | readonly [number, number, number, number]) | undefined;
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
 * select's list, a popover, a tooltip, a context menu. It gives three
 * pieces: `trigger` (a press toggles it; it says it is expanded; it is
 * what the content anchors to), `content` (anchored with native Rust
 * `autoFlip` + cross-axis `shift` + `availableSize` + `matchTriggerWidth`
 * inside 4-sided safe-area insets, modal when asked, closed by `back`),
 * and `outside` (a spotlight under it that takes presses outside and
 * closes it). Closing returns focus to the trigger via og-ui-next's modal stack.
 */
export function createPopup(options: PopupOptions) {
  const trigger = `${options.id}-trigger`;
  const content = `${options.id}-content`;
  const placement = () => options.placement?.() ?? "bottom-start";
  const close = (reason: string, e?: UiEvent) => options.setOpen(false, { reason, event: e });
  let hoverAt: number | null = null;
  let leaveAt: number | null = null;
  const now = () => options.now?.() ?? 0;
  const triggerPiece: SlotPiece<object, unknown, unknown> = {
    host: () => ({ name: trigger, expanded: options.open() }),
    on: {
      press: (e) => {
        if (options.hover) return;
        options.setOpen(!options.open(), { reason: "trigger-press", event: e });
      },
      pointerEnter: () => {
        if (!options.hover) return;
        hoverAt ??= now();
        leaveAt = null;
      },
      focus: (e) => {
        if (options.hover) options.setOpen(true, { reason: "trigger-focus", event: e });
      },
      blur: (e) => {
        if (options.hover) close("focus-out", e);
      },
      pointerLeave: () => {
        if (options.hover) { hoverAt = null; leaveAt = now(); }
      },
    },
  };
  const contentPiece: SlotPiece<object, unknown, unknown> = {
    host: () => {
      const modal = options.modal?.() ?? true;
      const shift = options.shift?.() ?? true;
      const flip = options.flip?.() ?? true;
      const constrainSize = options.constrainSize?.() ?? true;
      const matchWidth = options.matchWidth?.() ?? false;
      const offset = options.offset?.() ?? 4;
      const margin = options.margin?.() ?? 8;
      const p = placement();
      return {
        name: content,
        anchor: trigger,
        anchorPlacement: p,
        anchorOffset: offset,
        anchorFlip: flip,
        anchorMatchWidth: matchWidth,
        anchorConstrainSize: constrainSize,
        anchorSafeArea: "safe",
        clamp: shift ? "edge" : "none",
        clampMargin: formatMargin(margin),
        modal,
        focusGroup: modal ? "wrap" : undefined,
        sound: modal ? "open" : undefined,
        exitSound: modal ? "close" : undefined,
        "data-placement": p,
        class: "pointer-events-auto",
      } as unknown as Partial<HostProps>;
    },
    on: {
      pointerEnter: () => { if (options.hover) leaveAt = null; },
      pointerLeave: () => { if (options.hover) { hoverAt = null; leaveAt = now(); } },
      action: {
        back: (e) => {
          if (options.dismissBack?.() === false) return;
          close("back", e);
          return false;
        },
      },
    },
  };
  const outsidePiece: SlotPiece<object, unknown, unknown> = {
    host: () => ({ spotlight: content, class: "absolute pointer-events-auto" }),
    on: {
      press: (e) => {
        if (options.dismissOutside?.() === false) return;
        close("outside-press", e);
      },
    },
  };
  return {
    trigger: triggerPiece,
    content: contentPiece,
    outside: outsidePiece,
    /** The names the trigger and content take. */
    names: { trigger, content },
    open: (why: Why = {}) => options.setOpen(true, why),
    close: (why: Why = {}) => options.setOpen(false, why),
    toggle: (why: Why = {}) => options.setOpen(!options.open(), why),
    /** Advances the hover delays; call it each tick (a primitive does it from `useClock`). */
    tick() {
      const h = options.hover;
      if (!h) return;
      const t = now();
      if (hoverAt !== null && !options.open() && t - hoverAt >= h.delay) options.setOpen(true, { reason: "trigger-hover" });
      if (leaveAt !== null && options.open() && t - leaveAt >= (h.closeDelay ?? 0)) {
        options.setOpen(false, { reason: "trigger-hover" });
        hoverAt = leaveAt = null;
      }
    },
  };
}

/** What `createPopup` returns. */
export type Popup = ReturnType<typeof createPopup>;

/**
 * A section that opens and closes (ui-sdk's `createDisclosure`): an
 * accordion's item, a collapsible, a "show more". `trigger` says it is
 * expanded and toggles it; `panel` is present only while open (or hidden,
 * with `keepMounted`, so its state stays).
 */
export function createDisclosure(options: { open: () => boolean; setOpen: (open: boolean, why: Why) => boolean; disabled?: (() => boolean) | undefined }) {
  const trigger: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "button", expanded: options.open(), disabled: options.disabled?.(), tabIndex: 0 }),
    on: {
      press: (e) => {
        if (!options.disabled?.()) options.setOpen(!options.open(), { reason: "trigger-press", event: e });
      },
    },
  };
  const panel: SlotPiece<object, unknown, unknown> = {
    host: () => ({ role: "region", "data-open": options.open() || undefined }),
  };
  return { trigger, panel };
}

/** One toast (ui-sdk's toast queue). */
export interface ToastItem {
  id: string;
  title: string;
  description?: string | undefined;
  /** `info`, `success`, `warning`, `error`: the pack's variant. */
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
 * A queue of toasts (ui-sdk's toast manager): `add` shows one, at most
 * `max` (3) at once, oldest first out; each leaves `duration` seconds after
 * it shows, by the world's clock, paused while `paused()` (the pointer on
 * the region, the pause menu). Toasts are announced politely (`live`).
 */
export function createToastQueue(options: { now: () => number; max?: number | undefined; paused?: (() => boolean) | undefined }) {
  let items: ToastItem[] = [];
  let made = 0;
  let pausedAt: number | null = null;
  const listeners = new Set<(items: readonly ToastItem[]) => void>();
  const emit = () => listeners.forEach((l) => l(items));
  return {
    add(toast: Omit<ToastItem, "id" | "at"> & { id?: string | undefined }): string {
      const id = toast.id ?? `toast-${++made}`;
      items = [...items.filter((t) => t.id !== id), { ...toast, id, at: options.now() }];
      const max = options.max ?? 3;
      if (items.length > max) items = items.slice(items.length - max);
      emit();
      return id;
    },
    dismiss(id: string) {
      const next = items.filter((t) => t.id !== id);
      if (next.length !== items.length) {
        items = next;
        emit();
      }
    },
    clear() {
      items = [];
      emit();
    },
    items: () => items,
    subscribe(run: (items: readonly ToastItem[]) => void) {
      listeners.add(run);
      run(items);
      return () => listeners.delete(run);
    },
    /** Retires what has run out; call it each tick. */
    tick() {
      const t = options.now();
      if (options.paused?.()) {
        pausedAt ??= t;
        return;
      }
      if (pausedAt !== null) {
        const gap = t - pausedAt;
        items = items.map((i) => ({ ...i, at: (i.at ?? t) + gap }));
        pausedAt = null;
      }
      const next = items.filter((i) => (i.duration ?? 5) <= 0 || t - (i.at ?? t) < (i.duration ?? 5));
      if (next.length !== items.length) {
        items = next;
        emit();
      }
    },
  };
}

/** What `createToastQueue` returns. */
export type ToastQueue = ReturnType<typeof createToastQueue>;

/**
 * A sheet's snap points (ui-sdk's `sheet` and `snap-points`): a drawer, an
 * inventory sheet that pulls up from the bottom, a mobile pause panel.
 * `drag(dy)` follows a finger by its distance (px), `release(vy)` settles
 * on the nearest snap point the fling reaches (a fast one goes to the
 * next), and below the lowest one it dismisses.
 */
export function createSheet(options: {
  /** Snap points as shares of the sheet's height shown, ascending (`[0.4, 1]`). */
  snaps: () => readonly number[];
  /** The sheet's height in px. */
  height: () => number;
  snap: () => number;
  setSnap: (share: number, why: Why) => boolean;
  onDismiss: (why: Why) => void;
}) {
  let offset = 0;
  const shown = () => options.snap() * options.height() - offset;
  return {
    /** The px the drag has pulled it down by. */
    offset: () => offset,
    drag(dy: number) {
      offset = Math.max(-options.height() * (1 - options.snap()), dy);
    },
    release(vy: number, e?: UiEvent) {
      const snaps = options.snaps();
      const h = Math.max(1, options.height());
      const share = shown() / h + (Math.abs(vy) > 600 ? -Math.sign(vy) * 0.25 : 0);
      offset = 0;
      if (share < (snaps[0] ?? 0) / 2) {
        options.onDismiss({ reason: "swipe", event: e });
        return;
      }
      const nearest = snaps.reduce((a, b) => (Math.abs(b - share) < Math.abs(a - share) ? b : a), snaps[0] ?? 1);
      options.setSnap(nearest, { reason: "swipe", event: e });
    },
    /** The handle's keys: Up and Down step between snap points. */
    step(by: number, e?: UiEvent) {
      const snaps = options.snaps();
      const at = snaps.indexOf(options.snap());
      const next = snaps[Math.max(0, Math.min(snaps.length - 1, at + by))];
      if (next !== undefined) options.setSnap(next, { reason: "step", event: e });
    },
  };
}
