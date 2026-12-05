import { For, Text, createChange, createSpatialNav, createValueGroup, definePrimitive, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface SegmentedOption {
  /** Its value, which `value` and `onValueChange` name; unique among the options. */
  value: string;
  /** Its words on the segment, also what screen readers call it (Week). */
  label: string;
  /** This segment cannot be chosen. Default false. */
  disabled?: boolean | undefined;
}

export interface SegmentedControlOptions {
  /** The chosen segment's value. Given, the game owns it: a press, or the arrows reaching a segment, reports it with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: string | undefined;
  /** Its first choice when it keeps its own (no `value`). Default none chosen. */
  defaultValue?: string | undefined;
  /** No segment can be chosen, and the whole control dims. Default false. */
  disabled?: boolean | undefined;
  /** The player chose a segment: its value, and why (a press, or the arrows reaching it). */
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
      pack: "ToggleGroup.frame",
      role: "radiogroup",
      // Wrap within this control's available width, independently of the device.
      class: "flex-wrap @Layout.text disabled:opacity-50",
      attrs: (s) => ({ disabled: s.disabled }),
      use: (api) => [api.nav.region],
    }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({
      pack: "Toggle.item",
      role: "radio",
      focus: "roving",
      class: "@Layout.pane min-w-0 py-xs focus-visible:@Focus.ring min-h-control transition duration-instant active:scale-press",
      attrs: (s, p) => ({ haptic: "tick", disabled: s.disabled || p.props.disabled }),
      use: (api) => [api.group.item],
    }),
  }),
  agent: { actions: ["select"], closed: true },
});

export interface SegmentedControlProps extends SegmentedControlOptions, HostProps {
  /** The segments, in order from the start edge. */
  options: readonly SegmentedOption[];
  /** A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. */
  id?: string | undefined;
  /** What screen readers call it ("Range"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * Lets the player choose one of a few options shown side by side (Day, Week, All time; a difficulty), holding the chosen option's value.
 * One of a few options, side by side in a well (ui-sdk's
 * `SegmentedControl`, rune-kit's segmented control), the
 * `SegmentedControlPrimitive` dressed by the pack as a toggle group
 * (`ToggleGroup.frame`, `Toggle.item`, `checked:` on the chosen one).
 *
 * Also known as: segmented buttons, button group, radio buttons, toggle buttons, view switcher, pill tabs.
 */
export function SegmentedControl(props: SegmentedControlProps): UiChild {
  return (
    <SegmentedControlPrimitive.Root {...props}>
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
