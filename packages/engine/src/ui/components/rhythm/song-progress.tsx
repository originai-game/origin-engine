import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface RhythmSongProgressProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** How far through the song as a 0..1 fraction, clamped. */
  value: number;
  /** The time played as the game words it (2:07); empty hides the time. */
  elapsed: string;
  /** The song's length as the game words it (3:21), at the bar's end; shown only with elapsed, and empty hides it. */
  length: string;
}

/**
 * How far the player is through the song, with the time played and the
 * song's length, from `value`, `elapsed` and `length`. A lit bar across the screen's top: the time
 * played in large figures at its start, a thick ticked track lit to the
 * playhead with a glowing diamond riding it, and the song's length at its
 * end, inset from the screen's edge as the HUD is. The game keeps time;
 * read only.
 *
 * Also known as: song progress bar, track progress, playback bar, song timeline, time bar, song position.
 */
export function RhythmSongProgress(props: RhythmSongProgressProps) {
  const slot = useDockedHudSlot();
  const full = () => (props.value <= 0 ? 0 : props.value >= 1 ? 1 : props.value);
  return (
    <View
      class={`group/song-progress @Layout.content flex-row items-center w-full max-w-full gap-4 px-6 data-compact:gap-2 data-compact:px-3 ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="progressbar"
      label={t("rhythm.hud.progress")}
      valueMin={0}
      valueMax={100}
      valueNow={full() * 100}
      valueText={props.elapsed !== "" ? t("rhythm.progress.time", { elapsed: props.elapsed, length: props.length }) : `${formatNumber(full() * 100, { decimals: 0 })}%`}
    >
      <Show when={props.elapsed !== ""}>
        <Text class={`@Layout.content whitespace-nowrap ${packClass("RhythmSongProgress", "elapsed")}`}>{props.elapsed}</Text>
      </Show>
      <View class={`relative @Layout.fill h-meter-lg group-data-compact/song-progress:h-meter ${packClass("RhythmSongProgress", "track")}`}>
        <View class={`absolute start-0 inset-y-0 ${packClass("RhythmSongProgress", "fill")}`} style={{ width: `${full() * 100}%` }} />
        <View class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2" style={{ left: `${full() * 100}%` }}>
          <View class={`size-sm group-data-compact/song-progress:size-xs ${packClass("RhythmSongProgress", "head")}`} />
        </View>
      </View>
      <Show when={props.elapsed !== "" && props.length !== ""}>
        <Text class={`@Layout.content whitespace-nowrap ${packClass("RhythmSongProgress", "total")}`}>{props.length}</Text>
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
