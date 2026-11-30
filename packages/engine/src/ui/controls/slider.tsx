import { createChange, createDetails, createRange, definePrimitive, type ChangeDetails, type ChangeOptions, type ChangeReason, type UiChild } from "@origingame/engine/ui";

export interface SliderOptions {
  /** The value, from `min` to `max`. Given, the game owns it: a press, a drag or a key reports the next one with `onValueChange`. Left out, the slider keeps its own, from `defaultValue`. */
  value?: number | undefined;
  defaultValue?: number | undefined;
  /** The range; default 0 to 100. */
  min?: number | undefined;
  max?: number | undefined;
  /** What the value snaps to, and what one arrow key moves it by; default 1. */
  step?: number | undefined;
  disabled?: boolean | undefined;
  /** The value it asks for, snapped to the step, as often as it changes during a drag. */
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
  /** The change ended (the pointer lifted, a key's step done): the value it ended at, once. */
  onValueCommit?: ((value: number, details: ChangeDetails) => void) | undefined;
}

const finite = (v: number | undefined, or: number) => (v !== undefined && Number.isFinite(v) ? v : or);

/**
 * The slider's primitive (ui-sdk's `sliderPrimitive`): `Root` (role
 * slider, the press and drag target: a press or drag sets the value from
 * the pointer along the track, the arrows step it, Page Up and Down by a
 * tenth, Home and End to the ends, the d-pad too), `Track`, `Range` (the
 * filled part) and `Thumb`, built on `createRange`.
 */
export const SliderPrimitive = definePrimitive({
  name: "Slider",
  options: { value: "number", defaultValue: "number", min: "number", max: "number", step: "number", onValueChange: "callback", onValueCommit: "callback" },
  state: (o: SliderOptions) => ({ value: finite(o.value ?? o.defaultValue, finite(o.min, 0)), disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: finite(o.value, finite(o.min, 0)) }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const min = () => finite(ctx.options().min, 0);
    const max = () => finite(ctx.options().max, 100);
    const step = () => {
      const s = ctx.options().step ?? 1;
      return Number.isFinite(s) && s > 0 ? s : 1;
    };
    return createRange({
      value: () => ctx.store().value,
      min,
      max,
      step,
      disabled: () => ctx.store().disabled,
      setValue: (v, why) => change("value", v, why),
      onCommit: (v, why) => ctx.options().onValueCommit?.(v, createDetails((why.reason ?? "step") as ChangeReason, why as ChangeOptions)),
    });
  },
  slots: (slot) => ({
    root: slot({ class: "group/slider flex-row items-center min-h-control rounded-control", use: (api) => [api.track] }),
    track: slot({ attrs: (s) => ({ disabled: s.disabled }) }),
    range: slot({ attrs: (_s, p) => ({ style: { width: `${p.api.share() * 100}%` } }) }),
    thumb: slot({ attrs: (s, p) => ({ disabled: s.disabled, style: { left: `${p.api.share() * 100}%` } }) }),
  }),
  agent: { actions: ["set", "increment", "decrement"], args: { set: "number" } },
});

export interface SliderProps extends SliderOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own value is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it ("Music volume"). */
  label?: string | undefined;
  /** The value as words for screen readers ("80%"). */
  valueText?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * A value picked along a track (NSH base's `Slider`: a volume, a
 * sensitivity), the `SliderPrimitive` dressed by the pack: its track
 * (`Slider.track`), the filled range (`Slider.range`) and the thumb
 * (`Slider.thumb`).
 */
export function Slider(props: SliderProps): UiChild {
  return (
    <SliderPrimitive.Root {...props}>
      <SliderPrimitive.Track>
        <SliderPrimitive.Range />
        <SliderPrimitive.Thumb />
      </SliderPrimitive.Track>
    </SliderPrimitive.Root>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SliderProps>> = {
  // At a settings row's width: a slider has no width of its own (every fixture takes the default's class).
  default: { value: 70, label: "Music volume", onValueChange: change, class: "w-6xl" },
  empty: { value: 0, label: "Shake", onValueChange: change },
  full: { value: 100, label: "Brightness", onValueChange: change },
  disabled: { value: 40, label: "Voice volume", disabled: true, onValueChange: change },
};
