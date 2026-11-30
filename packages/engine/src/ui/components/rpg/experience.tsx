import { useDockedHudSlot } from "../../layout/hud-stage";
import { packClass, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface RpgExperienceProps {
  class?: string;
  /** The level now; 0 hides the caption's level. */
  level: number;
  /** The share of the way to the next level, 0 to 1. */
  value: number;
}

/**
 * The experience line across the screen's foot: a thin violet line lit to
 * the share of the way to the next level, with the level and that share
 * in small capitals over its start, inset from the screen's edge as the
 * HUD is. Read only.
 */
export function RpgExperience(props: RpgExperienceProps) {
  const dock = useDockedHudSlot();
  const share = (v: number) => `${formatNumber(v * 100, { decimals: 0 })}%`;
  return (
    <View
      class={`group/dock-rpg-experience @container/experience @Layout.content flex-col w-full gap-y-2 ${packClass("Plate", "frame")} ${props.class ?? ""}`}
      role="meter"
      label={t("rpg.xp.name")}
      valueMin={0}
      valueMax={100}
      valueNow={props.value <= 0 ? 0 : props.value >= 1 ? 100 : props.value * 100} data-compact={dock?.().compact}
    >
      <Text
        class={`self-start max-w-full px-6 text-xs font-semibold tracking-label uppercase text-fg-muted whitespace-nowrap overflow-hidden text-stroke-3 text-stroke-bg @max-reflow/experience:px-3 group-data-compact/dock-rpg-experience:px-3 @max-reflow/experience:tracking-normal group-data-compact/dock-rpg-experience:tracking-normal`}
      >
        {props.level > 0
          ? t("rpg.xp.caption", { level: props.level, share: share(props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value) })
          : t("rpg.xp.share", { share: share(props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value) })}
      </Text>
      <View class={`w-full h-meter bg-track @max-reflow/experience:h-meter-thin group-data-compact/dock-rpg-experience:h-meter-thin`}>
        <View
          class={`h-full bg-linear-to-r from-xp to-xp shadow-glow shadow-xp`}
          style={{ width: `${(props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value) * 100}%` }}
        />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgExperienceProps>> = {
  default: {"level":42,"value":0.62},
  empty: {"level":1,"value":0},
  full: {"level":99,"value":1},
};
