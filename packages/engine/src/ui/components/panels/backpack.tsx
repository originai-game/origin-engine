import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, createVirtualizer, formatCompact, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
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
 * A bag of items: a band with a kicker, the title and the purse, category
 * tabs between the action's key caps, how full the bag is, a grid of item
 * tiles and a footer with the carried weight. The game owns what a
 * category holds, the order and every number; the bag reports choose (an
 * item's key), choosetab (a category's key), tabNext and tabPrev. A tile
 * drags onto another (a locked one stays put) and the bag reports move
 * with { dragged, target }, the two items' keys. A tile
 * shows its rarity as its bar along the foot and its tags; its stack,
 * Equipped, New, Locked and Broken sit in its corners, each named in
 * words for a screen reader, Broken also on the tile. The selected tile
 * wears corner brackets. The grid fills the height it is given and
 * scrolls inside it.
 */
export function RpgBackpack(props: RpgBackpackProps) {
  // Only the cells near the view are made; the grid's classes size them, so they are measured.
  const virtual = createVirtualizer({ count: () => props.items.length, size: 64, overscan: 2 });
  return (
    <View class={`@container/backpack-body @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title}>
      <View class="absolute start-lg end-3/10 top-0 h-line bg-linear-to-r from-slot-selected-edge to-transparent to-70% pointer-events-none" />
      <View class={`flex-row flex-wrap items-end min-h-control border-b border-border-muted w-full py-1 px-4 gap-3 @max-reflow/backpack-body:py-1`}>
        <View class="@Layout.viewport w-action gap-0.5">
          <Show when={props.kicker}>
            <Text class={`text-xs font-semibold tracking-kicker uppercase text-fg-muted whitespace-nowrap text-ellipsis overflow-hidden`}>
              {props.kicker}
            </Text>
          </Show>
          <Text class={`font-display text-base font-bold leading-tight text-fg line-clamp-2 overflow-hidden`} label={props.title}>
            {props.title}
          </Text>
        </View>
        <Show when={props.gold}>
          <View class={`flex-row items-center gap-1 ${packClass("Chip", "frame")}`} label={t("rpg.backpack.gold", { gold: props.gold })}>
            <Icon class="size-icon text-gold" name="coin" />
            <Text class={`tabular-nums whitespace-nowrap font-bold `}>
              {props.gold}
            </Text>
          </View>
        </Show>
      </View>
      <Show when={props.tabs.length}>
        <View class="flex-row items-center w-full gap-1" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <Text glyph={"tabPrev"} class={keyCap} />
          <Scroll class="" scrollbar={false}>
            <Tabs label={t("rpg.backpack.tabs")} value={props.tab} onValueChange={(v, d) => props.onChoosetab?.(d.event!, v)}>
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
          </Scroll>
          <Text glyph={"tabNext"} class={keyCap} />
        </View>
      </Show>
      <Show when={props.capacity}>
        <Text class={`text-caption text-fg-muted px-1`}>
          {props.capacity}
        </Text>
      </Show>
      <Show when={props.items.length} fallback={
          <View class="@Layout.fill justify-center items-center w-full gap-2" role="status">
            <Icon class="size-icon-art" name="bag" />
            <Text class={`text-caption text-fg-muted`}>
              {t("rpg.backpack.empty")}
            </Text>
          </View>
      }>
        <View class="@Layout.fill gap-2 overflow-auto" onScroll={virtual.onScroll}>
          <View class="@Layout.grid grid-cols-fill-slot w-full p-1 gap-0.5" role="grid" focusGroup="stop" label={props.title} onLayout={virtual.offset("list")}>
            <ListWindow each={props.items} virtual={virtual} key={(i) => i.id}>
              {(i, _index, measure) => (
              <View onLayout={measure} class={`group/cell text-fg transition duration-control w-full aspect-square min-w-control p-0.5 data-down:opacity-dim`} role="gridcell" selected={i().id === props.selected} label={i().name} onPress={(e) => props.onChoose?.(e, i().id)} draggable={i().locked ? undefined : i().id} dropTarget={i().id} onDrop={(e) => { if (e.key !== i().id) props.onMove?.(e, { dragged: e.key, target: i().id }); }} data-selected={i().id === props.selected} data-broken={i().broken} data-tier-uncommon={(i().rarity || 'common') === "uncommon"} data-tier-rare={(i().rarity || 'common') === "rare"} data-tier-epic={(i().rarity || 'common') === "epic"} data-tier-legendary={(i().rarity || 'common') === "legendary"} data-tier-mythic={(i().rarity || 'common') === "mythic"}>
                <View class={`relative @Layout.fill justify-center items-center w-full gap-0 overflow-hidden hover:inset-ring-border-strong group-data-tier-uncommon/cell:inset-ring-regular group-data-tier-uncommon/cell:inset-ring-uncommon group-data-tier-rare/cell:inset-ring-regular group-data-tier-rare/cell:inset-ring-rare group-data-tier-epic/cell:inset-ring-regular group-data-tier-epic/cell:inset-ring-epic group-data-tier-legendary/cell:inset-ring-regular group-data-tier-legendary/cell:inset-ring-legendary group-data-tier-mythic/cell:inset-ring-regular group-data-tier-mythic/cell:inset-ring-mythic group-data-selected/cell:inset-ring-regular group-data-selected/cell:inset-ring-hud-accent ${packClass("Slot", "frame")}`}>
                  <Show when={i().texture} fallback={<Icon class="size-17/25" name={i().icon} />}>
                    <Image class="size-17/25 object-contain" src={i().texture!} />
                  </Show>
                  <View class="absolute bottom-0 h-indicator bg-current inset-x-sm text-common group-data-tier-uncommon/cell:text-uncommon group-data-tier-rare/cell:text-rare group-data-tier-epic/cell:text-epic group-data-tier-legendary/cell:text-legendary group-data-tier-mythic/cell:text-mythic" />
                  <Show when={i().broken}>
                    <Text class={`absolute bottom-xs text-center text-xs font-bold text-danger whitespace-nowrap inset-x-0`}>
                      {t("rpg.backpack.broken")}
                    </Text>
                  </Show>
                </View>
                <Show when={i().count > 1}>
                  <Text class={`font-bold text-xs leading-snug tabular-nums transition duration-control absolute whitespace-nowrap end-xs bottom-sm group-data-broken/cell:bottom-xl ${packClass("Chip", "frame")}`} label={formatNumber(i().count)}>
                    {formatCompact(i().count)}
                  </Text>
                </Show>
                <Show when={i().equipped}>
                  <Text class={`absolute text-xs font-bold leading-snug text-success-fg bg-success whitespace-nowrap start-xs top-xs py-0 px-1 rounded-control`} label={t("rpg.backpack.equipped")}>
                    {t("rpg.backpack.equippedMark")}
                  </Text>
                </Show>
                <Show when={i().locked}>
                  <View class={`absolute items-center justify-center end-xs top-xs size-icon ${packClass("Chip", "frame")}`} label={t("rpg.backpack.locked")}>
                    <Icon class="size-16/25" name="lock" />
                  </View>
                </Show>
                <Show when={i().fresh}>
                  <View class={`bg-hud-accent absolute end-sm top-sm shadow-glow-sm ring-regular ring-shade-deep size-dot-xs rounded-capsule data-locked:end-xxl`} label={t("rpg.backpack.new")} data-locked={i().locked} />
                </Show>
                <Show when={i().id === props.selected}>
                  <View class="absolute pointer-events-none inset-0">
                    <View class="absolute start-0 top-0 w-icon-xxs h-line-thick bg-fg" />
                    <View class="absolute start-0 top-0 w-line-thick h-icon-xxs bg-fg" />
                    <View class="absolute end-0 top-0 w-icon-xxs h-line-thick bg-fg" />
                    <View class="absolute end-0 top-0 w-line-thick h-icon-xxs bg-fg" />
                    <View class="absolute start-0 bottom-0 w-icon-xxs h-line-thick bg-fg" />
                    <View class="absolute start-0 bottom-0 w-line-thick h-icon-xxs bg-fg" />
                    <View class="absolute end-0 bottom-0 w-icon-xxs h-line-thick bg-fg" />
                    <View class="absolute end-0 bottom-0 w-line-thick h-icon-xxs bg-fg" />
                  </View>
                </Show>
              </View>
              )}
            </ListWindow>
          </View>
        </View>
      </Show>
      <Show when={props.weight}>
        <View class="w-full pt-sm pb-0 border-t border-border-muted px-1 gap-1">
          <View class="flex-row items-baseline gap-2">
            <Text class={`@Layout.fill text-caption text-fg-muted tracking-kicker uppercase`}>
              {t("rpg.backpack.weight")}
            </Text>
            <Text class={`tabular-nums text-fg whitespace-nowrap font-bold data-over:text-warn `} data-over={props.load > 1}>
              {props.weight}
            </Text>
          </View>
          <View class={`bg-track shadow-sunk h-meter mx-1 rounded-capsule data-over:shadow-glow-lg data-over:shadow-warn data-over:ring data-over:ring-warn`} role="meter" label={t("rpg.backpack.weight")} valueText={props.weight} data-over={props.load > 1}>
            <View class={`bg-hud-accent absolute start-0 inset-y-0 data-over:bg-none data-over:bg-warn`} data-over={props.load > 1} style={{ width: `${(100 * (props.load > 1 ? 1 : props.load))}%` }} />
          </View>
          <Show when={props.load > 1}>
            <Text class={`text-caption text-warn`}>
              {t("rpg.backpack.over")}
            </Text>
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
