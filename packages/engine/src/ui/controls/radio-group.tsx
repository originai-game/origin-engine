import {
  Show,
  Text,
  View,
  apiEvent,
  createContext,
  createDetails,
  createSignal,
  omit,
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
  usePart,
} from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";

/** Props accepted by `RadioGroup`. */
export interface RadioGroupProps extends Omit<HostProps, "onChange"> {
  /** Current controlled selected value. */
  value?: string | undefined;
  /** Initial selected value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Layout direction (`"vertical"` or `"horizontal"`). Default `"vertical"`. */
  orientation?: "horizontal" | "vertical" | undefined;
  /** Disables all items inside the radio group. */
  disabled?: boolean | undefined;
  /** Fired whenever the selected radio value changes. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** The skin's part it is drawn with (default `radio-group`): its class and frame are the ground behind the options. */
  part?: string | undefined;
  /** The part of every `RadioItem` in it (default `radio`). */
  itemPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the group container. */
  class?: string | undefined;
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
  /** The skin's part it is drawn with (default the group's `itemPart`, else `radio`): its class and frame are the option, with a frame for each state; its pieces are `label`, `dot` (none without it) and `core` (the chosen one's, in the dot). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to this item. */
  class?: string | undefined;
  /** Item label text or custom children. */
  children?: any;
}

interface RadioGroupCtx {
  value: () => string;
  disabled: () => boolean;
  itemPart: () => string | undefined;
  select: (value: string, why?: ChangeOptions<string>) => boolean;
}

const RadioGroupContext = createContext<RadioGroupCtx | null>(null);

/**
 * Accessible radio selection group with roving focus: a list of dots, or a bar of segments with `part="radio-segments" itemPart="radio-segment" orientation="horizontal"`.
 *
 * Also known as: segmented control, segmented buttons, toggle buttons, mode switch, language switcher, car picker, character select, difficulty select, option group, listbox
 */
export function RadioGroup(props: RadioGroupProps): UiChild {
  const look = usePart("radio-group", () => props.part);
  const world = useWorld();
  const internal = createSignal(untrack(() => props.value ?? props.defaultValue ?? ""));

  const currentValue = () => (props.value !== undefined ? props.value : internal());
  const orientation = () => props.orientation ?? "vertical";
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
    disabled,
    itemPart: () => props.itemPart,
    select,
  };

  const hostProps = omit(props, ["value"]);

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
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      data-orientation={orientation()}
      disabled={disabled() || undefined}
      class={`${orientation() === "horizontal" ? "flex-row items-center" : "flex-col items-stretch"} gap-1 ${look().class} ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  ));
}

/**
 * Individual selectable radio option inside a `RadioGroup`.
 *
 * Also known as: segment, radio option, option card
 */
export function RadioItem(props: RadioItemProps): UiChild {
  const ctx = useContext(RadioGroupContext);
  const isSelected = () => ctx !== null && ctx.value() === props.value;
  const isDisabled = () => props.disabled === true || ctx?.disabled() === true;
  const look = usePart("radio", () => props.part ?? ctx?.itemPart());
  const states = useLit(props);

  const hostProps = omit(props, ["value"]);

  const renderChildren = () => {
    const ch = props.children;
    if (ch === undefined || ch === null) {
      return props.label ? <Text class={`text-trim ${look().piece("label")}`}>{props.label}</Text> : null;
    }
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-trim ${look().piece("label")}`}>{String(ch)}</Text>
    ) : (
      ch
    );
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
      data-disabled={isDisabled() || undefined}
      role="radio"
      agentId={props.id}
      label={props.label ?? (typeof props.children === "string" ? props.children : undefined)}
      tabIndex={isDisabled() ? undefined : (props.tabIndex ?? 0)}
      disabled={isDisabled()}
      checked={isSelected()}
      selected={isSelected()}
      haptic={props.haptic ?? "tick"}
      onPress={(e: UiEvent) => {
        if (isDisabled()) return;
        ctx?.select(props.value, { reason: "item-press", source: "input", event: e });
        props.onPress?.(e);
      }}
      class={`group/part relative flex-none flex-row items-center ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <Show when={look().piece("dot")}>
        <View
          checked={isSelected()}
          hidden
          class={`flex items-center justify-center shrink-0 ${look().piece("dot")}`}
        >
          <Show when={isSelected()}>
            <View class={look().piece("core")} />
          </Show>
        </View>
      </Show>
      {renderChildren()}
    </View>
  );
}
