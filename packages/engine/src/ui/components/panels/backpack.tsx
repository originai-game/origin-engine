import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, apiEvent, createVirtualizer, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "../../controls/input-glyph";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import { GameTile } from "../base/game-tile";
import "./backpack.en.strings.ts";
import "../../controls/tabs.en.strings.ts";

/** One item in the bag. */
export interface RpgBackpackItem {
  /** Stable key; `selected`, `onChoose` and `onMove` name the item by it. */
  id: string;
  /** Display name, read out as the tile's label. */
  name: string;
  /** Atlas icon shown when there is no `texture`. */
  icon: string;
  /** Item art drawn in place of the icon; absent or 0 shows the icon. */
  texture?: Texture | 0;
  /** Stack size; shown on the tile only above 1. */
  count: number;
  /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; empty or unknown is common. */
  rarity: string;
  /** Worn by the character: shows the equipped mark on the tile. */
  equipped: boolean;
  /** Newly picked up: shows a "new" dot on the tile. */
  fresh: boolean;
  /** Cannot be picked or moved: the tile is disabled, shows a lock and cannot be dragged. */
  locked: boolean;
  /** Broken: shows a "Broken" banner across the tile's foot. */
  broken: boolean;
}

export interface RpgBackpackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The bag's heading (Backpack, Stash, a chest's name). */
  title: string;
  /** A small line over the title naming the screen (Inventory); empty hides it. */
  kicker: string;
  /** The category tabs, each { id, label, count }; a count above 0 is shown beside its label. Empty hides the tab row. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** The id of the category shown. */
  tab: string;
  /** The items shown, in the game's order. */
  items: ReadonlyArray<RpgBackpackItem>;
  /** The selected item's id; empty is none. */
  selected: string;
  /** How full the bag is, as the game words it (30 / 36 slots); empty hides it. */
  capacity: string;
  /** The load as the game words it (92.4 / 120); empty hides it. */
  weight: string;
  /** The load as a 0..1 fraction of the limit, filling the weight bar; above 1 fills it and shows the overburdened warning. Only shown with `weight`. */
  load: number;
  /** The purse as the game formats it; empty hides it. */
  gold: string;
  /** An item tile pressed: the event and the item's id. Locked items cannot be pressed. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** A category tab picked: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The next-category bumper pressed or the `tabNext` action: the event only, no key. */
  onTabNext?: (e: UiEvent, key?: string) => void;
  /** The previous-category bumper pressed or the `tabPrev` action: the event only, no key. */
  onTabPrev?: (e: UiEvent, key?: string) => void;
  /** A tile dropped on another: the dragged item's id and the target's. Not fired when dropped on itself; locked items cannot be dragged. */
  onMove?: (e: UiEvent, move: { dragged: string; target: string }) => void;
}

/**
 * The player's bag: the items they carry, by category, with stack counts,
 * what is equipped, new, locked or broken, how full it is, its weight and the
 * purse. Header with kicker, title and purse, category tabs, a GameTile grid
 * padded with empty slots (to 18 below 18 items, else to a multiple of 6) on
 * 6/4/3-column layouts, `E` equipped badges, non-truncating `BROKEN` banners,
 * and a weight meter footer. Tiles can be dragged onto one another.
 *
 * Also known as: inventory, bag, stash, item grid, storage, chest, satchel.
 */
