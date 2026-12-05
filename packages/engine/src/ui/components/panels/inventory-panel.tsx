import type { Texture } from "@origingame/engine";
import { For, Icon, Show, Text, View, apiEvent, createMemo, createSignal, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { SegmentedControl } from "../../controls/segmented-control";
import { Switch } from "../../controls/switch";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { EmptyState } from "../base/empty-state";
import { GameTile } from "../base/game-tile";
import { RpgBackpack, type RpgBackpackItem } from "./backpack";
import { RpgItemCard, type RpgItemCardProps } from "./item-card";
import "./inventory-panel.en.strings.ts";

const RARITY_RANK: Record<string, number> = {
  mythic: 6,
  legendary: 5,
  epic: 4,
  rare: 3,
  uncommon: 2,
  common: 1,
};

export type InventorySortKey = "rarity" | "name" | "recent";

/** One item in the inventory: a backpack item with its category, detail card and comparison. */
export interface InventoryItem extends RpgBackpackItem {
  /** Category tab id (e.g. "gear", "armour", "use", "mat"); omitted shows the item under every tab. */
  category?: string;
  /** Optional item card detail data for the right-hand inspector pane; each field left out comes from the item (name, icon, texture, rarity; kind falls back to the rarity; buttons Equip or Unequip and Drop). */
  card?: Partial<Omit<RpgItemCardProps, "class" | "onEquip" | "onDiscard">>;
  /** Name of the currently equipped item in the same slot; with `compare` on and the item not equipped it shows the comparison banner and the card's deltas, else the deltas are hidden. */
  compareName?: string;
}

/** One equipped slot in the loadout strip. */
export interface InventoryLoadoutSlot {
  /** Stable key. */
  id: string;
  /** The slot's name (Weapon, Ring), read out when `name` is empty. */
  slotLabel: string;
  /** The equipped item's id in `items`; pressing the slot selects it. Omitted, the slot does nothing when pressed. */
  itemId?: string;
  /** Atlas icon of the equipped item; with no icon and no texture the slot shows empty. */
  icon?: string;
  /** The equipped item's name, read out as the slot's label. */
  name?: string;
  /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; unknown is common. */
  rarity?: string;
  /** Item art drawn in place of the icon; absent or 0 shows the icon. */
  texture?: Texture | 0;
}

export interface InventoryPanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading for the backpack grid (default "Inventory"). */
  title?: string;
  /** Small kicker above the heading; omitted or empty hides it. */
  kicker?: string;
  /** Category tabs for filtering the backpack grid, each { id, label, count }; an id of `"all"` shows every item. Empty hides the tab row. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** Controlled active tab id; omitted, the panel tracks it itself from the first tab (or `"all"`). */
  tab?: string;
  /** Items in the backpack with optional rich `card` metadata for inspection/compare. */
  items: ReadonlyArray<InventoryItem>;
  /** Compact equipped loadout summary strip above the grid; omitted or empty hides it. */
  loadout?: ReadonlyArray<InventoryLoadoutSlot>;
  /** Controlled selected item id; omitted, the panel tracks it itself. An unknown id falls back to the first shown item. */
  selected?: string;
  /** Controlled sort mode: `"rarity"` (mythic first, the default), `"name"` (alphabetical) or `"recent"` (the order of `items`). */
  sort?: InventorySortKey;
  /** Controlled compare-against-equipped toggle; omitted, the panel tracks it itself, starting on. */
  compare?: boolean;
  /** Capacity readout (`"12 / 36 slots"`); omitted or empty hides it. */
  capacity?: string;
  /** Carry weight readout (`"92.4 / 120"`); omitted or empty hides the weight footer. */
  weight?: string;
  /** Carry weight as a 0..1 fraction of the limit; above 1 is overburdened. Default 0. */
  load?: number;
  /** Gold / purse display string; omitted or empty hides it. */
  gold?: string;
  /** An item tile, or a loadout slot with an `itemId`, pressed: the event and the item's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** A category picked, by its tab or by the panel's own previous/next cycling: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The previous-category bumper or `tabPrev` action: the event only. Omitted, the panel steps to the previous tab itself (wrapping) and reports `onChoosetab`. */
  onTabPrev?: (e: UiEvent, key?: string) => void;
  /** The next-category bumper or `tabNext` action: the event only. Omitted, the panel steps to the next tab itself (wrapping) and reports `onChoosetab`. */
  onTabNext?: (e: UiEvent, key?: string) => void;
  /** A sort mode picked: the event and the mode. */
  onSort?: (e: UiEvent, sort: InventorySortKey) => void;
  /** The compare switch flipped: the event and the new state. */
  onToggleCompare?: (e: UiEvent, compare: boolean) => void;
  /** The item card's main button (Equip, Unequip, Use) or `details` action: the event and the selected item's id. */
  onEquip?: (e: UiEvent, key?: string) => void;
  /** The item card's second button (Drop): the event and the selected item's id. */
  onDiscard?: (e: UiEvent, key?: string) => void;
  /** A backpack tile dropped on another: the dragged item's id and the target's. */
  onMove?: (e: UiEvent, move: { dragged: string; target: string }) => void;
}

