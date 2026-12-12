import { createChange, createRovingFocus, definePrimitive, type ChangeDetails } from "@origingame/engine/ui";

export interface ListboxOptions {
  /** Unique Listbox.Item ids, in display order. */
  items: readonly string[];
  /** Controlled selection, independent of keyboard focus. */
  value?: string | undefined;
  /** Initial selection when uncontrolled. */
  defaultValue?: string | undefined;
  /** Reports the id picked and which input selected it. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** Accessible name for the list. */
  label?: string | undefined;
}

/**
 * Select one entry without changing selection as focus moves. Arrows, Home, End and the pad
 * move focus within one tab stop; Enter, pad A, click or touch select the focused entry.
 * `<Listbox.Root items={ids} value={selected()} onValueChange={select}><Listbox.Item id="map">…</Listbox.Item></Listbox.Root>`
 *
 * Also known as: listbox, selectable list, journal entries, evidence list
 */
export const Listbox = definePrimitive({
  name: "Listbox",
  state: (o: ListboxOptions) => ({ value: o.value ?? o.defaultValue ?? "", focused: null as string | null }),
  sync: ["value"],
  api: (ctx) => {
    const change = createChange(ctx);
    const roving = createRovingFocus(ctx.store, { keys: () => ctx.options().items });
    return { roving, pick: (id: string) => change("value", id, { reason: "item-press" }) };
  },
  slots: (slot) => ({
    root: slot({ role: "listbox", class: "flex-col gap-2", use: (api) => [api.roving.group] }),
    item: slot<{ id: string }>({
      role: "option",
      focus: "roving",
      use: (api) => [api.roving.item],
      props: { id: "key" },
      class: "flex-row gap-3 p-2 rounded-control",
      attrs: (s, p) => ({ selected: s.value === p.key }),
      press: (_e, c) => {
        c.api.pick(c.key);
      },
    }),
  }),
  agent: { actions: ["pick"] },
});
