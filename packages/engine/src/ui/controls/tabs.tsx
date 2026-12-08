import { Scroll, Show, Text, View, createChange, createSpatialNav, createValueGroup, definePrimitive, t, type ChangeDetails, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import "./tabs.en.strings.ts";

export type TabsVariant = "bar" | "underline" | "pills";
export type TabsOrientation = "horizontal" | "vertical";

export interface TabsOptions {
  /** Current controlled value. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  /** Visual variant of the control. */
  variant?: TabsVariant | undefined;
  orientation?: TabsOrientation | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

const TabsPrimitive = definePrimitive({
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
      role: "tablist",
      class: (s) =>
        `${s.orientation === "vertical" ? "flex-col items-stretch gap-1" : "flex-row flex-nowrap items-stretch gap-1"} ${s.variant === "underline" ? "border-b border-white/10" : ""} min-w-0 shrink`,
      attrs: (s) => ({ "data-orientation": s.orientation, "data-variant": s.variant }),
      use: (api) => [api.nav.region],
      on: {
        action: {
          tabPrev: (e, c) => { if (c.api.step(-1, e)) return false; },
          tabNext: (e, c) => { if (c.api.step(1, e)) return false; },
        },
      },
    }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "tab",
      focus: "roving",
      class: (s) =>
        `flex-none whitespace-nowrap relative group/tab flex-row items-center gap-2 px-3.5 py-2 text-sm font-medium tracking-wide transition duration-100 disabled:opacity-35 focus-visible:outline-2 focus-visible:outline-white/75 ${
          s.variant === "pills"
            ? "rounded-full text-zinc-400 hover:text-zinc-100 hover:bg-white/5 selected:bg-white/15 selected:text-zinc-50 selected:border selected:border-white/25 selected:surface-rim"
            : s.variant === "bar"
              ? "rounded-md text-zinc-400 hover:text-zinc-100 hover:bg-white/5 selected:bg-white/12 selected:text-zinc-50 selected:surface-rim"
              : "text-zinc-400 hover:text-zinc-100 selected:text-zinc-50"
        }`,
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.group.item],
      bind: (_node, part) => part.api.register(part.key, () => Boolean(part.props.disabled)),
    }),
    mark: slot<{ value: string }>({
      class: (s) =>
        s.orientation === "vertical"
          ? "absolute inset-y-1 start-0 w-0.5 rounded-full bg-white/90 pointer-events-none glide-tabs transition-layout duration-150 ease-out"
          : "absolute inset-x-2 bottom-0 h-0.5 rounded-full bg-white/90 pointer-events-none glide-tabs transition-layout duration-150 ease-out",
      present: (s, p) => s.variant !== "pills" && s.value === p.key,
    }),
    panel: slot<{ value: string }>({
      role: "tabpanel",
      present: (s, p) => s.value === p.key,
      on: {
        action: {
          tabPrev: (e, c) => { if (c.api.step(-1, e)) return false; },
          tabNext: (e, c) => { if (c.api.step(1, e)) return false; },
        },
      },
    }),
  }),
  agent: { actions: ["select"] },
});

export interface TabsProps extends TabsOptions, HostProps {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Allows horizontal scrolling when tabs exceed available width. */
  scrollable?: boolean | undefined;
  /** Enables gamepad LB/RB tab switching hints. */
  bumpers?: boolean | undefined;
  /** Tab panel content mapped by tab value. */
  panels?: UiChild | (() => UiChild) | undefined;
  /** Additional Tailwind classes for the tab strip container. */
  listClass?: string | undefined;
  /** Additional Tailwind classes for the tab panels container. */
  panelsClass?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Accessible tab strip and optional panels with roving keyboard and bumper navigation. */
export function Tabs(props: TabsProps): UiChild {
  const isScrollable = () => (props.orientation ?? "horizontal") === "horizontal" && props.scrollable !== false;
  const showBumpers = () => (props.bumpers ?? false) && (props.orientation ?? "horizontal") === "horizontal";
  // Check descriptor presence without prematurely invoking JSX getter functions.
  const hasPanels = () => Object.prototype.hasOwnProperty.call(props, "panels") && (typeof props.panels === "function" || props.panels !== undefined);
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
        class={`grow-0 max-w-full ${stripClass ?? ""}`}
        contentClass="flex-row items-stretch"
      >
        <TabsPrimitive.Root {...props} controller={controller} class="w-fit min-w-full" />
      </Scroll>
    </Show>
  );
  const header = (headerClass?: string) => (
    <Show when={showBumpers()} fallback={strip(headerClass)}>
      <View
        onAction={hasPanels() ? undefined : tabActions()}
        class={`flex-row items-center gap-2 max-w-full ${headerClass ?? ""}`}
      >
        <View role="button" tabIndex={-1} label={t("control.tabs.previous")} class="p-1 opacity-75 hover:opacity-100" onPress={(e) => { apiRef?.step(-1, e); }}>
          <InputGlyph action="tabPrev" size="sm" />
        </View>
        {strip("grow min-w-0")}
        <View role="button" tabIndex={-1} label={t("control.tabs.next")} class="p-1 opacity-75 hover:opacity-100" onPress={(e) => { apiRef?.step(1, e); }}>
          <InputGlyph action="tabNext" size="sm" />
        </View>
      </View>
    </Show>
  );
  return (
    <Show when={hasPanels()} fallback={header(props.class)}>
      <View
        onAction={tabActions()}
        class={`${(props.orientation ?? "horizontal") === "vertical" ? "flex-row" : "flex-col"} gap-3 max-w-full ${props.class ?? ""}`}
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
  /** Current controlled value. */
  value: string;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Optional counter or status badge displayed beside the tab label. */
  badge?: string | number | undefined;
  /** Shows an unread indicator dot on the tab. */
  dot?: boolean | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Additional Tailwind classes for the active tab indicator bar. */
  markClass?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Individual tab trigger inside a `Tabs` control. */
export function Tab(props: TabProps): UiChild {
  const renderChildren = () => {
    const ch = props.children;
    return typeof ch === "string" ? <Text class="text-trim">{ch}</Text> : ch;
  };
  return (
    <TabsPrimitive.Item {...props}>
      <TabsPrimitive.Mark value={props.value} class={props.markClass} />
      <View class="relative flex-row items-center gap-2">
        {renderChildren()}
      </View>
      <Show when={props.badge !== undefined && props.badge !== ""}>
        <Text class="text-xs font-mono text-trim text-zinc-400">{String(props.badge)}</Text>
      </Show>
      <Show when={props.dot}>
        <View class="size-1.5 rounded-full bg-white/85" />
      </Show>
    </TabsPrimitive.Item>
  );
}
