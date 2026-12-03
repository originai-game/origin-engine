import { For, Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./star-bar.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface StarBarStar {
  id: string;
  /** Where it sits on the track, a fraction of max (0 to 1). */
  at: number;
}

export interface StarBarProps {
  class?: string;
  /** The score. */
  value?: number;
  /** The bar's full score (its last threshold). Default 1. */
  max?: number;
  /** The thresholds: lit once the score reaches each. */
  stars?: ReadonlyArray<StarBarStar>;
  /** A caption over the score; empty is none. */
  label?: string;
  /** The score in words instead of the grouped number. */
  valueText?: string;
  /** One row: the score beside a shorter bar. */
  compact?: boolean;
}

/**
 * A score against its thresholds: the figure over a track that fills in
 * the style's gold, each threshold a star set on the track where it falls,
 * lit once the score reaches it. The stars are the style's rating stars,
 * the same as a level's or a results screen's. The style draws SVG stars;
 * here each is the atlas star icon in a seat, which keeps their shape and
 * colour but not the style's glow.
 */
export function StarBar(props: StarBarProps) {
  const slot = useDockedHudSlot();
  const compact = () => props.compact ?? slot?.().compact ?? false;
  const max = () => props.max ?? 1;
  const stars = () => props.stars ?? [];
  const lit = (at: number) => (props.value ?? 0) >= at * max();
  return (
    <View
      class={`group/starbar flex-col items-center min-w-0 max-w-full gap-1 data-compact:flex-row ${props.class ?? ""}`}
      data-compact={compact()}
      role="meter"
      label={props.label || t("component.star-bar.name")}
      valueMin={0}
      valueMax={max()}
      valueNow={props.value ?? 0}
    >
      <View class={`flex-col min-w-0 max-w-full items-center ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")}`}>
        <Show when={(props.label ?? "") !== "" && !compact()}>
          <Text class={packClass("StarBar", "label")}>{props.label}</Text>
        </Show>
        <Text class={`${packClass("StarBar", "value")} whitespace-nowrap`}>{props.valueText || formatNumber(props.value ?? 0)}</Text>
      </View>
      <View class={`relative w-pane-xs min-w-0 max-w-full group-data-compact/starbar:w-xxl group-data-compact/starbar:h-icon-lg h-icon-xl`}>
        <View class={`absolute inset-x-lg top-md h-dot-lg overflow-hidden ${packClass("StarBar", "track")} group-data-compact/starbar:inset-x-md group-data-compact/starbar:top-panel-tight group-data-compact/starbar:h-meter-thin`}>
          <View class={`h-full ${packClass("StarBar", "fill")}`} style={{ width: `${((props.value ?? 0) / max()) * 100}%` }} />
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
