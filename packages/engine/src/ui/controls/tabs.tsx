import { Scroll, Show, Text, View, createChange, createSpatialNav, createValueGroup, definePrimitive, packClass, t, type ChangeDetails, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import "./tabs.en.strings.ts";

export type TabsVariant = "bar" | "underline" | "pills";
export type TabsOrientation = "horizontal" | "vertical";

export interface TabsOptions {
  /** The selected tab's value. Given, the game owns it: a press, or the arrows reaching a tab, reports it with `onValueChange`. Left out, the tabs keep their own, from `defaultValue`. */
  value?: string | undefined;
  /** The tab selected first when the tabs keep their own (no `value`). Default none selected. */
  defaultValue?: string | undefined;
  /** `"bar"` (the default: a game tab bar, a lit plate behind the selected tab), `"underline"` (a lighter row inside a panel, a bar under the selected tab) or `"pills"` (filter chips). */
  variant?: TabsVariant | undefined;
  /** Strip direction: `"horizontal"` (default) or `"vertical"`. */
  orientation?: TabsOrientation | undefined;
  /** The player selected a tab (a press, the arrows reaching it, or `tabPrev` / `tabNext`, which skip disabled tabs and wrap): its value, and why. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/**
 * The tab list's primitive (ui-sdk's `tabsPrimitive`): `Root` (one row,
 * or a vertical stack; `bar`, `underline` or `pills`), `Item`, `Mark` (the
 * lit plate or bar behind the selected item, sliding between tabs) and
 * `Panel`.
 */
export const TabsPrimitive = definePrimitive({
  name: "Tab",
  options: { value: "string", defaultValue: "string", variant: "string", orientation: "string", onValueChange: "callback" },
  state: (o: TabsOptions) => ({
    value: o.value ?? o.defaultValue ?? null,
    variant: (o.variant ?? "bar") as TabsVariant,
    orientation: (o.orientation ?? "horizontal") as TabsOrientation,
  }),
  sync: (o) => ({
    variant: (o.variant ?? "bar") as TabsVariant,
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
      variant: (s) => (s.variant === "bar" ? undefined : s.variant),
      variants: ["underline", "pills"],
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
      variant: (s) => (s.variant === "bar" ? undefined : s.variant),
      variants: ["underline", "pills"],
      class: "@Layout.content whitespace-nowrap focus-visible:@Focus.ring relative group/tab py-xs active:scale-press",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.group.item],
      bind: (_node, part) => part.api.register(part.key, () => Boolean(part.props.disabled)),
    }),
    mark: slot<{ value: string }>({
      class: `absolute pointer-events-none ${packClass("Tab", "indicator")}`,
      variant: (s) => (s.orientation === "vertical" ? "vertical" : s.variant === "underline" ? "underline" : undefined),
      variants: ["underline", "vertical"],
      present: (s, p) => s.variant !== "pills" && s.value === p.key,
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
  /** Wrap horizontal tabs in a smooth single-row `<Scroll>` strip (default true; vertical tabs never scroll). */
  scrollable?: boolean | undefined;
  /** The shoulder-button caps (`tabPrev` / `tabNext`: Q / E, LB / RB) at each end of a horizontal strip; default on for the `bar` variant. */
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
 * Lets the player switch between sections of a screen (inventory, quests, settings), holding the selected tab's value; Q / E or the shoulder buttons step through them.
 * A game tab bar around `Tab`s: big display words on a plate, the lit
 * plate gliding behind the selected tab, and the shoulder-button caps
 * (Q / E, LB / RB) at each end, which `tabPrev` / `tabNext` answer across
 * the bar and its `panels`. One row that scrolls when it overflows; also
 * `underline` (a lighter row inside a panel), `pills` (filter chips) and
 * `vertical`.
 *
 * Also known as: tab bar, tab strip, section tabs, category tabs, filter chips, navigation tabs, bumper tabs.
 */
export function Tabs(props: TabsProps): UiChild {
  const isScrollable = () => (props.orientation ?? "horizontal") === "horizontal" && props.scrollable !== false;
  const showBumpers = () => (props.bumpers ?? (props.variant ?? "bar") === "bar") && (props.orientation ?? "horizontal") === "horizontal";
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
        class={`flex-row items-center gap-sm max-w-full ${headerClass ?? ""}`}
      >
        <View role="button" tabIndex={-1} label={t("control.tabs.previous")} class={packClass("Tab", "bumper")} onPress={(e) => { apiRef?.step(-1, e); }}>
          <InputGlyph action="tabPrev" size="lg" />
        </View>
        {strip("grow min-w-0")}
        <View role="button" tabIndex={-1} label={t("control.tabs.next")} class={packClass("Tab", "bumper")} onPress={(e) => { apiRef?.step(1, e); }}>
          <InputGlyph action="tabNext" size="lg" />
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
  /** It cannot be selected: it refuses presses, and `tabPrev` / `tabNext` skip it. Default false. */
  disabled?: boolean | undefined;
  /** Optional count shown as a superscript after the tab's words (`Tab.count`); empty: none, while 0 shows. */
  badge?: string | number | undefined;
  /** Something new behind it: a small mark after its words (`Tab.dot`). Default false. */
  dot?: boolean | undefined;
  /** What a screen reader calls it when its children have no text that says it (an icon). */
  label?: string | undefined;
  /** What the tab holds, read by a screen reader after its name. */
  description?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its words (and any icon), before its badge and dot. */
  children?: any;
}

/**
 * One section the player can switch to in a `Tabs` bar, given its value and words, with an optional count and a dot for something new.
 * One tab of a `Tabs` bar: the pack dresses it (`Tab.item`, `.underline`,
 * `.pills`), the lit mark behind it while selected (`Tab.mark`, sliding by
 * `Tab.indicator`, with its diamond, `Tab.gem`), its count (`Tab.count`) and its new-things dot (`Tab.dot`).
 *
 * Also known as: tab button, tab item, section tab, category tab, filter chip.
 */
export function Tab(props: TabProps): UiChild {
  return (
    <TabsPrimitive.Item {...props}>
      <TabsPrimitive.Mark value={props.value}>
        <View class={packClass("Tab", "gem")} />
      </TabsPrimitive.Mark>
      <View class="relative flex-row items-center gap-2">{props.children}</View>
      <Show when={props.badge !== undefined && props.badge !== ""}>
        <Text class={packClass("Tab", "count")}>{String(props.badge)}</Text>
      </Show>
      <Show when={props.dot}>
        <View class={packClass("Tab", "dot")} />
      </Show>
    </TabsPrimitive.Item>
  );
}

/** The gallery mounts it inside a panel, where a game puts it: a window's strip. */
export const ground = "panel";

export const fixtures: Record<string, Partial<TabsProps>> = {
  bar: {
    label: "Inventory",
    defaultValue: "gear",
    children: () => [
      <Tab value="heroes" badge={3}><Text>Heroes</Text></Tab>,
      <Tab value="gear" badge={12} dot><Text>Gear</Text></Tab>,
      <Tab value="skills"><Text>Skills</Text></Tab>,
      <Tab value="crafting" dot><Text>Crafting</Text></Tab>,
      <Tab value="pets" disabled><Text>Pets</Text></Tab>,
    ],
  },
  underline: {
    label: "Quest log",
    variant: "underline",
    defaultValue: "active",
    children: () => [
      <Tab value="active" badge={4}><Text>Active</Text></Tab>,
      <Tab value="side"><Text>Side quests</Text></Tab>,
      <Tab value="done"><Text>Completed</Text></Tab>,
    ],
  },
  pills: {
    label: "Rarity",
    variant: "pills",
    defaultValue: "epic",
    children: () => [
      <Tab value="all"><Text>All</Text></Tab>,
      <Tab value="rare"><Text>Rare</Text></Tab>,
      <Tab value="epic" badge={2}><Text>Epic</Text></Tab>,
      <Tab value="legendary"><Text>Legendary</Text></Tab>,
    ],
  },
  vertical: {
    label: "Settings",
    variant: "underline",
    orientation: "vertical",
    defaultValue: "audio",
    children: () => [
      <Tab value="video"><Text>Video</Text></Tab>,
      <Tab value="audio"><Text>Audio</Text></Tab>,
      <Tab value="controls"><Text>Controls</Text></Tab>,
    ],
  },
};
