import { useDockedHudSlot } from "../../layout/hud-stage";
import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { HudCounter, HudPlate } from "../hud/hud-plate";
import "./rpg.en.strings.ts";

export interface RpgComboProps {
  /** Classes after its own on the root (a placement). */
  class?: string;
  /** The hits in the chain, a count; 0 or less hides the counter. */
  count: number;
  /** The word after the figure as the game words it; empty takes the component's Hits. */
  word: string;
  /** The share of the chain's window still to run, 0 to 1 (the decay bar); 1 or more is full; negative or absent hides the bar. */
  remaining?: number;
  /** The damage multiplier the chain gives (Damage ×1.6); 1 or less hides it. Default 0. */
  multiplier?: number;
}

/**
 * The player's current hit chain: the hit count from `count`, the time left
 * before the chain breaks and the damage multiplier it gives. The combo
 * counter beside the fight: the hits as a large slanted figure with its
 * word, the window still to run as a decay bar under it and the multiplier.
 * The game owns the chain; read only.
 *
 * Also known as: combo meter, hit counter, chain counter, combo streak, hit combo, combo multiplier.
 */
export function RpgCombo(props: RpgComboProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-combo @container/combo @Layout.content flex-col items-end max-w-full ${packClass("RpgCombo", "frame")} ${packClass("Hud", "text")} ${props.class ?? ""}`}
      role="status"
      label={t("rpg.combo.hits", { count: props.count })} data-compact={dock?.().compact}
    >
      <Show when={props.count > 0}>
        <HudPlate variant="minimal" class="items-end max-w-full">
        <View class={`flex-row items-baseline justify-end max-w-full @Layout.text gap-1`}>
          <HudCounter class={`@Layout.content ${packClass("RpgCombo", "count")}`}>
            {formatNumber(props.count)}
          </HudCounter>
          <Text
            class={`@Layout.text ${packClass("RpgCombo", "label")} whitespace-nowrap overflow-hidden`}
          >
            {props.word !== "" ? props.word : t("rpg.combo.word")}
          </Text>
        </View>
        <Show when={(props.remaining ?? -1) >= 0}>
          <View
            class={`w-3xl max-w-full h-meter mt-1.5 overflow-hidden ${packClass("RpgCombo", "meter")} group-data-compact/dock-rpg-combo:w-xxl group-data-compact/dock-rpg-combo:h-meter-thin group-data-compact/dock-rpg-combo:mt-1`}
          >
            <View
              class={`h-full ${packClass("RpgCombo", "fill")}`}
              style={{ width: `${Math.min((props.remaining ?? -1) >= 1 ? 1 : props.remaining ?? 0, 1) * 100}%` }}
            />
          </View>
        </Show>
        <Show when={(props.multiplier ?? 0) > 1}>
          <Text
            class={`mt-1.5 ${packClass("RpgCombo", "rank")} whitespace-nowrap group-data-compact/dock-rpg-combo:mt-0.75`}
          >
            {t("rpg.combo.bonus", { value: props.multiplier ?? 0 })}
          </Text>
        </Show>
        </HudPlate>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgComboProps>> = {
  default: {"count":27,"word":"","remaining":0.6,"multiplier":1.6},
  fading: {"count":4,"word":"","remaining":0.08,"multiplier":1},
  empty: {"count":0,"word":"","remaining":-1,"multiplier":0},
  overflow: {"count":1234567,"word":"Uninterrupted strikes","remaining":1,"multiplier":12.5},
};
