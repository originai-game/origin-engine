import { Button } from "../../controls/button";
import type { Texture } from "@origingame/engine";
import { Icon, Image, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgPlaceCardProps {
  /** Classes after its own on the card (a placement, a width). */
  class?: string;
  /** The place's name, the card's heading and label. */
  name: string;
  /** The region it lies in, as the game words it (Ashen Vale), on the art band; empty hides it. */
  region: string;
  /** A line or two about it; empty hides it. */
  about: string;
  /** Its picture (og.load.texture) on the art band; 0 draws a lit gradient with the glyph. */
  picture: Texture | 0;
  /** The glyph on the band when there is no picture (default map). */
  glyph?: string;
  /** A suggested level or danger as the game words it (Lv 20–24), on a tag; empty hides it. */
  level: string;
  /** What fast travel costs, as the game words it (120 gold), on the travel button; empty hides it. */
  cost: string;
  /** The player has marked it: the flag button is lit and reads Unmark. */
  marked: boolean;
  /** Fast travel to it is possible: the gold button is enabled; false greys it. */
  canTravel: boolean;
  /** Mark or unmark: fires when the player presses the flag button; the game flips marked. */
  onMark?: (e: UiEvent) => void;
  /** Fast travel: fires when the player presses the enabled travel button. */
  onTravel?: (e: UiEvent) => void;
}

/**
 * A place the player picked on the map: its name, region, suggested level,
 * a line about it and what fast travel costs; the player marks it or
 * travels there. As a game card: an art band (its picture, or
 * a lit gradient with a glyph) with its region on a tag and a corner flag
 * when marked; under it its name in display type over a gold rule, its
 * level tag, a line about it, and the actions: a square steel flag button
 * (Mark or Unmark) and the gold Fast travel plate with its cost. Reports
 * mark and travel.
 *
 * Also known as: location card, point of interest, map pin details, fast travel, waypoint info, location tooltip.
 */
export function RpgPlaceCard(props: RpgPlaceCardProps) {
  const markLabel = () => props.marked ? t("rpg.place.unmark") : t("rpg.place.mark");
  return (
    <View class={`@container/place-card-body flex-col w-full max-w-pane-sm overflow-hidden ${packClass("RpgPlaceCard", "frame")} ${props.class ?? ""}`} role="region" label={props.name} data-marked={props.marked} sound="open">
      {/* Art band */}
      <View class={`relative w-full h-4xl @Layout.content overflow-hidden items-center justify-center ${packClass("RpgPlaceCard", "band")}`}>
        <Show when={props.picture !== 0} fallback={<Icon class={`size-art ${packClass("RpgPlaceCard", "band-icon")}`} name={props.glyph || "map"} />}>
          <Image class="absolute inset-0 size-full object-cover" src={props.picture} />
        </Show>
        <View class={`absolute inset-x-0 bottom-0 h-1/2 ${packClass("RpgPlaceCard", "picture-shade")}`} />
        <Show when={props.region}>
          <View class={`absolute top-sm start-sm flex-row items-center gap-1 ${packClass("RpgPlaceCard", "region")}`}>
            <Icon class="size-icon-sm" name="map" />
            <Text class="whitespace-nowrap">{props.region}</Text>
          </View>
        </Show>
        <Show when={props.marked}>
          <View class={`absolute top-0 end-sm flex-col items-center justify-center w-lg h-xl ${packClass("RpgPlaceCard", "marker")}`} cue="stamp" cueKey={props.marked ? 1 : 0}>
            <Icon class="size-icon-lg" name="flag" />
          </View>
        </Show>
      </View>
      {/* Body */}
      <View class="flex-col w-full gap-2 px-5 pt-3 pb-4">
        <View class="flex-row items-center w-full gap-2">
          <Text role="heading" level={3} class={`@Layout.fill min-w-0 line-clamp-2 ${packClass("RpgPlaceCard", "name")}`}>
            {props.name}
          </Text>
          <Show when={props.level}>
            <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgPlaceCard", "level")}`}>{props.level}</Text>
          </Show>
        </View>
        <View class={`w-full h-line-thick @Layout.content ${packClass("RpgPlaceCard", "rule")}`} />
        <Show when={props.about}>
          <Text class={`line-clamp-3 ${packClass("RpgPlaceCard", "about")}`}>{props.about}</Text>
        </Show>
        <View class="flex-row items-stretch w-full gap-2 pt-2 @Layout.content">
          <Button class={`size-control-lg p-0 items-center justify-center @Layout.content ${packClass("RpgPlaceCard", "mark")}`} variant="neutral" label={markLabel()} pressed={props.marked} selected={props.marked} data-marked={props.marked} onPress={(e) => props.onMark?.(e)}>
            <Icon class="size-icon-xl" name="flag" />
          </Button>
          <Button class="@Layout.fill min-h-control-lg flex-row items-center justify-center gap-2 px-4" variant="primary" label={t("rpg.place.travel")} disabled={!props.canTravel} onPress={(e) => props.onTravel?.(e)}>
            <Icon class="size-icon-lg" name="map" />
            <Text class={`whitespace-nowrap ${packClass("RpgPlaceCard", "travel")}`}>{t("rpg.place.travel")}</Text>
            <Show when={props.cost}>
              <View class={`flex-row items-center gap-1 ${packClass("RpgPlaceCard", "cost")}`}>
                <Icon class="size-icon-sm" name="coin" />
                <Text class="whitespace-nowrap">{props.cost}</Text>
              </View>
            </Show>
          </Button>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgPlaceCardProps>> = {
  default: { name: "Dawnhold Ruins", region: "Ashen Vale", about: "Crumbling walls overlook the valley. The old bell still rings at dusk, though no one has climbed the tower in forty years.", picture: 0, glyph: "crown", level: "Lv 20–24", cost: "120", marked: false, canTravel: true },
  marked: { name: "Saltmarsh Shrine", region: "The Drowned Coast", about: "A shrine to the tide-mother, half sunk in the reeds.", picture: 0, glyph: "drop", level: "Lv 8", cost: "", marked: true, canTravel: true },
  locked: { name: "The Ninefold Gate", region: "Highlands", about: "Undiscovered. Reach it on foot to unlock fast travel.", picture: 0, glyph: "lock", level: "Lv 40+", cost: "", marked: false, canTravel: false },
};
