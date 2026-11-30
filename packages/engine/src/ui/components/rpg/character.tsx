import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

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
  slots?: ReadonlyArray<{ id: string; side: string; label: string; icon: string; rarity: string }>;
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

/**
 * A character sheet: a portrait with name and class, two columns of
 * equipment slots either side of the full figure, and the attributes in two
 * columns beneath. The game owns what fits where; the sheet reports choose
 * (a slot's key) and unequip (X or pad Y on the focused slot, its key).
 */
export function RpgCharacter(props: RpgCharacterProps) {
  return (
    <View
      class={`@container/character-body @Layout.pane group/sheet flex-col ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : props.name}
      data-narrow={props.compact}
      data-dense={props.dense}
    >
      <Show when={props.title !== ""} fallback={
          <View class={`flex-row items-start w-full gap-x-3 pb-2 inset-shadow-underline inset-shadow-sheen`}>
            <Show when={props.portrait !== 0}>
              <Image
                class={`size-portrait @Layout.content rounded-block @max-reflow/character-body:size-icon-xxl`}
                src={props.portrait}
                label=""
              />
            </Show>
            <View class={`flex-col items-start @Layout.text gap-y-0.5`}>
              <Text
                class={`max-w-full text-3xl leading-flat font-bold tracking-label uppercase text-fg @max-reflow/character-body:text-xl`}
              >
                {props.name}
              </Text>
              <Text
                class={`max-w-full text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted`}
              >
                {props.line}
              </Text>
              <View class={`w-full h-line bg-rim`} role="separator" />
            </View>
          </View>
      }>
        <View class={`flex-row items-center justify-center w-full @Layout.content`}>
          <View class={`w-icon-xxl h-icon-xs @Layout.content`} />
          <Text
            class={`@Layout.text text-title leading-tight font-bold tracking-label uppercase text-fg text-center whitespace-normal`}
          >
            {props.title}
          </Text>
          <View class={`w-icon-xxl h-icon-xs @Layout.content`} />
        </View>
      </Show>
      <View class={`relative flex-row justify-between w-full px-1 py-2 bg-linear-to-b from-hud-accent to-transparent`}>
        <Show when={props.figure !== 0}>
          <View class={`absolute left-9/50 top-0 bottom-0 w-16/25`}>
            <Image class={`size-full`} src={props.figure} label="" />
          </View>
        </Show>
        <View class={`relative flex-col justify-between self-stretch gap-y-1`} role="group">
          <For each={props.slots ?? []} key={(s) => s.id}>
            {(s) => (
            <Show when={s().side === "start"}>
              <Button
                class={`flex-row items-center justify-center gap-1 group/cell flex size-slot p-1 text-fg data-empty:bg-tile data-empty:text-fg-muted @max-reflow/character-body:size-lg @max-reflow/character-body:p-0.5 group-data-dense/sheet:size-icon-xxl group-data-dense/sheet:p-0.5 `}
                variant="neutral"
                label={s().label}
                selected={s().id === props.selected}
                data-empty={!s().icon}
                data-selected={s().id === props.selected}
                data-rarity-common={!!s().icon && s().rarity === "common"}
                data-rarity-uncommon={!!s().icon && s().rarity === "uncommon"}
                data-rarity-rare={!!s().icon && s().rarity === "rare"}
                data-rarity-epic={!!s().icon && s().rarity === "epic"}
                data-rarity-legendary={!!s().icon && s().rarity === "legendary"}
                data-rarity-mythic={!!s().icon && s().rarity === "mythic"}
                onPress={(e) => props.onChoose?.(e, s().id)}
                onAction={{ details: (e) => props.onUnequip?.(e, s().id) }}
                agentActions={props.onUnequip ? "unequip" : undefined}
                onAgent={(e) => { if (e.key === "unequip") props.onUnequip?.(e, s().id); }}
              >
                <View class={`flex-col justify-center items-center w-full h-full`}>
                  <Icon
                    class={`size-full group-data-empty/cell:size-1/2`}
                    name={s().icon || "plus"}
                  />
                </View>
              </Button>
            </Show>
            )}
          </For>
        </View>
        <View class={`relative flex-col justify-between self-stretch gap-y-1`} role="group">
          <For each={props.slots ?? []} key={(s) => s.id}>
            {(s) => (
            <Show when={s().side === "end"}>
              <Button
                class={`flex-row items-center justify-center gap-1 group/cell flex size-slot p-1 text-fg data-empty:bg-tile data-empty:text-fg-muted @max-reflow/character-body:size-lg @max-reflow/character-body:p-0.5 group-data-dense/sheet:size-icon-xxl group-data-dense/sheet:p-0.5 `}
                variant="neutral"
                label={s().label}
                selected={s().id === props.selected}
                data-empty={!s().icon}
                data-selected={s().id === props.selected}
                data-rarity-common={!!s().icon && s().rarity === "common"}
                data-rarity-uncommon={!!s().icon && s().rarity === "uncommon"}
                data-rarity-rare={!!s().icon && s().rarity === "rare"}
                data-rarity-epic={!!s().icon && s().rarity === "epic"}
                data-rarity-legendary={!!s().icon && s().rarity === "legendary"}
                data-rarity-mythic={!!s().icon && s().rarity === "mythic"}
                onPress={(e) => props.onChoose?.(e, s().id)}
                onAction={{ details: (e) => props.onUnequip?.(e, s().id) }}
                agentActions={props.onUnequip ? "unequip" : undefined}
                onAgent={(e) => { if (e.key === "unequip") props.onUnequip?.(e, s().id); }}
              >
                <View class={`flex-col justify-center items-center w-full h-full`}>
                  <Icon
                    class={`size-full group-data-empty/cell:size-1/2`}
                    name={s().icon || "plus"}
                  />
                </View>
              </Button>
            </Show>
            )}
          </For>
        </View>
      </View>
      <Show when={(props.attributes ?? []).length}>
        <View
          class={`flex flex-wrap items-stretch w-full gap-x-3 gap-y-1 pt-2 inset-shadow-lit group-data-dense/sheet:gap-x-2`}
          role="table"
          label={t("rpg.character.attributes")}
        >
          <View class={`flex-col self-stretch @Layout.fill`}>
            <For each={props.attributes ?? []} key={(a) => a.id}>
              {(a) => (
              <Show when={a().group === "a"}>
                <View class={`flex-row items-center gap-2 py-1 inset-shadow-underline inset-shadow-sheen`} role="row">
                  <Icon class={`text-fg-muted size-icon-sm @Layout.content group-data-dense/sheet:hidden`} name={a().icon} />
                  <Text class={`@Layout.viewport text-caption font-semibold text-fg-muted`} role="rowheader">
                    {a().label}
                  </Text>
                  <Text class={`@Layout.content whitespace-nowrap text-lg font-bold tabular-nums`} role="cell">
                    {a().value}
                  </Text>
                </View>
              </Show>
              )}
            </For>
          </View>
          <View class={`w-line self-stretch group-data-narrow/sheet:hidden`} />
          <View class={`flex-col self-stretch @Layout.fill`}>
            <For each={props.attributes ?? []} key={(a) => a.id}>
              {(a) => (
              <Show when={a().group === "b"}>
                <View class={`flex-row items-center gap-2 py-1 inset-shadow-underline inset-shadow-sheen`} role="row">
                  <Icon class={`text-fg-muted size-icon-sm @Layout.content group-data-dense/sheet:hidden`} name={a().icon} />
                  <Text class={`@Layout.viewport text-caption font-semibold text-fg-muted`} role="rowheader">
                    {a().label}
                  </Text>
                  <Text class={`@Layout.content whitespace-nowrap text-lg font-bold tabular-nums`} role="cell">
                    {a().value}
                  </Text>
                </View>
              </Show>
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
