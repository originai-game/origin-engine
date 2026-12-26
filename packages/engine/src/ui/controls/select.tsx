import {
  For,
  Icon,
  Image,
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
  usePart,
} from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";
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
  /** The skin's part it is drawn with (default `select`): its class and frame are the row that shows the choice, `data-lit` with the pointer or the focus on it, with a frame for each state; its pieces are `value` (`data-empty` with nothing chosen), `arrow` (a picture, if it has one, drawn pointing to the next: it is turned over for the one before) and `error`. */
  part?: string | undefined;
  /** The part of the list it opens (default `menu`, which every menu shares). */
  menuPart?: string | undefined;
  /** The part of an option in it (default `menu-item`): `selected:` is the chosen one, `check` its mark. */
  itemPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/**
 * Accessible dropdown selection control with keyboard stepping, safe-area clamping, and full sub-part styling hooks.
 *
 * Also known as: dropdown, combo box, picker, language picker, resolution picker
 */
export function Select(props: SelectProps): UiChild {
  const look = usePart("select", () => props.part);
  const menu = usePart("menu", () => props.menuPart);
  const option = usePart("menu-item", () => props.itemPart);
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
  const states = useLit({});
  const arrow = (name: "chevronLeft" | "chevronRight") => (
    <Show when={look().image("arrow")} fallback={<Icon name={name} class="size-4 rtl:-scale-x-100" />}>
      <Image hidden src={look().image("arrow")!} class={`size-6 object-contain ${name === "chevronLeft" ? "-scale-x-100 rtl:scale-x-100" : "rtl:-scale-x-100"}`} />
    </Show>
  );

  return (
    <View
      agentId={props.id}
      agentActions="pick step select"
      onAgent={onAgent}
      class={`relative flex-col gap-1 h-fit min-w-0 shrink ${props.class ?? ""}`}
    >
      <View
        {...popup.triggerProps()}
        {...states.handlers}
        data-lit={(!disabled() && states.lit()) || undefined}
        frame={look().frame}
        feedback={look().feedback}
        data-disabled={disabled() || undefined}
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
        class={`group/part relative w-full flex-row items-center gap-2 min-h-10 ${look().class}`}
      >
        <StateFrames look={look()} />
        <View
          role="button"
          label={t("control.select.previous")}
          disabled={disabled() || liveOptions().length < 2}
          haptic="tick"
          onPress={(e) => {
            step(-1, { reason: "item-press", source: "input", event: e });
          }}
          class={`flex-none p-1 ${look().piece("arrow")}`}
        >
          {arrow("chevronLeft")}
        </View>
        <View class="flex-1 min-w-0 items-center justify-center">
          <Text data-empty={chosenLabel() === undefined || undefined} class={`truncate ${look().piece("value")}`}>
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
          class={`flex-none p-1 ${look().piece("arrow")}`}
        >
          {arrow("chevronRight")}
        </View>
      </View>

      <Show when={(props.error ?? "") !== ""}>
        <Text class={look().piece("error")} role="alert">
          {props.error}
        </Text>
      </Show>

      <Show when={isOpen()}>
        <Portal layer="popover">
          <View {...popup.outsideProps()} class="absolute inset-0 pointer-events-auto" />
          <View
            {...popup.contentProps()}
            role="listbox"
            frame={menu().frame}
            label={props.label}
            class={`flex-initial min-w-0 min-h-0 z-40 overflow-hidden pointer-events-auto ${menu().class}`}
          >
            <Scroll>
              <For each={props.options} key={(o) => o.value}>
                {(o) => (
                  <View
                    role="option"
                    frame={option().frame}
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
                    class={`flex-row items-center gap-2 ${option().class}`}
                  >
                    <Text class="flex-1 min-w-0 truncate">{o().label}</Text>
                    <Show when={currentValue() === o().value}>
                      <Icon name="check" class={`shrink-0 ${option().piece("check")}`} />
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
