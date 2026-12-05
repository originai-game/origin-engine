// The UI gallery's composed components: three game components built only from og.ui behaviors with
// definePrimitive (an inventory grid that drags items between bag and equip slots, a radial wheel,
// a searchable item list), no hand-written focus, keys or pointer code. They show what a game
// composes when the built-ins lack a component. Not shipped: the gallery copies it into its project.
import {
  For, Icon, Scroll, Show, Text, View, createChange, createDragDrop, createGridFocus, createListbox, createRadial, definePrimitive,
  type ListItem, type UiChild,
} from "@origingame/engine/ui";

// ── inventory: createGridFocus + createDragDrop ─────────────────────────────

interface Item { id: string; name: string; icon: string; kind: "helmet" | "weapon" | "potion" | "gem" }

const ITEMS: Record<string, Item> = {
  helm: { id: "helm", name: "Iron helm", icon: "shield", kind: "helmet" },
  bow: { id: "bow", name: "Longbow", icon: "star", kind: "weapon" },
  potion: { id: "potion", name: "Potion", icon: "heart", kind: "potion" },
  gem: { id: "gem", name: "Ruby", icon: "gem", kind: "gem" },
  sword: { id: "sword", name: "Iron sword", icon: "star", kind: "weapon" },
};

const BAG = Array.from({ length: 12 }, (_, i) => `bag/${i}`);
const EQUIP = ["equip/head", "equip/weapon"];

interface InventoryOptions {
  /** Where each item sits, by slot id (`bag/3`, `equip/head`). */
  defaultSlots: Record<string, string>;
  /** A slot whose drag is shown carried, for the gallery. */
  carrying?: string | undefined;
}

const Inventory = definePrimitive({
  name: "Inventory",
  options: { defaultSlots: "value", carrying: "string" },
  state: (o: InventoryOptions) => ({
    slots: { ...o.defaultSlots } as Record<string, string>,
    carrying: o.carrying ?? (null as string | null),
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
      // The equip slots take only their kind; the bag takes anything.
      accept: ({ item, to }) => to.container !== "equip" || (to.slot === "head" ? ITEMS[item]?.kind === "helmet" : ITEMS[item]?.kind === "weapon"),
      onMove: ({ item, from, to, swapped }, why) => {
        const next = { ...ctx.store.peek().slots };
        delete next[`${from.container}/${from.slot}`];
        next[`${to.container}/${to.slot}`] = item;
        if (swapped) next[`${from.container}/${from.slot}`] = swapped;
        change("slots", next, why);
      },
      onCarry: (item) => ctx.store.set({ carrying: item }),
    });
    const grid = createGridFocus(ctx.store, { rows: () => [EQUIP, BAG.slice(0, 4), BAG.slice(4, 8), BAG.slice(8, 12)] });
    return { drag, grid, item: (slot: string) => ITEMS[ctx.store().slots[slot] ?? ""] };
  },
  slots: (slot) => ({
    // Every surface is a slot each pack already draws, named with a dotted `pack`: the panel, its title and inside, the item slots.
    root: slot({ pack: "Panel.window", class: "p-panel w-fit", use: (api) => [api.grid.group] }),
    body: slot({ pack: "Panel.body" }),
    title: slot({ pack: "Panel.title", render: "text" }),
    caption: slot({ render: "text", class: "text-sm font-bold uppercase tracking-label text-fg-muted" }),
    row: slot({ class: "flex-row gap-2" }),
    slot: slot<{ id: string }>({
      pack: "Slot.frame",
      class: "relative flex items-center justify-center size-slot transition duration-instant data-carried:opacity-dim data-accepts:shadow-glow data-accepts:shadow-success data-accepts:scale-105 data-refuses:opacity-dim data-refuses:grayscale",
      attrs: (s, p) => {
        const it = p.api.item(p.key);
        const c = s.carrying;
        // The gallery's frozen carry: light the slots it would be accepted in.
        const verdict = c && c !== it?.id ? (p.api.drag.allowed(c, p.key) ? { "data-accepts": true } : { "data-refuses": true }) : {};
        return { label: it ? it.name : `Empty ${p.key.replace("/", " ")}`, ...verdict, "data-carried": (c !== null && it?.id === c) || undefined };
      },
      use: (api) => [api.drag.slot, api.grid.cell],
    }),
  }),
  agent: { actions: [] },
});

function InventorySheet(props: InventoryOptions): UiChild {
  const inst = Inventory.use(() => props);
  const cell = (id: string) =>
    inst.part("slot", {
      id,
      children: (
        <Show when={inst.api.item(id)} fallback={<Text class="text-2xs font-semibold uppercase tracking-label">{id.startsWith("equip/") ? id.slice(6) : ""}</Text>}>
          {(it) => <Icon name={it().icon} class="size-icon-xl" />}
        </Show>
      ),
    });
  return inst.part("root", {
    label: "Inventory",
    children: inst.part("body", {
      children: [
        inst.part("title", { children: "Inventory" }),
        inst.part("caption", { children: "Equipped" }),
        inst.part("row", { children: EQUIP.map(cell) }),
        inst.part("caption", { children: "Bag" }),
        ...[0, 1, 2].map((r) => inst.part("row", { children: BAG.slice(r * 4, r * 4 + 4).map(cell) })),
      ],
    }),
  });
}

// ── radial: createRadial ────────────────────────────────────────────────────

const EMOTES = ["Wave", "Cheer", "Laugh", "Thanks", "Sorry", "Help", "Follow", "Wait"];
const ICONS = ["star", "heart", "gem", "shield", "close", "play", "chevronRight", "lock"];

