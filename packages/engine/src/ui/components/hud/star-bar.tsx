import { For, Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./star-bar.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface StarBarStar {
  /** A stable key for the star. */
  id: string;
  /** Where it sits on the track, a fraction of max (0 to 1); it lights once the score reaches at × max. */
  at: number;
}

export interface StarBarProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The score, in max's units. Default 0. */
  value?: number;
  /** The bar's full score (its last threshold); 0 or less draws an empty track with no star lit. Default 1. */
  max?: number;
  /** The thresholds: lit once the score reaches each. */
  stars?: ReadonlyArray<StarBarStar>;
  /** A caption over the score (not shown when compact), also its accessible name; empty is none (a screen reader then calls it Score). */
  label?: string;
  /** The score in words instead of the grouped number; empty is the number. */
  valueText?: string;
  /** One row: the score beside a shorter bar. Default: the docked HUD slot's compact state, else false. */
  compact?: boolean;
}

/**
 * A score against star thresholds, as in a level's one-to-three-star
 * rating: the figure over a track that fills, each star lit once the
 * score reaches it. The track fills in
 * the style's gold, each threshold a star set on the track where it falls.
 * The stars are the style's rating stars,
 * the same as a level's or a results screen's. The style draws SVG stars;
 * here each is the atlas star icon in a seat, which keeps their shape and
 * colour but not the style's glow.
 *
 * Also known as: star rating, score bar, star meter, star thresholds, level rating, three-star rating.
 */
export function StarBar(props: StarBarProps) {
  const slot = useDockedHudSlot();
  const compact = () => props.compact ?? slot?.().compact ?? false;
  const max = () => Math.max(props.max ?? 1, 0);
  const value = () => props.value ?? 0;
  const fill = () => (max() > 0 ? Math.min(Math.max(value() / max(), 0), 1) : 0);
  const stars = () => props.stars ?? [];
  const lit = (at: number) => max() > 0 && value() >= at * max();
  return (
    <View
      class={`group/starbar flex-col items-center min-w-0 max-w-full gap-1 data-compact:flex-row ${props.class ?? ""}`}
      data-compact={compact()}
      role="meter"
      label={props.label || t("component.star-bar.name")}
      valueMin={0}
      valueMax={max()}
      valueNow={Math.min(Math.max(value(), 0), max())}
    >
      <View class={`flex-col min-w-0 max-w-full items-center ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")}`}>
        <Show when={(props.label ?? "") !== "" && !compact()}>
          <Text class={packClass("StarBar", "label")}>{props.label}</Text>
        </Show>
        <Text class={`${packClass("StarBar", "value")} whitespace-nowrap`}>{props.valueText || formatNumber(props.value ?? 0)}</Text>
      </View>
      <View class={`relative w-pane-xs min-w-0 max-w-full group-data-compact/starbar:w-xxl group-data-compact/starbar:h-icon-lg h-icon-xl`}>
        <View class={`absolute inset-x-lg top-md h-dot-lg overflow-hidden ${packClass("StarBar", "track")} group-data-compact/starbar:inset-x-md group-data-compact/starbar:top-panel-tight group-data-compact/starbar:h-meter-thin`}>
          <View class={`h-full ${packClass("StarBar", "fill")}`} style={{ width: `${fill() * 100}%` }} />
        </View>
        <For each={stars()} key={(star) => star.id}>
          {(star) => (
            <View class="absolute inset-x-0 top-0 flex-row pointer-events-none">
              <View class="basis-0" style={{ flexGrow: Math.min(Math.max(star().at, 0), 1) }} />
              <View
                class={`@Layout.content size-icon-xl ${packClass("StarBar", "star")} flex-row items-center justify-center group-data-compact/starbar:size-icon-lg ${lit(star().at) ? packClass("StarBar", "star", "lit") : packClass("StarBar", "star", "unlit")}`}
                data-lit={lit(star().at)}
              >
                <Icon class={`size-37/50 ${lit(star().at) ? packClass("StarBar", "star-icon", "lit") : packClass("StarBar", "star-icon", "unlit")}`} name="star" />
              </View>
              <View class="basis-0" style={{ flexGrow: 1 - Math.min(Math.max(star().at, 0), 1) }} />
            </View>
          )}
        </For>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<StarBarProps>> = {
  default: {"value":2140,"max":3000,"stars":[{"id":"1","at":0.3333},{"id":"2","at":0.6667},{"id":"3","at":1}],"label":"Score","valueText":"","compact":false},
};
