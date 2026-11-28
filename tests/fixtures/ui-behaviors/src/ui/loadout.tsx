import type { UiWritable } from "@origingame/engine";
import { Text, createChange, createRovingFocus, definePrimitive, type ChangeDetails } from "@origingame/engine/ui";

interface LoadoutOptions {
  items: readonly string[];
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  label?: string | undefined;
}

export const Loadout = definePrimitive({
  name: "Loadout",
  state: (o: LoadoutOptions) => ({ value: o.value ?? o.defaultValue ?? "", focused: null as string | null }),
  sync: ["value"],
  api: (ctx) => {
    const change = createChange(ctx);
    const roving = createRovingFocus(ctx.store, { keys: () => ctx.options().items });
    return { roving, equip: (id: string) => change("value", id, { reason: "item-press" }) };
  },
  slots: (slot) => ({
    root: slot({ role: "listbox", class: "flex-col gap-2 rounded-control", use: (api) => [api.roving.group] }),
    item: slot<{ id: string }>({
      role: "option",
      focus: "roving",
      use: (api) => [api.roving.item],
      props: { id: "key" },
      class: "flex-row gap-2 p-2 rounded-control",
      variants: ["equipped"],
      attrs: (s, p) => ({ selected: s.value === p.key }),
      variant: (s, p) => (s.value === p.key ? "equipped" : undefined),
      press: (_e, c) => {
        c.api.equip(c.key);
      },
    }),
  }),
  agent: { actions: ["equip"] },
});

export function Demo(props: { picked: UiWritable<{ value: string; source: string }> }) {
  return (
    <Loadout.Root items={["sword", "bow"]} label="Loadout" defaultValue="sword" onValueChange={(v, d) => { props.picked.set({ value: v, source: d.source }); }}>
      <Loadout.Item id="sword"><Text>Sword</Text></Loadout.Item>
      <Loadout.Item id="bow"><Text>Bow</Text></Loadout.Item>
    </Loadout.Root>
  );
}
