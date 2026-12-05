import { Show, Text, View, formatDuration, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./hud-timer.en.strings.ts";
import { HudDivider, HudLabel, HudPlate } from "./hud-plate";

export interface HudTimerProps {
  /** Extra classes on the root, after its own. */
  class?: string;
  /** Seconds on the clock: a duration, or tenths with s under 10 s on a running countdown. */
  seconds: number;
  /** A countdown's whole time in seconds: a ring of what is left beside it (0 or absent: none; ignored on a stopwatch). */
  total?: number;
  /** Counts down (warns and turns red near zero); false is a stopwatch. Default false. */
  countdown?: boolean;
  /** Seconds left when it turns warn; a third of it is critical. Default 0: no warning, critical only at zero or below. */
  warnAt?: number;
  /** Paused: the time dims and breathes. Default false. */
  paused?: boolean;
  /** A caption before it (Round 2), also the timer's name for a screen reader; empty is none. */
  label?: string;
}

/**
 * Shows the player a round, match or objective clock counting down or up,
 * from seconds, warning as a countdown nears zero. A HUD clock on a ribbon
 * as wide as its contents (HudPlate ribbon): a
 * caption, the seconds in the HUD's headline figure, and for a countdown
 * with a total a ring of what is left, which warns and then turns red near
 * zero (the ribbon's start lights in the same tone); paused, the time dims
 * and breathes. Read only.
 *
 * Also known as: countdown, round timer, match timer, stopwatch, game clock, time limit.
 */
export function HudTimer(props: HudTimerProps) {
  const warn = () => (props.countdown ?? false) && props.seconds <= (props.warnAt ?? 0) && props.seconds > (props.warnAt ?? 0) / 3;
  const critical = () => (props.countdown ?? false) && props.seconds <= (props.warnAt ?? 0) / 3;
  const display = () =>
    (props.countdown ?? false) && props.seconds > 0 && props.seconds < 10
      ? `${formatNumber(props.seconds, { decimals: 1 })}s`
      : formatDuration(props.seconds);
  return (
    <View
      class={`flex-col items-center max-w-full ${packClass("HudTimer", "root")} ${props.class ?? ""}`}
      role="timer"
      label={props.label || t("component.hud-timer.name")}
      valueText={display()}
      data-warn={warn()}
      data-critical={critical()}
      data-paused={props.paused}
    >
      <HudPlate variant="ribbon" accent={warn() || critical() ? "start" : "none"} tone={critical() ? "danger" : "warn"} class="items-center gap-x-2">
        <Show when={props.label}>
          <>
            <HudLabel class={packClass("HudTimer", "label")}>{props.label}</HudLabel>
            <HudDivider />
          </>
        </Show>
        <Show when={(props.countdown ?? false) && (props.total ?? 0) > 0}>
          <View class="group/hudtimer relative @Layout.content size-icon-xxl" data-warn={warn()} data-critical={critical()}>
            <View class={`absolute inset-0 ${packClass("HudTimer", "ring-track")}`} />
            <View
              class={`absolute inset-0 ${packClass("HudTimer", "ring-fill")}`}
              wipe={Math.min(Math.max(props.seconds / (props.total ?? 1), 0), 1)}
            />
          </View>
        </Show>
        <Text
          class={`whitespace-nowrap ${packClass("Hud", "counter")} ${packClass("HudTimer", "time")}`}
          data-warn={warn()}
          data-critical={critical()}
          data-paused={props.paused}
          cue={critical() ? "beat" : "pop"}
          cueKey={warn() || critical() ? Math.ceil(props.seconds) : 0}
        >
          {display()}
        </Text>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudTimerProps>> = {
  default: {"seconds":8.4,"total":90,"countdown":true,"warnAt":10,"paused":false,"label":"Round 2"},
  running: {"seconds":74,"total":90,"countdown":true,"warnAt":10,"paused":false,"label":"Round 2"},
  critical: {"seconds":2.6,"total":90,"countdown":true,"warnAt":10,"paused":false,"label":"Extraction"},
  elapsed: {"seconds":754,"countdown":false,"label":"Lap 3"},
  paused: {"seconds":41,"total":90,"countdown":true,"warnAt":10,"paused":true,"label":"Round 2"},
};
