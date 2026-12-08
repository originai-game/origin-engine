import { Icon, Show, Text, View, apiEvent, createChange, createSignal, definePrimitive, formatNumber, t, type ChangeDetails, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import "./field.en.strings.ts";

export interface FieldOptions {
  /** Current controlled value. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  error?: string | undefined;
  invalid?: boolean | undefined;
  maxLength?: number | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  required?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  onSubmit?: ((e: UiEvent) => void) | undefined;
}

const INPUT_SURFACE = "rounded-md bg-black/60 border border-white/15 shadow-sunk px-3 py-2 text-sm text-zinc-100 focus-within:border-white/55 focus-visible:border-white/55 aria-invalid:border-red-400 disabled:opacity-40 transition duration-100";

const FieldPrimitive = definePrimitive({
  name: "Field",
  options: { value: "string", defaultValue: "string", error: "string", invalid: "boolean", maxLength: "number", disabled: "boolean", readOnly: "boolean", required: "boolean", onValueChange: "callback", onSubmit: "callback" },
  state: (o: FieldOptions) => ({ value: o.value ?? o.defaultValue ?? "", disabled: o.disabled === true, readOnly: o.readOnly === true, required: o.required === true }),
  sync: (o) => ({ ...(o.value === undefined ? {} : { value: o.value }), disabled: o.disabled === true, readOnly: o.readOnly === true, required: o.required === true }),
  api: (ctx) => {
    const change = createChange(ctx);
    const invalid = () => ctx.options().invalid === true || (ctx.options().error ?? "") !== "";
    const set = (value: string, why = {}) => {
      if (ctx.options().disabled || ctx.options().readOnly) return false;
      const max = ctx.options().maxLength;
      return change("value", max ? value.slice(0, max) : value, why);
    };
    const actions = (): ("set" | "clear" | "submit")[] => {
      const o = ctx.options();
      if (o.disabled) return [];
      return [...(o.readOnly ? [] : ["set", "clear"] as const), ...(o.onSubmit ? ["submit"] as const : [])];
    };
    const submit = (event: UiEvent = apiEvent(ctx.world, "submit")) => {
      if (!ctx.options().disabled) ctx.options().onSubmit?.(event);
    };
    return { set, invalid, actions, submit, clear: () => set("", { reason: "imperative" }) };
  },
  slots: (slot) => ({
    root: slot({
      class: "flex-col gap-1.5 w-full",
      role: "group",
      attrs: (s, p) => ({ "data-invalid": p.api.invalid(), "data-disabled": s.disabled, disabled: s.disabled }),
    }),
    label: slot({ render: "text", class: "text-sm font-medium text-zinc-200 leading-snug" }),
    control: slot({ render: "input", class: `w-full min-h-10 ${INPUT_SURFACE}`, attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }), key: (e, c) => { if (e.key === "Enter") c.api.submit(e); } } }),
    area: slot({ render: "input", class: `w-full min-h-24 ${INPUT_SURFACE}`, attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required, multiline: true }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }) } }),
    description: slot({ render: "text", class: "flex-1 min-w-0 text-xs text-zinc-400" }),
    error: slot({ render: "text", class: "flex-1 min-w-0 text-xs text-red-400", attrs: () => ({ role: "alert" }) }),
    count: slot<{ max: number }>({
      render: "text",
      class: "flex-none text-xs font-mono tabular-nums text-zinc-400 data-over:text-red-400",
      state: (s, p) => ({ over: s.value.length >= p.props.max }),
    }),
  }),
  agent: { actions: (api) => api.actions() },
});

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
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

export interface TextAreaProps extends Omit<TextFieldProps, "type" | "onSubmit" | "leadingIcon" | "trailingIcon" | "prefix" | "suffix" | "clearable" | "revealPassword"> {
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
  const inst = FieldPrimitive.use(() => props);
  const revealed = createSignal(false);
  const hasError = () => (props.error ?? "") !== "";
  const hasDescription = () => (props.description ?? "") !== "";
  const showFooter = () => hasError() || hasDescription() || Boolean(props.maxLength);
  const showReveal = () => !props.multiline && props.type === "password" && props.revealPassword !== false;
  const hasAffordances = () =>
    !props.multiline &&
    Boolean(props.leadingIcon || props.trailingIcon || props.prefix || props.suffix || props.clearable || showReveal());
  const effectiveType = () => (props.type === "password" && revealed() ? "text" : props.type);
  const canClear = () =>
    Boolean(props.clearable) &&
    inst.state().value.length > 0 &&
    !inst.state().disabled &&
    !inst.state().readOnly;

  return inst.part("root", {
    id: props.id,
    class: props.class,
    label: props.label,
    children: [
      <View class="flex-row items-baseline gap-1">
        {inst.part("label", { children: props.label })}
        <Show when={props.required}>
          <Text class="text-red-400 font-bold" hidden>*</Text>
        </Show>
      </View>,
      <Show
        when={hasAffordances()}
        fallback={inst.part(props.multiline ? "area" : "control", {
          rows: props.multiline ? (props.rows ?? 3) : undefined,
          label: props.label,
          description: props.error || props.description,
          placeholder: props.placeholder,
          type: effectiveType(),
          maxLength: props.maxLength,
          autofocus: props.autofocus,
        })}
      >
        <View
          class={`flex-row items-center gap-2 w-full min-h-10 ${INPUT_SURFACE}`}
          invalid={inst.api.invalid() || undefined}
          disabled={inst.state().disabled || undefined}
        >
          <Show when={props.leadingIcon}>
            <Icon name={props.leadingIcon!} class="size-4 text-zinc-400 shrink-0" />
          </Show>
          <Show when={props.prefix}>
            <Text class="text-sm text-zinc-400 whitespace-nowrap shrink-0">{props.prefix}</Text>
          </Show>
          {inst.part("control", {
            class: "flex-1 min-w-0 bg-transparent border-0 p-0 min-h-0 focus-visible:outline-0",
            label: props.label,
            description: props.error || props.description,
            placeholder: props.placeholder,
            type: effectiveType(),
            secret: props.type === "password" ? !revealed() : undefined,
            maxLength: props.maxLength,
            autofocus: props.autofocus,
          })}
          <Show when={props.suffix}>
            <Text class="text-sm text-zinc-400 whitespace-nowrap shrink-0">{props.suffix}</Text>
          </Show>
          <Show when={canClear()}>
            <Button
              variant="ghost-muted"
              size="sm"
              class="min-h-0 px-1 py-0.5"
              label={t("control.field.clear")}
              onPress={(e) => void inst.api.set("", { reason: "clear", event: e })}
            >
              <Icon name="close" class="size-3.5" />
            </Button>
          </Show>
          <Show when={showReveal()}>
            <Button
              variant="ghost-muted"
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
            <Icon name={props.trailingIcon!} class="size-4 text-zinc-400 shrink-0" />
          </Show>
        </View>
      </Show>,
      <Show when={showFooter()}>
        <View class="flex-row items-start gap-2">
          <Show
            when={hasError()}
            fallback={
              <Show when={hasDescription()}>
                {inst.part("description", { children: props.description })}
              </Show>
            }
          >
            {inst.part("error", { children: props.error })}
          </Show>
          <Show when={props.maxLength}>
            {inst.part("count", {
              max: props.maxLength ?? 0,
              children: () => `${formatNumber(inst.state().value.length)} / ${formatNumber(props.maxLength ?? 0)}`,
            })}
          </Show>
        </View>
      </Show>,
    ],
  });
}

/** Single-line text input field with optional icons, prefix/suffix, and clear button. */
export function TextField(props: TextFieldProps): UiChild {
  return <FieldShell {...props} />;
}

/** Multi-line text input area. */
export function TextArea(props: TextAreaProps): UiChild {
  return <FieldShell {...props} multiline />;
}
