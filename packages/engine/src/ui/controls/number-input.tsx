import { Show, Text, View, createChange, createEffect, createRepeat, createSignal, definePrimitive, snap, stepKey, t, untrack, useClock, type ChangeDetails, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import "./number-input.en.strings.ts";

export interface NumberInputOptions {
  /** The number. Given, the game owns it: a step, key, or typed commit reports the next one with `onValueChange`. Left out, the input keeps its own, from `defaultValue`. */
  value?: number | undefined;
  /** Its first number when the input keeps its own (no `value`). Default `min`, else 0. */
  defaultValue?: number | undefined;
  /** The least a step or commit holds it to; none by default. */
  min?: number | undefined;
  /** The most a step or commit holds it to; none by default. */
  max?: number | undefined;
  /** What one step moves it by (PageUp and PageDown move ten); default 1, as is anything not above 0. Typed numbers are not snapped to it. */
  step?: number | undefined;
  /** It cannot be stepped, typed in or focused, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** The player stepped, typed and committed, or jumped to a new number: that number, held within `min` and `max`, and why. */
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
}

/**
 * The number input's primitive (ui-sdk's `numberInputPrimitive`): `Root`
 * (the frame), `Decrement` and `Increment` (repeating stepper buttons), and
 * `Field` (a real editable `<Input inputMode="decimal">` supporting direct
 * typing, Enter/blur commit, and Up/Down/PageUp/PageDown/Home/End stepping).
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
    const draft = createSignal<string | null>(null);
    const step = () => {
      const s = ctx.options().step ?? 1;
      return Number.isFinite(s) && s > 0 ? s : 1;
    };
    const lo = () => ctx.options().min ?? -Infinity;
    const hi = () => ctx.options().max ?? Infinity;
    const set = (v: number, why = {}) => {
      draft.set(null);
      return !ctx.store.peek().disabled && change("value", Math.min(hi(), Math.max(lo(), v)), why);
    };
    const commitDraft = (e?: UiEvent) => {
      const text = draft();
      if (text === null) return;
      const trimmed = text.trim();
      draft.set(null);
      if (trimmed === "") return;
      const parsed = Number(trimmed);
      if (Number.isFinite(parsed)) {
        set(parsed, { reason: "input", event: e });
      }
    };
    const by = (n: number) => (why = {}) => set(ctx.store.peek().value + n * step(), why);
    const increment = by(1);
    const decrement = by(-1);
    const up = createRepeat({ now, run: (why) => increment(why), disabled: () => ctx.store().disabled || ctx.store().value >= hi() });
    const down = createRepeat({ now, run: (why) => decrement(why), disabled: () => ctx.store().disabled || ctx.store().value <= lo() });
    createEffect(() => {
      clock();
      untrack(() => {
        up.tick();
        down.tick();
      });
    });
    return { set, increment, decrement, up, down, step, lo, hi, draft, commitDraft };
  },
  slots: (slot) => ({
    root: slot({ pack: "frame", attrs: (s) => ({ disabled: s.disabled }) }),
    decrement: slot({
      pack: "step",
      role: "button",
      focus: "self",
      class: "focus-visible:inset-ring-regular focus-visible:inset-ring-focus transition duration-instant active:scale-press",
      attrs: (s, p) => ({ label: "−", haptic: "tick", disabled: s.disabled || s.value <= p.api.lo() }),
      use: (api) => [api.down.button],
    }),
    field: slot({
      render: "input",
      role: "spinbutton",
      focus: "self",
      keys: ["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End", "Enter"],
      class: "min-w-control self-center py-1.5 leading-none text-center tabular-nums",
      attrs: (s, p) => ({
        inputMode: "decimal",
        value: p.api.draft() ?? String(s.value),
        disabled: s.disabled,
        valueNow: s.value,
        valueMin: Number.isFinite(p.api.lo()) ? p.api.lo() : undefined,
        valueMax: Number.isFinite(p.api.hi()) ? p.api.hi() : undefined,
      }),
      on: {
        change: (e, c) => {
          if (c.state.disabled) return;
          c.api.draft.set(e.value);
        },
        blur: (e, c) => {
          c.api.commitDraft(e);
        },
        key: (e, c) => {
          if (e.key === "Enter") {
            c.api.commitDraft(e);
            return false;
          }
          const s = c.api.step();
          const v = c.state.value;
          const big: Record<string, number> = { PageUp: v + s * 10, PageDown: v - s * 10 };
          const next =
            e.key in big
              ? big[e.key]
              : e.key === "Home"
                ? c.api.lo()
                : e.key === "End"
                  ? c.api.hi()
                  : stepKey(e.key === "ArrowUp" ? "ArrowRight" : e.key === "ArrowDown" ? "ArrowLeft" : e.key, v, -Infinity, Infinity, s);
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
      class: "focus-visible:inset-ring-regular focus-visible:inset-ring-focus transition duration-instant active:scale-press",
      attrs: (s, p) => ({ label: "+", haptic: "tick", disabled: s.disabled || s.value >= p.api.hi() }),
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
  /** Show compact `Min` / `Half` / `Max` quick-jump buttons for RPG crafting and shop stack selection; each needs its bound (`Half` both), and none show without one. Default false. */
  quick?: boolean | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * Lets the player choose an amount (how many to buy, craft or drop) with minus and plus buttons or by typing it, holding a number between `min` and `max`.
 * A number stepped up and down or typed directly via `<Input inputMode="decimal">`
 * with Enter/blur clamping, repeating stepper buttons, and optional `Min`/`Half`/`Max`
 * quick-jump controls (`quick`).
 *
 * Also known as: stepper, quantity picker, spinner, amount selector, spin box, counter input, plus minus.
 */
export function NumberInput(props: NumberInputProps): UiChild {
  const inst = NumberInputPrimitive.use(() => props);
  const hasMin = () => Number.isFinite(inst.api.lo());
  const hasMax = () => Number.isFinite(inst.api.hi());
  const halfValue = () => {
    const lo = inst.api.lo();
    const hi = inst.api.hi();
    return snap(lo + (hi - lo) / 2, lo, hi, inst.api.step());
  };
  const showQuick = () => props.quick === true && (hasMin() || hasMax());
  const stepper = (rootClass?: string) =>
    inst.part("root", {
      id: props.id,
      class: rootClass ?? props.class,
      children: [
        inst.part("decrement", { children: <Text>−</Text> }),
        inst.part("field", { label: props.label }),
        inst.part("increment", { children: <Text>+</Text> }),
      ],
    });
  return (
    <Show when={showQuick()} fallback={stepper()}>
      <View class={`flex-col gap-xs @Layout.content ${props.class ?? ""}`}>
        {stepper("")}
        <View class="flex-row items-center gap-xs">
          <Show when={hasMin()}>
            <Button
              size="sm"
              variant="ghost-muted"
              class="grow px-sm text-sm"
              disabled={inst.state().disabled || inst.state().value <= inst.api.lo()}
              onPress={(e) => inst.api.set(inst.api.lo(), { reason: "quick", event: e })}
            >
              {t("control.numberInput.min")}
            </Button>
          </Show>
          <Show when={hasMin() && hasMax()}>
            <Button
              size="sm"
              variant="ghost-muted"
              class="grow px-sm text-sm"
              disabled={inst.state().disabled || inst.state().value === halfValue()}
              onPress={(e) => inst.api.set(halfValue(), { reason: "quick", event: e })}
            >
              {t("control.numberInput.half")}
            </Button>
          </Show>
          <Show when={hasMax()}>
            <Button
              size="sm"
              variant="ghost-muted"
              class="grow px-sm text-sm"
              disabled={inst.state().disabled || inst.state().value >= inst.api.hi()}
              onPress={(e) => inst.api.set(inst.api.hi(), { reason: "quick", event: e })}
            >
              {t("control.numberInput.max")}
            </Button>
          </Show>
        </View>
      </View>
    </Show>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<NumberInputProps>> = {
  default: { value: 3, min: 1, max: 99, label: "Quantity", onValueChange: change },
  quick: { value: 12, min: 1, max: 99, quick: true, label: "Craft quantity", onValueChange: change },
  "at min": { value: 1, min: 1, max: 99, label: "Quantity", onValueChange: change },
  disabled: { value: 12, label: "Quantity", disabled: true, onValueChange: change },
};
