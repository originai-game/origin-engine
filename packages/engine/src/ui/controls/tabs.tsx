import { Scroll, Show, Text, View, createChange, createSpatialNav, createValueGroup, definePrimitive, packClass, t, type ChangeDetails, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import "./tabs.en.strings.ts";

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
    const items: Array<{ value: string; disabled: () => boolean }> = [];
    const register = (value: string, disabled: () => boolean) => {
      const entry = { value, disabled };
      items.push(entry);
      return () => {
        const idx = items.indexOf(entry);
        if (idx >= 0) items.splice(idx, 1);
      };
    };
    const step = (delta: number, event?: UiEvent) => {
      const enabled = items.filter((item) => !item.disabled());
      if (enabled.length === 0) return false;
      const current = ctx.store.peek().value;
      const idx = enabled.findIndex((item) => item.value === current);
      const next = enabled[((idx < 0 ? 0 : idx) + delta + enabled.length) % enabled.length];
      if (!next || next.value === current) return false;
      return change("value", next.value, { reason: "tab-cycle", event });
    };
    return {
      nav: createSpatialNav({ oneStop: true }),
      group: createValueGroup({
        value: () => ctx.store().value,
        setValue: (v, why) => v !== null && change("value", v, why),
        followFocus: () => true,
        states: ["selected"],
      }),
      register,
      step,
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
      on: {
        action: {
          tabPrev: (e, c) => {
            if (c.api.step(-1, e)) return false;
          },
          tabNext: (e, c) => {
            if (c.api.step(1, e)) return false;
          },
        },
      },
    }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "tab",
      focus: "roving",
      variant: (s) => (s.variant === "underline" ? undefined : s.variant),
      variants: ["pills", "enclosed"],
      class: "@Layout.content whitespace-nowrap focus-visible:@Focus.ring relative group/tab min-h-control py-xs transition duration-instant active:scale-press",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.group.item],
      bind: (_node, part) => part.api.register(part.key, () => Boolean(part.props.disabled)),
    }),
    mark: slot<{ value: string }>({
      class: (s) =>
        s.orientation === "vertical"
          ? "absolute pointer-events-none inset-y-sm start-0 inset-x-auto bottom-auto w-indicator h-auto transition duration-control ease-out"
          : "absolute pointer-events-none transition duration-control ease-out",
      present: (s, p) => s.variant === "underline" && s.value === p.key,
      attrs: () => ({ class: packClass("Tab", "indicator") }),
    }),
    panel: slot<{ value: string }>({
      role: "tabpanel",
      present: (s, p) => s.value === p.key,
      on: {
        action: {
          tabPrev: (e, c) => {
            if (c.api.step(-1, e)) return false;
          },
          tabNext: (e, c) => {
            if (c.api.step(1, e)) return false;
          },
        },
      },
    }),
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
  /** Show flanking `LB` / `RB` (`tabPrev` / `tabNext`) bumper caps on horizontal strips. */
  bumpers?: boolean | undefined;
  /** Optional tab panel content rendered inside the outer `Tabs` wrapper so `LB`/`RB` (`tabPrev`/`tabNext`) bumper switching works even when focus is inside a panel. */
  panels?: UiChild | (() => UiChild) | undefined;
  /** Optional classes applied to the tablist strip when `panels` is provided. */
  listClass?: string | undefined;
  /** Optional classes applied to the `panels` container. */
  panelsClass?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its `Tab`s; a game shows the selected tab's content beside it, in `panels`, or in `TabsPrimitive.Panel`s. */
  children?: any;
}

/**
 * The tab list around `Tab`s (`Tabs`): single-row scrollable strip on horizontal
 * (never wraps into broken 2-row floating underlines!), native `tabPrev`/`tabNext`
 * shoulder-bumper cycling across both the tablist and optional `panels`, optional
 * bumper keycaps, plus `pills`, `enclosed`, and `vertical` support.
 */
