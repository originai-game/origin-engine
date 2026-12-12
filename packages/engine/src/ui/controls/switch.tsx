import {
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
} from "@origingame/engine/ui";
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
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the switch pill track. */
  trackClass?: string | undefined;
  /** Additional Tailwind classes for the sliding switch thumb. */
  thumbClass?: string | undefined;
  /** Additional Tailwind classes for the switch label text. */
  labelClass?: string | undefined;
  /** Text label displayed when the switch is on. */
  onLabel?: string | undefined;
  /** Text label displayed when the switch is off. */
  offLabel?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/**
 * Accessible binary toggle switch control with full `HostProps` forwarding and sub-part styling hooks.
 *
 * Also known as: toggle, on off switch, setting toggle
 */
export function Switch(props: SwitchProps): UiChild {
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
  const showWord = () => props.onLabel !== undefined || props.offLabel !== undefined;
  const rowed = inSettingRow();
  const renderChildren = () => {
    // Without children its `label` is its text, except in a SettingRow, which draws the name itself.
    const ch = props.children ?? (rowed ? undefined : props.label);
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-trim ${props.labelClass ?? ""}`}>{String(ch)}</Text>
    ) : (
      ch
    );
  };

  return (
    <View
      {...(props as HostProps)}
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
      class={`flex-none group/switch flex-row items-center justify-between gap-6 min-h-10 py-1.5 px-3 rounded-control text-base font-medium text-fg hover:bg-tint/5 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-focus/75 transition duration-100 ${props.class ?? ""}`}
    >
      {renderChildren()}
      <View class="flex-row items-center gap-2 shrink-0">
        <Show when={rowed || showWord()}>
          <Text class={rowed ? `text-sm uppercase tracking-wider text-trim ${isChecked() ? "text-accent-ink" : "text-fg-muted"}` : "text-xs font-medium text-fg-subtle text-trim"} hidden>
            {word()}
          </Text>
        </Show>
        <Show when={!rowed} fallback={<View class={`size-2.5 rotate-45 border ${isChecked() ? "border-accent bg-accent" : "border-fg-muted"}`} />}>
          <View
            checked={isChecked()}
            disabled={disabled()}
            hidden
            class={`relative flex-row items-center w-11 h-6 p-0.5 rounded-full bg-shade/60 border border-tint/15 shadow-sunk checked:bg-accent/85 checked:border-tint/60 transition duration-150 shrink-0 ${props.trackClass ?? ""}`}
          >
            <View
              checked={isChecked()}
              disabled={disabled()}
              class={`size-5 rounded-full bg-fg checked:bg-accent-fg surface-rim shadow-raise transition-layout duration-150 ease-out checked:order-last ${props.thumbClass ?? ""}`}
            />
            <View checked={isChecked()} class="flex-1" />
          </View>
        </Show>
      </View>
    </View>
  );
}