export function RpgBackpack(props: RpgBackpackProps) {
  const world = useWorld();
  const virtual = createVirtualizer({
    count: () => props.items.length,
    size: 64,
    overscan: 2,
    datasetKey: () => props.tab,
  });

  // Pad to a clean 3×6 grid (18 slots) on compact bags so rows fit cleanly without bottom half-clipping,
  // and multiples of 6 above 18 so every row stays complete.
  const emptyPadCount = () => {
    const n = props.items.length;
    if (n === 0) return 0;
    const minSlots = 18;
    const target = n <= minSlots ? minSlots : Math.ceil(n / 6) * 6;
    return Math.max(0, target - n);
  };

  return (
    <View
      class={`@container/backpack-body @Layout.fill gap-sm ${packClass("RpgBackpack", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title}
    >
      <View class={`flex-row flex-wrap items-end min-h-control ${packClass("RpgBackpack", "header")} w-full py-xs px-lg gap-md @max-reflow/backpack-body:py-xs`}>
        <View class="@Layout.viewport w-action gap-xxs">
          <Show when={props.kicker}>
            <Text class={`${packClass("RpgBackpack", "kicker")} whitespace-nowrap text-ellipsis overflow-hidden`}>
              {props.kicker}
            </Text>
          </Show>
          <Text class={`${packClass("RpgBackpack", "title")} line-clamp-2 overflow-hidden`} label={props.title}>
            {props.title}
          </Text>
        </View>
        <Show when={props.gold}>
          <View class={`flex-row items-center gap-xs ${packClass("Chip", "frame")}`} label={t("rpg.backpack.gold", { gold: props.gold })}>
            <Icon class={`size-icon-sm ${packClass("RpgBackpack", "gold-icon")}`} name="coin" />
            <Text class={`${packClass("RpgBackpack", "gold")} whitespace-nowrap`}>{props.gold}</Text>
          </View>
        </Show>
      </View>

      <Show when={props.tabs.length}>
        <View class="flex-row items-center w-full gap-xs" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <View role="button" label={t("control.tabs.previous")} class={`@Layout.content pointer-coarse:hidden ${packClass("Tab", "bumper")}`} onPress={(e) => props.onTabPrev?.(e)}>
            <InputGlyph action="tabPrev" size="lg" />
          </View>
          <View class="@Layout.fill">
            <Tabs scrollable bumpers={false} label={t("rpg.backpack.tabs")} value={props.tab} onValueChange={(v, d) => props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v)}>
              <For each={props.tabs} key={(c) => c.id}>
                {(c) => (
                  <Tab class="@Layout.content px-sm gap-xs" value={c().id}>
                    <Text class="whitespace-nowrap">{c().label}</Text>
                    <Show when={c().count > 0}>
                      <Text class={packClass("Tab", "count")}>{formatNumber(c().count)}</Text>
                    </Show>
                  </Tab>
                )}
              </For>
            </Tabs>
          </View>
          <View role="button" label={t("control.tabs.next")} class={`@Layout.content pointer-coarse:hidden ${packClass("Tab", "bumper")}`} onPress={(e) => props.onTabNext?.(e)}>
            <InputGlyph action="tabNext" size="lg" />
          </View>
        </View>
      </Show>

      <Show when={props.capacity}>
        <Text class={`${packClass("RpgBackpack", "capacity")} px-xs`}>{props.capacity}</Text>
      </Show>

      <Show
        when={props.items.length}
        fallback={
          <View class="@Layout.fill justify-center items-center w-full" role="status">
            <EmptyState icon="bag" title={t("rpg.backpack.empty")} />
          </View>
        }
      >
        <Scroll class="@Layout.fill w-full mask-scroll-y" onScroll={virtual.onScroll}>
          <View
            class="@Layout.grid grid-cols-6 @max-md/backpack-body:grid-cols-4 @max-xs/backpack-body:grid-cols-3 w-full p-xs gap-sm"
            role="grid"
            focusGroup="stop"
            label={props.title}
            onLayout={virtual.offset("list")}
          >
            <ListWindow each={props.items} virtual={virtual} key={(i) => i.id}>
              {(i, _index, measure) => (
                <View
                  onLayout={measure}
                  class="relative w-full aspect-square min-w-control"
                  role="gridcell"
                  draggable={i().locked ? undefined : i().id}
                  dropTarget={i().id}
                  onDrop={(e) => {
                    if (e.key !== i().id) props.onMove?.(e, { dragged: e.key, target: i().id });
                  }}
                >
                  <GameTile
                    size="fit"
                    icon={i().icon}
                    image={i().texture}
                    label={i().name}
                    rarity={i().rarity || "common"}
                    count={i().count > 1 ? i().count : undefined}
                    selected={i().id === props.selected}
                    equipped={i().equipped}
                    equippedMark={t("rpg.backpack.equippedMark")}
                    locked={i().locked}
                    onPress={(e) => props.onChoose?.(e, i().id)}
                  >
                    <Show when={i().broken}>
                      <View class="absolute bottom-xxs inset-x-xxs px-xxs py-0 rounded-control bg-danger-hi text-danger-fill-fg items-center justify-center pointer-events-none shadow-sm">
                        <Text class="text-sm font-bold uppercase tracking-tight leading-tight whitespace-nowrap">
                          {t("rpg.backpack.broken")}
                        </Text>
                      </View>
                    </Show>
                    <Show when={i().fresh}>
                      <View
                        class={`${packClass("RpgBackpack", "new-dot")} absolute end-xs top-xs size-dot-xs pointer-events-none ${i().equipped ? "end-lg" : ""}`}
                        label={t("rpg.backpack.new")}
                      />
                    </Show>
                  </GameTile>
                </View>
              )}
            </ListWindow>
            <For each={Array.from({ length: emptyPadCount() }, (_, idx) => idx)} key={(idx) => idx}>
              {() => (
                <View class={`relative w-full aspect-square min-w-control pointer-events-none ${packClass("RpgBackpack", "empty")}`}>
                  <GameTile size="fit" empty />
                </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>

      <Show when={props.weight}>
        <View class={`w-full pt-sm pb-0 ${packClass("RpgBackpack", "footer")} px-xs gap-xs`}>
          <View class="flex-row items-baseline gap-sm">
            <Text class={`@Layout.fill ${packClass("RpgBackpack", "weight-label")}`}>
              {t("rpg.backpack.weight")}
            </Text>
            <Text class={`${packClass("RpgBackpack", "weight")} whitespace-nowrap`} data-over={props.load > 1}>
              {props.weight}
            </Text>
          </View>
          <View
            class={`${packClass("RpgBackpack", "meter")} h-meter mx-xs overflow-hidden`}
            role="meter"
            label={t("rpg.backpack.weight")}
            valueText={props.weight}
            data-over={props.load > 1}
          >
            <View
              class={`${packClass("RpgBackpack", "meter-fill")} absolute start-0 inset-y-0`}
              data-over={props.load > 1}
              style={{ width: `${100 * (props.load > 1 ? 1 : Math.max(0, props.load))}%` }}
            />
          </View>
          <Show when={props.load > 1}>
            <Text class={packClass("RpgBackpack", "over")}>{t("rpg.backpack.over")}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgBackpackProps>> = {
  default: {
    title: "Backpack",
    kicker: "Inventory",
    tab: "all",
    tabs: [
      { id: "all", label: "All", count: 15 },
      { id: "gear", label: "Weapons", count: 4 },
      { id: "armour", label: "Armour", count: 3 },
      { id: "use", label: "Consumables", count: 4 },
      { id: "mat", label: "Materials", count: 4 },
    ],
    items: [
      { id: "blade", name: "Emberwake Blade", icon: "sword", count: 1, rarity: "legendary", equipped: true, fresh: false, locked: false, broken: false },
      { id: "potion", name: "Healing Draught", icon: "potion", count: 5, rarity: "common", equipped: false, fresh: true, locked: false, broken: false },
      { id: "shield", name: "Warden Shield", icon: "shield", count: 1, rarity: "epic", equipped: false, fresh: false, locked: true, broken: false },
      { id: "crown", name: "Cracked Circlet", icon: "crown", count: 1, rarity: "rare", equipped: false, fresh: false, locked: false, broken: true },
      { id: "gem", name: "Storm Crystal", icon: "gem", count: 12, rarity: "uncommon", equipped: false, fresh: false, locked: false, broken: false },
      { id: "key", name: "Vault Key", icon: "key", count: 1, rarity: "mythic", equipped: false, fresh: false, locked: false, broken: false },
      { id: "bow", name: "Gullwing Bow", icon: "bolt", count: 1, rarity: "rare", equipped: false, fresh: true, locked: false, broken: false },
      { id: "dagger", name: "Tidecutter Dagger", icon: "sword", count: 1, rarity: "uncommon", equipped: false, fresh: false, locked: false, broken: false },
      { id: "bomb", name: "Pitch Bomb", icon: "bomb", count: 3, rarity: "common", equipped: false, fresh: false, locked: false, broken: false },
      { id: "helm", name: "Keeper's Helm", icon: "shield", count: 1, rarity: "rare", equipped: true, fresh: false, locked: false, broken: false },
      { id: "apple", name: "Salt Apple", icon: "apple", count: 8, rarity: "common", equipped: false, fresh: false, locked: false, broken: false },
      { id: "elixir", name: "Moonlit Elixir", icon: "drop", count: 2, rarity: "epic", equipped: false, fresh: false, locked: false, broken: false },
      { id: "wheat", name: "Sea Wheat", icon: "wheat", count: 24, rarity: "common", equipped: false, fresh: false, locked: false, broken: false },
      { id: "leaf", name: "Silverleaf", icon: "leaf", count: 6, rarity: "uncommon", equipped: false, fresh: false, locked: false, broken: false },
      { id: "ember", name: "Ember Core", icon: "fire", count: 1, rarity: "legendary", equipped: false, fresh: true, locked: false, broken: false },
    ],
    selected: "blade",
    capacity: "15 / 36 slots",
    weight: "92.4 / 120",
    load: 0.77,
    gold: "4,327",
  },
  empty: { title: "Backpack", tab: "all", tabs: [{ id: "all", label: "All", count: 0 }], items: [], selected: "", weight: "0 / 120", load: 0, gold: "0" },
  over: {
    title: "Backpack",
    tab: "all",
    tabs: [{ id: "all", label: "All", count: 2 }],
    items: [
      { id: "tower", name: "Tower Shield", icon: "shield", count: 1, rarity: "common", equipped: false, fresh: false, locked: false, broken: false },
      { id: "ore", name: "Iron Ore", icon: "gem", count: 40, rarity: "common", equipped: false, fresh: false, locked: false, broken: false },
    ],
    selected: "",
    weight: "131.0 / 120",
    load: 1.09,
    gold: "12",
  },
  overflow: {
    title: "The Bottomless Satchel of the Wandering Quartermaster",
    kicker: "Inventory",
    tab: "mat",
    tabs: [
      { id: "all", label: "All", count: 1240 },
      { id: "gear", label: "Weapons", count: 312 },
      { id: "armour", label: "Armour", count: 208 },
      { id: "acc", label: "Accessories", count: 96 },
      { id: "use", label: "Consumables", count: 420 },
      { id: "mat", label: "Crafting materials", count: 204 },
    ],
    items: [
      { id: "a", name: "Ore", icon: "gem", count: 99999, rarity: "common", equipped: false, fresh: true, locked: true, broken: false },
      { id: "b", name: "Blade", icon: "sword", count: 1, rarity: "mythic", equipped: true, fresh: true, locked: true, broken: true },
    ],
    selected: "b",
    capacity: "1,240 / 1,500 slots",
    weight: "1,234.5 / 2,000",
    load: 0.62,
    gold: "1,234,567,890",
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { tabPrev: "Previous category", tabNext: "Next category" } as const;
