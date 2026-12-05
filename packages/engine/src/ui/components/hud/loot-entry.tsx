import { Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import "./loot-entry.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "./hud-plate";

export interface HudLootEntryProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The item's name (Ember Blade). */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** common (the default), uncommon, rare, epic, legendary or mythic: the edge's colour (on data-rarity); an epic, legendary or mythic item's name is inked too and its row plays the unlock sound, any other the reward sound. */
  rarity?: string;
  /** The rarity as the game words it (Epic), on a tag; empty is none. */
  label?: string;
  /** The count gained, written ×3 (or +1,240 when currency is true); 0 or less hides it. */
  quantity?: number;
  /** The quantity is money (gold): written as a gain. */
  currency?: boolean;
  /** An old row on its way out: dimmed. */
  fading?: boolean;
}

/**
 * One item the player just looted: its art, name, rarity and the count or
 * money gained, as one row of a loot feed. A block a feed is built from:
 * the icon, the name, the rarity on a tag and the count, on a compact
 * translucent capsule (HudPlate ribbon) whose start mark is tinted by
 * rarity; a fading row dims. Read only. The art's cut corner
 * (corner-shape) has no TSX surface: a rounded one stands in.
 *
 * Also known as: loot toast, loot notification, item pickup, drop notification, item acquired, loot row.
 */
export function HudLootEntry(props: HudLootEntryProps) {
  const slot = useDockedHudSlot();
  const rarity = () => props.rarity ?? "common";
  return (
    <View
      class={`group/loot flex-row w-fit @Layout.text max-w-full ${packClass("HudLootEntry", "root")} ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={(props.quantity ?? 0) > 0 ? t("hud.loot-entry.row", { name: props.name, quantity: props.currency ? t("hud.loot-entry.gain", { quantity: formatNumber(props.quantity ?? 0) }) : t("hud.loot-entry.count", { quantity: formatNumber(props.quantity ?? 0) }) }) : props.name}
      data-rarity={rarity()}
      data-fading={props.fading}
      sound={rarity() === "legendary" || rarity() === "mythic" || rarity() === "epic" ? "unlock" : "reward"}
    >
      <HudPlate variant="ribbon" class="items-center gap-x-2 ps-0 overflow-hidden max-w-full">
        <View class={`@Layout.content self-stretch w-indicator ${packClass("HudLootEntry", "rarity")}`} data-uncommon={rarity() === "uncommon"} data-rare={rarity() === "rare"} data-epic={rarity() === "epic"} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"} />
        <View class={`relative @Layout.content my-1 size-xl group-data-compact/loot:size-lg ${packClass("HudLootEntry", "icon-frame")} overflow-hidden`}>
          <Show when={props.icon} fallback={
            <Show when={props.glyph}>
              <Icon class={`absolute inset-0 size-full ${packClass("HudLootEntry", "icon")}`} name={props.glyph} />
            </Show>
          }>
            <Image class="absolute inset-0 size-full" src={props.icon} />
          </Show>
        </View>
        <Text class={`@Layout.text ${packClass("HudLootEntry", "name")} whitespace-nowrap truncate`} data-epic={rarity() === "epic"} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"}>
          {props.name}
        </Text>
        <Show when={props.label}>
          <Text class={`@Layout.text ${packClass("HudLootEntry", "label")} whitespace-nowrap truncate ${packClass("Chip", "frame")}`}>
            {props.label}
          </Text>
        </Show>
        <Show when={(props.quantity ?? 0) > 0}>
          <Text class={`@Layout.content ${packClass("HudLootEntry", "quantity")} whitespace-nowrap`} data-legendary={rarity() === "legendary"} data-mythic={rarity() === "mythic"}>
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
