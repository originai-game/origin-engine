import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { Icon, Image, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import { HudPlate } from "../hud/hud-plate";
import "./rpg.en.strings.ts";

export interface RpgPlaceCardProps {
  class?: string;
  /** The place's name. */
  name: string;
  /** A line or two about it; empty hides it. */
  about: string;
  /** Its picture (og.load.texture); 0 hides it. */
  picture: Texture | 0;
  /** The player has marked it: the button offers Unmark. */
  marked: boolean;
  /** Fast travel to it is possible: the button is enabled. */
  canTravel: boolean;
  /** Mark or unmark. */
  onMark?: (e: UiEvent) => void;
  /** Fast travel. */
  onTravel?: (e: UiEvent) => void;
}

/**
 * A place picked on the map, on dark glass: its picture at the start
 * fading into the glass, its name in the HUD's title type over a gold
 * rule, a line about it, and two buttons, Mark (a lit ghost plate) and
 * Fast travel (the gold primary plate). Reports mark (marking or
 * unmarking) and travel (fast travel). Narrow the line about it is left
 * out, so the name and the buttons keep their room.
 */
export function RpgPlaceCard(props: RpgPlaceCardProps) {
  return (
    <HudPlate variant="minimal" class={`w-full ${props.class ?? ""}`} role="region" label={props.name}>
    <View class={`@container/place-card-body flex-row items-stretch w-full @Layout.text gap-x-4 @max-reflow/place-card-body:gap-x-3`}>
      <Show when={props.picture}>
        <View class="relative @Layout.content w-17/50 @max-reflow/place-card-body:w-13/50 overflow-hidden rounded-card shadow-plate">
          <Image class="absolute inset-0 size-full" src={props.picture} />
          <View class="absolute inset-x-0 bottom-0 h-1/2 bg-linear-to-t from-shade-deep to-transparent" />
        </View>
      </Show>
      <View class={`flex-col justify-center @Layout.viewport gap-y-1.5 py-md`}>
        <Text role="heading" level={3} class={`max-w-full text-start font-display text-display-lg leading-flat font-bold tracking-wide whitespace-nowrap overflow-hidden text-fg ${packClass("Hud", "text")} @max-reflow/place-card-body:text-3xl`}>
          {props.name}
        </Text>
        <View class="w-full h-line @Layout.content bg-linear-to-r from-gold via-gold/60 to-transparent" />
        <Show when={props.about}>
          <Text class={`line-clamp-2 text-start text-base leading-normal text-fg-muted text-shadow-tag overflow-hidden @max-reflow/place-card-body:hidden`}>
            {props.about}
          </Text>
        </Show>
        <View class="flex-row w-full @Layout.content gap-1 pt-1">
          <Button class={`transition duration-fast @Layout.action flex-row items-center justify-center gap-1 px-sm text-caption font-bold tracking-label uppercase `} variant="neutral" label={props.marked ? t("rpg.place.unmark") : t("rpg.place.mark")} pressed={props.marked} selected={props.marked} data-marked={props.marked} onPress={(e) => props.onMark?.(e)}>
            <Icon class="@Layout.content size-icon-xs @max-reflow/place-card-body:hidden" name="flag" />
            <Text class="whitespace-nowrap">{props.marked ? t("rpg.place.unmark") : t("rpg.place.mark")}</Text>
          </Button>
          <Button class={`transition duration-fast @Layout.action flex-row items-center justify-center gap-1 px-sm text-caption font-bold tracking-label uppercase disabled:opacity-dim `} variant={"primary"} label={t("rpg.place.travel")} disabled={!props.canTravel} onPress={(e) => props.onTravel?.(e)}>
            <Icon class="@Layout.content size-icon-xs @max-reflow/place-card-body:hidden" name="map" />
            <Text class="whitespace-nowrap">{t("rpg.place.travel")}</Text>
          </Button>
        </View>
      </View>
    </View>
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<RpgPlaceCardProps>> = {
  default: {"name":"Dawnhold Ruins","about":"Crumbling walls overlook the valley.","picture":0,"marked":false,"canTravel":true},
  marked: {"name":"Dawnhold Ruins","about":"Crumbling walls overlook the valley. The old bell still rings at dusk, though no one has climbed the tower in forty years.","picture":0,"marked":true,"canTravel":false},
};
