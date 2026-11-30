// An inventory built only from og.ui behaviors: createGridFocus moves the
// focus over its cells (arrows, d-pad), createDragDrop carries an item from
// the bag to the weapon slot (pointer, confirm, the probe's drag), and the
// root publishes `sort` to agents. No hand-written focus, keys or pointer code.
import { createChange, createDragDrop, createGridFocus, definePrimitive } from "@origingame/engine/ui";

const NAMES: Record<string, string> = { bow: "Longbow", potion: "Potion", sword: "Iron sword" };
const KIND: Record<string, string> = { bow: "weapon", sword: "weapon", potion: "potion" };
export const CELLS = ["equip/weapon", "bag/0", "bag/1", "bag/2"];

export const Loadout = definePrimitive({
  name: "Loadout",
  options: { defaultSlots: "value" },
  state: (o: { defaultSlots: Record<string, string> }) => ({
    slots: { ...o.defaultSlots } as Record<string, string>,
    focused: null as string | null,
    focusAsk: null as { key: string; ask: string } | null,
  }),
  api: (ctx) => {
    const change = createChange(ctx);
    const where = (item: string) => Object.entries(ctx.store.peek().slots).find(([, v]) => v === item)?.[0];
    const split = (id: string) => ({ container: id.slice(0, id.indexOf("/")), slot: id.slice(id.indexOf("/") + 1) });
    const drag = createDragDrop({
      placeOf: (item) => { const at = where(item); return at ? split(at) : undefined; },
      occupant: (p) => ctx.store().slots[`${p.container}/${p.slot}`],
      accept: ({ item, to }) => to.container !== "equip" || KIND[item] === "weapon",
      onMove: ({ item, from, to, swapped }, why) => {
        const next = { ...ctx.store.peek().slots };
        delete next[`${from.container}/${from.slot}`];
        next[`${to.container}/${to.slot}`] = item;
        if (swapped) next[`${from.container}/${from.slot}`] = swapped;
        change("slots", next, why);
      },
    });
    const grid = createGridFocus(ctx.store, { rows: () => [["equip/weapon"], ["bag/0", "bag/1", "bag/2"]] });
    /** Packs the bag's items to its front, in name order. */
    const sort = () => {
      const s = ctx.store.peek().slots;
      const bag = ["bag/0", "bag/1", "bag/2"].map((k) => s[k]).filter((v): v is string => !!v).sort();
      const next: Record<string, string> = s["equip/weapon"] ? { "equip/weapon": s["equip/weapon"] } : {};
      bag.forEach((item, i) => { next[`bag/${i}`] = item; });
      change("slots", next, { reason: "imperative" });
    };
    return { drag, grid, sort, label: (cell: string) => NAMES[ctx.store().slots[cell] ?? ""] ?? `Empty ${cell.replace("/", " ")}` };
  },
  slots: (slot) => ({
    root: slot({ role: "grid", class: "flex-col gap-2 p-4", use: (api) => [api.grid.group] }),
    row: slot({ role: "row", class: "flex-row gap-2" }),
    cell: slot<{ id: string }>({
      role: "gridcell",
      pack: "Slot.frame",
      class: "flex items-center justify-center w-3xl h-lg",
      attrs: (_s, p) => ({ label: p.api.label(p.key) }),
      use: (api) => [api.drag.slot, api.grid.cell],
    }),
    name: slot({ render: "text", class: "text-sm text-fg" }),
  }),
  agent: { actions: ["sort"] },
});

export function LoadoutScreen() {
  const inv = Loadout.use(() => ({ id: "inv", defaultSlots: { "bag/0": "potion", "bag/2": "bow" } }));
  const cell = (id: string) => inv.part("cell", { id, children: inv.part("name", { children: () => inv.api.label(id) }) });
  return inv.part("root", {
    label: "Loadout",
    children: [inv.part("row", { children: cell("equip/weapon") }), inv.part("row", { children: CELLS.slice(1).map(cell) })],
  });
}
