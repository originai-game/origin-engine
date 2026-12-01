// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/popups/{create-popup,dismissal,hover,presentation,sheet}.ts,
// disclosure/disclosure.ts and components/toast. The DOM's portals, top layer
// and positioning are og-ui-next's: a popup anchors to its trigger by `name`
// (`anchor`, `lift`, `clamp`), a modal one traps focus (`modal`), `spotlight`
// takes presses outside it, and `exitSound`/`exit:` classes run its leaving.

import type { UiEvent } from "../types.ts";
import type { ChangeOptions } from "./change.ts";
import type { SlotPiece } from "./primitive.ts";

type Why = ChangeOptions<string>;

/** Where a popup opens by its trigger. */
export type Placement = "bottom" | "top" | "left" | "right" | "bottom-end" | "top-end";

const LIFT: Record<Placement, readonly [number, number, number]> = {
  bottom: [0, 1, 0],
  top: [0, 0, 0],
  left: [0, 0, 0],
  right: [1, 0, 0],
  "bottom-end": [1, 1, 0],
  "top-end": [1, 0, 0],
};
const SHIFT: Record<Placement, string> = {
  bottom: "mt-1",
  top: "-translate-y-full -mt-1",
  left: "-translate-x-full -ml-1",
  right: "ml-1",
  "bottom-end": "-translate-x-full mt-1",
  "top-end": "-translate-x-full -translate-y-full -mt-1",
};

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
  placement?: (() => Placement) | undefined;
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
 * what the content anchors to), `content` (anchored, kept inside the
 * screen, modal when asked, closed by `back`), and `outside` (a
 * spotlight under it that takes the presses outside and closes it).
 * Closing returns the focus to the trigger (og-ui-next's modal stack).
 */
export function createPopup(options: PopupOptions) {
  const trigger = `${options.id}-trigger`;
  const content = `${options.id}-content`;
  const placement = () => options.placement?.() ?? "bottom";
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
      return {
        name: content,
        anchor: trigger,
        lift: LIFT[placement()],
        clamp: "edge",
        clampMargin: 8,
        modal,
        focusGroup: modal ? "wrap" : undefined,
        sound: modal ? "open" : undefined,
        exitSound: modal ? "close" : undefined,
        "data-placement": placement(),
        class: SHIFT[placement()],
      };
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
    host: () => ({ spotlight: content, class: "absolute" }),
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
