import { For, Icon, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./world.en.strings.ts";

export interface LootTier {
  /** Its key: a dot keeps its node while it stays in the list. */
  id: string;
  /** The folded item's tier: uncommon, rare, epic, legendary or mythic colours its dot; empty or any other word is common. */
  rarity?: string;
}

export interface LootLabelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The item, by its bits (0: use at). Default 0. */
  entity?: number;
  /** A world point it lies at without an entity (x y z), in world units; a missing or unreadable part is 0. Default "0 0 0". */
  at?: string;
  /** World units above it the label stands. Default 0. */
  height?: number;
  /** The item's name, in its tier's ink; a long one scrolls on one line. */
  name?: string;
  /** Optional atlas icon for the item (defaults to a rarity-appropriate crest icon). */
  icon?: string;
  /** A stack's size, a count, shown as ×n from 2. Default 0. */
  count?: number;
  /** Its tier: common (empty), uncommon, rare, epic, legendary or mythic: drives its diamond, edge and ink, and the light pillar (rare and up); any other word is drawn as common. */
  rarity?: string;
  /** Aimed at or under the pointer (the chip takes :hover too): it lifts 1.06 times, its shade deepens and the pick-up key shows. Default false. */
  hovered?: boolean;
  /** The input action whose bound key shows on a hovered label (og.input.defineAction); empty shows none. */
  action?: string;
  /** A label standing for this many more items the game folded into one (+n), with a dot per tier in tiers; 0 is an item's own label, and a +n label has no beam. Default 0. */
  more?: number;
  /** The folded items' tiers, keyed rows of { id, rarity }, a diamond each on a +n label. */
  tiers?: ReadonlyArray<LootTier>;
  /** Fires when the player presses the label, with the press event: the game owns what is picked up. */
  onPick?: (e: UiEvent) => void;
  /** Hidden beyond this distance from the camera, in world units; zero or omitted is unlimited. */
  maxDistance?: number;
  /** Distance in world units at which the label is drawn at scale 1 (nearer is larger); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Minimum world-distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Maximum world-distance scale when `scaleAt` is set. Default 1.5. */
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

function defaultLootIcon(rarity: string): string {
  if (rarity === "legendary" || rarity === "mythic") return "crown";
  if (rarity === "epic" || rarity === "rare") return "gem";
  if (rarity === "uncommon") return "star";
  return "bag";
}

function pillarSize(rarity: string): string {
  if (rarity === "mythic" || rarity === "legendary") return "w-md h-5xl";
  if (rarity === "epic") return "w-sm h-4xl";
  return "w-xs h-3xl";
}

function groundSize(rarity: string): string {
  if (rarity === "mythic" || rarity === "legendary") return "w-xxl h-sm";
  if (rarity === "epic") return "w-xl h-xs";
  return "w-lg h-dot-lg";
}

/**
 * Names an item lying in the world and lets the player pick it up: its `name`,
 * tier, icon and stack count, or a +n label for several folded into one.
 * An item on the ground: its tier's diamond, icon and name stroked on the
 * scene in the tier's ink, a lit tier edge down its start, a shimmer across
 * legendary and mythic, over a tall beam of light and a ground flare for
 * rare, epic, legendary and mythic drops. Reports
 * pick; the game owns what is picked up.
 *
 * Also known as: loot tag, item label, drop label, ground item name, loot beam, item nameplate, pickup label.
 */
export function LootLabel(props: LootLabelProps) {
  const rarity = () => ((props.rarity ?? "") == "" ? "common" : (props.rarity ?? ""));
  const name = () => props.name ?? "";
  const action = () => props.action ?? "";
  const more = () => props.more ?? 0;
  const hasPillar = () => more() === 0 && (rarity() === "rare" || rarity() === "epic" || rarity() === "legendary" || rarity() === "mythic");
  const isHighTier = () => rarity() === "legendary" || rarity() === "mythic";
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
        class={`group/chip relative overflow-hidden flex-row items-center gap-x-2 ps-3.5 pe-3 py-1.5 @Layout.content max-w-full whitespace-nowrap ${packClass("LootLabel", "chip")}`}
        data-more={more() > 0}
        data-hovered={props.hovered}
        label={more() > 0 ? t("world.loot.moreName", { n: more() }) : name()}
        onPress={(e) => props.onPick?.(e)}
      >
        <Show when={more() === 0 && isHighTier()}>
          <View class={`absolute start-0 top-0 bottom-0 w-3/10 ${packClass("LootLabel", "shimmer")} pointer-events-none`} />
        </Show>
        <View class={`absolute start-0 top-0 bottom-0 w-dot ${packClass("LootLabel", "strip")}`} />
        <Show when={props.hovered && action() !== ""}>
          <Text class={`relative @Layout.content ${packClass("LootLabel", "key")}`} glyph={action()} />
        </Show>
        <Show when={more() > 0}>
          <Text class={`relative @Layout.content ${packClass("LootLabel", "count")}`}>{t("world.loot.more", { n: more() })}</Text>
          <For each={props.tiers ?? []} key={(d) => d.id}>
            {(d) => <View class={`relative @Layout.content size-dot-lg ${packClass("LootLabel", "tier")}`} data-rarity-uncommon={d().rarity === "uncommon"} data-rarity-rare={d().rarity === "rare"} data-rarity-epic={d().rarity === "epic"} data-rarity-legendary={d().rarity === "legendary"} data-rarity-mythic={d().rarity === "mythic"} />}
          </For>
        </Show>
        <Show when={more() === 0}>
          {/* Rarity crest + item icon */}
          <View class="relative @Layout.content flex-row items-center gap-1 pointer-events-none">
            <View class={`size-dot-lg ${packClass("LootLabel", "crest")}`} />
            <Icon class={`size-icon-lg ${packClass("LootLabel", "icon")}`} name={props.icon || defaultLootIcon(rarity())} />
          </View>
          <Text class={`relative @Layout.text max-w-6xl truncate ${packClass("LootLabel", "name")}`}>{name()}</Text>
          <Show when={(props.count ?? 0) > 1}>
            <Text class={`relative @Layout.content ${packClass("LootLabel", "count")}`}>{t("world.loot.count", { count: props.count ?? 0 })}</Text>
          </Show>
        </Show>
      </Button>
      {/* Tapered vertical light pillar radiating upward from a glowing ground ring */}
      <Show when={hasPillar()}>
        <View class="relative flex-col items-center pointer-events-none">
          <View class={`-mt-xxs size-dot-lg ${packClass("LootLabel", "crest")}`} />
          <View class={`relative flex-col items-center justify-end ${pillarSize(rarity())} ${packClass("LootLabel", "beam")}`}>
            <View class={`w-indicator h-full ${packClass("LootLabel", "beam-core")}`} />
          </View>
          <View class={`relative -mt-xxs flex items-center justify-center ${groundSize(rarity())} ${packClass("LootLabel", "ground")}`}>
            <View class={`w-1/2 h-dot-xs ${packClass("LootLabel", "spark")}`} />
          </View>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<LootLabelProps>> = {
  default: {"entity":0,"at":"0 0 0","height":0,"name":"Ember Blade","icon":"sword","count":1,"rarity":"epic","hovered":false,"action":"","more":0,"tiers":[]},
  common: {"name":"Rusted Buckle","icon":"shield","rarity":""},
  stack: {"name":"Gold","icon":"coin","count":214,"rarity":""},
  uncommon: {"name":"Wolfhide Bracers","icon":"shield","rarity":"uncommon"},
  rare: {"name":"Stormglass Pendant","icon":"gem","rarity":"rare"},
  legendary: {"name":"Crown of the Ninefold King","icon":"crown","rarity":"legendary"},
  epic: {"name":"Ember Blade","icon":"sword","rarity":"epic"},
  mythic: {"name":"Heart of the Hollow Star","icon":"gem","rarity":"mythic"},
  hovered: {"name":"Stormglass Pendant","icon":"gem","rarity":"rare","hovered":true,"action":"interact"},
  more: {"name":"","more":6,"rarity":"","tiers":[{"id":"a","rarity":"rare"},{"id":"b","rarity":"uncommon"},{"id":"c","rarity":"uncommon"},{"id":"d","rarity":""}]},
  overflow: {"name":"Blade of the Ninefold King’s Last Oath, Reforged in Ember","icon":"sword","count":1250,"rarity":"legendary"},
};
