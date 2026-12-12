// The folio's entry list: a listbox built from og.ui behaviours, one tab stop whose arrows,
// Home, End, d-pad and stick rove among the entries, and whose Enter, pad A, click or touch
// picks the entry the inspector reads.
import { createChange, createRovingFocus, definePrimitive, type ChangeDetails } from "@origingame/engine/ui";

interface FolioListOptions {
  items: readonly string[];
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  label?: string | undefined;
}

export const FolioList = definePrimitive({
  name: "FolioList",
  state: (o: FolioListOptions) => ({ value: o.value ?? o.defaultValue ?? "", focused: null as string | null }),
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
