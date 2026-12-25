import {
  Icon,
  Input,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createSignal,
  formatNumber,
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
import { Button } from "./button";
import { inSettingRow } from "./menu-page";
import "./field.en.strings.ts";

/** Shared value, validation, and accessibility options for `TextField` and `TextArea`. */
export interface FieldOptions {
  /** Current controlled value. */
  value?: string | undefined;
  /** Initial value when uncontrolled. */
  defaultValue?: string | undefined;
  /** Validation error message; marks the field invalid when non-empty. */
  error?: string | undefined;
  /** Marks the field invalid even without an error message. */
  invalid?: boolean | undefined;
  /** Maximum character length allowed in the input. */
  maxLength?: number | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Prevents editing while still allowing focus and selection. */
  readOnly?: boolean | undefined;
  /** Marks the field as required for screen readers and probes. */
  required?: boolean | undefined;
  /** Fired whenever the input text changes. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Fired when Enter is pressed on a single-line field or via semantic `submit`. */
  onSubmit?: ((e: UiEvent) => void) | undefined;
}

/** Props accepted by `TextField`. */
export interface TextFieldProps extends FieldOptions {
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Placeholder hint displayed when the field is empty. */
  placeholder?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Input field semantic type (`text`, `password`, `number`, etc.). */
  type?: "text" | "password" | "number" | "email" | "url" | "tel" | "search" | undefined;
  /** Icon name rendered at the start of the field. */
  leadingIcon?: string | undefined;
  /** Icon name rendered at the end of the field. */
  trailingIcon?: string | undefined;
  /** Leading static text prefix inside the field box. */
  prefix?: string | undefined;
  /** Trailing static text suffix inside the field box. */
  suffix?: string | undefined;
  /** Shows a button to clear non-empty input. */
  clearable?: boolean | undefined;
  /** Shows a toggle to reveal masked password text. */
  revealPassword?: boolean | undefined;
  /** Focuses this control automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** The skin's part it is drawn with (default `field`): its class and frame are the box typed in; its pieces are `label`, `required`, `icon`, `affix` (the prefix and suffix), `hint`, `error` and `count`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/** Props accepted by `TextArea`. */
export interface TextAreaProps
  extends Omit<
    TextFieldProps,
    "type" | "onSubmit" | "leadingIcon" | "trailingIcon" | "prefix" | "suffix" | "clearable" | "revealPassword"
  > {
  /** Minimum visible line count for the multiline text area. */
  rows?: number | undefined;
}

type ShellProps = TextAreaProps & {
  type?: TextFieldProps["type"];
  leadingIcon?: string | undefined;
  trailingIcon?: string | undefined;
  prefix?: string | undefined;
  suffix?: string | undefined;
  clearable?: boolean | undefined;
  revealPassword?: boolean | undefined;
  multiline?: boolean | undefined;
  onSubmit?: ((e: UiEvent) => void) | undefined;
};

function FieldShell(props: ShellProps): UiChild {
  const look = usePart("field", () => props.part);
  const world = useWorld();
  const internal = createSignal(untrack(() => props.value ?? props.defaultValue ?? ""));
  const revealed = createSignal(false);

  const currentValue = () => (props.value !== undefined ? props.value : internal());
  const disabled = () => props.disabled === true;
  const readOnly = () => props.readOnly === true;
  const required = () => props.required === true;
  const hasError = () => (props.error ?? "") !== "";
  const invalid = () => props.invalid === true || hasError();
  const hasDescription = () => (props.description ?? "") !== "";
  const rowed = inSettingRow();
  const showFooter = () => hasError() || (!rowed && (hasDescription() || Boolean(props.maxLength)));
  const showReveal = () => !props.multiline && props.type === "password" && props.revealPassword !== false;
  const hasAffordances = () =>
    !props.multiline &&
    Boolean(props.leadingIcon || props.trailingIcon || props.prefix || props.suffix || props.clearable || showReveal());
  const effectiveType = () => (props.type === "password" && revealed() ? "text" : props.type);
  const isSecret = () => (props.type === "password" ? !revealed() : undefined);

  const setValue = (raw: string, why: ChangeOptions<string> = {}) => {
    if (disabled() || readOnly()) return false;
    const max = props.maxLength;
    const next = max ? raw.slice(0, max) : raw;
    if (Object.is(currentValue(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "imperative") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internal.set(next);
    return true;
  };

  const canClear = () => Boolean(props.clearable) && currentValue().length > 0 && !disabled() && !readOnly();

  const agentActions = () => {
    if (disabled()) return "";
    const list: string[] = [];
    if (!readOnly()) list.push("set", "clear");
    if (!props.multiline && props.onSubmit) list.push("submit");
    return list.join(" ");
  };

  const onAgent = (e: UiEvent) => {
    if (disabled()) return;
    if (e.key === "set") {
      if (!readOnly()) setValue(e.value, { reason: "imperative", source: "agent", event: e });
    } else if (e.key === "clear") {
      if (!readOnly()) setValue("", { reason: "imperative", source: "agent", event: e });
    } else if (e.key === "submit") {
      if (!props.multiline) props.onSubmit?.(e);
    }
  };

  const handleInputChange = (e: UiEvent) => {
    const source = (e as { agent?: boolean }).agent ? "agent" : "input";
    setValue(e.value, { reason: "input", source, event: e });
  };

  const handleInputKey = (e: UiEvent) => {
    if (!props.multiline && e.key === "Enter" && !disabled()) {
      props.onSubmit?.(e);
    }
  };

  return (
    <View
      role="group"
      label={props.label}
      agentId={props.id}
      agentActions={agentActions()}
      onAgent={onAgent}
      disabled={disabled() || undefined}
      data-disabled={disabled() || undefined}
      data-invalid={invalid() || undefined}
      class={`flex-col gap-1.5 w-full ${props.class ?? ""}`}
    >
      <Show when={!rowed}>
        <View class="flex-row items-baseline gap-1">
          <Text class={look().piece("label")}>{props.label}</Text>
          <Show when={required()}>
            <Text class={look().piece("required")} hidden>*</Text>
          </Show>
        </View>
      </Show>

      <Show
        when={hasAffordances()}
        fallback={
          <Input
            frame={look().frame}
            feedback={look().feedback}
            value={currentValue()}
            label={props.label}
            description={props.error || props.description}
            placeholder={props.placeholder}
            type={props.multiline ? undefined : effectiveType()}
            secret={props.multiline ? undefined : isSecret()}
            multiline={props.multiline || undefined}
            rows={props.multiline ? (props.rows ?? 3) : undefined}
            maxLength={props.maxLength}
            autofocus={props.autofocus}
            invalid={invalid()}
            disabled={disabled()}
            readOnly={readOnly()}
            required={required()}
            onChange={handleInputChange}
            onKey={props.multiline ? undefined : handleInputKey}
            class={`w-full ${props.multiline ? "min-h-24" : "min-h-10"} ${rowed ? "" : "text-sm"} ${look().class}`}
          />
        }
      >
        <View
          invalid={invalid() || undefined}
          disabled={disabled() || undefined}
          frame={look().frame}
          feedback={look().feedback}
          class={`flex-row items-center gap-2 w-full min-h-10 ${rowed ? "" : "text-sm"} ${look().class}`}
        >
          <Show when={props.leadingIcon}>
            <Icon name={props.leadingIcon!} class={`size-4 shrink-0 ${look().piece("icon")}`} />
          </Show>
          <Show when={props.prefix}>
            <Text class={`whitespace-nowrap shrink-0 ${look().piece("affix")}`}>{props.prefix}</Text>
          </Show>
          <Input
            value={currentValue()}
            label={props.label}
            description={props.error || props.description}
            placeholder={props.placeholder}
            type={effectiveType()}
            secret={isSecret()}
            maxLength={props.maxLength}
            autofocus={props.autofocus}
            invalid={invalid()}
            disabled={disabled()}
            readOnly={readOnly()}
            required={required()}
            onChange={handleInputChange}
            onKey={handleInputKey}
            class="flex-1 min-w-0 bg-transparent border-0 p-0 min-h-0 focus-visible:outline-0"
          />
          <Show when={props.suffix}>
            <Text class={`whitespace-nowrap shrink-0 ${look().piece("affix")}`}>{props.suffix}</Text>
          </Show>
          <Show when={canClear()}>
            <Button
              part="button-quiet"
              size="sm"
              class="min-h-0 px-1 py-0.5"
              label={t("control.field.clear")}
              onPress={(e) => void setValue("", { reason: "clear", source: "input", event: e })}
            >
              <Icon name="close" class="size-3.5" />
            </Button>
          </Show>
          <Show when={showReveal()}>
            <Button
              part="button-quiet"
              size="sm"
              class="min-h-0 px-1 py-0.5"
              label={revealed() ? t("control.field.hidePassword") : t("control.field.showPassword")}
              pressed={revealed()}
              onPress={() => revealed.set(!revealed())}
            >
              <Icon name={revealed() ? "eyeOff" : "eye"} class="size-3.5" />
            </Button>
          </Show>
          <Show when={props.trailingIcon}>
            <Icon name={props.trailingIcon!} class={`size-4 shrink-0 ${look().piece("icon")}`} />
          </Show>
        </View>
      </Show>

      <Show when={showFooter()}>
        <View class="flex-row items-start gap-2">
          <Show
            when={hasError()}
            fallback={
              <Show when={hasDescription()}>
                <Text class={`flex-1 min-w-0 ${look().piece("hint")}`}>{props.description}</Text>
              </Show>
            }
          >
            <Text role="alert" class={`flex-1 min-w-0 ${look().piece("error")}`}>
              {props.error}
            </Text>
          </Show>
          <Show when={props.maxLength && !rowed}>
            <Text
              data-over={currentValue().length >= (props.maxLength ?? 0) || undefined}
              class={`flex-none ${look().piece("count")}`}
            >
              {`${formatNumber(currentValue().length)} / ${formatNumber(props.maxLength ?? 0)}`}
            </Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

/**
 * Single-line text input field with optional icons, prefix/suffix, clear button, and password reveal toggle.
 *
 * Also known as: text input, input box, name entry, chat box, search box
 */
export function TextField(props: TextFieldProps): UiChild {
  return <FieldShell {...props} />;
}

/**
 * Multi-line text input area with label, validation state, and optional character counter.
 *
 * Also known as: multiline input, note field, text box
 */
export function TextArea(props: TextAreaProps): UiChild {
  return <FieldShell {...props} multiline />;
}
