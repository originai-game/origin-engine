import { Show, Text, View, apiEvent, createChange, definePrimitive, formatNumber, type ChangeDetails, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface FieldOptions {
  /** The value. Given, the game owns it and writes back each `onValueChange`. Left out, the field keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  /** What is wrong with the value; non-empty marks the field invalid. */
  error?: string | undefined;
  /** Marks the field invalid without words (the error is shown elsewhere). */
  invalid?: boolean | undefined;
  /** The most characters it takes; shows a count of them under the field. */
  maxLength?: number | undefined;
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  /** A mark after the label; the game still checks the value. */
  required?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Enter in a single-line field, or the semantic submit operation. */
  onSubmit?: ((e: UiEvent) => void) | undefined;
}

/**
 * A labelled text field's primitive (ui-sdk's `fieldPrimitive` and its
 * text field): `Root` (the group, `data-invalid` and `data-disabled`),
 * `Label`, `Control` and `Area` (the single- and multi-line text `Input`: typing reports the value, cut to
 * `maxLength`; Enter submits a single-line one; it says it is invalid and
 * is described by the error or the description), `Description`, `Error`
 * (role alert) and `Count` (the characters typed of `maxLength`).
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
    label: slot({ render: "text" }),
    control: slot({ render: "input", pack: "frame", class: "w-full", attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }), key: (e, c) => { if (e.key === "Enter") c.api.submit(e); } } }),
    area: slot({ render: "input", pack: "area", class: "w-full", attrs: (s, p) => ({ value: s.value, invalid: p.api.invalid(), disabled: s.disabled, readOnly: s.readOnly, required: s.required, multiline: true }), on: { change: (e, c) => void c.api.set(e.value, { reason: "input", event: e }) } }),
    description: slot({ render: "text", pack: "hint", class: "grow shrink basis-0" }),
    error: slot({ render: "text", class: "grow shrink basis-0", attrs: () => ({ role: "alert" }) }),
    count: slot<{ max: number }>({
      render: "text",
      pack: "hint",
      class: "shrink-0 tabular-nums data-over:text-danger",
      state: (s, p) => ({ over: s.value.length >= p.props.max }),
    }),
  }),
  agent: { actions: (api) => api.actions() },
});

export interface TextFieldProps extends FieldOptions {
  /** The field's visible label, also its name for screen readers. */
  label: string;
  placeholder?: string | undefined;
  /** A line under the field explaining it; replaced by `error` while there is one. */
  description?: string | undefined;
  type?: "text" | "password" | "number" | "email" | "url" | "tel" | "search" | undefined;
  autofocus?: boolean | undefined;
  /** A stable id: the probe's `#id`, and with no `value` its own text is checkpointed. */
  id?: string | undefined;
  /** Classes after the field group's own. */
  class?: string | undefined;
}

export interface TextAreaProps extends Omit<TextFieldProps, "type" | "onSubmit"> {
  /** Lines tall at least (default 3). */
  rows?: number | undefined;
}

function FieldShell(props: TextAreaProps & { type?: TextFieldProps["type"]; multiline?: boolean | undefined; onSubmit?: ((e: UiEvent) => void) | undefined }): UiChild {
  const inst = FieldPrimitive.use(() => props);
  const hasError = () => (props.error ?? "") !== "";
  return inst.part("root", {
    class: props.class,
    label: props.label,
    children: [
      <View class="flex-row items-baseline gap-1">
        {inst.part("label", { children: props.label })}
        <Show when={props.required}>
          <Text class="text-danger font-bold" hidden>*</Text>
        </Show>
      </View>,
      inst.part(props.multiline ? "area" : "control", {
        rows: props.multiline ? (props.rows ?? 3) : undefined,
        label: props.label,
        description: props.error || props.description,
        placeholder: props.placeholder,
        type: props.type,
        maxLength: props.maxLength,
        autofocus: props.autofocus,
      }),
      <Show when={inst.api.invalid() || props.description || props.maxLength}>
        <View class="flex-row items-start gap-2">
          <Show when={hasError()} fallback={inst.part("description", { children: props.description ?? "" })}>
            {inst.part("error", { children: props.error })}
          </Show>
          <Show when={props.maxLength}>
            {inst.part("count", { max: props.maxLength ?? 0, children: () => `${formatNumber(inst.state().value.length)} / ${formatNumber(props.maxLength ?? 0)}` })}
          </Show>
        </View>
      </Show>,
    ],
  });
}

/**
 * A labelled single-line text field, the `FieldPrimitive` dressed by the
 * pack: the label (`Field.label`, with a required mark), the field box
 * (`Field.frame`, every state), and under it the description
 * (`Field.hint`), or the error while there is one (`Field.error`), and a
 * character count when it has a `maxLength`.
 */
export function TextField(props: TextFieldProps): UiChild {
  return <FieldShell {...props} />;
}

/** A labelled multi-line text field, as TextField, `rows` lines tall at least (`Field.area`). */
export function TextArea(props: TextAreaProps): UiChild {
  return <FieldShell {...props} multiline />;
}

const change = () => {};

export const ground = "panel";

export const fixtures: Record<string, Partial<TextFieldProps>> = {
  default: { label: "Display name", placeholder: "Your name", value: "", onValueChange: change },
  described: { label: "Clan tag", description: "2 to 5 letters.", value: "NYX", maxLength: 5, required: true, onValueChange: change },
  error: { label: "Email", value: "nyx@", error: "Enter a full address.", type: "email", onValueChange: change },
  disabled: { label: "Server", value: "eu-west", disabled: true },
  readonly: { label: "Account", value: "0037", readOnly: true },
};
