import {
  Scroll,
  Show,
  Text,
  View,
  apiEvent,
  createContext,
  createDetails,
  createSignal,
  onCleanup,
  provide,
  t,
  untrack,
  useContext,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type HostProps,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import "./tabs.en.strings.ts";

/** Visual style variant for `Tabs`. */
export type TabsVariant = "bar" | "underline" | "pills";

/** Layout direction for `Tabs`. */
export type TabsOrientation = "horizontal" | "vertical";

/** Shared selection and styling options for `Tabs`. */
export interface TabsOptions {
  /** Current controlled active tab value. */
  value?: string | undefined;
  /** Initial active tab value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Visual variant of the tab strip (`"underline"`, `"bar"`, or `"pills"`). */
  variant?: TabsVariant | undefined;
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
  /** Additional Tailwind classes for the tab strip container. */
  listClass?: string | undefined;
  /** Additional Tailwind classes applied to every `Tab` item. */
  tabClass?: string | undefined;
  /** Additional Tailwind classes for the tab panels container. */
  panelsClass?: string | undefined;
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
  /** Additional Tailwind classes for the active tab indicator bar. */
  markClass?: string | undefined;
  /** Additional Tailwind utility classes applied to the tab trigger element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this tab trigger. */
  children?: any;
}

interface TabsCtx {
  value: () => string | null;
  variant: () => TabsVariant;
  orientation: () => TabsOrientation;
  tabClass: () => string | undefined;
  select: (value: string, why?: ChangeOptions<string>) => boolean;
  register: (value: string, disabled: () => boolean) => () => void;
}

const TabsContext = createContext<TabsCtx | null>(null);

const TAB_OWN_KEYS = new Set<PropertyKey>([
  "value",
  "disabled",
  "badge",
  "dot",
  "markClass",
  "class",
  "children",
  "onFocus",
  "onPress",
]);

/** Accessible tab strip and optional panels with roving focus, gliding indicator, and bumper cycling. */
export function Tabs(props: TabsProps): UiChild {
  const world = useWorld();
  const internal = createSignal<string | null>(untrack(() => props.value ?? props.defaultValue ?? null));
  const items: Array<{ value: string; disabled: () => boolean }> = [];

  const currentValue = (): string | null => (props.value !== undefined ? props.value : internal());
  const variant = (): TabsVariant => props.variant ?? "underline";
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
    variant,
    orientation,
    tabClass: () => props.tabClass,
    select,
    register,
  };

  const isScrollable = () => orientation() === "horizontal" && props.scrollable !== false;
  const showBumpers = () => (props.bumpers ?? false) && orientation() === "horizontal";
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

  const tabList = (extraClass?: string) =>
    provide(TabsContext, ctx, () => (
      <View
        role="tablist"
        agentId={props.id}
        agentActions="select"
        onAgent={onAgent}
        label={props.label}
        focusGroup="stop"
        focusRoving
        focusMemory
        data-orientation={orientation()}
        data-variant={variant()}
        onAction={tabActions()}
        class={`${
          orientation() === "vertical" ? "flex-col items-stretch gap-1" : "flex-row flex-nowrap items-stretch gap-1"
        } ${variant() === "underline" ? "border-b border-white/10" : ""} min-w-0 shrink ${extraClass ?? ""}`}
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
          class="p-1 opacity-75 hover:opacity-100"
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
          class="p-1 opacity-75 hover:opacity-100"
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
        onAction={tabActions()}
        class={`${orientation() === "vertical" ? "flex-row" : "flex-col"} gap-3 max-w-full ${props.class ?? ""}`}
      >
        {header(props.listClass)}
        {provide(TabsContext, ctx, () => (
          <View role="tabpanel" class={`min-w-0 grow ${props.panelsClass ?? ""}`}>
            {typeof props.panels === "function" ? props.panels() : props.panels}
          </View>
        ))}
      </View>
    </Show>
  );
}

/** Individual tab trigger inside a `Tabs` control. */
export function Tab(props: TabProps): UiChild {
  const ctx = useContext(TabsContext);
  if (ctx) {
    onCleanup(ctx.register(props.value, () => props.disabled === true));
  }

  const isSelected = () => ctx !== null && ctx.value() === props.value;
  const variant = () => ctx?.variant() ?? "underline";
  const orientation = () => ctx?.orientation() ?? "horizontal";

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !TAB_OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (TAB_OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  const renderChildren = () => {
    const ch = props.children;
    return typeof ch === "string" || typeof ch === "number" ? <Text class="text-trim">{String(ch)}</Text> : ch;
  };

  return (
    <View
      {...(hostProps as HostProps)}
      role="tab"
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      selected={isSelected()}
      haptic={props.haptic ?? "tick"}
      onFocus={(e) => {
        if (!props.disabled) ctx?.select(props.value, { reason: "list-navigation", source: "input", event: e });
        props.onFocus?.(e);
      }}
      onPress={(e) => {
        if (!props.disabled) ctx?.select(props.value, { reason: "item-press", source: "input", event: e });
        props.onPress?.(e);
      }}
      class={`flex-none whitespace-nowrap relative group/tab flex-row items-center gap-2 px-3.5 py-2 text-sm font-medium tracking-wide transition duration-100 disabled:opacity-35 focus-visible:outline-2 focus-visible:outline-white/75 ${
        variant() === "pills"
          ? "rounded-full text-zinc-400 hover:text-zinc-100 hover:bg-white/5 selected:bg-white/15 selected:text-zinc-50 selected:border selected:border-white/25 selected:surface-rim"
          : variant() === "bar"
            ? "rounded-md text-zinc-400 hover:text-zinc-100 hover:bg-white/5 selected:bg-white/12 selected:text-zinc-50 selected:surface-rim"
            : "text-zinc-400 hover:text-zinc-100 selected:text-zinc-50"
      } ${ctx?.tabClass() ?? ""} ${props.class ?? ""}`}
    >
      <Show when={variant() !== "pills" && isSelected()}>
        <View
          class={`${
            orientation() === "vertical"
              ? "absolute inset-y-1 start-0 w-0.5 rounded-full bg-white/90 pointer-events-none glide-tabs transition-layout duration-150 ease-out"
              : "absolute inset-x-2 bottom-0 h-0.5 rounded-full bg-white/90 pointer-events-none glide-tabs transition-layout duration-150 ease-out"
          } ${props.markClass ?? ""}`}
        />
      </Show>
      <View class="relative flex-row items-center gap-2">{renderChildren()}</View>
      <Show when={props.badge !== undefined && props.badge !== ""}>
        <Text class="text-xs font-mono text-trim text-zinc-400">{String(props.badge)}</Text>
      </Show>
      <Show when={props.dot}>
        <View class="size-1.5 rounded-full bg-white/85" />
      </Show>
    </View>
  );
}
