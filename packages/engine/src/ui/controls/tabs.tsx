import { Text, createChange, createSpatialNav, createValueGroup, definePrimitive, packClass, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface TabsOptions {
  /** The selected tab's value. Given, the game owns it: a press, or the arrows reaching a tab, reports it with `onValueChange`. Left out, the tabs keep their own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/**
 * The tab list's primitive (ui-sdk's `tabsPrimitive`): `Root` (the list,
 * one stop of Tab at the selected tab), `Item` (one tab, keyed by
 * `value`), `Mark` (the line under the selected tab, given its tab's
 * `value`) and `Panel` (the selected tab's content, given its `value`).
 * The arrows select each tab they reach (WAI-ARIA's automatic activation),
 * by `createValueGroup` with `followFocus` in a one-stop spatial region.
 */
export const TabsPrimitive = definePrimitive({
  name: "Tab",
  options: { value: "string", defaultValue: "string", onValueChange: "callback" },
  state: (o: TabsOptions) => ({ value: o.value ?? o.defaultValue ?? null }),
  sync: (o) => (o.value === undefined ? {} : { value: o.value }),
  api: (ctx) => {
    const change = createChange(ctx);
    return {
      nav: createSpatialNav({ oneStop: true }),
      group: createValueGroup({
        value: () => ctx.store().value,
        setValue: (v, why) => v !== null && change("value", v, why),
        followFocus: () => true,
        states: ["selected"],
      }),
      select: (value: string) => change("value", value, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({ pack: "list", role: "tablist", class: "flex-wrap @Layout.text", use: (api) => [api.nav.region] }),
    item: slot<{ value: string }>({
      role: "tab",
      focus: "roving",
      class: "@Layout.content focus-visible:@Focus.ring relative group/tab min-h-control",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.group.item],
    }),
    mark: slot<{ value: string }>({
      class: "absolute pointer-events-none",
      present: (s, p) => s.value === p.key,
      attrs: () => ({ class: packClass("Tab", "indicator") }),
    }),
    panel: slot<{ value: string }>({ role: "tabpanel", present: (s, p) => s.value === p.key }),
  }),
  agent: { actions: ["select"] },
});

export interface TabsProps extends TabsOptions, HostProps {
  /** A stable id: the probe's `#id`, and with no `value` its own selection is checkpointed. */
  id?: string | undefined;
  /** What screen readers call the list ("Sections"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its `Tab`s; a game shows the selected tab's content beside it, or in `TabsPrimitive.Panel`s. */
  children?: any;
}

/**
 * The tab list around `Tab`s (NSH base's `Tabs`), the `TabsPrimitive`
 * dressed by the pack (`Tab.list`): one stop of Tab, at the selected tab;
 * the arrows move among its tabs and select each one they reach.
 */
export function Tabs(props: TabsProps): UiChild {
  return <TabsPrimitive.Root {...props} />;
}

export interface TabProps extends HostProps {
  /** Its value, unique in its list. */
  value: string;
  disabled?: boolean | undefined;
  /** What a screen reader calls it when its children have no text that says it (an icon). */
  label?: string | undefined;
  description?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  children?: any;
}

/**
 * One tab of a `Tabs` list: the pack dresses it (`Tab.item`) and the mark
 * under the selected one (`Tab.mark`), which slides from the tab it
 * replaces (`Tab.indicator`). A count beside its label is a `Text` of
 * `packClass("Tab", "count")`, lit while selected.
 */
export function Tab(props: TabProps): UiChild {
  return (
    <TabsPrimitive.Item {...props}>
      <TabsPrimitive.Mark value={props.value} />
      {props.children}
    </TabsPrimitive.Item>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<TabsProps>> = {
  default: {
    label: "Sections",
    defaultValue: "heroes",
    children: () => [
      <Tab value="heroes"><Text>Heroes</Text><Text class={packClass("Tab", "count")}>3</Text></Tab>,
      <Tab value="gear"><Text>Gear</Text><Text class={packClass("Tab", "count")}>12</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
      <Tab value="pets" disabled><Text>Pets</Text></Tab>,
    ],
  },
};
