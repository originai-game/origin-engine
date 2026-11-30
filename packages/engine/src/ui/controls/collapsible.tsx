import { For, Icon, Text, createChange, createDisclosure, createRovingFocus, definePrimitive, packClass, type ChangeDetails, type UiChild } from "@origingame/engine/ui";

export interface CollapsibleOptions {
  /** Its content is shown. Given, the game owns it: a press on the header reports the next value with `onOpenChange`. Left out, it keeps its own, from `defaultOpen`. */
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  disabled?: boolean | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The collapsible's primitive (ui-sdk's `collapsiblePrimitive`): `Root`
 * (says whether it is expanded), `Trigger` (the header, a button that
 * toggles it), `Chevron` and `Panel` (role region, present while open),
 * on `createDisclosure`.
 */
export const CollapsiblePrimitive = definePrimitive({
  name: "Collapsible",
  options: { open: "boolean", defaultOpen: "boolean", disabled: "boolean", onOpenChange: "callback" },
  state: (o: CollapsibleOptions) => ({ open: o.open ?? o.defaultOpen ?? false, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.open === undefined ? {} : { open: o.open }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const setOpen = (open: boolean, why = {}) => change("open", open, why);
    return {
      ...createDisclosure({ open: () => ctx.store().open, setOpen, disabled: () => ctx.store().disabled }),
      expand: () => setOpen(true, { reason: "imperative" }),
      collapse: () => setOpen(false, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "group/collapsible flex-col", attrs: (s) => ({ expanded: s.open }) }),
    trigger: slot({ role: "button", focus: "self", use: (api) => [api.trigger] }),
    chevron: slot({ render: "icon", attrs: () => ({ name: "chevronDown" }) }),
    panel: slot({ present: (s) => s.open, use: (api) => [api.panel] }),
  }),
  agent: { actions: ["expand", "collapse"] },
});

export interface CollapsibleProps extends CollapsibleOptions {
  /** The header's text. */
  title: string;
  /** A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. */
  id?: string | undefined;
  /** Classes of the document that uses it. */
  class?: string | undefined;
  children?: any;
}

/**
 * A section whose content is shown or left out (NSH base's
 * `Collapsible`), the `CollapsiblePrimitive` dressed by the pack: the
 * header (`Collapsible.trigger`), the chevron that turns
 * (`Collapsible.chevron`) and the content, which enters and leaves by
 * `Collapsible.panel`.
 */
export function Collapsible(props: CollapsibleProps): UiChild {
  return (
    <CollapsiblePrimitive.Root open={props.open} defaultOpen={props.defaultOpen} disabled={props.disabled} onOpenChange={props.onOpenChange} id={props.id} class={props.class}>
      <CollapsiblePrimitive.Trigger>
        <Text class="@Layout.viewport">{props.title}</Text>
        <CollapsiblePrimitive.Chevron />
      </CollapsiblePrimitive.Trigger>
      <CollapsiblePrimitive.Panel label={props.title}>{props.children}</CollapsiblePrimitive.Panel>
    </CollapsiblePrimitive.Root>
  );
}

export interface AccordionSection {
  value: string;
  title: string;
  disabled?: boolean | undefined;
  /** What it shows while open. */
  content: () => any;
}

export interface AccordionOptions {
  /** The open sections' values. Given, the game owns them: a press reports the next list with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: readonly string[] | undefined;
  defaultValue?: readonly string[] | undefined;
  sections: readonly AccordionSection[];
  /** Several may be open at once; otherwise opening one closes the others. */
  multiple?: boolean | undefined;
  onValueChange?: ((value: string[], details: ChangeDetails) => void) | undefined;
}

/**
 * The accordion's primitive (ui-sdk's `accordionPrimitive`): `Root`, one
 * roving group whose arrows, Home and End move between the headers, and
 * `Item` (one section, keyed by `value`), whose `Trigger`, `Chevron` and
 * `Panel` are a collapsible's.
 */
export const AccordionPrimitive = definePrimitive({
  name: "Accordion",
  options: { value: "list", defaultValue: "list", sections: "list", multiple: "boolean", onValueChange: "callback" },
  state: (o: AccordionOptions) => ({ value: [...(o.value ?? o.defaultValue ?? [])], focused: null as string | null }),
  sync: (o) => (o.value === undefined ? {} : { value: [...o.value] }),
  api: (ctx) => {
    const change = createChange(ctx);
    const set = (value: string, open: boolean, why = {}) => {
      const now = ctx.store.peek().value;
      if (ctx.options().sections.find((s) => s.value === value)?.disabled) return false;
      const rest = ctx.options().multiple ? now.filter((x) => x !== value) : [];
      return change("value", open ? [...rest, value] : rest, why);
    };
    return {
      roving: createRovingFocus(ctx.store, {
        keys: () => ctx.options().sections.map((s) => s.value),
        skip: (k) => ctx.options().sections.find((s) => s.value === k)?.disabled === true,
      }),
      set,
      expand: (value: string) => set(value, true, { reason: "imperative" }),
      collapse: (value: string) => set(value, false, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "flex-col", use: (api) => [api.roving.group] }),
    item: slot<{ value: string }>({ class: "group/collapsible flex-col", attrs: (s, p) => ({ expanded: s.value.includes(p.key) }) }),
    trigger: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "button",
      focus: "roving",
      attrs: (s, p) => ({ expanded: s.value.includes(p.key), disabled: p.props.disabled }),
      use: (api) => [api.roving.item],
      press: (e, c) => {
        c.api.set(c.key, !c.state.value.includes(c.key), { reason: "trigger-press", event: e });
      },
    }),
    panel: slot<{ value: string }>({ role: "region", present: (s, p) => s.value.includes(p.key) }),
  }),
  agent: { actions: ["expand", "collapse"] },
});

export interface AccordionProps extends AccordionOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own state is checkpointed. */
  id?: string | undefined;
  /** Classes of the document that uses it. */
  class?: string | undefined;
}

/**
 * Stacked sections that expand and collapse (NSH base's `Accordion`), one
 * at a time unless `multiple`, the `AccordionPrimitive` dressed as
 * collapsibles in the pack's `Accordion.item`; the arrows move between
 * their headers.
 */
export function Accordion(props: AccordionProps): UiChild {
  return (
    <AccordionPrimitive.Root {...props}>
      <For each={props.sections} key={(s) => s.value}>
        {(s) => (
          <AccordionPrimitive.Item value={s().value}>
            <AccordionPrimitive.Trigger value={s().value} disabled={s().disabled} class={packClass("Collapsible", "trigger")}>
              <Text class="@Layout.viewport">{s().title}</Text>
              <Icon name="chevronDown" class={packClass("Collapsible", "chevron")} />
            </AccordionPrimitive.Trigger>
            <AccordionPrimitive.Panel value={s().value} label={s().title} class={packClass("Collapsible", "panel")}>
              {s().content()}
            </AccordionPrimitive.Panel>
          </AccordionPrimitive.Item>
        )}
      </For>
    </AccordionPrimitive.Root>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

const change = () => {};

export const fixtures: Record<string, Partial<CollapsibleProps>> = {
  open: { open: true, title: "Rewards", onOpenChange: change, children: () => <Text>300 gold, a rare chest and 2 hero shards.</Text> },
  closed: { open: false, title: "Rules", onOpenChange: change, children: () => <Text>Hidden.</Text> },
};
