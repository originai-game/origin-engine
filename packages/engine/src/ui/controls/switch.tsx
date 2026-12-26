import {
  Image,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createSignal,
  t,
  untrack,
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
import { inSettingRow } from "./menu-page";
import "./switch.en.strings.ts";

/** Shared toggle state options for `Switch`. */
export interface SwitchOptions {
  /** Current controlled checked state. */
  checked?: boolean | undefined;
  /** Initial checked state when uncontrolled. */
  defaultChecked?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Prevents toggling while remaining focusable. */
  readOnly?: boolean | undefined;
  /** Fired whenever the switch toggles. */
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

/** Props accepted by `Switch`. */
export interface SwitchProps extends SwitchOptions, Omit<HostProps, keyof SwitchOptions> {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** The skin's part it is drawn with (default `switch`): its class and frame are the row, `data-selected` when on, with a frame for each state; its pieces are `label`, `word` (On, Off), `mark` and `core` (in the mark: what shows it is on). The mark and the core are each a picture, if they have one, as large as the mark's class says: a lever's plate and the lever thrown. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Text label displayed when the switch is on. */
  onLabel?: string | undefined;
  /** Text label displayed when the switch is off. */
  offLabel?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/**
 * Accessible binary toggle switch control with full `HostProps` forwarding.
 *
 * Also known as: toggle, on off switch, setting toggle
 */
export function Switch(props: SwitchProps): UiChild {
  const look = usePart("switch", () => props.part);
  const states = useLit(props as HostProps);
  const world = useWorld();
  const internal = createSignal(untrack(() => props.checked ?? props.defaultChecked ?? false));
  const isChecked = () => (props.checked !== undefined ? props.checked : internal());
  const disabled = () => props.disabled === true;
  const readOnly = () => props.readOnly === true;

  const setChecked = (next: boolean, why: ChangeOptions<string> = {}) => {
    if (disabled() || readOnly() || Object.is(isChecked(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "press") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "checked"),
    });
    props.onCheckedChange?.(next, details);
    if (details.canceled) return false;
    if (props.checked === undefined) internal.set(next);
    return true;
  };

  const toggle = (why: ChangeOptions<string> = {}) => setChecked(!isChecked(), why);

  const onAgent = (e: UiEvent) => {
    if (e.key === "setChecked") {
      if (e.value === "true" || e.value === "false") {
        setChecked(e.value === "true", { reason: "imperative", source: "agent", event: e });
      }
    } else if (e.key === "toggle") {
      toggle({ reason: "press", source: "agent", event: e });
    }
  };

  const word = () => (isChecked() ? (props.onLabel ?? t("control.switch.on")) : (props.offLabel ?? t("control.switch.off")));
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
      data-selected={isChecked() || undefined}
      data-disabled={disabled() || undefined}
      role="switch"
      agentId={props.id}
      agentActions="setChecked toggle"
      onAgent={onAgent}
      tabIndex={disabled() ? undefined : (props.tabIndex ?? 0)}
      checked={isChecked()}
      disabled={disabled()}
      readOnly={readOnly() || undefined}
      haptic={props.haptic ?? "tick"}
      onPress={(e) => {
        props.onPress?.(e);
        toggle({ reason: "press", source: "input", event: e });
      }}
      class={`flex-none group/part relative flex-row items-center justify-between gap-6 min-h-10 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      {renderChildren()}
      <View class="flex-row items-center gap-2 shrink-0">
        <Text class={`text-trim ${look().piece("word")}`} hidden>{word()}</Text>
        <View hidden class={`relative items-center justify-center ${look().piece("mark")}`}>
          <Show when={look().image("mark")}>
            <Image hidden src={look().image("mark")!} class="absolute inset-0 size-full object-contain" />
          </Show>
          <Show when={look().image("core")} fallback={<View class={look().piece("core")} />}>
            <Image hidden src={look().image("core")!} class={`absolute inset-0 size-full object-contain ${look().piece("core")}`} />
          </Show>
        </View>
      </View>
    </View>
  );
}