const Wheel = definePrimitive({
  name: "Wheel",
  options: { defaultHighlighted: "number" },
  state: (o: { defaultHighlighted?: number | undefined }) => ({ highlighted: o.defaultHighlighted ?? (null as number | null), picked: null as number | null }),
  api: (ctx) =>
    createRadial({
      count: () => EMOTES.length,
      highlighted: () => ctx.store().highlighted,
      setHighlighted: (i) => ctx.store.set({ highlighted: i }),
      onPick: (i) => ctx.store.set({ picked: i }),
    }),
  slots: (slot) => ({
    // The wheel stands in the pack's panel; a sector is the pack's row, and the lit one its selected row.
    root: slot({ pack: "Panel.window", class: "relative size-7xl p-panel", use: (api) => [api.wheel] }),
    sector: slot<{ value: number }>({
      pack: "Row.frame",
      variant: (s, p) => (s.highlighted === Number(p.key) ? "selected" : undefined),
      variants: ["selected"],
      class: "absolute flex-col items-center justify-center gap-1 size-xl -translate-x-1/2 -translate-y-1/2 text-xs font-semibold transition duration-instant data-highlighted:scale-110",
      attrs: (_s, p) => {
        // Radius and centre in percent of the wheel, so the sectors follow its size role.
        const [x, y] = p.api.place(Number(p.key), 35);
        return { style: { left: `${50 + x}%`, top: `${50 + y}%` } };
      },
      use: (api) => [api.item],
    }),
    hub: slot({ pack: "Plate.frame", class: "absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex items-center justify-center size-xxl text-sm font-bold" }),
  }),
});

function WheelSheet(props: { defaultHighlighted?: number | undefined }): UiChild {
  const inst = Wheel.use(() => props);
  return inst.part("root", {
    label: "Emotes",
    children: [
      ...EMOTES.map((name, i) => inst.part("sector", { value: i, label: name, children: [<Icon name={ICONS[i]!} class="size-icon" />, <Text>{name}</Text>] })),
      inst.part("hub", { children: <Text>{() => (inst.state().highlighted !== null ? EMOTES[inst.state().highlighted!] : "Emote")}</Text> }),
    ],
  });
}

// ── searchable list: createListbox ──────────────────────────────────────────

const LOOT: ListItem[] = [
  { value: "potion", label: "Health potion", keywords: ["heal"], group: "Consumables" },
  { value: "elixir", label: "Mana elixir", group: "Consumables" },
  { value: "bow", label: "Longbow", group: "Weapons" },
  { value: "bomb", label: "Smoke bomb", group: "Consumables" },
  { value: "boots", label: "Boots of haste", group: "Armour" },
  { value: "helm", label: "Iron helm", group: "Armour" },
];

const Finder = definePrimitive({
  name: "Finder",
  options: { defaultQuery: "string" },
  state: (o: { defaultQuery?: string | undefined }) => ({ highlighted: null as string | null, query: o.defaultQuery ?? "", picked: null as string | null }),
  api: (ctx) => createListbox(ctx.store, { items: () => LOOT, onPick: (v) => ctx.store.set({ picked: v }) }),
  slots: (slot) => ({
    // The pack's panel, its field, and its rows, the highlighted option its selected row.
    root: slot({ pack: "Panel.window", class: "p-panel w-pane-xs" }),
    body: slot({ pack: "Panel.body" }),
    search: slot({ render: "input", pack: "Field.frame", class: "w-full", use: (api) => [api.input] }),
    option: slot<{ value: string }>({
      pack: "Row.frame",
      variant: (_s, p) => (p.api.highlighted() === p.key ? "selected" : undefined),
      variants: ["selected"],
      class: "flex-row items-center justify-between gap-2 min-h-row px-3 text-sm font-semibold",
      use: (api) => [api.option],
    }),
  }),
});

function FinderSheet(props: { defaultQuery?: string | undefined }): UiChild {
  const inst = Finder.use(() => props);
  return inst.part("root", {
    children: inst.part("body", {
      children: [
        inst.part("search", { label: "Search loot", placeholder: "Search loot" }),
        <Scroll class="max-h-6xl flex-col">
          <View role="listbox" label="Loot" class="flex-col gap-1">
            <For each={inst.api.visible()} key={(i) => i.value}>
              {(i) => inst.part("option", { value: i().value, label: i().label, children: [<Text class="truncate">{i().label}</Text>, <Text class="text-xs font-medium">{i().group ?? ""}</Text>] })}
            </For>
          </View>
        </Scroll>,
      ],
    }),
  });
}

// ── the sheet ───────────────────────────────────────────────────────────────

export interface ComposedSheetProps {
  /** Which state the three show: at rest, or mid-use (a helmet carried, a sector lit, a query typed). */
  state: "rest" | "active";
}

/** The three composed components side by side. */
export function ComposedSheet(props: ComposedSheetProps): UiChild {
  const active = props.state === "active";
  const slots = { "equip/weapon": "sword", "bag/0": "helm", "bag/1": "bow", "bag/2": "potion", "bag/5": "gem" };
  return (
    <View class="flex-row flex-wrap items-center justify-center gap-10 w-full h-full">
      <InventorySheet defaultSlots={slots} carrying={active ? "helm" : undefined} />
      <WheelSheet defaultHighlighted={active ? 2 : undefined} />
      <FinderSheet defaultQuery={active ? "bo" : ""} />
    </View>
  );
}

export const fixtures: Record<string, Partial<ComposedSheetProps>> = {
  rest: { state: "rest" },
  active: { state: "active" },
};
