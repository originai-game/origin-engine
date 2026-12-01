import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, createVirtualizer, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import { GameTile } from "../base/game-tile";
import "./backpack.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph leading-none`;

export interface RpgBackpackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The bag's heading (Backpack, Stash, a chest's name). */
  title: string;
  /** A small line over the title naming the screen (Inventory); empty hides it. */
  kicker: string;
  /** The categories, a keyed collection of { id, label, count }: count, how many items the category holds, is shown beside its label above 0. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** The id of the category shown. */
  tab: string;
  /** The items shown, in the game's order: each { id, name, icon, count, rarity, equipped, fresh, locked, broken }. rarity is common, uncommon, rare, epic, legendary or mythic; count above 1 is shown; fresh marks an unseen item, locked one the game will not let go, broken one it will not equip. */
  items: ReadonlyArray<{ id: string; name: string; icon: string; texture?: Texture | 0; count: number; rarity: string; equipped: boolean; fresh: boolean; locked: boolean; broken: boolean }>;
  /** The selected item's id; empty is none. */
  selected: string;
  /** How full the bag is, as the game words it (30 / 36 slots); empty hides it. */
  capacity: string;
  /** The load as the game words it (92.4 / 120); empty hides it. */
  weight: string;
  /** The load from 0 to 1 for its bar; above 1 is overburdened. */
  load: number;
  /** The purse as the game formats it; empty hides it. */
  gold: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The choosetab event, with the row's key where it comes from a row. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The tabNext event, with the row's key where it comes from a row. */
  onTabNext?: (e: UiEvent, key?: string) => void;
  /** The tabPrev event, with the row's key where it comes from a row. */
  onTabPrev?: (e: UiEvent, key?: string) => void;
  /** A tile dropped on another: the dragged item's key and the target's. A locked tile is not picked up; the dragged tile goes home, and the game reorders, swaps or stacks as it sees fit. */
  onMove?: (e: UiEvent, move: { dragged: string; target: string }) => void;
}

/**
 * A bag of items: header with kicker, title and purse, category tabs,
 * virtualized GameTile grid padded with subtle empty slots so the grid
 * feels structured without empty wood voids, and a weight meter footer.
 */
