import { Text, createChange, createSpatialNav, createToggle, definePrimitive, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

/**
 * A row of toggles' primitive: `Root` (role toolbar), one stop of Tab at
 * the item the focus last left, the arrows moving among its items without
 * pressing them (`createSpatialNav`, one stop).
 */
export const ToggleGroupPrimitive = definePrimitive({
  name: "ToggleGroup",
  state: () => ({}),
  api: () => createSpatialNav({ oneStop: true }),
  slots: (slot) => ({
    root: slot({ pack: "frame", role: "toolbar", class: "flex-wrap @Layout.text", use: (api) => [api.region] }),
  }),
});

export interface ToggleGroupProps extends HostProps {
  /** What screen readers call the group ("View"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  children?: any;
}

/**
 * A row of `Toggle`s (NSH base's `ToggleGroup`); one pressed at a time is
 * a `SegmentedControl`. One stop of Tab, at its first pressed toggle; the
 * arrows move among its toggles without pressing them (WAI-ARIA's
 * toolbar). The pack draws its well (`ToggleGroup.frame`).
 */
export function ToggleGroup(props: ToggleGroupProps): UiChild {
  return <ToggleGroupPrimitive.Root {...props} />;
}

export interface ToggleOptions {
  /** On or off. Given, the game owns it: a press reports the next value with `onPressedChange`. Left out, the toggle keeps its own, from `defaultPressed`. */
  pressed?: boolean | undefined;
  defaultPressed?: boolean | undefined;
  disabled?: boolean | undefined;
  onPressedChange?: ((pressed: boolean, details: ChangeDetails) => void) | undefined;
}

/** The toggle button's primitive (ui-sdk's `togglePrimitive`): one part, `Root` (role button, `pressed`), built on `createToggle`. */
export const TogglePrimitive = definePrimitive({
  name: "Toggle",
  options: { pressed: "boolean", defaultPressed: "boolean", onPressedChange: "callback" },
  state: (o: ToggleOptions) => ({ pressed: o.pressed ?? o.defaultPressed ?? false, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.pressed === undefined ? {} : { pressed: o.pressed }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    return createToggle({
      as: "pressed",
      checked: () => ctx.store().pressed,
      setChecked: (v, why) => change("pressed", v, why),
      disabled: () => ctx.store().disabled,
    });
  },
  slots: (slot) => ({
    root: slot({
      pack: "item",
      role: "button",
      focus: "self",
      class: "@Layout.pane min-w-0 py-xs focus-visible:@Focus.ring min-h-control",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.control],
    }),
  }),
  agent: { actions: ["setChecked", "toggle"], args: { setChecked: "boolean" } },
});

export interface ToggleProps extends ToggleOptions, Omit<HostProps, keyof ToggleOptions> {
  /** A stable id: the probe's `#id`, and with no `pressed` its own value is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it when its children have no text that says it (an icon). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  children?: any;
}

/**
 * A button that is on or off, alone or in a `ToggleGroup`: a steel plate
 * that lights gold while on (`Toggle.item`, `aria-pressed:`), and sinks
 * when pressed.
 */
export function Toggle(props: ToggleProps): UiChild {
  return <TogglePrimitive.Root {...props} />;
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<ToggleGroupProps>> = {
  filters: {
    label: "Show on map",
    children: () => [
      <Toggle class="@Layout.action.intrinsic" pressed onPressedChange={change}><Text>Quests</Text></Toggle>,
      <Toggle class="@Layout.action.intrinsic" pressed onPressedChange={change}><Text>Shops</Text></Toggle>,
      <Toggle class="@Layout.action.intrinsic" onPressedChange={change}><Text>Loot</Text></Toggle>,
      <Toggle class="@Layout.action.intrinsic" disabled onPressedChange={change}><Text>Boss</Text></Toggle>,
    ],
  },
  single: { label: "Auto-battle", children: () => <Toggle class="@Layout.action.intrinsic" pressed onPressedChange={change}><Text>Auto x2</Text></Toggle> },
};
