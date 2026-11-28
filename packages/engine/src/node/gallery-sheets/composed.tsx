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
    root: slot({ class: "flex-col gap-4 p-4 rounded-panel bg-glass text-fg inset-ring-hairline inset-ring-border w-fit", use: (api) => [api.grid.group] }),
    row: slot({ class: "flex-row gap-2" }),
    slot: slot<{ id: string }>({
      class: "relative flex items-center justify-center size-16 rounded-control bg-well inset-ring-hairline inset-ring-border transition duration-instant hover:inset-ring-border-strong focus:inset-ring-regular focus:inset-ring-accent data-carried:opacity-40 data-accepts:inset-ring-regular data-accepts:inset-ring-success data-refuses:opacity-50",
      variant: (_s, p) => (p.key.startsWith("equip/") ? "equip" : undefined),
      variants: ["equip"],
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
        <Show when={inst.api.item(id)} fallback={<Text class="text-2xs uppercase tracking-label text-fg-subtle">{id.startsWith("equip/") ? id.slice(6) : ""}</Text>}>
          {(it) => <Icon name={it().icon} class="size-8" />}
        </Show>
      ),
    });
  return inst.part("root", {
    label: "Inventory",
    children: [
      <Text class="text-sm font-bold uppercase tracking-label text-fg-muted">Equipped</Text>,
      inst.part("row", { children: EQUIP.map(cell) }),
      <Text class="text-sm font-bold uppercase tracking-label text-fg-muted">Bag</Text>,
      ...[0, 1, 2].map((r) => inst.part("row", { children: BAG.slice(r * 4, r * 4 + 4).map(cell) })),
    ],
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
    root: slot({ class: "relative size-80 rounded-capsule bg-glass inset-ring-hairline inset-ring-border", use: (api) => [api.wheel] }),
    sector: slot<{ value: number }>({
      class: "absolute flex-col items-center justify-center gap-1 size-20 -translate-x-1/2 -translate-y-1/2 rounded-capsule bg-layer-3 text-fg-muted text-xs font-semibold transition duration-instant data-highlighted:bg-accent data-highlighted:text-accent-fg data-highlighted:scale-110 data-highlighted:shadow-glow",
      attrs: (_s, p) => {
        const [x, y] = p.api.place(Number(p.key), 112);
        return { style: { left: `${160 + x}px`, top: `${160 + y}px` } };
      },
      use: (api) => [api.item],
    }),
    hub: slot({ class: "absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex items-center justify-center size-24 rounded-capsule bg-layer-2 text-sm font-bold text-fg" }),
  }),
});

function WheelSheet(props: { defaultHighlighted?: number | undefined }): UiChild {
  const inst = Wheel.use(() => props);
  return inst.part("root", {
    label: "Emotes",
    children: [
      ...EMOTES.map((name, i) => inst.part("sector", { value: i, label: name, children: [<Icon name={ICONS[i]!} class="size-6" />, <Text>{name}</Text>] })),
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
    root: slot({ class: "flex-col gap-2 w-96 p-3 rounded-panel bg-glass text-fg inset-ring-hairline inset-ring-border" }),
    search: slot({
      render: "input",
      class: "w-full min-h-11 px-3 rounded-field bg-well text-base text-fg inset-ring-hairline inset-ring-border placeholder:text-fg-subtle focus:inset-ring-regular focus:inset-ring-accent",
      use: (api) => [api.input],
    }),
    option: slot<{ value: string }>({
      class: "flex-row items-center justify-between gap-2 min-h-11 px-3 rounded-control text-sm font-semibold text-fg data-highlighted:bg-accent data-highlighted:text-accent-fg",
      use: (api) => [api.option],
    }),
  }),
});

function FinderSheet(props: { defaultQuery?: string | undefined }): UiChild {
  const inst = Finder.use(() => props);
  return inst.part("root", {
    children: [
      inst.part("search", { label: "Search loot", placeholder: "Search loot" }),
      <Scroll class="max-h-72 flex-col">
        <View role="listbox" label="Loot" class="flex-col gap-0.5">
          <For each={inst.api.visible()} key={(i) => i.value}>
            {(i) => inst.part("option", { value: i().value, label: i().label, children: [<Text class="truncate">{i().label}</Text>, <Text class="text-xs opacity-70">{i().group ?? ""}</Text>] })}
          </For>
        </View>
      </Scroll>,
    ],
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
