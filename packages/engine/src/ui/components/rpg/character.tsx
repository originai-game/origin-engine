import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import { GameTile } from "../base/game-tile";
import "./rpg.en.strings.ts";
import "../panels/economy.en.strings.ts";

export interface RpgCharacterSlot {
  /** The slot's key, reported back with choose and unequip. */
  id: string;
  /** The column it stands in: start or end (mirrored right to left); any other value leaves the slot out. */
  side: string;
  /** The slot's name as the game words it (Weapon): the tile's label, and beside the tile unless the place is narrow. */
  label: string;
  /** The equipped item's atlas icon; empty is an empty slot (a plus in a recessed tile, Empty under the label). */
  icon: string;
  /** The equipped item's rarity: common, uncommon, rare, epic, legendary or mythic (the tile's rim and the word under the label); another word rims as common with no word. */
  rarity: string;
}

export interface RpgCharacterProps {
  /** Classes after its own on the sheet's root (a placement, a size). */
  class?: string;
  /** A heading band over the figure (Equipment); empty shows the name header instead. */
  title: string;
  /** The character's name; with an empty title it heads the sheet beside the portrait. */
  name: string;
  /** The class and level line as the game words it (Rogue · Level 12). */
  line: string;
  /** A head-and-shoulders texture (og.load.texture); 0 hides it. */
  portrait: Texture | 0;
  /** A full-figure texture shown between the slot columns, on the ground; 0 draws a large person glyph there instead. */
  figure: Texture | 0;
  /** The equipment slots, keyed rows of { id, side, label, icon, rarity }: side is start or end (the column it stands in, mirrored right to left); an empty icon is an empty slot showing its label. */
  slots?: ReadonlyArray<RpgCharacterSlot>;
  /** The selected slot's id; empty is none. */
  selected: string;
  /** The attributes as a grid of icon cells, keyed rows of { id, icon, label, value }; empty hides them (a page with RpgStats beside it). */
  attributes?: ReadonlyArray<{ id: string; icon: string; label: string; value: string }>;
  /** Its place is narrow (under about 300 px): the attributes (their split goes) tighten. The place decides, not the screen. */
  compact: boolean;
  /** A wide but short place (a laptop window): smaller slots and tighter attributes. */
  dense: boolean;
  /** The choose event, with the slot's key. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Unequip, from the focused slot (X or pad Y, the details action), with the slot's key. */
  onUnequip?: (e: UiEvent, id: string) => void;
}

const RARITY_NAMES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

