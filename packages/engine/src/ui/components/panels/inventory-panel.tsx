import type { Texture } from "@origingame/engine";
import { For, Icon, Show, Text, View, createMemo, createSignal, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
import { InventoryGrid, InventoryPurse, InventoryTabs, InventoryWeight, type InventoryGridItem } from "./inventory-parts";
import { ItemCard, type ItemCardProps } from "./item-card";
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

/** One item in the inventory: an item slot entry with its category, detail card and comparison. */
export interface InventoryItem extends InventoryGridItem {
  /** Category tab id (e.g. "gear", "armour", "use", "mat"); omitted shows the item under every tab. */
  category?: string;
  /** Optional item card detail data for the right-hand inspector pane; each field left out comes from the item (name, icon, texture, rarity; buttons Equip or Unequip and Drop), except kind: left out, the card shows no kind line. */
  card?: Partial<Omit<ItemCardProps, "class" | "onEquip" | "onDiscard">>;
  /** Name of the currently equipped item in the same slot; with `compare` on and the item not equipped it shows the comparison banner and the card's deltas, else the deltas are hidden. */
  compareName?: string;
}

/** One equipped slot in the row of what is worn, over the grid. */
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
  /** Space-separated `draggable` item tokens/prefixes accepted when dropping onto this loadout slot. */
  accept?: string;
}

export interface InventoryPanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The window's heading (default "Inventory"). */
  title?: string;
  /** The small line under the heading (whose bag, where); omitted or empty hides it. */
  kicker?: string;
  /** Category tabs for filtering the backpack grid, each { id, label, count }; an id of `"all"` shows every item. Empty hides the tabs; the sort stays in the strip. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** Controlled active tab id; omitted, the panel tracks it itself from the first tab (or `"all"`). */
  tab?: string;
  /** Items in the backpack with optional rich `card` metadata for inspection/compare. */
  items: ReadonlyArray<InventoryItem>;
  /** What is worn: a row of slots over the grid; omitted or empty hides it. */
  loadout?: ReadonlyArray<InventoryLoadoutSlot>;
  /** Controlled selected item id; omitted, the panel tracks it itself. An unknown id falls back to the first shown item. */
  selected?: string;
  /** Controlled sort mode, stepped by the sort at the strip's end: `"rarity"` (mythic first, the default), `"name"` (alphabetical) or `"recent"` (the order of `items`). */
  sort?: InventorySortKey;
  /** Controlled compare-against-equipped, toggled by its hint in the foot band; omitted, the panel tracks it itself, starting on. */
  compare?: boolean;
  /** Capacity readout (`"12 / 36 slots"`) in the foot band; omitted or empty hides it. */
  capacity?: string;
  /** Carry weight readout (`"92.4 / 120"`), with its meter at the foot band's start; omitted or empty hides them. */
  weight?: string;
  /** Carry weight as a 0..1 fraction of the limit; above 1 is overburdened. Default 0. */
  load?: number;
  /** Gold / purse display string, in a well at the band's end; omitted or empty hides it. */
  gold?: string;
  /** An item tile, or a loadout slot with an `itemId`, pressed: the event and the item's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** A category picked, by its tab or by the panel's own previous/next cycling: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The previous-category bumper or `tabPrev` action: the event only. Omitted, the panel steps to the previous tab itself (wrapping) and reports `onChoosetab`. */
  onTabPrev?: (e: UiEvent) => void;
  /** The next-category bumper or `tabNext` action: the event only. Omitted, the panel steps to the next tab itself (wrapping) and reports `onChoosetab`. */
  onTabNext?: (e: UiEvent) => void;
  /** The sort stepped to its next mode: the event and the mode. */
  onSort?: (e: UiEvent, sort: InventorySortKey) => void;
  /** The compare hint pressed: the event and the new state. */
  onToggleCompare?: (e: UiEvent, compare: boolean) => void;
  /** The item card's main button (Equip, Unequip, Use) or `details` action: the event and the selected item's id. */
  onEquip?: (e: UiEvent, key?: string) => void;
  /** The item card's second button (Drop): the event and the selected item's id. */
  onDiscard?: (e: UiEvent, key?: string) => void;
  /** A backpack tile dropped on another (or onto an empty cell `empty-<index>`): the dragged item's id and the target's. */
  onMove?: (e: UiEvent, move: { dragged: string; target: string }) => void;
  /** An item dropped onto an equipment loadout slot: the dragged item's id and the target loadout slot id. */
  onEquipDrop?: (e: UiEvent, drop: { dragged: string; slotId: string }) => void;
  /** Optional character paperdoll / 3D preview slot rendered beside the loadout row. */
  paperdoll?: () => UiChild;
}

