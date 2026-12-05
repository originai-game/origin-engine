import { useDockedHudSlot } from "../../layout/hud-stage";
import { packClass, Show, t, Text, View } from "@origingame/engine/ui";
import { HudCounter, HudDivider, HudLabel, HudPlate } from "../hud/hud-plate";
import "./strategy.en.strings.ts";

export interface StrategyClockProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** What the clock counts as the game words it (Day 3, Match), before the time; empty hides it (a reader hears Game time). */
  label: string;
  /** The time as the game words it (12:34), drawn large. */
  time: string;
  /** The game's speed as it words it (×1, ×2), on a tag after the time; empty hides it. */
  speed: string;
  /** The game is paused: the Paused word stands on the tag in place of the speed (data-paused). */
  paused: boolean;
}

/**
 * The match's game time, the game speed and whether it is paused, from
 * `label`, `time`, `speed` and `paused`. At the top right: what it counts
 * (Day 3), the time large and the game's speed on a tag, or Paused. The
 * game owns the time and the speed; read only.
 *
 * Also known as: game clock, match timer, game time, day counter, speed indicator, pause indicator.
 */
export function StrategyClock(props: StrategyClockProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-strategy-clock @container/strategy-clock group/clock flex-col items-start w-fit max-w-full @Layout.text data-compact:w-full ${props.class ?? ""}`}
      role="timer"
      label={props.label !== "" ? props.label : t("strategy.clock.name")}
      valueText={props.time}
      data-paused={props.paused} data-compact={dock?.().compact}
    >
      <HudPlate variant="ribbon" accent={props.paused ? "start" : "none"} tone="gold" class="gap-x-2.5 group-data-compact/dock-strategy-clock:w-full group-data-compact/dock-strategy-clock:gap-x-1.5">
      <Show when={props.label !== ""}>
        <HudLabel class={`@Layout.text overflow-hidden ${packClass("StrategyClock", "label")}`}>
          {props.label}
        </HudLabel>
        <HudDivider />
      </Show>
      <HudCounter class={`${packClass("StrategyClock", "time")}`}>
        {props.time}
      </HudCounter>
      <Show when={props.paused} fallback={
          <Show when={props.speed !== ""}>
            <Text class={`min-w-icon ${packClass("StrategyClock", "speed")} text-center whitespace-nowrap ${packClass("Chip", "frame")}`}>
              {props.speed}
            </Text>
          </Show>
      }>
        <Text class={`min-w-icon ${packClass("StrategyClock", "paused")} text-center whitespace-nowrap ${packClass("Chip", "frame")}`} role="status">
          {t("strategy.clock.paused")}
        </Text>
      </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<StrategyClockProps>> = {
  default: {"label":"Day 3","time":"12:34","speed":"×1","paused":false},
  paused: {"label":"Day 3","time":"12:34","speed":"×1","paused":true},
  empty: {"label":"","time":"0:00","speed":"","paused":false},
  overflow: {"label":"Third Day of the Long Winter Campaign","time":"1,284:59:59","speed":"×16","paused":false},
};