/**
 * The player's whole inventory: what they carry by category, what they have
 * equipped, and the selected item's details compared with their gear, with
 * equip and drop. A split panel: equipped loadout quick-strip, sort &
 * compare-equipped toolbar, `RpgBackpack` grid on the start side (filtered by
 * tab and sorted here), and a live `RpgItemCard` detail & stat-comparison
 * inspector on the end side.
 *
 * Also known as: inventory screen, bag, items menu, equipment screen, gear screen, stash, loot management.
 */
export function InventoryPanel(props: InventoryPanelProps) {
  const world = useWorld();
  const localTab = createSignal(props.tab ?? props.tabs[0]?.id ?? "all");
  const localSelected = createSignal(props.selected ?? props.items[0]?.id ?? "");
  const localSort = createSignal<InventorySortKey>(props.sort ?? "rarity");
  const localCompare = createSignal(props.compare ?? true);

  const activeTab = () => props.tab ?? localTab();
  const activeSort = () => props.sort ?? localSort();
  const compareOn = () => props.compare ?? localCompare();

  const visibleItems = createMemo(() => {
    const tab = activeTab();
    const sort = activeSort();
    const list = props.items.filter((item) => !tab || tab === "all" || !item.category || item.category === tab);
    if (sort === "recent") return list;
    return [...list].sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name);
      return (RARITY_RANK[b.rarity] ?? 0) - (RARITY_RANK[a.rarity] ?? 0);
    });
  });

  const activeSelectedId = createMemo(() => {
    const picked = props.selected ?? localSelected();
    if (picked && props.items.some((i) => i.id === picked)) return picked;
    return visibleItems()[0]?.id ?? props.items[0]?.id ?? "";
  });

  const selectedItem = createMemo(() => props.items.find((i) => i.id === activeSelectedId()));

  const sortOptions = () => [
    { value: "rarity", label: t("rpg.inventory.sortRarity") },
    { value: "name", label: t("rpg.inventory.sortName") },
    { value: "recent", label: t("rpg.inventory.sortRecent") },
  ];

  return (
    <View
      class={`@container/inventory-panel @Layout.fill w-full flex-col gap-md ${props.class ?? ""}`}
      label={props.title || t("rpg.inventory.title")}
    >
      <View class={`flex-row flex-wrap items-center justify-between gap-md px-md py-sm rounded-card ${packClass("Plate", "frame", "tight")}`}>
        <Show when={(props.loadout ?? []).length > 0}>
          <View class="flex-row flex-wrap items-center gap-sm" role="group" label={t("rpg.inventory.loadout")}>
            <Text class="font-display text-lg font-bold text-gold whitespace-nowrap">
              {t("rpg.inventory.loadout")}
            </Text>
            <View class="flex-row flex-wrap items-center gap-xs">
              <For each={props.loadout ?? []} key={(slot) => slot.id}>
                {(slot) => (
                  <GameTile
                    size="sm"
                    empty={!slot().icon && !slot().texture}
                    icon={slot().icon}
                    image={slot().texture}
                    name={slot().name || slot().slotLabel}
                    rarity={slot().rarity}
                    selected={Boolean(slot().itemId && slot().itemId === activeSelectedId())}
                    equipped={Boolean(slot().icon || slot().texture)}
                    onPress={(e) => {
                      if (slot().itemId) {
                        localSelected.set(slot().itemId!);
                        props.onChoose?.(e, slot().itemId!);
                      }
                    }}
                  />
                )}
              </For>
            </View>
          </View>
        </Show>

        <View class="flex-row flex-wrap items-center gap-md ms-auto">
          <View class="flex-row items-center gap-xs">
            <Text class="text-sm font-semibold text-fg-muted whitespace-nowrap">
              {t("rpg.inventory.sort")}
            </Text>
            <SegmentedControl
              label={t("rpg.inventory.sort")}
              value={activeSort()}
              options={sortOptions()}
              onValueChange={(v, d) => {
                const next = v as InventorySortKey;
                localSort.set(next);
                props.onSort?.(d.event ?? apiEvent(world, "select"), next);
              }}
            />
          </View>
          <View class="flex-row items-center gap-xs">
            <Text class="text-sm font-semibold text-fg-muted whitespace-nowrap">
              {t("rpg.inventory.compare")}
            </Text>
            <Switch
              checked={compareOn()}
              label={t("rpg.inventory.compare")}
              onCheckedChange={(checked, d) => {
                localCompare.set(checked);
                props.onToggleCompare?.(d.event ?? apiEvent(world, "select"), checked);
              }}
            />
          </View>
        </View>
      </View>

      <AdaptiveSplit
        at="md"
        proportion="wide-start"
        class="@Layout.fill"
        gridClass="gap-md"
        start={() => (
          <RpgBackpack
            title={props.title || t("rpg.inventory.title")}
            kicker={props.kicker ?? ""}
            tabs={props.tabs}
            tab={activeTab()}
            items={visibleItems()}
            selected={activeSelectedId()}
            capacity={props.capacity ?? ""}
            weight={props.weight ?? ""}
            load={props.load ?? 0}
            gold={props.gold ?? ""}
            onChoose={(e, key) => {
              if (key) localSelected.set(key);
              props.onChoose?.(e, key);
            }}
            onChoosetab={(e, key) => {
              if (key) localTab.set(key);
              props.onChoosetab?.(e, key);
            }}
            onTabPrev={(e, key) => {
              if (props.onTabPrev) {
                props.onTabPrev(e, key);
              } else if (props.tabs.length > 0) {
                const idx = props.tabs.findIndex((tb) => tb.id === activeTab());
                const prev = props.tabs[(idx - 1 + props.tabs.length) % props.tabs.length]!;
                localTab.set(prev.id);
                props.onChoosetab?.(e, prev.id);
              }
            }}
            onTabNext={(e, key) => {
              if (props.onTabNext) {
                props.onTabNext(e, key);
              } else if (props.tabs.length > 0) {
                const idx = props.tabs.findIndex((tb) => tb.id === activeTab());
                const next = props.tabs[(idx + 1) % props.tabs.length]!;
                localTab.set(next.id);
                props.onChoosetab?.(e, next.id);
              }
            }}
            {...(props.onMove ? { onMove: props.onMove } : {})}
          />
        )}
        end={() => (
          <Show
            when={selectedItem()}
            fallback={
              <View class={`@Layout.fill items-center justify-center p-lg ${packClass("Panel", "frame")}`}>
                <EmptyState icon="bag" title={t("rpg.inventory.emptyInspect")} />
              </View>
            }
          >
            {(item) => {
              const card = () => item().card;
              const showingCompare = () => compareOn() && Boolean(item().compareName) && !item().equipped;
              const stats = () => {
                const rows = card()?.stats ?? [];
                if (showingCompare()) return rows;
                return rows.map((r) => ({ ...r, delta: "", trend: "none", current: "" }));
              };
              const lead = () => {
                const rows = card()?.lead ?? [];
                if (showingCompare()) return rows;
                return rows.map((r) => ({ ...r, delta: "", trend: "none", current: "" }));
              };
              return (
                <View class="@Layout.fill flex-col gap-xs">
                  <Show when={showingCompare()}>
                    <View class={`flex-row items-center justify-between gap-sm px-md py-xs rounded-card ${packClass("Well", "frame")}`}>
                      <View class="flex-row items-center gap-xs @Layout.text">
                        <Icon class="size-icon-xs text-accent @Layout.content" name="shield" />
                        <Text class="text-sm font-semibold text-fg-muted truncate">
                          {t("rpg.inventory.equippedWith", { name: item().compareName! })}
                        </Text>
                      </View>
                      <Badge tone="accent" variant="soft">
                        <Text class="whitespace-nowrap">{t("rpg.inventory.compare")}</Text>
                      </Badge>
                    </View>
                  </Show>
                  <RpgItemCard
                    class="@Layout.fill max-w-full"
                    name={card()?.name ?? item().name}
                    icon={card()?.icon ?? item().icon}
                    art={card()?.art ?? item().texture ?? 0}
                    rarity={card()?.rarity ?? item().rarity}
                    kind={card()?.kind ?? item().rarity}
                    {...(card()?.line !== undefined ? { line: card()!.line } : {})}
                    lead={lead()}
                    stats={stats()}
                    lore={card()?.lore ?? ""}
                    primary={card()?.primary ?? (item().equipped ? t("rpg.inventory.unequip") : t("rpg.inventory.equip"))}
                    secondary={card()?.secondary ?? (item().locked ? "" : t("rpg.inventory.drop"))}
                    canPrimary={card()?.canPrimary ?? !item().broken}
                    canSecondary={card()?.canSecondary ?? !item().locked}
                    {...(card()?.reason !== undefined ? { reason: card()!.reason } : {})}
                    onEquip={(e) => props.onEquip?.(e, item().id)}
                    onDiscard={(e) => props.onDiscard?.(e, item().id)}
                  />
                </View>
              );
            }}
          </Show>
        )}
      />
    </View>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<InventoryPanelProps>> = {
  default: {
    title: "Backpack",
    kicker: "Inventory",
    tab: "all",
    tabs: [
      { id: "all", label: "All", count: 12 },
      { id: "gear", label: "Weapons", count: 4 },
      { id: "armour", label: "Armour", count: 4 },
      { id: "use", label: "Consumables", count: 4 },
    ],
    loadout: [
      { id: "weapon", slotLabel: "Weapon", itemId: "blade", icon: "sword", name: "Emberwake Blade", rarity: "legendary" },
      { id: "offhand", slotLabel: "Shield", itemId: "shield", icon: "shield", name: "Warden Shield", rarity: "epic" },
      { id: "helm", slotLabel: "Helm", itemId: "crown", icon: "crown", name: "Sun Circlet", rarity: "rare" },
      { id: "ring", slotLabel: "Ring", icon: "gem", name: "Moonlit Band", rarity: "rare" },
      { id: "amulet", slotLabel: "Amulet" },
    ],
    items: [
      {
        id: "blade",
        name: "Emberwake Blade",
        icon: "sword",
        count: 1,
        rarity: "legendary",
        equipped: true,
        fresh: false,
        locked: false,
        broken: false,
        category: "gear",
        card: {
          kind: "Legendary · Longsword",
          line: "One-handed · Item level 60",
          lead: [{ id: "dmg", icon: "sword", label: "Attack", value: "248", delta: "", trend: "none", current: "" }],
          stats: [
            { id: "crit", icon: "star", label: "Crit chance", value: "+14%", delta: "", trend: "none", current: "" },
            { id: "fire", icon: "fire", label: "Fire damage", value: "+62", delta: "", trend: "none", current: "" },
          ],
          lore: "Forged in the ember kilns beneath the Ninefold Gate.",
          primary: "Unequip",
          secondary: "",
          canPrimary: true,
          canSecondary: false,
        },
      },
      {
        id: "greatsword",
        name: "Tidebreaker Edge",
        icon: "sword",
        count: 1,
        rarity: "mythic",
        equipped: false,
        fresh: true,
        locked: false,
        broken: false,
        category: "gear",
        compareName: "Emberwake Blade",
        card: {
          kind: "Mythic · Greatsword",
          line: "Two-handed · Item level 64",
          lead: [{ id: "dmg", icon: "sword", label: "Attack", value: "312", delta: "+64", trend: "up", current: "248" }],
          stats: [
            { id: "crit", icon: "star", label: "Crit chance", value: "+18%", delta: "+4%", trend: "up", current: "+14%" },
            { id: "spd", icon: "bolt", label: "Attack speed", value: "1.05", delta: "-0.20", trend: "down", current: "1.25" },
            { id: "fire", icon: "fire", label: "Fire damage", value: "+80", delta: "+18", trend: "up", current: "+62" },
            { id: "stag", icon: "shield", label: "Stagger", value: "+30%", delta: "+30%", trend: "up", current: "0%" },
          ],
          lore: "A storm-quenched blade recovered from the Sunken Archive.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "shield",
        name: "Warden Shield",
        icon: "shield",
        count: 1,
        rarity: "epic",
        equipped: true,
        fresh: false,
        locked: true,
        broken: false,
        category: "armour",
        card: {
          kind: "Epic · Kite Shield",
          line: "Off-hand · Item level 56",
          lead: [{ id: "def", icon: "shield", label: "Defense", value: "184", delta: "", trend: "none", current: "" }],
          stats: [{ id: "block", icon: "heart", label: "Block value", value: "42%", delta: "", trend: "none", current: "" }],
          lore: "Carried by the last lighthouse garrison.",
          primary: "Unequip",
          secondary: "",
          canPrimary: true,
          canSecondary: false,
        },
      },
      {
        id: "crown",
        name: "Cracked Circlet",
        icon: "crown",
        count: 1,
        rarity: "rare",
        equipped: false,
        fresh: false,
        locked: false,
        broken: true,
        category: "armour",
        card: {
          kind: "Rare · Circlet",
          line: "Head · Needs repair",
          lead: [{ id: "int", icon: "star", label: "Intellect", value: "+22", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Its runes still glimmer faintly through the fracture.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: false,
          canSecondary: true,
          reason: "Repair required before equipping",
        },
      },
      {
        id: "potion",
        name: "Healing Draught",
        icon: "potion",
        count: 5,
        rarity: "uncommon",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "use",
        card: {
          kind: "Uncommon · Consumable",
          line: "Stack of 5",
          lead: [{ id: "hp", icon: "heart", label: "Restores", value: "240 HP", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Distilled from dusk-picked silverleaf.",
          primary: "Use",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "elixir",
        name: "Storm Elixir",
        icon: "bolt",
        count: 2,
        rarity: "rare",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "use",
        card: {
          kind: "Rare · Elixir",
          line: "Duration 60 s",
          lead: [{ id: "pwr", icon: "bolt", label: "Lightning", value: "+35%", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Crackles softly inside its sealed glass vial.",
          primary: "Use",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "bow",
        name: "Gullwing Bow",
        icon: "bolt",
        count: 1,
        rarity: "rare",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "gear",
        card: {
          kind: "Rare · Longbow",
          line: "Two-handed · Item level 58",
          lead: [{ id: "dmg", icon: "sword", label: "Attack", value: "196", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Strung with gull-feather sinew; it sings in a crosswind.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "dagger",
        name: "Tidecutter Dagger",
        icon: "sword",
        count: 1,
        rarity: "uncommon",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "gear",
        card: {
          kind: "Uncommon · Dagger",
          line: "Off-hand · Item level 52",
          lead: [{ id: "dmg", icon: "sword", label: "Attack", value: "118", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Salt-pitted, but it still finds the gap in a coat of mail.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "helm",
        name: "Keeper's Helm",
        icon: "shield",
        count: 1,
        rarity: "rare",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "armour",
        card: {
          kind: "Rare · Helm",
          line: "Head · Item level 57",
          lead: [{ id: "def", icon: "shield", label: "Defense", value: "96", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Worn smooth by a lifetime of climbing the lighthouse stair.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "cloak",
        name: "Fogweave Cloak",
        icon: "leaf",
        count: 1,
        rarity: "epic",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "armour",
        card: {
          kind: "Epic · Cloak",
          line: "Back · Item level 60",
          lead: [{ id: "eva", icon: "star", label: "Evasion", value: "+12%", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Woven from harbor mist, it never quite stays dry.",
          primary: "Equip",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "apple",
        name: "Salt Apple",
        icon: "apple",
        count: 8,
        rarity: "common",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "use",
        card: {
          kind: "Common · Food",
          line: "Stack of 8",
          lead: [{ id: "hp", icon: "heart", label: "Restores", value: "60 HP", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Sour enough to wake a drowned man.",
          primary: "Use",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
      {
        id: "bomb",
        name: "Pitch Bomb",
        icon: "bomb",
        count: 3,
        rarity: "uncommon",
        equipped: false,
        fresh: false,
        locked: false,
        broken: false,
        category: "use",
        card: {
          kind: "Uncommon · Throwable",
          line: "Stack of 3",
          lead: [{ id: "dmg", icon: "fire", label: "Fire damage", value: "140", delta: "", trend: "none", current: "" }],
          stats: [],
          lore: "Tar, saltpetre and a short fuse.",
          primary: "Throw",
          secondary: "Drop",
          canPrimary: true,
          canSecondary: true,
        },
      },
    ],
    selected: "greatsword",
    sort: "rarity",
    compare: true,
    capacity: "12 / 36 slots",
    weight: "86.5 / 120",
    load: 0.72,
    gold: "12,450",
    onChoose: press,
    onEquip: press,
    onDiscard: press,
  },
};

export const actions = { details: "Equip or use", tabPrev: "Previous category", tabNext: "Next category" } as const;
