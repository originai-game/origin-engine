import { For, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./world.en.strings.ts";

export interface LootTier {
  id: string;
  rarity?: string;
}

export interface LootLabelProps {
  class?: string;
  /** The item, by its bits (0: use at). */
  entity?: number;
  /** A world point it lies at without an entity (x y z). */
  at?: string;
  /** World units above it the label stands. */
  height?: number;
  /** The item's name, in its tier's ink; a long one scrolls on one line. */
  name?: string;
  /** A stack's size, shown as ×n from 2. */
  count?: number;
  /** Its tier: common (empty), uncommon, rare, epic or legendary: the strip on the chip's leading edge, the name's ink and the glow on the ground; epic and legendary raise a beam, a legendary wears a gold wash and rim and shimmers every 2.4 s. */
  rarity?: string;
  /** Aimed at or under the pointer (the chip takes :hover too): it lifts 1.06 times, its rim goes all round and the pick-up key shows. */
  hovered?: boolean;
  /** The input action whose bound key shows on a hovered chip (og.input.defineAction); empty shows none. */
  action?: string;
  /** A chip standing for this many more items the game folded into one (+n), with a dot per tier in tiers; 0 is an item's own chip. */
  more?: number;
  /** The folded items' tiers, keyed rows of { id, rarity }, a dot each on a +n chip. */
  tiers?: ReadonlyArray<LootTier>;
  /** The chip is pressed: the game owns what is picked up. */
  onPick?: (e: UiEvent) => void;
  /** Maximum world distance before hiding. */
  maxDistance?: number;
  /** Distance at which the label is drawn at scale 1. */
  scaleAt?: number;
  /** Minimum world-distance scale. */
  scaleMin?: number;
  /** Maximum world-distance scale. */
  scaleMax?: number;
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

/**
 * An item on the ground: over it a dark chip with the tier's strip on its
 * leading edge and the name in the tier's ink (a stack's count after it);
 * epic, legendary and mythic raise a beam. Reports pick (the chip); the
 * game owns what is picked up.
 */
export function LootLabel(props: LootLabelProps) {
  const rarity = () => ((props.rarity ?? "") == "" ? "common" : (props.rarity ?? ""));
  const name = () => props.name ?? "";
  const action = () => props.action ?? "";
  const more = () => props.more ?? 0;
  return (
    <View
      anchor={props.entity ? (props.entity as Entity) : parsePoint(props.at)}
      lift={[0, props.height ?? 0, 0]}
      declutter="stack"
      occlusion="fade"
      maxDistance={props.maxDistance}
      scaleAt={props.scaleAt}
      scaleMin={props.scaleMin}
      scaleMax={props.scaleMax}
      class={`@container/loot-label -translate-x-1/2 group flex-col items-center ${props.class ?? ""}`}
      data-common={rarity() === "common"}
      data-uncommon={rarity() === "uncommon"}
      data-rare={rarity() === "rare"}
      data-epic={rarity() === "epic"}
      data-legendary={rarity() === "legendary"}
      data-mythic={rarity() === "mythic"}
    >
      <Button variant="ghost" size="sm"
        class={`group/chip relative overflow-hidden flex-row items-center gap-x-1.5 @Layout.content max-w-full text-caption leading-tight font-semibold whitespace-nowrap animate-pop hover:scale-lift hover:bg-tile group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:font-bold group-data-legendary:text-gold group-data-legendary:bg-tile group-data-mythic:font-bold group-data-mythic:text-mythic group-data-mythic:bg-tile data-hovered:scale-lift data-hovered:bg-tile ${packClass("Chip", "frame")}`}
        data-more={more() > 0}
        data-hovered={props.hovered}
        label={more() > 0 ? t("world.loot.moreName", { n: more() }) : name()}
        onPress={(e) => props.onPick?.(e)}
      >
        <View class="absolute start-0 top-0 bottom-0 w-indicator bg-fg-subtle group-data-uncommon:bg-uncommon group-data-rare:bg-rare group-data-epic:bg-epic group-data-legendary:bg-gold group-data-mythic:bg-mythic" />
        <Show when={props.hovered && action() !== ""}>
          <Text class="@Layout.content text-base leading-none text-fg" glyph={action()} />
        </Show>
        <Show when={more() > 0}>
          <Text class="@Layout.content font-bold tabular-nums">{t("world.loot.more", { n: more() })}</Text>
          <For each={props.tiers ?? []} key={(d) => d.id}>
            {(d) => <View class="@Layout.content size-dot-lg rotate-45 bg-fg-subtle data-rarity-uncommon:bg-uncommon data-rarity-rare:bg-rare data-rarity-epic:bg-epic data-rarity-legendary:bg-gold data-rarity-mythic:bg-mythic" data-rarity-uncommon={d().rarity === "uncommon"} data-rarity-rare={d().rarity === "rare"} data-rarity-epic={d().rarity === "epic"} data-rarity-legendary={d().rarity === "legendary"} data-rarity-mythic={d().rarity === "mythic"} />}
          </For>
        </Show>
        <Show when={more() === 0}>
          <Text class="@Layout.text max-w-4xl truncate opacity-soft group-data-uncommon:text-uncommon group-data-rare:text-rare group-data-epic:text-epic group-data-legendary:text-gold group-data-mythic:text-mythic">{name()}</Text>
          <Show when={(props.count ?? 0) > 1}>
            <Text class="@Layout.content font-bold tabular-nums">{t("world.loot.count", { count: props.count ?? 0 })}</Text>
          </Show>
          <Show when={rarity() === "legendary" || rarity() === "mythic"}>
            <View class="absolute start-0 top-0 bottom-0 w-3/10 bg-linear-to-r from-transparent via-gold-hi to-transparent animate-shimmer pointer-events-none" />
          </Show>
        </Show>
      </Button>
      <Show when={more() === 0 && (rarity() === "epic" || rarity() === "legendary" || rarity() === "mythic")}>
        <View class="@Layout.content w-indicator h-control bg-epic shadow-glow-lg shadow-xp group-data-legendary:bg-gold group-data-legendary:shadow-glow-lg group-data-legendary:shadow-gold group-data-mythic:bg-mythic group-data-mythic:shadow-glow-lg group-data-mythic:shadow-mythic opacity-quiet pointer-events-none" />
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<LootLabelProps>> = {
  default: {"entity":0,"at":"0 0 0","height":0,"name":"Ember Blade","count":1,"rarity":"epic","hovered":false,"action":"","more":0,"tiers":[]},
  common: {"name":"Rusted Buckle","rarity":""},
  stack: {"name":"Gold","count":214,"rarity":""},
  uncommon: {"name":"Wolfhide Bracers","rarity":"uncommon"},
  rare: {"name":"Stormglass Pendant","rarity":"rare"},
  legendary: {"name":"Crown of the Ninefold King","rarity":"legendary"},
  hovered: {"hovered":true,"action":"pick"},
  more: {"name":"","more":6,"rarity":"","tiers":[{"id":"a","rarity":"rare"},{"id":"b","rarity":"uncommon"},{"id":"c","rarity":"uncommon"},{"id":"d","rarity":""}]},
  overflow: {"name":"Blade of the Ninefold King’s Last Oath, Reforged in Ember","count":1250,"rarity":"legendary"},
};
