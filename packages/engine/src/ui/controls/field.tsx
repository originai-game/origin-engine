import { Icon, Show, Text, View, apiEvent, createChange, createSignal, definePrimitive, formatNumber, packClass, t, type ChangeDetails, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { IconButton } from "./icon-button";
import "./field.en.strings.ts";

export interface FieldOptions {
  /** The value. Given, the game owns it and writes back each `onValueChange`. Left out, the field keeps its own, from `defaultValue`. */
  value?: string | undefined;
  /** Its first text when the field keeps its own (no `value`). Default empty. */
  defaultValue?: string | undefined;
  /** What is wrong with the value; non-empty marks the field invalid. */
  error?: string | undefined;
  /** Marks the field invalid without words (the error is shown elsewhere). */
  invalid?: boolean | undefined;
  /** The most characters it takes (longer text is cut); shows a count of them under the field. 0 or absent: no limit and no count. */
  maxLength?: number | undefined;
  /** It cannot be focused or edited, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** Its text can be read, selected and focused, but not edited. Default false. */
  readOnly?: boolean | undefined;
  /** A mark after the label; the game still checks the value. */
  required?: boolean | undefined;
  /** The player edited the text (or pressed clear): the new text, cut to `maxLength`, and why. Not called while disabled or read only. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Enter in a single-line field, or the semantic submit operation. */
  onSubmit?: ((e: UiEvent) => void) | undefined;
}

/**
 * A labelled text field's primitive (ui-sdk's `fieldPrimitive` and its
 * text field): `Root`, `Label`, `Control`, `Area`, `Description`, `Error`, and `Count`.
 */
export const FieldPrimitive = definePrimitive({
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
    label: slot({ render: "text", class: "leading-snug" }),
    control: slot({ render: "input", pack: "frame", class: "w-full", attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }), key: (e, c) => { if (e.key === "Enter") c.api.submit(e); } } }),
    area: slot({ render: "input", pack: "area", class: "w-full", attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required, multiline: true }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }) } }),
    description: slot({ render: "text", pack: "hint", class: "@Layout.fill" }),
    error: slot({ render: "text", class: "@Layout.fill transition duration-instant ease-out starting:opacity-0 starting:-translate-y-xxs", attrs: () => ({ role: "alert" }) }),
    count: slot<{ max: number }>({
      render: "text",
      pack: "hint",
      class: "@Layout.content tabular-nums data-over:text-danger",
      state: (s, p) => ({ over: s.value.length >= p.props.max }),
    }),
  }),
  agent: { actions: (api) => api.actions() },
});

export interface TextFieldProps extends FieldOptions {
  /** The field's visible label, also its name for screen readers. */
  label: string;
  /** Faint text shown in the field while it is empty (Your name). */
  placeholder?: string | undefined;
  /** A line under the field explaining it; replaced by `error` while there is one. */
  description?: string | undefined;
  /** The kind of text, handed to the platform's text input (its on-screen keyboard): `text` (the default), `password` (hidden as typed), `number`, `email`, `url`, `tel` or `search`. */
  type?: "text" | "password" | "number" | "email" | "url" | "tel" | "search" | undefined;
  /** Optional leading atlas icon inside the field frame. */
  leadingIcon?: string | undefined;
  /** Optional trailing atlas icon inside the field frame. */
  trailingIcon?: string | undefined;
  /** Optional leading text prefix (e.g. `"@"`, `"https://"`). */
  prefix?: string | undefined;
  /** Optional trailing text suffix (e.g. `"ms"`, `"gold"`). */
  suffix?: string | undefined;
  /** Show a clear button when the field has text and is editable. Default false. */
  clearable?: boolean | undefined;
  /** For `type="password"`, show an eye toggle to reveal/hide the password (default true when `type="password"`). */
  revealPassword?: boolean | undefined;
  /** It takes the focus once it shows. Default false. */
  autofocus?: boolean | undefined;
  /** A stable id: the probe's `#id`, and with no `value` its own text is checkpointed. */
  id?: string | undefined;
  /** Classes after the field group's own. */
  class?: string | undefined;
}

