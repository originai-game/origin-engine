import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import { GameTile } from "../base/game-tile";
import "./rpg.en.strings.ts";

export interface RpgCharacterSlot {
  id: string;
  side: string;
  label: string;
  icon: string;
  rarity: string;
}

export interface RpgCharacterProps {
  class?: string;
  /** A heading band over the figure (Equipment); empty shows the name header instead. */
  title: string;
  /** The character's name; with an empty title it heads the sheet beside the portrait. */
  name: string;
  /** The class and level line as the game words it (Rogue · Level 12). */
  line: string;
  /** A head-and-shoulders texture (og.load.texture); 0 hides it. */
  portrait: Texture | 0;
  /** A full-figure texture shown between the slot columns; 0 leaves the ground. */
  figure: Texture | 0;
  /** The equipment slots, keyed rows of { id, side, label, icon, rarity }: side is start or end (the column it stands in, mirrored right to left); an empty icon is an empty slot showing its label. */
  slots?: ReadonlyArray<RpgCharacterSlot>;
  /** The selected slot's id; empty is none. */
  selected: string;
  /** The attributes, keyed rows of { id, group, icon, label, value }: group a or b, the two columns; empty hides them (a page with RpgStats beside it). */
  attributes?: ReadonlyArray<{ id: string; group: string; icon: string; label: string; value: string }>;
  /** Its place is narrow (under about 300 px): the attributes (their split goes) tighten. The place decides, not the screen. */
  compact: boolean;
  /** A wide but short place (a laptop window): smaller slots and tighter attributes. */
  dense: boolean;
  /** The choose event, with the slot's key. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Unequip, from the focused slot (X or pad Y, the details action), with the slot's key. */
  onUnequip?: (e: UiEvent, id: string) => void;
}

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
    <View class="relative flex-col justify-between self-stretch gap-y-2" role="group">
      <For each={columnSlots()} key={(s) => s.id}>
        {(s) => (
          <View
            onAction={props.onUnequip ? { details: (e) => props.onUnequip?.(e, s().id) } : undefined}
            agentActions={props.onUnequip ? "unequip" : undefined}
            onAgent={props.onUnequip ? (e) => { if (e.key === "unequip") props.onUnequip?.(e, s().id); } : undefined}
          >
            <GameTile
              size={props.dense ? "sm" : "md"}
              icon={s().icon || "plus"}
              label={s().label}
              rarity={s().icon ? s().rarity : undefined}
              empty={!s().icon}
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
 * A character sheet: a portrait with name and class, two columns of
 * equipment GameTiles either side of the character preview frame, and
 * attributes in two columns beneath. Reports choose (a slot's key) and
 * unequip (details action on the focused slot, its key).
 */
export function RpgCharacter(props: RpgCharacterProps) {
  return (
    <View
      class={`@container/character-body @Layout.pane group/sheet flex-col gap-3 ${packClass("Panel", "frame")} ${props.class ?? ""}`}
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
                class={`size-portrait @Layout.content ${packClass("RpgCharacter", "portrait")} @max-reflow/character-body:size-icon-xxl`}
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
      <View class={`relative flex-row items-stretch justify-between w-full gap-3 p-3 ${packClass("RpgCharacter", "equipment")} overflow-hidden ${packClass("Well", "frame")}`}>
        <View class={`absolute inset-0 ${packClass("RpgCharacter", "glow")} pointer-events-none`} />
        <EquipmentColumn
          side="start"
          slots={props.slots ?? []}
          selected={props.selected}
          dense={props.dense}
          onChoose={props.onChoose}
          onUnequip={props.onUnequip}
        />
        <View class={`relative @Layout.fill min-h-pane-xs items-center justify-center ${packClass("RpgCharacter", "stage")} overflow-hidden`}>
          <Show
            when={props.figure !== 0}
            fallback={
              <View class="size-full items-center justify-center gap-1">
                <Icon class={`size-art ${packClass("RpgCharacter", "figure-icon")}`} name="person" />
              </View>
            }
          >
            <Image class="size-full object-contain" src={props.figure} label="" />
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
          class={`flex flex-wrap items-stretch w-full gap-x-4 gap-y-1 pt-2 ${packClass("RpgCharacter", "attributes")} group-data-dense/sheet:gap-x-2`}
          role="table"
          label={t("rpg.character.attributes")}
        >
          <View class="flex-col self-stretch @Layout.fill">
            <For each={(props.attributes ?? []).filter((a) => a.group === "a")} key={(a) => a.id}>
              {(a) => (
                <View class={`flex-row items-center gap-2 py-1 ${packClass("RpgCharacter", "attribute")}`} role="row">
                  <Icon class={`${packClass("RpgCharacter", "attribute-icon")} size-icon-sm @Layout.content group-data-dense/sheet:hidden`} name={a().icon} />
                  <Text class={`@Layout.viewport ${packClass("RpgCharacter", "attribute-label")}`} role="rowheader">
                    {a().label}
                  </Text>
                  <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgCharacter", "attribute-value")}`} role="cell">
                    {a().value}
                  </Text>
                </View>
              )}
            </For>
          </View>
          <View class={`w-line ${packClass("RpgCharacter", "divider")} self-stretch group-data-narrow/sheet:hidden`} />
          <View class="flex-col self-stretch @Layout.fill">
            <For each={(props.attributes ?? []).filter((a) => a.group === "b")} key={(a) => a.id}>
              {(a) => (
                <View class={`flex-row items-center gap-2 py-1 ${packClass("RpgCharacter", "attribute")}`} role="row">
                  <Icon class={`${packClass("RpgCharacter", "attribute-icon")} size-icon-sm @Layout.content group-data-dense/sheet:hidden`} name={a().icon} />
                  <Text class={`@Layout.viewport ${packClass("RpgCharacter", "attribute-label")}`} role="rowheader">
                    {a().label}
                  </Text>
                  <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgCharacter", "attribute-value")}`} role="cell">
                    {a().value}
                  </Text>
                </View>
              )}
            </For>
          </View>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgCharacterProps>> = {
  default: {"title":"","name":"Brenna Vale","line":"Ranger · Level 12","portrait":0,"figure":0,"slots":[{"id":"hand","side":"start","label":"Weapon","icon":"sword","rarity":"legendary"},{"id":"neck","side":"end","label":"Amulet","icon":"","rarity":"common"}],"selected":"hand","attributes":[{"id":"vit","group":"a","icon":"heart","label":"Vitality","value":"142"},{"id":"str","group":"b","icon":"sword","label":"Strength","value":"14"}],"compact":false,"dense":false},
};
