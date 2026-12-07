import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, apiEvent, createVirtualizer, formatNumber, packClass, t, useWorld, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "../../controls/input-glyph";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
import { GameTile } from "../base/game-tile";
import "./inventory-parts.en.strings.ts";
import "../../controls/tabs.en.strings.ts";

/** One item slot entry in an inventory grid. */
export interface InventoryGridItem {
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

/** Props for `InventoryPurse`. */
export interface InventoryPurseProps {
  /** Formatted currency string shown beside the coin icon. */
  gold: string;
}

/** The purse at an inventory band's end: a coin and the figure in a well. */
export function InventoryPurse(props: InventoryPurseProps): UiChild {
  return (
    <View class={`@Layout.content ${packClass("InventoryPanel", "purse")}`} role="status" label={t("rpg.backpack.gold", { gold: props.gold })}>
      <Icon class={`size-icon-lg ${packClass("InventoryPanel", "purse-icon")}`} name="coin" />
      <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "purse-figure")}`}>{props.gold}</Text>
    </View>
  );
}

/** Props for `InventoryTabs`. */
export interface InventoryTabsProps {
  /** Category tabs in display order, each with `{ id, label, count }`. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** Active category tab id. */
  tab: string;
  /** Accessible label for the tablist. */
  label?: string | undefined;
  /** Optional trailing content at the strip's end (such as a sort control). */
  end?: UiChild;
  /** Fires when the player selects a category tab. */
  onChoosetab?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires when the previous-category bumper or `tabPrev` action is triggered. */
  onTabPrev?: ((e: UiEvent) => void) | undefined;
  /** Fires when the next-category bumper or `tabNext` action is triggered. */
  onTabNext?: ((e: UiEvent) => void) | undefined;
}

/** Category tabs between bumper keys, each label with its count raised after it; `end` sits at the strip's end. */
export function InventoryTabs(props: InventoryTabsProps): UiChild {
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

/** Props for `InventoryWeight`. */
export interface InventoryWeightProps {
  /** Carry weight readout string; empty hides the meter. */
  weight: string;
  /** Carry weight as a 0..1 fraction of limit; above 1 triggers overburdened warning. */
  load: number;
  /** Bag slot capacity readout; empty hides it. */
  capacity: string;
}

/** Load bar for an inventory foot band: label, meter that warns past the limit, figure, and capacity. */
export function InventoryWeight(props: InventoryWeightProps): UiChild {
  const over = () => props.load > 1;
  return (
    <View class="@Layout.text flex-row flex-wrap items-center gap-x-3 gap-y-1">
      <Show when={props.weight}>
        <Icon class="size-icon text-fg-muted" name="strength" />
        <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "weight-label")}`}>{t("rpg.backpack.weight")}</Text>
        <View
          class={`@Layout.content w-6xl max-w-full ${packClass("InventoryPanel", "meter")}`}
          role="meter"
          label={t("rpg.backpack.weight")}
          valueText={props.weight}
          data-over={over()}
        >
          <View class={`absolute start-0 inset-y-0 ${packClass("InventoryPanel", "meter-fill")}`} data-over={over()} style={{ width: `${100 * (over() ? 1 : Math.max(0, props.load))}%` }} />
        </View>
        <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "weight")}`} data-over={over()}>
          {props.weight}
        </Text>
        <Show when={over()}>
          <Text class={packClass("InventoryPanel", "over")} role="status">{t("rpg.backpack.over")}</Text>
        </Show>
      </Show>
      <Show when={props.capacity}>
        <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "capacity")}`}>{props.capacity}</Text>
      </Show>
    </View>
  );
}

/** Props for `InventoryGrid`. */
export interface InventoryGridProps {
  /** Accessible grid label. */
  label: string;
  /** Visible items to render in the grid. */
  items: ReadonlyArray<InventoryGridItem>;
  /** Active tab key used to reset scroll virtualization when changing tabs. */
  tab: string;
  /** Selected item id. */
  selected: string;
  /** Extra classes applied to the grid container. */
  class?: string;
  /** Fires when an item tile is pressed. */
  onChoose?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires when an item tile is dropped onto another item tile. */
  onMove?: ((e: UiEvent, move: { dragged: string; target: string }) => void) | undefined;
}

/** Inventory slot grid: rarity-rimmed tiles padded with sunk empty slots so every row is complete; draggable onto one another. */
export function InventoryGrid(props: InventoryGridProps): UiChild {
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
        <Text class={`px-xs ${packClass("InventoryPanel", "empty-note")}`} role="status">{t("rpg.backpack.empty")}</Text>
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
                class="relative w-full aspect-square min-w-control rounded-control transition-transform data-dragging:opacity-50 data-drop-over:ring-2 data-drop-over:ring-accent data-drop-over:scale-105"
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
                      <Text class={`whitespace-nowrap ${packClass("InventoryPanel", "broken")}`}>{t("rpg.backpack.broken")}</Text>
                    </View>
                  </Show>
                  <Show when={i().fresh}>
                    <View
                      class={`absolute top-xs size-dot pointer-events-none ${i().equipped ? "start-xs" : "end-xs"} ${packClass("InventoryPanel", "new-dot")}`}
                      label={t("rpg.backpack.new")}
                    />
                  </Show>
                </GameTile>
              </View>
            )}
          </ListWindow>
          <For each={Array.from({ length: emptyPadCount() }, (_, idx) => idx)} key={(idx) => idx}>
            {(idx) => (
              <View
                class="relative w-full aspect-square min-w-control rounded-control data-drop-over:ring-2 data-drop-over:ring-accent"
                dropTarget={`empty-${idx()}`}
                onDrop={(e) => props.onMove?.(e, { dragged: e.key, target: `empty-${idx()}` })}
              >
                <GameTile size="fit" empty />
              </View>
            )}
          </For>
        </View>
      </Scroll>
    </View>
  );
}
