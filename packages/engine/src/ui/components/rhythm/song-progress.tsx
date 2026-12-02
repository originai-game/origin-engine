import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface RhythmSongProgressProps {
  class?: string;
  /** How far through the song, 0 to 1. */
  value: number;
  /** The time played as the game words it (2:07); empty hides the time. */
  elapsed: string;
  /** The song's length as the game words it (3:21), after the time played. */
  length: string;
}

/**
 * The song's progress as a thin lit line along the screen's top edge, and
 * the time played over the length riding under its played end. The game
 * keeps time; read only.
 */
export function RhythmSongProgress(props: RhythmSongProgressProps) {
  const slot = useDockedHudSlot();
  const full = () => (props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value);
  return (
    <View
      class={`@container/song-progress-body @Layout.content flex-col w-full max-w-full data-compact:gap-0.5 ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="progressbar"
      label={t("rhythm.hud.progress")}
      valueMin={0}
      valueMax={100}
      valueNow={full() * 100}
      valueText={props.elapsed !== "" ? t("rhythm.progress.time", { elapsed: props.elapsed, length: props.length }) : `${formatNumber(full() * 100, { decimals: 0 })}%`}
    >
      <View class={`relative w-full h-meter-thin bg-track shadow-plate`}>
        <View class={`absolute left-0 top-0 h-full bg-linear-to-r from-hud-accent/40 to-hud-accent shadow-glow shadow-hud-accent`} style={{ width: `${full() * 100}%` }} />
        <View class={`absolute top-1/2 size-dot-lg -translate-x-1/2 -translate-y-1/2 rounded-full bg-fg shadow-glow-sm shadow-hud-accent`} style={{ left: `${full() * 100}%` }} />
      </View>
      <Show when={props.elapsed !== ""}>
        <Show when={full() < 0.9} fallback={
          <View class={`flex-row w-full px-3 mt-1 justify-end`}>
            <View class={`@Layout.text max-w-full flex-row items-baseline gap-0.5 @max-reflow/song-progress-body:flex-wrap @max-reflow/song-progress-body:justify-end`}>
              <Text class={`text-caption font-bold tabular-nums whitespace-nowrap text-fg ${packClass("Hud", "text")}`}>{props.elapsed}</Text>
              <Show when={props.length !== ""}>
                <Text class={`text-caption font-bold tabular-nums whitespace-nowrap text-fg-muted ${packClass("Hud", "text")}`}>
                  {t("rhythm.progress.length", { length: props.length })}
                </Text>
              </Show>
            </View>
          </View>
        }>
          <View class={`flex-row w-full px-3 mt-1`}>
            <View class={`@Layout.text max-w-full flex-row items-baseline gap-0.5 @max-reflow/song-progress-body:flex-wrap`} style={{ marginLeft: `${full() * 100}%` }}>
              <Text class={`text-caption font-bold tabular-nums whitespace-nowrap text-fg ${packClass("Hud", "text")}`}>{props.elapsed}</Text>
              <Show when={props.length !== ""}>
                <Text class={`text-caption font-bold tabular-nums whitespace-nowrap text-fg-muted ${packClass("Hud", "text")}`}>
                  {t("rhythm.progress.length", { length: props.length })}
                </Text>
              </Show>
            </View>
          </View>
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmSongProgressProps>> = {
  default: {"value":0.63,"elapsed":"2:07","length":"3:21"},
  start: {"value":0,"elapsed":"0:00","length":"3:21"},
  end: {"value":1,"elapsed":"3:21","length":"3:21"},
  bare: {"value":0.4,"elapsed":"","length":""},
  overflow: {"value":0.5,"elapsed":"1:02:44","length":"2:05:28"},
};
