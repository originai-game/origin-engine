import { useDockedHudSlot } from "../../layout/hud-stage";
import { packClass, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgExperienceProps {
  /** Classes after its own on the bar's root (a placement, a width). */
  class?: string;
  /** The level now, on the crest at the bar's start; 0 or less hides the crest and the caption's level. */
  level: number;
  /** The share of the way to the next level, 0 to 1 (clamped): the fill and the percent at the bar's end. */
  value: number;
}

/**
 * The player's level and how far they are toward the next one, from `level`
 * and `value`. The experience bar across the screen's foot: the level on an
 * octagon crest at its start, a thick ticked violet bar lit to the share of
 * the way to the next level, and that share in figures at its end, inset
 * from the screen's edge as the HUD is. Read only.
 *
 * Also known as: xp bar, exp bar, level bar, level progress, experience meter, progress to next level.
 */
export function RpgExperience(props: RpgExperienceProps) {
  const dock = useDockedHudSlot();
  const clamp = () => props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value;
  const share = () => `${formatNumber(clamp() * 100, { decimals: 0 })}%`;
  return (
    <View
      class={`group/dock-rpg-experience @container/experience @Layout.content flex-row items-center w-full gap-3 px-6 @max-reflow/experience:px-3 group-data-compact/dock-rpg-experience:px-3 ${props.class ?? ""}`}
      role="meter"
      label={props.level > 0 ? t("rpg.xp.caption", { level: props.level, share: share() }) : t("rpg.xp.share", { share: share() })}
      valueMin={0}
      valueMax={100}
      valueNow={clamp() * 100} data-compact={dock?.().compact}
    >
      <Show when={props.level > 0}>
        <View class={`@Layout.content size-xl group-data-compact/dock-rpg-experience:size-lg flex-row items-center justify-center ${packClass("RpgExperience", "crest")}`} cue="pop" cueKey={props.level}>
          <Text class={`whitespace-nowrap ${packClass("RpgExperience", "level")}`}>{formatNumber(props.level)}</Text>
        </View>
      </Show>
      <View class={`relative @Layout.fill h-meter-thick overflow-hidden ${packClass("RpgExperience", "track")} group-data-compact/dock-rpg-experience:h-meter-lg`}>
        <View class={`absolute inset-y-0 start-0 ${packClass("RpgExperience", "fill")}`} style={{ width: `${clamp() * 100}%` }} />
      </View>
      <Text class={`@Layout.content whitespace-nowrap ${packClass("RpgExperience", "label")}`}>{share()}</Text>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgExperienceProps>> = {
  default: {"level":42,"value":0.62},
  empty: {"level":1,"value":0},
  full: {"level":99,"value":1},
};
