import { For, createChange, definePrimitive, snap, type ChangeDetails, type UiChild } from "@origingame/engine/ui";

export interface RatingOptions {
  /** The rating, 0 to `max`. Given, the game owns it: a press on a star, or a key, reports the next one with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: number | undefined;
  defaultValue?: number | undefined;
  /** How many stars; 5 by default. */
  max?: number | undefined;
  /** A press on the star already rated clears it to 0. */
  clearable?: boolean | undefined;
  readOnly?: boolean | undefined;
  disabled?: boolean | undefined;
  /** Staggered `animate-stamp` readonly victory/clear-grade presentation. */
  reveal?: boolean | undefined;
  /** Custom atlas icon name for each pip (default `"star"`). */
  icon?: string | undefined;
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
}

/**
 * The rating's primitive (ui-sdk's `ratingPrimitive`): `Root` (role
 * slider, one Tab stop: Left and Right, Up and Down and the d-pad step it,
 * Home and End go to 0 and `max`) and `Star` (one per point, keyed by its
 * number from 1: a press rates it, the pointer over it previews it, lit
 * while at or under the rating or the preview, `data-on`).
 */
export const RatingPrimitive = definePrimitive({
  name: "Rating",
  options: { value: "number", defaultValue: "number", max: "number", clearable: "boolean", readOnly: "boolean", disabled: "boolean", reveal: "boolean", icon: "string", onValueChange: "callback" },
  state: (o: RatingOptions) => ({
    value: o.value ?? o.defaultValue ?? 0,
    hover: null as number | null,
    disabled: o.disabled === true,
    readOnly: o.readOnly === true || o.reveal === true,
    reveal: o.reveal === true,
    icon: o.icon || "star",
  }),
  sync: (o) => ({
    disabled: o.disabled === true,
    readOnly: o.readOnly === true || o.reveal === true,
    reveal: o.reveal === true,
    icon: o.icon || "star",
    ...(o.value === undefined ? {} : { value: o.value }),
  }),
  api: (ctx) => {
    const change = createChange(ctx);
    const max = () => Math.max(1, Math.round(ctx.options().max ?? 5));
    const set = (value: number, why = {}) => {
      const s = ctx.store.peek();
      return !s.disabled && !s.readOnly && change("value", snap(value, 0, max(), 1), why);
    };
    return { set, max, stars: () => Array.from({ length: max() }, (_, i) => i + 1) };
  },
  slots: (slot) => ({
    root: slot({
      role: "slider",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"],
      class: "@Layout.content focus-visible:@Focus.ring flex-row flex-wrap items-center gap-1 min-h-control max-w-full px-2 -mx-2 rounded-control",
      attrs: (s, p) => ({ valueMin: 0, valueMax: p.api.max(), valueNow: s.value, valueText: `${s.value} / ${p.api.max()}`, disabled: s.disabled, readOnly: s.readOnly }),
      on: {
        key: (e, c) => {
          const v = c.state.value;
          const to = { ArrowRight: v + 1, ArrowUp: v + 1, ArrowLeft: v - 1, ArrowDown: v - 1, Home: 0, End: c.api.max() }[e.key];
          if (to === undefined) return;
          c.api.set(to, { reason: "step", event: e });
          return false;
        },
        pointerLeave: (_e, c) => c.store.set({ hover: null }),
        pointerUp: (_e, c) => c.store.set({ hover: null }),
      },
    }),
    star: slot<{ value: number; clearable?: boolean | undefined }>({
      render: "icon",
      class: (s, p) => {
        const n = Number(p.key);
        const lit = n <= (s.hover ?? s.value);
        const stamp = s.reveal && lit ? "animate-stamp" : "";
        return `@Layout.content size-control p-2 transition duration-instant ease-out active:scale-press data-on:scale-105 data-preview:scale-115 ${lit ? "text-gold" : "text-fg-subtle opacity-dim"} ${stamp}`;
      },
      attrs: (s, p) => {
        const n = Number(p.key);
        const lit = n <= (s.hover ?? s.value);
        return {
          name: s.icon,
          haptic: "tick",
          ...(s.reveal && lit ? { style: { animationDelay: `${(n - 1) * 120}ms` } } : {}),
        };
      },
      state: (s, p) => ({ on: Number(p.key) <= (s.hover ?? s.value), preview: s.hover !== null && Number(p.key) <= s.hover }),
      on: {
        pointerMove: (_e, c) => {
          if (!c.state.disabled && !c.state.readOnly && c.state.hover !== Number(c.key)) c.store.set({ hover: Number(c.key) });
        },
      },
      press: (e, c) => {
        const n = Number(c.key);
        c.store.set({ hover: null });
        c.api.set(c.props.clearable && n === c.state.value ? 0 : n, { reason: "item-press", event: e });
      },
    }),
  }),
  agent: { actions: ["set"], args: { set: "number" } },
});

export interface RatingProps extends RatingOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own rating is checkpointed. */
  id?: string | undefined;
  /** What screen readers call it ("Rate this level"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * A rating of so many stars (ui-sdk's `Rating`: a level's score, a
 * recipe's rating, a review), the `RatingPrimitive` dressed by the pack
 * (`Rating.root`, `Rating.star`, whose `data-on:` lights it).
 */
export function Rating(props: RatingProps): UiChild {
  const inst = RatingPrimitive.use(() => props);
  return inst.part("root", {
    id: props.id,
    label: props.label,
    class: props.class,
    children: <For each={inst.api.stars()}>{(n) => inst.part("star", { value: n(), clearable: props.clearable })}</For>,
  });
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<RatingProps>> = {
  default: { label: "Rate this level", value: 3, onValueChange: change },
  empty: { label: "Rate this level", value: 0, onValueChange: change },
  "read only": { label: "Average rating", value: 4, readOnly: true },
  reveal: { label: "Stage clear rating", value: 3, max: 3, reveal: true },
  customIcon: { label: "Threat level", value: 4, max: 5, icon: "flame", readOnly: true },
};
