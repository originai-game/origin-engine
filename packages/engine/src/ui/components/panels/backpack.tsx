import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, apiEvent, createVirtualizer, formatNumber, packClass, t, useWorld, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "../../controls/input-glyph";
import { ListWindow } from "../../controls/list";
import { Panel } from "../../controls/panel";
import { Tab, Tabs } from "../../controls/tabs";
import { GameTile } from "../base/game-tile";
import "./backpack.en.strings.ts";
import "../../controls/tabs.en.strings.ts";

/** One item in the bag. */
export interface BackpackItem {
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
  /** Broken: the word Broken across the tile's foot. */
  broken: boolean;
}

export interface BackpackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The bag's heading (Backpack, Stash, a chest's name). */
  title: string;
  /** A small line under the title naming the screen (Inventory); empty hides it. */
  kicker: string;
  /** The category tabs, each { id, label, count }; a count above 0 is shown beside its label. Empty hides the tab row. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** The id of the category shown. */
  tab: string;
  /** The items shown, in the game's order. */
  items: ReadonlyArray<BackpackItem>;
  /** The selected item's id; empty is none. */
  selected: string;
  /** How full the bag is, as the game words it (30 / 36 slots); empty hides it. */
  capacity: string;
  /** The load as the game words it (92.4 / 120); empty hides it. */
  weight: string;
  /** The load as a 0..1 fraction of the limit, filling the weight meter; above 1 fills it and shows the overburdened warning. Only shown with `weight`. */
  load: number;
  /** The purse as the game formats it; empty hides it. */
  gold: string;
  /** An item tile pressed: the event and the item's id. Locked items cannot be pressed. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** A category tab picked: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The next-category bumper pressed or the `tabNext` action: the event only. */
  onTabNext?: (e: UiEvent) => void;
  /** The previous-category bumper pressed or the `tabPrev` action: the event only. */
  onTabPrev?: (e: UiEvent) => void;
  /** A tile dropped on another: the dragged item's id and the target's. Not fired when dropped on itself; locked items cannot be dragged. */
  onMove?: (e: UiEvent, move: { dragged: string; target: string }) => void;
}

/**
 * The player's bag: the items they carry, by category, with stack counts,
 * what is equipped, new, locked or broken, how full it is, its weight and the
 * purse. A window: the band with the bag's name and the purse in a well,
 * the category tabs in the strip between the bumper keys, a grid of item
 * slots on 6, 4 or 3 columns padded with sunk empty slots to a multiple of
 * 12 (at least 24) so every row is complete whichever layout the width picks,
 * and the weight meter and capacity in the foot band. Tiles can be dragged
 * onto one another.
 *
 * Also known as: inventory, bag, stash, item grid, storage, chest, satchel.
 */
export function Backpack(props: BackpackProps) {
  return (
    <Panel
      class={`@Layout.fill max-w-full ${props.class ?? ""}`}
      variant="tight"
      icon="bag"
      title={props.title}
      subtitle={props.kicker}
      headerActions={props.gold ? () => <BackpackPurse gold={props.gold} /> : undefined}
      strip={props.tabs.length ? () => <BackpackTabs tabs={props.tabs} tab={props.tab} onChoosetab={props.onChoosetab} onTabPrev={props.onTabPrev} onTabNext={props.onTabNext} /> : undefined}
      footer={props.weight || props.capacity ? () => <BackpackWeight weight={props.weight} load={props.load} capacity={props.capacity} /> : undefined}
    >
      <BackpackGrid label={props.title} items={props.items} tab={props.tab} selected={props.selected} onChoose={props.onChoose} onMove={props.onMove} />
    </Panel>
  );
}

/** The purse at a bag's band end: a coin and the figure in a well. */
export function BackpackPurse(props: { gold: string }): UiChild {
  return (
    <View class={`@Layout.content ${packClass("Backpack", "purse")}`} role="status" label={t("rpg.backpack.gold", { gold: props.gold })}>
      <Icon class={`size-icon-lg ${packClass("Backpack", "purse-icon")}`} name="coin" />
      <Text class={`whitespace-nowrap ${packClass("Backpack", "purse-figure")}`}>{props.gold}</Text>
    </View>
  );
}

