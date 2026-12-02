import { Scroll, Show, Text, createChange, createSpatialNav, createValueGroup, definePrimitive, packClass, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

export type TabsVariant = "underline" | "pills" | "enclosed";
export type TabsOrientation = "horizontal" | "vertical";

export interface TabsOptions {
  /** The selected tab's value. Given, the game owns it: a press, or the arrows reaching a tab, reports it with `onValueChange`. Left out, the tabs keep their own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  /** Visual treatment: `"underline"` (default), `"pills"`, or `"enclosed"`. */
  variant?: TabsVariant | undefined;
  /** Strip direction: `"horizontal"` (default) or `"vertical"`. */
  orientation?: TabsOrientation | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/**
 * The tab list's primitive (ui-sdk's `tabsPrimitive`): `Root` (single-row
 * without `flex-wrap`, supporting horizontal scroll strip or vertical stack,
 * plus `underline` / `pills` / `enclosed` variants), `Item`, `Mark`, and `Panel`.
 */
export const TabsPrimitive = definePrimitive({
  name: "Tab",
  options: { value: "string", defaultValue: "string", variant: "string", orientation: "string", onValueChange: "callback" },
  state: (o: TabsOptions) => ({
    value: o.value ?? o.defaultValue ?? null,
    variant: (o.variant ?? "underline") as TabsVariant,
    orientation: (o.orientation ?? "horizontal") as TabsOrientation,
  }),
  sync: (o) => ({
    variant: (o.variant ?? "underline") as TabsVariant,
    orientation: (o.orientation ?? "horizontal") as TabsOrientation,
    ...(o.value === undefined ? {} : { value: o.value }),
  }),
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
    root: slot({
      pack: "list",
      role: "tablist",
      variant: (s) => (s.variant === "underline" ? undefined : s.variant),
      variants: ["pills", "enclosed"],
      class: (s) =>
        `${s.orientation === "vertical" ? "flex-col items-stretch" : "flex-row flex-nowrap items-stretch"} @Layout.text`,
      attrs: (s) => ({ "data-orientation": s.orientation, "data-variant": s.variant }),
      use: (api) => [api.nav.region],
    }),
    item: slot<{ value: string }>({
      role: "tab",
      focus: "roving",
      variant: (s) => (s.variant === "underline" ? undefined : s.variant),
      variants: ["pills", "enclosed"],
      class: "@Layout.content whitespace-nowrap focus-visible:@Focus.ring relative group/tab min-h-control py-xs transition duration-instant active:scale-press",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.group.item],
    }),
    mark: slot<{ value: string }>({
      class: (s) =>
        s.orientation === "vertical"
          ? "absolute pointer-events-none inset-y-sm start-0 inset-x-auto bottom-auto w-indicator h-auto transition duration-control ease-out"
          : "absolute pointer-events-none transition duration-control ease-out",
      present: (s, p) => s.variant === "underline" && s.value === p.key,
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
  /** Wrap horizontal tabs in a smooth single-row `<Scroll>` strip (default true for horizontal). */
  scrollable?: boolean | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its `Tab`s; a game shows the selected tab's content beside it, or in `TabsPrimitive.Panel`s. */
  children?: any;
}

/**
 * The tab list around `Tab`s (`Tabs`): single-row scrollable strip on horizontal
 * (never wraps into broken 2-row floating underlines!), plus `pills`, `enclosed`,
 * and `vertical` support.
 */
export function Tabs(props: TabsProps): UiChild {
  const isScrollable = () => (props.orientation ?? "horizontal") === "horizontal" && props.scrollable !== false;
  // The strip is content-tall (`grow-0`), not a viewport that grows into a
  // column's free height: its document stretches the tray to its height.
  return (
    <Show
      when={isScrollable()}
      fallback={<TabsPrimitive.Root {...props} />}
    >
      <Scroll scrollbar={false} class={`grow-0 max-w-full mask-scroll-x ${props.class ?? ""}`} contentClass="flex-row items-stretch py-xxs">
        <TabsPrimitive.Root {...props} class="w-fit min-w-full" />
      </Scroll>
    </Show>
  );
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
 * One tab of a `Tabs` list: the pack dresses it (`Tab.item` / `Tab.item.pills` /
 * `Tab.item.enclosed`) and the sliding mark (`Tab.mark`, `Tab.indicator`) under
 * the selected tab when `variant="underline"`.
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
  pills: {
    label: "Sections",
    variant: "pills",
    defaultValue: "heroes",
    children: () => [
      <Tab value="heroes"><Text>Heroes</Text></Tab>,
      <Tab value="gear"><Text>Gear</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
    ],
  },
  enclosed: {
    label: "Sections",
    variant: "enclosed",
    defaultValue: "gear",
    children: () => [
      <Tab value="heroes"><Text>Heroes</Text></Tab>,
      <Tab value="gear"><Text>Gear</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
    ],
  },
};