export interface TextAreaProps extends Omit<TextFieldProps, "type" | "onSubmit" | "leadingIcon" | "trailingIcon" | "prefix" | "suffix" | "clearable" | "revealPassword"> {
  /** Lines tall at least (default 3). */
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
          <Text class="text-danger font-bold" hidden>*</Text>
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
          class={`flex-row items-center gap-sm w-full transition duration-instant ${packClass("Field", "frame")}`}
          invalid={inst.api.invalid() || undefined}
          disabled={inst.state().disabled || undefined}
        >
          <Show when={props.leadingIcon}>
            <Icon name={props.leadingIcon!} class="size-icon-sm text-fg-muted @Layout.content" />
          </Show>
          <Show when={props.prefix}>
            <Text class="text-sm text-fg-muted whitespace-nowrap @Layout.content">{props.prefix}</Text>
          </Show>
          {inst.part("control", {
            class: "@Layout.viewport min-w-0 bg-transparent bg-none nine-none shadow-none inset-shadow-none inset-ring-0 border-0 p-0 min-h-0 focus-visible:outline-0 focus-visible:inset-ring-0",
            label: props.label,
            description: props.error || props.description,
            placeholder: props.placeholder,
            type: effectiveType(),
            secret: props.type === "password" ? !revealed() : undefined,
            maxLength: props.maxLength,
            autofocus: props.autofocus,
          })}
          <Show when={props.suffix}>
            <Text class="text-sm text-fg-muted whitespace-nowrap @Layout.content">{props.suffix}</Text>
          </Show>
          <Show when={canClear()}>
            <IconButton
              variant="ghost-muted"
              size="sm"
              icon="close"
              label={t("control.field.clear")}
              onPress={(e) => void inst.api.set("", { reason: "clear", event: e })}
            />
          </Show>
          <Show when={showReveal()}>
            <IconButton
              variant="ghost-muted"
              size="sm"
              icon={revealed() ? "eyeOff" : "eye"}
              label={revealed() ? t("control.field.hidePassword") : t("control.field.showPassword")}
              pressed={revealed()}
              onPress={() => revealed.set(!revealed())}
            />
          </Show>
          <Show when={props.trailingIcon}>
            <Icon name={props.trailingIcon!} class="size-icon-sm text-fg-muted @Layout.content" />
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

/**
 * Lets the player type one line of text (a name, a password, a search), holding it as a string, under a label with an optional hint, error and count.
 * A labelled single-line text field supporting leading/trailing icons,
 * prefix/suffix labels, clearable button, and password reveal toggle.
 *
 * Also known as: text input, input box, name entry, search box, password field, edit box.
 */
export function TextField(props: TextFieldProps): UiChild {
  return <FieldShell {...props} />;
}

/**
 * Lets the player type several lines of text (a message, a note, a bio), holding it as a string, under a label with an optional hint, error and count.
 * A labelled multi-line text field, as TextField, `rows` lines tall at least (`Field.area`).
 *
 * Also known as: multiline input, text box, message box, notes field, comment box, chat input.
 */
export function TextArea(props: TextAreaProps): UiChild {
  return <FieldShell {...props} multiline />;
}

const change = () => {};

export const ground = "panel";

export const fixtures: Record<string, Partial<TextFieldProps>> = {
  default: { label: "Display name", placeholder: "Your name", value: "", onValueChange: change },
  described: { label: "Clan tag", description: "2 to 5 letters.", prefix: "[", suffix: "]", value: "NYX", maxLength: 5, required: true, clearable: true, onValueChange: change },
  password: { label: "Password", type: "password", value: "hunter2", leadingIcon: "lock", onValueChange: change },
  error: { label: "Email", value: "nyx@", error: "Enter a full address.", type: "email", onValueChange: change },
  disabled: { label: "Server", value: "eu-west", disabled: true },
  readonly: { label: "Account", value: "0037", readOnly: true },
};
