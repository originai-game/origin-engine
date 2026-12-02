import { Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import "./loot-entry.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "./hud-plate";

export interface HudLootEntryProps {
  class?: string;
  /** The item's name (Ember Blade). */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** common, uncommon, rare, epic or legendary: the edge's colour (on data-rarity); an epic or legendary item's name is inked too. */
  rarity?: string;
  /** The rarity as the game words it (Epic), on a tag; empty is none. */
  label?: string;
  /** The count gained, written ×3 (or +1,240 when currency is true); 0 hides it. */
  quantity?: number;
  /** The quantity is money (gold): written as a gain. */
  currency?: boolean;
  /** An old row on its way out: dimmed. */
  fading?: boolean;
}

/**
 * One row of a HUD's loot feed, a block a feed is built from: an icon,
 * the item's name, its rarity on a tag and the count gained, on a compact
 * translucent capsule (HudPlate ribbon) whose start mark is tinted by
 * rarity; a fading row dims. Read only. The art's cut corner
 * (corner-shape) has no TSX surface: a rounded one stands in.
 */
export function HudLootEntry(props: HudLootEntryProps) {
  const slot = useDockedHudSlot();
  const rarity = () => props.rarity ?? "common";
  return (
    <View
      class={`group/loot flex-row w-fit @Layout.text max-w-full data-fading:opacity-dim ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={(props.quantity ?? 0) > 0 ? t("hud.loot-entry.row", { name: props.name, quantity: props.currency ? t("hud.loot-entry.gain", { quantity: formatNumber(props.quantity ?? 0) }) : t("hud.loot-entry.count", { quantity: formatNumber(props.quantity ?? 0) }) }) : props.name}
      data-rarity={rarity()}
      data-fading={props.fading}
    >
      <HudPlate variant="ribbon" class="items-center gap-x-2 ps-0 overflow-hidden max-w-full">
        <View class={`@Layout.content self-stretch w-indicator bg-sheen data-uncommon:bg-uncommon data-rare:bg-rare data-epic:bg-epic data-legendary:bg-legendary data-mythic:bg-mythic`} data-uncommon={rarity() === "uncommon"} data-rare={rarity() === "rare"} data-epic={rarity() === "epic"} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"} />
        <View class="relative @Layout.content my-1 size-icon group-data-compact/loot:size-icon-sm rounded-control overflow-hidden bg-raised-lo">
          <Show when={props.icon} fallback={
            <Show when={props.glyph}>
              <Icon class="absolute inset-0 size-full text-fg" name={props.glyph} />
            </Show>
          }>
            <Image class="absolute inset-0 size-full" src={props.icon} />
          </Show>
        </View>
        <Text class={`@Layout.text text-sm font-semibold whitespace-nowrap truncate text-fg text-shadow-tag data-epic:text-epic-hi data-legendary:text-legendary data-mythic:text-mythic`} data-epic={rarity() === "epic"} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"}>
          {props.name}
        </Text>
        <Show when={props.label}>
          <Text class={`@Layout.text text-xs font-bold whitespace-nowrap truncate ${packClass("Chip", "frame")}`}>
            {props.label}
          </Text>
        </Show>
        <Show when={(props.quantity ?? 0) > 0}>
          <Text class={`@Layout.content text-sm font-bold tabular-nums whitespace-nowrap text-fg-muted text-shadow-tag data-legendary:text-legendary data-mythic:text-mythic`} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"}>
            {props.currency ? t("hud.loot-entry.gain", { quantity: formatNumber(props.quantity ?? 0) }) : t("hud.loot-entry.count", { quantity: formatNumber(props.quantity ?? 0) })}
          </Text>
        </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudLootEntryProps>> = {
  default: {"name":"Ember Blade","icon":0,"glyph":"sword","rarity":"epic","label":"Epic","quantity":0,"currency":false,"fading":false},
  gold: {"name":"Gold","icon":0,"glyph":"coin","rarity":"legendary","label":"","quantity":1240,"currency":true,"fading":false},
  fading: {"name":"Rune shard","icon":0,"glyph":"gem","rarity":"common","label":"","quantity":3,"currency":false,"fading":true},
  empty: {"name":"","icon":0,"glyph":"","rarity":"common","label":"","quantity":0,"currency":false,"fading":false},
  overflow: {"name":"Greatsword of the Ninefold Gate, Forged in the Ashen Vale","icon":0,"glyph":"sword","rarity":"legendary","label":"Legendary artefact","quantity":123456,"currency":false,"fading":false},
};
