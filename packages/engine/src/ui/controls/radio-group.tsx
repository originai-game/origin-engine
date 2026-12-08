import {
  Show,
  Text,
  View,
  apiEvent,
  createContext,
  createDetails,
  createSignal,
  provide,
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

/** Visual layout variant for `RadioGroup`. */
export type RadioGroupVariant = "list" | "segmented" | "cards";

/** Props accepted by `RadioGroup`. */
export interface RadioGroupProps extends Omit<HostProps, "onChange"> {
  /** Current controlled selected value. */
  value?: string | undefined;
  /** Initial selected value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Visual presentation variant (`"list"`, `"segmented"`, or `"cards"`). */
  variant?: RadioGroupVariant | undefined;
  /** Layout direction (`"vertical"` or `"horizontal"`). Defaults to `"horizontal"` for `"segmented"`, else `"vertical"`. */
  orientation?: "horizontal" | "vertical" | undefined;
  /** Disables all items inside the radio group. */
  disabled?: boolean | undefined;
  /** Fired whenever the selected radio value changes. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the group container. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to every `RadioItem` inside this group. */
  itemClass?: string | undefined;
  /** Additional Tailwind classes applied to the radio circle indicator (in `"list"` / `"cards"` variants). */
  indicatorClass?: string | undefined;
  /** Additional Tailwind classes applied to auto-wrapped item label text. */
  labelClass?: string | undefined;
  /** Child `RadioItem` elements. */
  children?: any;
}

/** Props accepted by `RadioItem`. */
export interface RadioItemProps extends HostProps {
  /** Unique value represented by this radio option. */
  value: string;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Disables selecting this individual item. */
  disabled?: boolean | undefined;
  /** Additional Tailwind utility classes applied to this item. */
  class?: string | undefined;
  /** Item label text or custom children. */
  children?: any;
}

interface RadioGroupCtx {
  value: () => string;
  variant: () => RadioGroupVariant;
  disabled: () => boolean;
  itemClass: () => string | undefined;
  indicatorClass: () => string | undefined;
  labelClass: () => string | undefined;
  select: (value: string, why?: ChangeOptions<string>) => boolean;
}

const RadioGroupContext = createContext<RadioGroupCtx | null>(null);

const GROUP_OWN_KEYS = new Set<PropertyKey>([
  "value",
  "defaultValue",
  "variant",
  "orientation",
  "disabled",
  "onValueChange",
  "id",
  "class",
  "itemClass",
  "indicatorClass",
  "labelClass",
  "children",
]);

const ITEM_OWN_KEYS = new Set<PropertyKey>([
  "value",
  "id",
  "disabled",
  "class",
  "children",
  "onPress",
]);

/** Accessible radio selection group supporting list, segmented pill bar, and card variants with roving focus. */
export function RadioGroup(props: RadioGroupProps): UiChild {
  const world = useWorld();
  const internal = createSignal(untrack(() => props.value ?? props.defaultValue ?? ""));

  const currentValue = () => (props.value !== undefined ? props.value : internal());
  const variant = (): RadioGroupVariant => props.variant ?? "list";
  const orientation = () => props.orientation ?? (variant() === "segmented" ? "horizontal" : "vertical");
  const disabled = () => props.disabled === true;

  const select = (next: string, why: ChangeOptions<string> = {}) => {
    if (disabled() || Object.is(currentValue(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "item-press") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internal.set(next);
    return true;
  };

  const ctx: RadioGroupCtx = {
    value: currentValue,
    variant,
    disabled,
    itemClass: () => props.itemClass,
    indicatorClass: () => props.indicatorClass,
    labelClass: () => props.labelClass,
    select,
  };

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !GROUP_OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (GROUP_OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  const groupBase = () => {
    const dir = orientation() === "horizontal" ? "flex-row items-center" : "flex-col items-stretch";
    if (variant() === "segmented") {
      return `${dir} gap-1 p-0.5 rounded-md bg-black/45 border border-white/15`;
    }
    if (variant() === "cards") {
      return `${dir} gap-2`;
    }
    return `${dir} gap-1`;
  };

  return provide(RadioGroupContext, ctx, () => (
    <View
      {...(hostProps as HostProps)}
      role="radiogroup"
      agentId={props.id}
      agentActions="select"
      onAgent={(e) => {
        if (e.key === "select" && e.value) {
          select(e.value, { reason: "imperative", source: "agent", event: e });
        }
      }}
      focusGroup="stop"
      focusRoving
      focusMemory
      data-variant={variant()}
      data-orientation={orientation()}
      disabled={disabled() || undefined}
      class={`${groupBase()} ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  ));
}

/** Individual selectable radio option inside a `RadioGroup`. */
export function RadioItem(props: RadioItemProps): UiChild {
  const ctx = useContext(RadioGroupContext);
  const isSelected = () => ctx !== null && ctx.value() === props.value;
  const isDisabled = () => props.disabled === true || ctx?.disabled() === true;
  const variant = () => ctx?.variant() ?? "list";

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !ITEM_OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (ITEM_OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  const baseClass = () => {
    if (variant() === "segmented") {
      return "flex-none flex-row items-center justify-center gap-1.5 px-2.5 py-1 rounded text-xs font-medium text-zinc-300 hover:text-zinc-100 hover:bg-white/10 checked:bg-zinc-100 checked:text-zinc-950 checked:font-semibold disabled:opacity-35 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100";
    }
    if (variant() === "cards") {
      return "flex-row items-center gap-3 px-3.5 py-2.5 rounded-md bg-zinc-900/75 border border-white/15 hover:border-white/30 checked:bg-white/12 checked:border-white/55 checked:surface-rim text-sm text-zinc-100 disabled:opacity-35 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100";
    }
    return "flex-row items-center gap-2.5 min-h-9 px-2.5 py-1.5 rounded-md text-sm font-medium text-zinc-200 hover:bg-white/5 checked:text-zinc-50 disabled:opacity-35 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100";
  };

  const renderChildren = () => {
    const ch = props.children;
    if (ch === undefined || ch === null) {
      return props.label ? <Text class={`text-trim ${ctx?.labelClass() ?? ""}`}>{props.label}</Text> : null;
    }
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-trim ${ctx?.labelClass() ?? ""}`}>{String(ch)}</Text>
    ) : (
      ch
    );
  };

  return (
    <View
      {...(hostProps as HostProps)}
      role="radio"
      agentId={props.id}
      label={props.label ?? (typeof props.children === "string" ? props.children : undefined)}
      tabIndex={isDisabled() ? undefined : (props.tabIndex ?? 0)}
      disabled={isDisabled()}
      checked={isSelected()}
      selected={isSelected()}
      data-checked={isSelected() || undefined}
      haptic={props.haptic ?? "tick"}
      onPress={(e: UiEvent) => {
        if (isDisabled()) return;
        ctx?.select(props.value, { reason: "item-press", source: "input", event: e });
        props.onPress?.(e);
      }}
      class={`${baseClass()} ${ctx?.itemClass() ?? ""} ${props.class ?? ""}`}
    >
      <Show when={variant() !== "segmented"}>
        <View
          checked={isSelected()}
          hidden
          class={`flex items-center justify-center size-4 shrink-0 rounded-full bg-black/60 border border-white/30 checked:border-white/85 transition duration-100 ${ctx?.indicatorClass() ?? ""}`}
        >
          <Show when={isSelected()}>
            <View class="size-2 rounded-full bg-zinc-100 transition duration-100 starting:scale-50" />
          </Show>
        </View>
      </Show>
      {renderChildren()}
    </View>
  );
}