function EquipmentColumn(props: {
  side: "start" | "end";
  slots: ReadonlyArray<RpgCharacterSlot>;
  selected: string;
  dense: boolean;
  onChoose?: ((e: UiEvent, id: string) => void) | undefined;
  onUnequip?: ((e: UiEvent, id: string) => void) | undefined;
}) {
  const columnSlots = () => props.slots.filter((s) => s.side === props.side);
  return (
    <View class={`relative @Layout.fill flex-col justify-center ${props.side === "start" ? "items-end" : "items-start"} self-stretch gap-y-4 min-w-0`} role="group">
      <For each={columnSlots()} key={(s) => s.id}>
        {(s) => (
          <View
            class={`group/slot flex-row ${props.side === "start" ? "" : "flex-row-reverse"} items-center gap-3 max-w-full`}
            data-empty={!s().icon}
            data-selected={s().id === props.selected}
            onAction={props.onUnequip ? { details: (e) => props.onUnequip?.(e, s().id) } : undefined}
            agentActions={props.onUnequip ? "unequip" : undefined}
            onAgent={props.onUnequip ? (e) => { if (e.key === "unequip") props.onUnequip?.(e, s().id); } : undefined}
          >
            <View class={`flex-col ${props.side === "start" ? "items-end" : "items-start"} @Layout.text gap-0.5 @max-reflow/character-body:hidden group-data-narrow/sheet:hidden`}>
              <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("RpgCharacter", "slot-label")}`}>{s().label}</Text>
              <Show when={!s().icon || RARITY_NAMES.has(s().rarity)}>
                <Text class={`max-w-full whitespace-nowrap ${packClass("RpgCharacter", "slot-rarity")}`} data-rarity={s().icon ? s().rarity : "none"}>
                  {s().icon ? t(`rpg.craft.rarity.${s().rarity}`) : t("rpg.character.empty")}
                </Text>
              </Show>
            </View>
            <GameTile
              size={props.dense ? "md" : "lg"}
              icon={s().icon || "plus"}
              label={s().label}
              rarity={s().icon ? s().rarity : undefined}
              empty={!s().icon}
              emptyIcon="plus"
              selected={s().id === props.selected}
              onPress={(e) => props.onChoose?.(e, s().id)}
            />
          </View>
        )}
      </For>
    </View>
  );
}

/**
 * The player's character sheet: name and class, the gear in each equipment
 * slot and the attributes; the player picks a slot or unequips it. A
 * portrait with name and class, two columns of equipment GameTiles either
 * side of the character preview frame, and the attributes beneath as a
 * grid of icon cells with big figures. Reports choose (a slot's key) and
 * unequip (details action on the focused slot, its key).
 *
 * Also known as: equipment screen, paper doll, gear screen, character screen, hero sheet, equipped items.
 */
export function RpgCharacter(props: RpgCharacterProps) {
  return (
    <View
      class={`@container/character-body @Layout.pane group/sheet flex-col size-full gap-4 ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : props.name}
      data-narrow={props.compact}
      data-dense={props.dense}
    >
      <Show
        when={props.title !== ""}
        fallback={
          <View class={`flex-row items-center w-full gap-x-3 pb-2 ${packClass("RpgCharacter", "header")}`}>
            <Show when={props.portrait !== 0}>
              <Image
                class={`size-xl @Layout.content ${packClass("RpgCharacter", "portrait")} @max-reflow/character-body:size-icon-xxl`}
                src={props.portrait}
                label=""
              />
            </Show>
            <View class="flex-col items-start @Layout.text gap-y-0.5">
              <Text class={`max-w-full ${packClass("RpgCharacter", "name")}`}>
                {props.name}
              </Text>
              <Text class={`max-w-full ${packClass("RpgCharacter", "line")}`}>
                {props.line}
              </Text>
            </View>
          </View>
        }
      >
        <View class={`flex-row items-center justify-center w-full @Layout.content pb-1 ${packClass("RpgCharacter", "title-bar")}`}>
          <Text class={`@Layout.text ${packClass("RpgCharacter", "title")} text-center whitespace-normal`}>
            {props.title}
          </Text>
        </View>
      </Show>
      <View class={`relative flex-row items-stretch justify-center w-full @Layout.fill min-h-0 gap-6 p-4 ${packClass("RpgCharacter", "equipment")} overflow-hidden ${packClass("Well", "frame")}`}>
        <View class={`absolute inset-0 ${packClass("RpgCharacter", "glow")} pointer-events-none`} />
        <EquipmentColumn
          side="start"
          slots={props.slots ?? []}
          selected={props.selected}
          dense={props.dense}
          onChoose={props.onChoose}
          onUnequip={props.onUnequip}
        />
        <View class={`relative w-2/5 min-w-4xl self-stretch flex-col items-center justify-end ${packClass("RpgCharacter", "stage")} overflow-hidden`}>
          <View class={`absolute inset-x-0 bottom-0 h-1/3 ${packClass("RpgCharacter", "pedestal")} pointer-events-none`} />
          <Show
            when={props.figure !== 0}
            fallback={
              <View class="relative size-full items-center justify-end pb-6">
                <Icon class={`size-7xl group-data-dense/sheet:size-5xl @max-reflow/character-body:size-4xl ${packClass("RpgCharacter", "figure-icon")}`} name="person" />
              </View>
            }
          >
            <Image class="relative size-full object-contain" src={props.figure} label="" />
          </Show>
        </View>
        <EquipmentColumn
          side="end"
          slots={props.slots ?? []}
          selected={props.selected}
          dense={props.dense}
          onChoose={props.onChoose}
          onUnequip={props.onUnequip}
        />
      </View>
      <Show when={(props.attributes ?? []).length}>
        <View
          class={`@Layout.grid grid-cols-6 @max-reflow/character-body:grid-cols-3 group-data-narrow/sheet:grid-cols-2 gap-2 w-full pt-3 @Layout.content ${packClass("RpgCharacter", "attributes")}`}
          role="list"
          label={t("rpg.character.attributes")}
        >
          <For each={props.attributes ?? []} key={(a) => a.id}>
            {(a) => (
              <View class={`flex-row items-center gap-2.5 px-3 py-2 ${packClass("RpgCharacter", "attribute")}`} role="listitem" label={`${a().label} ${a().value}`}>
                <Icon class={`${packClass("RpgCharacter", "attribute-icon")} size-icon-xxl @Layout.content group-data-dense/sheet:size-icon-lg`} name={a().icon} />
                <View class="flex-col @Layout.text">
                  <Text class={`whitespace-nowrap ${packClass("RpgCharacter", "attribute-value")}`} cue="beat" cueKey={a().value}>{a().value}</Text>
                  <Text class={`max-w-full ${packClass("RpgCharacter", "attribute-label")}`}>{a().label}</Text>
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgCharacterProps>> = {
  default: {"title":"","name":"Brenna Vale","line":"Ranger · Level 34","portrait":0,"figure":0,"slots":[{"id":"head","side":"start","label":"Head","icon":"crown","rarity":"rare"},{"id":"chest","side":"start","label":"Chest","icon":"shield","rarity":"epic"},{"id":"hand","side":"start","label":"Weapon","icon":"sword","rarity":"legendary"},{"id":"neck","side":"end","label":"Amulet","icon":"","rarity":"common"},{"id":"ring","side":"end","label":"Ring","icon":"gem","rarity":"uncommon"},{"id":"belt","side":"end","label":"Belt","icon":"bag","rarity":"common"}],"selected":"hand","attributes":[{"id":"str","icon":"sword","label":"Strength","value":"48"},{"id":"dex","icon":"bolt","label":"Dexterity","value":"72"},{"id":"int","icon":"star","label":"Intellect","value":"31"},{"id":"vit","icon":"heart","label":"Vitality","value":"142"},{"id":"arm","icon":"shield","label":"Armour","value":"912"},{"id":"crit","icon":"fire","label":"Critical","value":"24.5%"}],"compact":false,"dense":false},
  equipment: {"title":"Equipment","name":"Brenna Vale","line":"","portrait":0,"figure":0,"slots":[{"id":"hand","side":"start","label":"Weapon","icon":"sword","rarity":"legendary"},{"id":"off","side":"end","label":"Off-hand","icon":"","rarity":"common"}],"selected":"","attributes":[],"compact":false,"dense":false},
};
