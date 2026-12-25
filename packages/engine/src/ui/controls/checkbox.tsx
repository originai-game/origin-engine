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
  usePart,
} from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";
import { inSettingRow } from "./menu-page";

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
  /** The skin's part it is drawn with (default `checkbox`): its class and frame are the row, `data-selected` when ticked; its pieces are `label`, `box` (`checked:`, `indeterminate:`), `check` and `dash`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/**
 * Accessible checkbox control with keyboard, pointer, and indeterminate state support.
 *
 * Also known as: tick box, check box, option tick
 */
export function Checkbox(props: CheckboxProps): UiChild {
  const look = usePart("checkbox", () => props.part);
  const states = useLit(props as HostProps);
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

  const rowed = inSettingRow();
  const renderChildren = () => {
    // Without children its `label` is its text, except in a SettingRow, which draws the name itself.
    const ch = props.children ?? (rowed ? undefined : props.label);
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-trim ${look().piece("label")}`}>{String(ch)}</Text>
    ) : (
      ch
    );
  };

  return (
    <View
      {...(props as HostProps)}
      {...states.handlers}
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      data-lit={states.lit() || undefined}
      data-selected={checkedState() === true || undefined}
      data-disabled={disabled() || undefined}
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
      class={`flex-none group/part relative flex-row items-center justify-between gap-4 min-h-10 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      {renderChildren()}
      <View
        checked={checkedState()}
        disabled={disabled()}
        invalid={invalid() || undefined}
        hidden
        class={`flex items-center justify-center shrink-0 ${look().piece("box")}`}
      >
        <Show when={checkedState() === "mixed"}>
          <View class={`${look().piece("dash")}`} />
        </Show>
        <Show when={checkedState() === true}>
          <View class="flex items-center justify-center transition duration-150 starting:scale-50">
            <Icon name="check" class={`${look().piece("check")}`} />
          </View>
        </Show>
      </View>
    </View>
  );
}
