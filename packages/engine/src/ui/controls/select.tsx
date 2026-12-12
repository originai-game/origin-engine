import {
  For,
  Icon,
  Portal,
  Scroll,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createPopup,
  createSignal,
  t,
  untrack,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";
import { inSettingRow } from "./menu-page";
import "./select.en.strings.ts";

let nextSelectId = 0;

/** One selectable item inside a `Select` dropdown. */
export interface SelectOption {
  /** Machine-readable option value. */
  value: string;
  /** Human-readable option label shown in the trigger and dropdown list. */
  label: string;
  /** Disables selecting this individual option. */
  disabled?: boolean | undefined;
}

/** Shared value, options, and state options for `Select`. */
export interface SelectOptions {
  /** Current controlled selected value. */
  value?: string | undefined;
  /** Initial selected value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Available options rendered in the dropdown list. */
  options: readonly SelectOption[];
  /** Placeholder text shown when no option is selected. */
  placeholder?: string | undefined;
  /** Controlled open state of the dropdown menu. */
  open?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Marks the control invalid even without an error message. */
  invalid?: boolean | undefined;
  /** Validation error message displayed beneath the trigger. */
  error?: string | undefined;
  /** Matches the dropdown menu's minimum width to the trigger width (default `true`). */
  matchTriggerWidth?: boolean | undefined;
  /** Fired when the selected option changes. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Fired when the dropdown menu opens or closes. */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/** Props accepted by `Select`. */
export interface SelectProps extends SelectOptions {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the combobox trigger button. */
  triggerClass?: string | undefined;
  /** Additional Tailwind classes for the floating dropdown menu panel. */
  menuClass?: string | undefined;
  /** Additional Tailwind classes for each dropdown option row. */
  optionClass?: string | undefined;
  /** Additional Tailwind classes for the previous/next step chevron buttons. */
  chevronClass?: string | undefined;
}

/**
 * Accessible dropdown selection control with keyboard stepping, safe-area clamping, and full sub-part styling hooks.
 *
 * Also known as: dropdown, combo box, picker, language picker, resolution picker
 */
export function Select(props: SelectProps): UiChild {
  // In a SettingRow the row is the plate: the stepper is its arrows and its value.
  const rowed = inSettingRow();
  const world = useWorld();
  const instanceId = untrack(() => props.id ?? `select-${++nextSelectId}`);
  const internalValue = createSignal(
    untrack(() => props.value ?? props.defaultValue ?? (props.placeholder ? "" : (props.options[0]?.value ?? ""))),
  );
  const internalOpen = createSignal(untrack(() => props.open === true));

  const disabled = () => props.disabled === true;
  const invalid = () => props.invalid === true || (props.error ?? "") !== "";
  const currentValue = () => (props.value !== undefined ? props.value : internalValue());
  const isOpen = () => (props.open !== undefined ? props.open === true : internalOpen());
  const liveOptions = () => props.options.filter((o) => !o.disabled);
  const chosen = () => props.options.find((o) => o.value === currentValue());

  const setOpen = (next: boolean, why: ChangeOptions<string> = {}) => {
    if (next && disabled()) return false;
    if (Object.is(isOpen(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "imperative") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "open"),
    });
    props.onOpenChange?.(next, details);
    if (details.canceled) return false;
    if (props.open === undefined) internalOpen.set(next);
    return true;
  };

  const pick = (next: string, why: ChangeOptions<string> = {}) => {
    if (disabled() || Object.is(currentValue(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "imperative") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internalValue.set(next);
    return true;
  };

  const step = (by: number, why: ChangeOptions<string> = {}) => {
    const list = liveOptions();
    if (disabled() || list.length === 0) return false;
    const at = Math.max(0, list.findIndex((o) => o.value === currentValue()));
    return pick(list[(at + by + list.length) % list.length]!.value, why);
  };

  const popup = createPopup({
    id: instanceId,
    open: isOpen,
    setOpen,
    placement: () => "bottom-start",
    offset: () => 4,
    flip: () => true,
    shift: () => true,
    matchWidth: () => props.matchTriggerWidth !== false,
  });

  const onAgent = (e: UiEvent) => {
    if (disabled()) return;
    if (e.key === "pick") {
      pick(e.value, { reason: "imperative", source: "agent", event: e });
    } else if (e.key === "step") {
      const delta = Number(e.value) || 1;
      step(delta, { reason: "list-navigation", source: "agent", event: e });
    } else if (e.key === "select") {
      const want = e.value.toLowerCase();
      const match = liveOptions().find((o) => o.label.toLowerCase() === want || o.value.toLowerCase() === want);
      if (match) pick(match.value, { reason: "item-press", source: "agent", event: e });
    }
  };

  const chosenLabel = () => chosen()?.label;

  return (
    <View
      agentId={props.id}
      agentActions="pick step select"
      onAgent={onAgent}
      class={`relative flex-col gap-1 h-fit min-w-0 shrink ${props.class ?? ""}`}
    >
      <View
        {...popup.triggerProps()}
        role="combobox"
        tabIndex={disabled() ? undefined : 0}
        keys="ArrowLeft ArrowRight"
        label={props.label}
        description={props.error}
        valueText={chosenLabel() ?? ""}
        disabled={disabled() || undefined}
        invalid={invalid() || undefined}
        onKey={(e) => {
          if (isOpen() || disabled()) return;
          if (e.key === "ArrowRight") step(1, { reason: "list-navigation", source: "input", event: e });
          else if (e.key === "ArrowLeft") step(-1, { reason: "list-navigation", source: "input", event: e });
        }}
        class={`group/select w-full flex-row items-center gap-2 min-h-10 px-2.5 rounded-control ${rowed ? "border border-transparent" : "bg-layer-2/85 border border-tint/15 surface-rim shadow-plate hover:border-tint/30"} text-fg disabled:opacity-40 aria-invalid:border-danger focus-visible:outline-2 focus-visible:outline-focus/75 transition duration-100 ${props.triggerClass ?? ""}`}
      >
        <View
          role="button"
          label={t("control.select.previous")}
          disabled={disabled() || liveOptions().length < 2}
          haptic="tick"
          onPress={(e) => {
            step(-1, { reason: "item-press", source: "input", event: e });
          }}
          class={`flex-none p-1 text-fg-subtle hover:text-fg disabled:opacity-30 ${props.chevronClass ?? ""}`}
        >
          <Icon name="chevronLeft" class="size-4 rtl:-scale-x-100" />
        </View>
        <View class="flex-1 min-w-0 items-center justify-center">
          <Text class={`truncate text-sm font-medium ${chosenLabel() === undefined ? "text-fg-subtle" : "text-fg"}`}>
            {chosenLabel() ?? props.placeholder ?? ""}
          </Text>
        </View>
        <View
          role="button"
          label={t("control.select.next")}
          disabled={disabled() || liveOptions().length < 2}
          haptic="tick"
          onPress={(e) => {
            step(1, { reason: "item-press", source: "input", event: e });
          }}
          class={`flex-none p-1 text-fg-subtle hover:text-fg disabled:opacity-30 ${props.chevronClass ?? ""}`}
        >
          <Icon name="chevronRight" class="size-4 rtl:-scale-x-100" />
        </View>
      </View>

      <Show when={(props.error ?? "") !== ""}>
        <Text class="text-xs text-danger" role="alert">
          {props.error}
        </Text>
      </Show>

      <Show when={isOpen()}>
        <Portal layer="popover">
          <View {...popup.outsideProps()} class="absolute inset-0 pointer-events-auto" />
          <View
            {...popup.contentProps()}
            role="listbox"
            label={props.label}
            class={`flex-initial min-w-0 min-h-0 z-40 rounded-control backdrop-blur-md backdrop-saturate-150 bg-layer-1/92 border border-tint/15 surface-rim shadow-overlay overflow-hidden p-1 pointer-events-auto transition duration-150 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95 ${props.menuClass ?? ""}`}
          >
            <Scroll>
              <For each={props.options} key={(o) => o.value}>
                {(o) => (
                  <View
                    role="option"
                    tabIndex={o().disabled ? undefined : 0}
                    selected={currentValue() === o().value}
                    autofocus={currentValue() === o().value}
                    disabled={o().disabled}
                    label={o().label}
                    onPress={(e) => {
                      if (o().disabled) return;
                      pick(o().value, { reason: "item-press", source: "input", event: e });
                      popup.close({ reason: "item-press", source: "input", event: e });
                    }}
                    class={`flex-row items-center gap-2 px-3 py-2 rounded text-sm text-fg-soft hover:bg-tint/10 selected:bg-tint/12 selected:text-fg-strong disabled:opacity-35 focus-visible:bg-tint/10 transition duration-100 ${props.optionClass ?? ""}`}
                  >
                    <Text class="flex-1 min-w-0 truncate">{o().label}</Text>
                    <Show when={currentValue() === o().value}>
                      <Icon name="check" class="size-3.5 text-fg shrink-0" />
                    </Show>
                  </View>
                )}
              </For>
            </Scroll>
          </View>
        </Portal>
      </Show>
    </View>
  );
}