export function RpgBackpack(props: RpgBackpackProps) {
  const virtual = createVirtualizer({
    count: () => props.items.length,
    size: 64,
    overscan: 2,
    datasetKey: () => props.tab,
  });
  const emptyPadCount = () => {
    const n = props.items.length;
    if (n === 0 || n >= 24) return 0;
    const target = Math.min(24, Math.max(18, Math.ceil(n / 6) * 6));
    return Math.max(0, target - n);
  };
  return (
    <View
      class={`@container/backpack-body @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title}
    >
      <View class="flex-row flex-wrap items-end min-h-control border-b border-border-muted w-full py-1 px-4 gap-3 @max-reflow/backpack-body:py-1">
        <View class="@Layout.viewport w-action gap-0.5">
          <Show when={props.kicker}>
            <Text class="text-xs font-semibold tracking-kicker uppercase text-fg-muted whitespace-nowrap text-ellipsis overflow-hidden">
              {props.kicker}
            </Text>
          </Show>
          <Text class="font-display text-base font-bold leading-tight text-fg line-clamp-2 overflow-hidden" label={props.title}>
            {props.title}
          </Text>
        </View>
        <Show when={props.gold}>
          <View class={`flex-row items-center gap-1 ${packClass("Chip", "frame")}`} label={t("rpg.backpack.gold", { gold: props.gold })}>
            <Icon class="size-icon-sm text-gold" name="coin" />
            <Text class="tabular-nums whitespace-nowrap font-bold">{props.gold}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.tabs.length}>
        <View class="flex-row items-center w-full gap-1" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <Text glyph="tabPrev" class={keyCap} />
          <View class="@Layout.fill">
            <Tabs scrollable label={t("rpg.backpack.tabs")} value={props.tab} onValueChange={(v, d) => props.onChoosetab?.(d.event!, v)}>
              <For each={props.tabs} key={(c) => c.id}>
                {(c) => (
                  <Tab class="@Layout.content px-1.5 gap-1" value={c().id}>
                    <Text class="whitespace-nowrap">{c().label}</Text>
                    <Show when={c().count > 0}>
                      <Text class={packClass("Tab", "count")}>{formatNumber(c().count)}</Text>
                    </Show>
                  </Tab>
                )}
              </For>
            </Tabs>
          </View>
          <Text glyph="tabNext" class={keyCap} />
        </View>
      </Show>
      <Show when={props.capacity}>
        <Text class="text-caption text-fg-muted px-1">{props.capacity}</Text>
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
            class="@Layout.grid grid-cols-fill-slot w-full p-1 gap-1.5"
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
                  onDrop={(e) => { if (e.key !== i().id) props.onMove?.(e, { dragged: e.key, target: i().id }); }}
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
                    locked={i().locked}
                    onPress={(e) => props.onChoose?.(e, i().id)}
                  >
                    <Show when={i().broken}>
                      <Badge tone="danger" variant="solid" class="absolute bottom-xxs inset-x-xxs justify-center pointer-events-none">
                        <Text class="truncate">{t("rpg.backpack.broken")}</Text>
                      </Badge>
                    </Show>
                    <Show when={i().fresh}>
                      <View
                        class={`bg-hud-accent absolute end-xs top-xs shadow-glow-sm ring-regular ring-shade-deep size-dot-xs rounded-capsule pointer-events-none ${i().locked ? "end-lg" : ""}`}
                        label={t("rpg.backpack.new")}
                      />
                    </Show>
                  </GameTile>
                </View>
              )}
            </ListWindow>
            <For each={Array.from({ length: emptyPadCount() }, (_, idx) => idx)} key={(idx) => idx}>
              {() => (
                <View class="relative w-full aspect-square min-w-control opacity-muted pointer-events-none">
                  <GameTile size="fit" empty />
                </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>
      <Show when={props.weight}>
        <View class="w-full pt-sm pb-0 border-t border-border-muted px-1 gap-1">
          <View class="flex-row items-baseline gap-2">
            <Text class="@Layout.fill text-caption text-fg-muted tracking-kicker uppercase">
              {t("rpg.backpack.weight")}
            </Text>
            <Text class="tabular-nums text-fg whitespace-nowrap font-bold data-over:text-warn" data-over={props.load > 1}>
              {props.weight}
            </Text>
          </View>
          <View
            class="bg-track shadow-sunk h-meter mx-1 rounded-capsule overflow-hidden data-over:shadow-glow-lg data-over:shadow-warn data-over:ring data-over:ring-warn"
            role="meter"
            label={t("rpg.backpack.weight")}
            valueText={props.weight}
            data-over={props.load > 1}
          >
            <View
              class="bg-hud-accent absolute start-0 inset-y-0 rounded-capsule data-over:bg-warn"
              data-over={props.load > 1}
              style={{ width: `${100 * (props.load > 1 ? 1 : Math.max(0, props.load))}%` }}
            />
          </View>
          <Show when={props.load > 1}>
            <Text class="text-caption text-warn">{t("rpg.backpack.over")}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgBackpackProps>> = {
  default: {"title":"Backpack","kicker":"Inventory","tab":"all","tabs":[{"id":"all","label":"All","count":6},{"id":"gear","label":"Weapons","count":2},{"id":"armour","label":"Armour","count":1},{"id":"use","label":"Consumables","count":2},{"id":"mat","label":"Materials","count":1}],"items":[{"id":"blade","name":"Emberwake Blade","icon":"sword","count":1,"rarity":"legendary","equipped":true,"fresh":false,"locked":false,"broken":false},{"id":"potion","name":"Healing Draught","icon":"potion","count":5,"rarity":"common","equipped":false,"fresh":true,"locked":false,"broken":false},{"id":"shield","name":"Warden Shield","icon":"shield","count":1,"rarity":"epic","equipped":false,"fresh":false,"locked":true,"broken":false},{"id":"crown","name":"Cracked Circlet","icon":"crown","count":1,"rarity":"rare","equipped":false,"fresh":false,"locked":false,"broken":true},{"id":"gem","name":"Storm Crystal","icon":"gem","count":12,"rarity":"uncommon","equipped":false,"fresh":false,"locked":false,"broken":false},{"id":"key","name":"Vault Key","icon":"key","count":1,"rarity":"mythic","equipped":false,"fresh":false,"locked":false,"broken":false}],"selected":"blade","capacity":"6 / 36 slots","weight":"92.4 / 120","load":0.77,"gold":"4,327"},
  empty: {"title":"Backpack","tab":"all","tabs":[{"id":"all","label":"All","count":0}],"items":[],"selected":"","weight":"0 / 120","load":0,"gold":"0"},
  over: {"title":"Backpack","tab":"all","tabs":[{"id":"all","label":"All","count":2}],"items":[{"id":"tower","name":"Tower Shield","icon":"shield","count":1,"rarity":"common","equipped":false,"fresh":false,"locked":false,"broken":false},{"id":"ore","name":"Iron Ore","icon":"gem","count":40,"rarity":"common","equipped":false,"fresh":false,"locked":false,"broken":false}],"selected":"","weight":"131.0 / 120","load":1.09,"gold":"12"},
  overflow: {"title":"The Bottomless Satchel of the Wandering Quartermaster","kicker":"Inventory","tab":"mat","tabs":[{"id":"all","label":"All","count":1240},{"id":"gear","label":"Weapons","count":312},{"id":"armour","label":"Armour","count":208},{"id":"acc","label":"Accessories","count":96},{"id":"use","label":"Consumables","count":420},{"id":"mat","label":"Crafting materials","count":204}],"items":[{"id":"a","name":"Ore","icon":"gem","count":99999,"rarity":"common","equipped":false,"fresh":true,"locked":true,"broken":false},{"id":"b","name":"Blade","icon":"sword","count":1,"rarity":"mythic","equipped":true,"fresh":true,"locked":true,"broken":true}],"selected":"b","capacity":"1,240 / 1,500 slots","weight":"1,234.5 / 2,000","load":0.62,"gold":"1,234,567,890"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"tabPrev":"Previous category","tabNext":"Next category"} as const;
