import {
  Icon,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createSignal,
  untrack,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type Checked,
  type HostProps,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";

/** Shared checked and validation state options for `Checkbox`. */
export interface CheckboxOptions {
  /** Current controlled checked state. */
  checked?: boolean | undefined;
  /** Initial checked state when uncontrolled. */
  defaultChecked?: boolean | undefined;
  /** Displays the mixed/indeterminate dash indicator regardless of checked value. */
  indeterminate?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Prevents toggling while remaining focusable. */
  readOnly?: boolean | undefined;
  /** Marks the checkbox invalid for styling and accessibility probes. */
  invalid?: boolean | undefined;
  /** Fired whenever the checkbox toggles. */
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

/** Props accepted by `Checkbox`. */
export interface CheckboxProps extends CheckboxOptions, Omit<HostProps, keyof CheckboxOptions> {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the square checkbox indicator box. */
  boxClass?: string | undefined;
  /** Additional Tailwind classes for the checkmark icon or mixed dash. */
  checkClass?: string | undefined;
  /** Additional Tailwind classes for auto-wrapped text labels. */
  labelClass?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

const OWN_KEYS = new Set<PropertyKey>([
  "checked",
  "defaultChecked",
  "indeterminate",
  "disabled",
  "readOnly",
  "invalid",
  "onCheckedChange",
  "id",
  "class",
  "boxClass",
  "checkClass",
  "labelClass",
  "children",
  "onPress",
  "onAgent",
  "agentId",
  "agentActions",
]);

/** Accessible checkbox control with keyboard, pointer, and indeterminate state support. */
export function Checkbox(props: CheckboxProps): UiChild {
  const world = useWorld();
  const internal = createSignal(untrack(() => props.checked ?? props.defaultChecked ?? false));

  const disabled = () => props.disabled === true;
  const readOnly = () => props.readOnly === true;
  const invalid = () => props.invalid === true;
  const checkedState = (): Checked => {
    if (props.indeterminate) return "mixed";
    return props.checked !== undefined ? props.checked : internal();
  };

  const setChecked = (next: boolean, why: ChangeOptions<string> = {}) => {
    if (disabled() || readOnly()) return false;
    if (Object.is(checkedState(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "press") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "checked"),
    });
    props.onCheckedChange?.(next, details);
    if (details.canceled) return false;
    if (props.checked === undefined) internal.set(next);
    return true;
  };

  const toggle = (why: ChangeOptions<string> = {}) => {
    const cur = checkedState();
    return setChecked(cur !== true, why);
  };

  const onAgent = (e: UiEvent) => {
    if (e.key === "setChecked") {
      if (e.value === "true" || e.value === "false") {
        setChecked(e.value === "true", { reason: "imperative", source: "agent", event: e });
      }
    } else if (e.key === "toggle") {
      toggle({ reason: "press", source: "agent", event: e });
    }
  };

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  const renderChildren = () => {
    const ch = props.children;
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-trim ${props.labelClass ?? ""}`}>{String(ch)}</Text>
    ) : (
      ch
    );
  };

  return (
    <View
      {...(hostProps as HostProps)}
      role="checkbox"
      agentId={props.id}
      agentActions="setChecked toggle"
      onAgent={onAgent}
      tabIndex={disabled() ? undefined : (props.tabIndex ?? 0)}
      checked={checkedState()}
      disabled={disabled()}
      readOnly={readOnly() || undefined}
      invalid={invalid() || undefined}
      haptic={props.haptic ?? "tick"}
      onPress={(e) => {
        props.onPress?.(e);
        toggle({ reason: "press", source: "input", event: e });
      }}
      class={`flex-none group/checkbox flex-row items-center justify-between gap-4 min-h-10 py-1.5 px-3 rounded-md text-base font-medium text-zinc-100 hover:bg-white/5 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100 ${props.class ?? ""}`}
    >
      {renderChildren()}
      <View
        checked={checkedState()}
        disabled={disabled()}
        invalid={invalid() || undefined}
        hidden
        class={`flex items-center justify-center size-5 shrink-0 rounded bg-black/60 border border-white/25 shadow-sunk checked:bg-zinc-100 checked:border-white/70 checked:surface-rim aria-invalid:border-red-400 transition duration-100 ${props.boxClass ?? ""}`}
      >
        <Show when={checkedState() === "mixed"}>
          <View class={`w-2.5 h-0.5 rounded-full bg-zinc-950 transition duration-150 starting:scale-50 ${props.checkClass ?? ""}`} />
        </Show>
        <Show when={checkedState() === true}>
          <View class="flex items-center justify-center text-zinc-950 transition duration-150 starting:scale-50">
            <Icon name="check" class={`size-3.5 text-zinc-950 ${props.checkClass ?? ""}`} />
          </View>
        </Show>
      </View>
    </View>
  );
}
