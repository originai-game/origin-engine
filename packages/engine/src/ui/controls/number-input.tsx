import { Text, createChange, createEffect, createRepeat, definePrimitive, stepKey, untrack, useClock, type ChangeDetails, type UiChild } from "@origingame/engine/ui";

export interface NumberInputOptions {
  /** The number. Given, the game owns it: a step or a key reports the next one with `onValueChange`. Left out, the input keeps its own, from `defaultValue`. */
  value?: number | undefined;
  defaultValue?: number | undefined;
  /** The bounds a step holds it to; none by default. */
  min?: number | undefined;
  max?: number | undefined;
  /** What one step moves it by; default 1. */
  step?: number | undefined;
  disabled?: boolean | undefined;
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
}

/**
 * The number input's primitive (ui-sdk's `numberInputPrimitive`): `Root`
 * (the frame), `Decrement` and `Increment` (buttons that step it once on
 * press and repeat while held, `createRepeat`) and `Field` (role
 * spinbutton: the arrows step it, Page Up and Down by ten steps, Home and
 * End to the bounds).
 */
export const NumberInputPrimitive = definePrimitive({
  name: "NumberInput",
  options: { value: "number", defaultValue: "number", min: "number", max: "number", step: "number", disabled: "boolean", onValueChange: "callback" },
  state: (o: NumberInputOptions) => ({ value: o.value ?? o.defaultValue ?? o.min ?? 0, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const clock = useClock();
    const now = () => clock().tick * clock().dt;
    const step = () => {
      const s = ctx.options().step ?? 1;
      return Number.isFinite(s) && s > 0 ? s : 1;
    };
    const lo = () => ctx.options().min ?? -Infinity;
    const hi = () => ctx.options().max ?? Infinity;
    const set = (v: number, why = {}) => !ctx.store.peek().disabled && change("value", Math.min(hi(), Math.max(lo(), v)), why);
    const by = (n: number) => (why = {}) => set(ctx.store.peek().value + n * step(), why);
    const increment = by(1);
    const decrement = by(-1);
    const up = createRepeat({ now, run: (why) => increment(why), disabled: () => ctx.store().disabled || ctx.store().value >= hi() });
    const down = createRepeat({ now, run: (why) => decrement(why), disabled: () => ctx.store().disabled || ctx.store().value <= lo() });
    // A held button repeats by the world's clock, at each tick boundary.
    createEffect(() => {
      clock();
      untrack(() => {
        up.tick();
        down.tick();
      });
    });
    return { set, increment, decrement, up, down, step, lo, hi };
  },
  slots: (slot) => ({
    root: slot({ pack: "frame", attrs: (s) => ({ disabled: s.disabled }) }),
    decrement: slot({
      pack: "step",
      role: "button",
      focus: "self",
      attrs: (s, p) => ({ label: "−", disabled: s.disabled || s.value <= p.api.lo() }),
      use: (api) => [api.down.button],
    }),
    field: slot({
      role: "spinbutton",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"],
      class: "flex-row items-center justify-center self-stretch",
      attrs: (s, p) => ({
        disabled: s.disabled,
        valueNow: s.value,
        valueMin: Number.isFinite(p.api.lo()) ? p.api.lo() : undefined,
        valueMax: Number.isFinite(p.api.hi()) ? p.api.hi() : undefined,
      }),
      on: {
        key: (e, c) => {
          const s = c.api.step();
          const v = c.state.value;
          const big: Record<string, number> = { PageUp: v + s * 10, PageDown: v - s * 10 };
          const next = e.key in big ? big[e.key] : e.key === "Home" ? c.api.lo() : e.key === "End" ? c.api.hi() : stepKey(e.key === "ArrowUp" ? "ArrowRight" : e.key === "ArrowDown" ? "ArrowLeft" : e.key, v, -Infinity, Infinity, s);
          if (next === undefined || !Number.isFinite(next)) return;
          c.api.set(next, { reason: "step", event: e });
          return false;
        },
      },
    }),
    increment: slot({
      pack: "step",
      role: "button",
      focus: "self",
      attrs: (s, p) => ({ label: "+", disabled: s.disabled || s.value >= p.api.hi() }),
      use: (api) => [api.up.button],
    }),
  }),
  agent: { actions: ["set", "increment", "decrement"], args: { set: "number" } },
});

export interface NumberInputProps extends NumberInputOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own number is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it ("Quantity"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * A number stepped up and down (NSH base's `NumberInput`: a quantity to
 * buy, a count to send), the `NumberInputPrimitive` dressed by the pack:
 * its box (`NumberInput.frame`), its figure (`NumberInput.field`) and its
 * buttons (`NumberInput.step`), which repeat while held.
 */
export function NumberInput(props: NumberInputProps): UiChild {
  const inst = NumberInputPrimitive.use(() => props);
  return inst.part("root", {
    class: props.class,
    children: [
      inst.part("decrement", { children: <Text>−</Text> }),
      inst.part("field", { label: props.label, children: <Text>{() => String(inst.state().value)}</Text> }),
      inst.part("increment", { children: <Text>+</Text> }),
    ],
  });
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<NumberInputProps>> = {
  default: { value: 3, min: 1, max: 99, label: "Quantity", onValueChange: change },
  "at min": { value: 1, min: 1, max: 99, label: "Quantity", onValueChange: change },
  disabled: { value: 12, label: "Quantity", disabled: true, onValueChange: change },
};