/** A bag's category tabs between the bumper keys, each label with its count raised after it; `end` sits at the strip's end (a sort). */
export function BackpackTabs(props: {
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  tab: string;
  label?: string | undefined;
  end?: UiChild;
  onChoosetab?: ((e: UiEvent, key?: string) => void) | undefined;
  onTabPrev?: ((e: UiEvent) => void) | undefined;
  onTabNext?: ((e: UiEvent) => void) | undefined;
}): UiChild {
  const world = useWorld();
  return (
    <View class="@Layout.fill flex-row items-center gap-sm" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
      <View role="button" label={t("control.tabs.previous")} class={`@Layout.content pointer-coarse:hidden ${packClass("Tab", "bumper")}`} onPress={(e) => props.onTabPrev?.(e)}>
        <InputGlyph action="tabPrev" />
      </View>
      <View class="@Layout.text">
        <Tabs scrollable bumpers={false} label={props.label ?? t("rpg.backpack.tabs")} value={props.tab} onValueChange={(v, d) => props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v)}>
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
        <InputGlyph action="tabNext" />
      </View>
      <Show when={props.end !== undefined}>
        <View class="@Layout.content flex-row items-center gap-sm ms-auto">{props.end}</View>
      </Show>
    </View>
  );
}

/** A bag's load for its foot band: the words, a meter that warns past the limit, the figure, and the capacity after. */
export function BackpackWeight(props: { weight: string; load: number; capacity: string }): UiChild {
  const over = () => props.load > 1;
  return (
    <View class="@Layout.text flex-row flex-wrap items-center gap-x-3 gap-y-1">
      <Show when={props.weight}>
        <Icon class={`size-icon ${packClass("Backpack", "weight-icon")}`} name="strength" />
        <Text class={`whitespace-nowrap ${packClass("Backpack", "weight-label")}`}>{t("rpg.backpack.weight")}</Text>
        <View
          class={`@Layout.content w-6xl max-w-full ${packClass("Backpack", "meter")}`}
          role="meter"
          label={t("rpg.backpack.weight")}
          valueText={props.weight}
          data-over={over()}
        >
          <View class={`absolute start-0 inset-y-0 ${packClass("Backpack", "meter-fill")}`} data-over={over()} style={{ width: `${100 * (over() ? 1 : Math.max(0, props.load))}%` }} />
        </View>
        <Text class={`whitespace-nowrap ${packClass("Backpack", "weight")}`} data-over={over()}>
          {props.weight}
        </Text>
        <Show when={over()}>
          <Text class={packClass("Backpack", "over")} role="status">{t("rpg.backpack.over")}</Text>
        </Show>
      </Show>
      <Show when={props.capacity}>
        <Text class={`whitespace-nowrap ${packClass("Backpack", "capacity")}`}>{props.capacity}</Text>
      </Show>
    </View>
  );
}

/** A bag's slot grid: the items as rarity-rimmed slots, padded with sunk empty slots so every row is complete; draggable onto one another. */
export function BackpackGrid(props: {
  label: string;
  items: ReadonlyArray<BackpackItem>;
  tab: string;
  selected: string;
  class?: string;
  onChoose?: ((e: UiEvent, key?: string) => void) | undefined;
  onMove?: ((e: UiEvent, move: { dragged: string; target: string }) => void) | undefined;
}): UiChild {
  const virtual = createVirtualizer({
    count: () => props.items.length,
    size: 64,
    overscan: 2,
    datasetKey: () => props.tab,
  });

  // The grid's 6, 4 or 3 columns follow the container's width, unknown here:
  // pad to a multiple of 12 (divisible by all three) so every row is complete,
  // and to at least the 18 slots a small bag shows (24, the next multiple).
  const emptyPadCount = () => Math.ceil(Math.max(props.items.length, 18) / 12) * 12 - props.items.length;

  return (
    <View class={`@container/backpack-body @Layout.fill w-full gap-sm ${props.class ?? ""}`}>
      <Show when={!props.items.length}>
        <Text class={`px-xs ${packClass("Backpack", "empty-note")}`} role="status">{t("rpg.backpack.empty")}</Text>
      </Show>
      <Scroll class="@Layout.fill w-full mask-scroll-y" onScroll={virtual.onScroll}>
        <View
          class="@Layout.grid grid-cols-6 @max-md/backpack-body:grid-cols-4 @max-xs/backpack-body:grid-cols-3 w-full p-xs gap-sm"
          role="grid"
          focusGroup="stop"
          label={props.label}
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
                    <View class="absolute bottom-xxs inset-x-xxs items-center justify-center pointer-events-none">
                      <Text class={`whitespace-nowrap ${packClass("Backpack", "broken")}`}>{t("rpg.backpack.broken")}</Text>
                    </View>
                  </Show>
                  <Show when={i().fresh}>
                    <View
                      class={`absolute top-xs size-dot pointer-events-none ${i().equipped ? "start-xs" : "end-xs"} ${packClass("Backpack", "new-dot")}`}
                      label={t("rpg.backpack.new")}
                    />
                  </Show>
                </GameTile>
              </View>
            )}
          </ListWindow>
          <For each={Array.from({ length: emptyPadCount() }, (_, idx) => idx)} key={(idx) => idx}>
            {() => (
              <View class="relative w-full aspect-square min-w-control pointer-events-none">
                <GameTile size="fit" empty />
              </View>
            )}
          </For>
        </View>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<BackpackProps>> = {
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