export function Tabs(props: TabsProps): UiChild {
  const isScrollable = () => (props.orientation ?? "horizontal") === "horizontal" && props.scrollable !== false;
  const showBumpers = () => props.bumpers === true && (props.orientation ?? "horizontal") === "horizontal";
  const hasPanels = () => props.panels !== undefined;
  let apiRef: { step: (delta: number, event?: UiEvent) => boolean } | undefined;
  const controller = {
    connect(api: { step: (delta: number, event?: UiEvent) => boolean } | undefined) {
      apiRef = api;
    },
  };
  const tabActions = (): Record<string, (e: UiEvent) => boolean | void> => ({
    tabPrev: (e) => (apiRef?.step(-1, e) ? false : undefined),
    tabNext: (e) => (apiRef?.step(1, e) ? false : undefined),
    ...props.onAction,
  });
  const strip = (stripClass?: string) => (
    <Show
      when={isScrollable()}
      fallback={<TabsPrimitive.Root {...props} controller={controller} class={stripClass} />}
    >
      <Scroll
        scrollbar={false}
        onAction={hasPanels() || showBumpers() ? undefined : tabActions()}
        class={`grow-0 max-w-full mask-scroll-x ${stripClass ?? ""}`}
        contentClass="flex-row items-stretch py-xxs"
      >
        <TabsPrimitive.Root {...props} controller={controller} class="w-fit min-w-full" />
      </Scroll>
    </Show>
  );
  const header = (headerClass?: string) => (
    <Show when={showBumpers()} fallback={strip(headerClass)}>
      <View
        onAction={hasPanels() ? undefined : tabActions()}
        class={`flex-row items-center gap-xs max-w-full ${headerClass ?? ""}`}
      >
        <View
          role="button"
          label={t("control.tabs.previous")}
          class="@Layout.content rounded-control px-xs py-xxs hover:bg-hover active:scale-press transition duration-instant"
          onPress={(e) => { apiRef?.step(-1, e); }}
        >
          <InputGlyph action="tabPrev" size="sm" />
        </View>
        {strip("grow min-w-0")}
        <View
          role="button"
          label={t("control.tabs.next")}
          class="@Layout.content rounded-control px-xs py-xxs hover:bg-hover active:scale-press transition duration-instant"
          onPress={(e) => { apiRef?.step(1, e); }}
        >
          <InputGlyph action="tabNext" size="sm" />
        </View>
      </View>
    </Show>
  );
  // The strip is content-tall (`grow-0`), not a viewport that grows into a
  // column's free height: its document stretches the tray to its height.
  // When `panels` is provided, wrap BOTH the tablist and panels in one
  // container carrying `onAction={{ tabPrev, tabNext }}` so LB/RB switching
  // works even while focus is inside the active panel.
  return (
    <Show when={hasPanels()} fallback={header(props.class)}>
      <View
        onAction={tabActions()}
        class={`${(props.orientation ?? "horizontal") === "vertical" ? "flex-row" : "flex-col"} gap-sm max-w-full ${props.class ?? ""}`}
      >
        {header(props.listClass)}
        <View role="tabpanel" class={`min-w-0 grow ${props.panelsClass ?? ""}`}>
          {typeof props.panels === "function" ? props.panels() : props.panels}
        </View>
      </View>
    </Show>
  );
}

export interface TabProps extends HostProps {
  /** Its value, unique in its list. */
  value: string;
  disabled?: boolean | undefined;
  /** Optional count or short badge pill shown inside the tab (`Tab.count`). */
  badge?: string | number | undefined;
  /** Unread/new notification indicator dot. */
  dot?: boolean | undefined;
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
      <Show when={props.badge !== undefined && props.badge !== ""}>
        <Text class={packClass("Tab", "count")}>{String(props.badge)}</Text>
      </Show>
      <Show when={props.dot}>
        <View class="size-dot rounded-capsule bg-danger shrink-0" />
      </Show>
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
      <Tab value="heroes" badge={3}><Text>Heroes</Text></Tab>,
      <Tab value="gear" badge={12} dot><Text>Gear</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
      <Tab value="pets" disabled><Text>Pets</Text></Tab>,
    ],
  },
  bumpers: {
    label: "Sections",
    bumpers: true,
    defaultValue: "gear",
    children: () => [
      <Tab value="heroes" badge={3}><Text>Heroes</Text></Tab>,
      <Tab value="gear" dot><Text>Gear</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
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
