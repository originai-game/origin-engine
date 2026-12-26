import { og } from "@origingame/engine";
import {
  Scroll,
  Show,
  Text,
  View,
  apiEvent,
  createContext,
  createDetails,
  createSignal,
  omit,
  onCleanup,
  provide,
  t,
  untrack,
  useContext,
  useRead,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type HostProps,
  type UiChild,
  type UiEvent,
  usePart,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { StateFrames, useLit } from "./plate";
import "./tabs.en.strings.ts";

/** Layout direction for `Tabs`. */
export type TabsOrientation = "horizontal" | "vertical";

/** Shared selection and styling options for `Tabs`. */
export interface TabsOptions {
  /** Current controlled active tab value. */
  value?: string | undefined;
  /** Initial active tab value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Layout direction of the tab strip (`"horizontal"` or `"vertical"`). */
  orientation?: TabsOrientation | undefined;
  /** Fired when the active tab changes. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/** Props accepted by `Tabs`. */
export interface TabsProps extends TabsOptions, Omit<HostProps, keyof TabsOptions> {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Allows horizontal scrolling when tabs exceed available width (default `true`). */
  scrollable?: boolean | undefined;
  /** Renders gamepad LB/RB tab switching hints alongside horizontal tabs. */
  bumpers?: boolean | undefined;
  /** Tab panel content rendered beside or beneath the tab strip. */
  panels?: UiChild | (() => UiChild) | undefined;
  /** Additional Tailwind classes for the tab panels container. */
  panelsClass?: string | undefined;
  /** The skin's part it is drawn with (default `tabs`): its class and frame are the ground behind the tabs, its piece `bumper` the two keys beside them. */
  part?: string | undefined;
  /** The part of every `Tab` in it (default `tab`). */
  tabPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child `Tab` elements rendered inside the tab strip. */
  children?: any;
}

/** Props accepted by `Tab`. */
export interface TabProps extends HostProps {
  /** Unique value identifying this tab. */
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
  /** The skin's part it is drawn with (default its `Tabs`' `tabPart`, else `tab`): its class and frame are the tab, with a frame for each state; its pieces are `label`, `badge`, `dot` and `mark` (under the chosen one, gliding between them; `mark-side` in a vertical strip). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the tab trigger element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this tab trigger. */
  children?: any;
}

interface TabsCtx {
  value: () => string | null;
  orientation: () => TabsOrientation;
  tabPart: () => string | undefined;
  select: (value: string, why?: ChangeOptions<string>) => boolean;
  register: (value: string, disabled: () => boolean) => () => void;
}

const TabsContext = createContext<TabsCtx | null>(null);

/**
 * Accessible tab strip and optional panels with roving focus, gliding indicator, and bumper cycling.
 *
 * Also known as: tab bar, tab strip, category tabs, journal tabs, inventory tabs
 */
export function Tabs(props: TabsProps): UiChild {
  const look = usePart("tabs", () => props.part);
  const world = useWorld();
  const internal = createSignal<string | null>(untrack(() => props.value ?? props.defaultValue ?? null));
  const items: Array<{ value: string; disabled: () => boolean }> = [];

  const currentValue = (): string | null => (props.value !== undefined ? props.value : internal());
  const orientation = (): TabsOrientation => props.orientation ?? "horizontal";

  const register = (value: string, disabled: () => boolean) => {
    const entry = { value, disabled };
    items.push(entry);
    return () => {
      const idx = items.indexOf(entry);
      if (idx >= 0) items.splice(idx, 1);
    };
  };

  const select = (next: string, why: ChangeOptions<string> = {}) => {
    if (Object.is(currentValue(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "item-press") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internal.set(next);
    return true;
  };

  const step = (delta: number, event?: UiEvent) => {
    const enabled = items.filter((item) => !item.disabled());
    if (enabled.length === 0) return false;
    const cur = currentValue();
    const idx = enabled.findIndex((item) => item.value === cur);
    const next = enabled[((idx < 0 ? 0 : idx) + delta + enabled.length) % enabled.length];
    if (!next || next.value === cur) return false;
    return select(next.value, { reason: "list-navigation", source: "input", event });
  };

  const ctx: TabsCtx = {
    value: currentValue,
    orientation,
    tabPart: () => props.tabPart,
    select,
    register,
  };

  const isScrollable = () => orientation() === "horizontal" && props.scrollable !== false;
  const touch = useRead((world) => og.input.device(world) === "touch");
  // A thumb presses the tab itself.
  const showBumpers = () => (props.bumpers ?? false) && !touch() && orientation() === "horizontal";
  const hasPanels = () =>
    Object.prototype.hasOwnProperty.call(props, "panels") &&
    (typeof props.panels === "function" || props.panels !== undefined);

  const tabActions = (): Record<string, (e: UiEvent) => void> => ({
    ...props.onAction,
    tabPrev: (e) => {
      step(-1, e);
    },
    tabNext: (e) => {
      step(1, e);
    },
  });

  const onAgent = (e: UiEvent) => {
    if (e.key === "select" && e.value) {
      select(e.value, { reason: "imperative", source: "agent", event: e });
    }
  };

  const rootHostProps = omit(props, ["value", "label"]);

  const tabList = (extraClass?: string) =>
    provide(TabsContext, ctx, () => (
      <View
        {...(hasPanels() ? undefined : (rootHostProps as HostProps))}
        role="tablist"
        part={undefined}
        frame={look().frame}
        feedback={look().feedback}
        agentId={props.id}
        agentActions="select"
        onAgent={onAgent}
        label={props.label}
        focusGroup="stop"
        focusRoving
        focusMemory
        data-orientation={orientation()}
        onAction={tabActions()}
        class={`${
          orientation() === "vertical" ? "flex-col items-stretch gap-1" : "flex-row flex-nowrap items-stretch gap-1"
        } ${look().class} min-w-0 shrink ${extraClass ?? ""}`}
      >
        {props.children}
      </View>
    ));

  const strip = (stripClass?: string) => (
    <Show when={isScrollable()} fallback={tabList(stripClass)}>
      <Scroll
        scrollbar={false}
        onAction={hasPanels() || showBumpers() ? undefined : tabActions()}
        class={`grow-0 max-w-full ${stripClass ?? ""}`}
        contentClass="flex-row items-stretch"
      >
        {tabList("w-fit min-w-full")}
      </Scroll>
    </Show>
  );

  const header = (headerClass?: string) => (
    <Show when={showBumpers()} fallback={strip(headerClass)}>
      <View
        onAction={hasPanels() ? undefined : tabActions()}
        class={`flex-row items-center gap-2 max-w-full ${headerClass ?? ""}`}
      >
        <View
          role="button"
          tabIndex={-1}
          label={t("control.tabs.previous")}
          class={`p-1 ${look().piece("bumper")}`}
          onPress={(e) => {
            step(-1, e);
          }}
        >
          <InputGlyph action="tabPrev" size="sm" />
        </View>
        {strip("grow min-w-0")}
        <View
          role="button"
          tabIndex={-1}
          label={t("control.tabs.next")}
          class={`p-1 ${look().piece("bumper")}`}
          onPress={(e) => {
            step(1, e);
          }}
        >
          <InputGlyph action="tabNext" size="sm" />
        </View>
      </View>
    </Show>
  );

  return (
    <Show when={hasPanels()} fallback={header(props.class)}>
      <View
        {...(rootHostProps as HostProps)}
        onAction={tabActions()}
        class={`${orientation() === "vertical" ? "flex-row" : "flex-col"} gap-3 max-w-full ${props.class ?? ""}`}
      >
        {header()}
        {provide(TabsContext, ctx, () => (
          <View role="tabpanel" class={`min-w-0 grow ${props.panelsClass ?? ""}`}>
            {typeof props.panels === "function" ? props.panels() : props.panels}
          </View>
        ))}
      </View>
    </Show>
  );
}

/**
 * Individual tab trigger inside a `Tabs` control.
 *
 * Also known as: tab button, tab header
 */
export function Tab(props: TabProps): UiChild {
  const ctx = useContext(TabsContext);
  const look = usePart("tab", () => props.part ?? ctx?.tabPart());
  const states = useLit(props);
  if (ctx) {
    onCleanup(ctx.register(props.value, () => props.disabled === true));
  }

  const isSelected = () => ctx !== null && ctx.value() === props.value;
  const orientation = () => ctx?.orientation() ?? "horizontal";

  const hostProps = omit(props, ["value"]);

  const renderChildren = () => {
    const ch = props.children;
    return typeof ch === "string" || typeof ch === "number" ? <Text class={`text-trim ${look().piece("label")}`}>{String(ch)}</Text> : ch;
  };

  return (
    <View
      {...(hostProps as HostProps)}
      {...states.handlers}
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      data-lit={states.lit() || undefined}
      data-selected={isSelected() || undefined}
      data-disabled={props.disabled || undefined}
      role="tab"
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      selected={isSelected()}
      haptic={props.haptic ?? "tick"}
      onFocus={(e) => {
        if (!props.disabled) ctx?.select(props.value, { reason: "list-navigation", source: "input", event: e });
        states.handlers.onFocus?.(e);
      }}
      onPress={(e) => {
        if (!props.disabled) ctx?.select(props.value, { reason: "item-press", source: "input", event: e });
        props.onPress?.(e);
      }}
      class={`flex-none whitespace-nowrap relative group/part flex-row items-center gap-2 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <Show when={isSelected()}>
        <View class={`absolute pointer-events-none ${orientation() === "vertical" ? "inset-y-1 start-0" : "inset-x-2 bottom-0"} glide-tabs transition-layout duration-150 ease-out ${look().piece(orientation() === "vertical" ? "mark-side" : "mark")}`} />
      </Show>
      <View class="relative flex-row items-center gap-2">{renderChildren()}</View>
      <Show when={props.badge !== undefined && props.badge !== ""}>
        <Text class={`text-trim ${look().piece("badge")}`}>{String(props.badge)}</Text>
      </Show>
      <Show when={props.dot}>
        <View class={look().piece("dot")} />
      </Show>
    </View>
  );
}