/**
 * The player's whole inventory: what they carry by category, what they have
 * equipped, and the selected item's details compared with their gear, with
 * equip and drop. One window: the band with its emblem, heading, kicker and
 * the purse in a well; the category tabs between the bumper keys in the
 * strip, with the sort at its end; the body split into the row of what is
 * worn over the slot grid (filtered by tab and sorted here) and the
 * selected item's `ItemCard`; and the foot band with the carry weight meter
 * and capacity at its start and the keyed hints (equip, compare) at its end.
 * Narrow, the card stacks under the grid.
 *
 * Also known as: inventory screen, bag, items menu, equipment screen, gear screen, stash, loot management.
 */
export function InventoryPanel(props: InventoryPanelProps) {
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

  const SORTS: InventorySortKey[] = ["rarity", "name", "recent"];
  const sortLabel = (s: InventorySortKey) => t(s === "name" ? "rpg.inventory.sortName" : s === "recent" ? "rpg.inventory.sortRecent" : "rpg.inventory.sortRarity");
  const stepSort = (e: UiEvent) => {
    const next = SORTS[(SORTS.indexOf(activeSort()) + 1) % SORTS.length]!;
    localSort.set(next);
    props.onSort?.(e, next);
  };
  const toggleCompare = (e: UiEvent) => {
    const next = !compareOn();
    localCompare.set(next);
    props.onToggleCompare?.(e, next);
  };
  const stepTab = (e: UiEvent, delta: number) => {
    if (props.tabs.length === 0) return;
    const idx = props.tabs.findIndex((tb) => tb.id === activeTab());
    const next = props.tabs[(idx + delta + props.tabs.length) % props.tabs.length]!;
    localTab.set(next.id);
    props.onChoosetab?.(e, next.id);
  };
  const primaryLabel = () => {
    const item = selectedItem();
    if (!item) return "";
    return item.card?.primary ?? (item.equipped ? t("rpg.inventory.unequip") : t("rpg.inventory.equip"));
  };
  const canPrimary = () => {
    const item = selectedItem();
    return Boolean(item) && (item?.card?.canPrimary ?? !item?.broken);
  };

  return (
    <Panel
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      variant="tight"
      icon="bag"
      title={props.title || t("rpg.inventory.title")}
      subtitle={props.kicker ?? ""}
      headerActions={props.gold ? () => <InventoryPurse gold={props.gold!} /> : undefined}
      strip={() => (
        <InventoryTabs
          tabs={props.tabs}
          tab={activeTab()}
          onChoosetab={(e, key) => {
            if (key) localTab.set(key);
            props.onChoosetab?.(e, key);
          }}
          onTabPrev={(e) => (props.onTabPrev ? props.onTabPrev(e) : stepTab(e, -1))}
          onTabNext={(e) => (props.onTabNext ? props.onTabNext(e) : stepTab(e, 1))}
          end={
            <>
              <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "sort-label")}`}>{t("rpg.inventory.sort")}</Text>
              <Button size="sm" class="gap-2" label={`${t("rpg.inventory.sort")}: ${sortLabel(activeSort())}`} onPress={stepSort}>
                <Text class="whitespace-nowrap">{sortLabel(activeSort())}</Text>
                <View class={`size-0 ${packClass("InventoryPanel", "sort-mark")}`} />
              </Button>
            </>
          }
        />
      )}
      footer={() => (
        <>
          <InventoryWeight weight={props.weight ?? ""} load={props.load ?? 0} capacity={props.capacity ?? ""} />
          <HintBar
            class="ms-auto"
            hints={[
              ...(primaryLabel() && canPrimary() ? [{ action: "details", label: primaryLabel(), onPress: (e: UiEvent) => props.onEquip?.(e, activeSelectedId()) }] : []),
              { label: compareOn() ? t("rpg.inventory.compareHide") : t("rpg.inventory.compare"), onPress: toggleCompare },
            ]}
          />
        </>
      )}
    >
      <View class="@container/inventory-body @Layout.fill w-full min-h-0">
        <View class="@Layout.fill w-full min-h-0 flex-row gap-lg @max-xxl/inventory-body:flex-col @max-xxl/inventory-body:gap-md">
          <View class="@Layout.fill min-w-0 min-h-0 flex-col">
          <View class="@Layout.fill w-full gap-sm">
            <Show when={(props.loadout ?? []).length > 0 || props.paperdoll !== undefined}>
              <View class="flex-row flex-wrap items-center gap-md px-xs" role="group" label={t("rpg.inventory.loadout")}>
                <Show when={props.paperdoll !== undefined}>
                  <View class="@Layout.content">{props.paperdoll?.()}</View>
                </Show>
                <Show when={(props.loadout ?? []).length > 0}>
                  <View class="@Layout.fill flex-row flex-wrap items-center gap-sm">
                    <Text class={`whitespace-nowrap @Type.kicker`}>{t("rpg.inventory.loadout")}</Text>
                    <View class="flex-row flex-wrap items-center gap-xs">
                      <For each={props.loadout ?? []} key={(slot) => slot.id}>
                        {(slot) => (
                          <View
                            class="relative rounded-control transition-transform data-dragging:opacity-50 data-drop-over:ring-2 data-drop-over:ring-accent data-drop-over:scale-105"
                            draggable={slot().itemId || undefined}
                            dropTarget={`loadout:${slot().id}`}
                            dropAccept={slot().accept}
                            onDrop={(e) => props.onEquipDrop?.(e, { dragged: e.key, slotId: slot().id })}
                          >
                            <GameTile
                              size="sm"
                              empty={!slot().icon && !slot().texture}
                              icon={slot().icon}
                              image={slot().texture}
                              name={slot().name || slot().slotLabel}
                              rarity={slot().rarity}
                              selected={Boolean(slot().itemId && slot().itemId === activeSelectedId())}
                              onPress={(e) => {
                                if (slot().itemId) {
                                  localSelected.set(slot().itemId!);
                                  props.onChoose?.(e, slot().itemId!);
                                }
                              }}
                            />
                          </View>
                        )}
                      </For>
                    </View>
                  </View>
                </Show>
              </View>
            </Show>
            <InventoryGrid
              label={props.title || t("rpg.inventory.title")}
              items={visibleItems()}
              tab={activeTab()}
              selected={activeSelectedId()}
              onChoose={(e, key) => {
                if (key) localSelected.set(key);
                props.onChoose?.(e, key);
              }}
              onMove={props.onMove}
            />
          </View>
          </View>
          <View class="w-2/5 min-w-0 min-h-0 flex-col @max-xxl/inventory-body:w-full @max-xxl/inventory-body:h-1/2">
          <Show
            when={selectedItem()}
            fallback={
              <View class={`@Layout.fill items-center justify-center p-lg @Surface.well`} role="status">
                <Text class={`text-center ${packClass("InventoryPanel", "empty-text")}`}>{t("rpg.inventory.emptyInspect")}</Text>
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
                    <View class="flex-row items-center gap-xs px-xs">
                      <Icon class={`size-icon-xs @Layout.content text-fg-muted`} name="shield" />
                      <Text class={`truncate ${packClass("InventoryPanel", "compare")}`}>
                        {t("rpg.inventory.equippedWith", { name: item().compareName! })}
                      </Text>
                    </View>
                  </Show>
                  <ItemCard
                    class="@Layout.fill w-full max-w-full"
                    name={card()?.name ?? item().name}
                    icon={card()?.icon ?? item().icon}
                    art={card()?.art ?? item().texture ?? 0}
                    rarity={card()?.rarity ?? item().rarity}
                    kind={card()?.kind ?? ""}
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
          </View>
        </View>
      </View>
    </Panel>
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
