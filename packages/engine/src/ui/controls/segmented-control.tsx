import { For, Text, createChange, createSpatialNav, createValueGroup, definePrimitive, type ChangeDetails, type UiChild } from "@origingame/engine/ui";

export interface SegmentedOption {
  value: string;
  label: string;
  disabled?: boolean | undefined;
}

export interface SegmentedControlOptions {
  /** The chosen segment's value. Given, the game owns it: a press, or the arrows reaching a segment, reports it with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  disabled?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/**
 * The segmented control's primitive (ui-sdk's `segmentedControlPrimitive`):
 * `Root` (role radiogroup, one stop of Tab at the chosen segment, a well
 * the segments sit in) and `Item` (one segment, keyed by `value`, role
 * radio). The arrows and the d-pad choose each segment they reach
 * (`createValueGroup` with `followFocus`): a view switch (Day, Week, All
 * time), a difficulty row, a map filter.
 */
export const SegmentedControlPrimitive = definePrimitive({
  name: "SegmentedControl",
  options: { value: "string", defaultValue: "string", disabled: "boolean", onValueChange: "callback" },
  state: (o: SegmentedControlOptions) => ({ value: o.value ?? o.defaultValue ?? null, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    return {
      nav: createSpatialNav({ oneStop: true }),
      group: createValueGroup({
        value: () => ctx.store().value,
        setValue: (v, why) => !ctx.store.peek().disabled && v !== null && change("value", v, why),
        followFocus: () => true,
        states: ["checked"],
      }),
      select: (value: string) => change("value", value, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({
      role: "radiogroup",
      class: "flex-row items-stretch gap-0.5 p-0.5 rounded-field bg-layer-2 inset-ring-hairline inset-ring-border",
      attrs: (s) => ({ disabled: s.disabled }),
      use: (api) => [api.nav.region],
    }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "radio",
      focus: "roving",
      class:
        "grow basis-0 flex-row items-center justify-center gap-2 min-h-11 min-w-11 px-3 rounded-control text-sm font-semibold text-fg-muted transition duration-instant hover:bg-hover hover:text-fg active:bg-pressed checked:bg-layer-4 checked:text-fg checked:shadow-raise disabled:text-fg-subtle",
      attrs: (s, p) => ({ haptic: "tick", disabled: s.disabled || p.props.disabled }),
      use: (api) => [api.group.item],
    }),
  }),
  agent: { actions: ["select"], closed: true },
});

export interface SegmentedControlProps extends SegmentedControlOptions {
  options: readonly SegmentedOption[];
  /** A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. */
  id?: string | undefined;
  /** What screen readers call it ("Range"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * One of a few options, side by side in a well (ui-sdk's
 * `SegmentedControl`, rune-kit's segmented control), the
 * `SegmentedControlPrimitive` dressed by the pack (`SegmentedControl.root`,
 * `SegmentedControl.item`, `checked:` on the chosen one).
 */
export function SegmentedControl(props: SegmentedControlProps): UiChild {
  return (
    <SegmentedControlPrimitive.Root value={props.value} defaultValue={props.defaultValue} disabled={props.disabled} onValueChange={props.onValueChange} id={props.id} label={props.label} class={props.class}>
      <For each={props.options} key={(o) => o.value}>
        {(o) => (
          <SegmentedControlPrimitive.Item value={o().value} disabled={o().disabled} label={o().label}>
            <Text class="truncate">{o().label}</Text>
          </SegmentedControlPrimitive.Item>
        )}
      </For>
    </SegmentedControlPrimitive.Root>
  );
}

const RANGE = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "all", label: "All time" },
];

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SegmentedControlProps>> = {
  default: { label: "Range", options: RANGE, defaultValue: "week" },
  disabled: { label: "Range", options: RANGE, defaultValue: "day", disabled: true },
};
