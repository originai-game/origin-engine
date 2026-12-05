import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudLabel } from "../hud/hud-plate";

export interface RhythmScoreHudProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The score as the game counts it, in points, shown with grouping. */
  score: number;
  /** The accuracy as the game words it (98.42%); empty hides it. */
  accuracy: string;
  /** The grade the run is on course for as the game names it (S, AA); empty hides it. */
  grade: string;
  /** The player's best score on this chart, in points; 0 or less hides it. Ahead (or level) or behind it shows as a signed gap beside it (on data-trend-up or data-trend-down). Default 0. */
  best?: number;
}

/**
 * The player's running score, accuracy, the grade they are on course for
 * and the gap to their best, from `score`, `accuracy`, `grade` and `best`.
 * Over the play field, set against the screen's end on a
 * frameless soft shade (HudPlate minimal):
 * the score as the hero figure, the accuracy with the grade it is on course
 * for, and the player's best with the gap to it. The game owns every
 * figure; read only. Pair it with RhythmGauge for life and fever and
 * RhythmSongProgress for the song's progress.
 *
 * Also known as: score display, score counter, accuracy display, rank display, run status, points hud.
 */
export function RhythmScoreHud(props: RhythmScoreHudProps) {
  const slot = useDockedHudSlot();
  return (
    <View
      class={`@container/score-hud-body group/score-hud @Layout.content relative flex-col items-end gap-y-0.5 w-full max-w-pane-xs ps-6 pe-3 py-1.5 ${props.class ?? ""}`}
      role="group"
      label={t("rhythm.hud.name")}
      data-compact={slot?.().compact}
    >
      <View class="absolute inset-0 pointer-events-none bg-gradient-to-l from-stage/85 via-stage/70 to-transparent rounded-panel" />
      <HudLabel class="relative text-shadow-lift text-stage-muted">{t("rhythm.hud.score")}</HudLabel>
      <HudCounter class={`relative pe-1 text-shadow-soft ${packClass("RhythmScoreHud", "score")} ${packClass("Count", "roll")} text-stage-fg`}>
        {formatNumber(props.score)}
      </HudCounter>
      <Show when={props.accuracy !== "" || props.grade !== ""}>
        <View class="relative flex-row flex-wrap items-baseline justify-end gap-x-2 max-w-full">
          <Show when={props.accuracy !== ""}>
            <Text
              class={`text-shadow-lift ${packClass("RhythmScoreHud", "accuracy")} whitespace-nowrap ${packClass("Hud", "text")} text-stage-fg`}
              label={t("rhythm.hud.accuracyName", { accuracy: props.accuracy })}
            >
              {props.accuracy}
            </Text>
          </Show>
          <Show when={props.grade !== ""}>
            <Text
              class={`pe-1 text-shadow-soft ${packClass("RhythmScoreHud", "rank")} text-fx-gold whitespace-nowrap`}
              label={t("rhythm.hud.gradeName", { grade: props.grade })}
            >
              {props.grade}
            </Text>
          </Show>
        </View>
      </Show>
      <Show when={(props.best ?? 0) > 0}>
        <View class="relative flex-row flex-wrap items-baseline justify-end gap-x-1.5 max-w-full">
          <HudLabel class="text-shadow-lift text-stage-muted">{t("rhythm.hud.best")}</HudLabel>
          <Text class={`whitespace-nowrap text-shadow-lift ${packClass("Hud", "text")} ${packClass("RhythmScoreHud", "best")} text-stage-fg`}>
            {formatNumber(props.best ?? 0)}
          </Text>
          <Text
            class={`${packClass("RhythmScoreHud", "delta")} whitespace-nowrap ${packClass("Chip", "frame")}`}
            data-trend-up={props.score >= (props.best ?? 0)}
            data-trend-down={props.score < (props.best ?? 0)}
          >
            {props.score >= (props.best ?? 0) ? t("rhythm.hud.ahead", { gap: props.score - (props.best ?? 0) }) : t("rhythm.hud.behind", { gap: (props.best ?? 0) - props.score })}
          </Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmScoreHudProps>> = {
  default: {"score":987450,"accuracy":"98.42%","grade":"S","best":991208},
  ahead: {"score":482310,"accuracy":"97.42%","grade":"AA","best":455000},
  first: {"score":215880,"accuracy":"81.05%","grade":"B","best":0},
  start: {"score":0,"accuracy":"","grade":"","best":0},
  overflow: {"score":123456789,"accuracy":"100.0000%","grade":"SSS+","best":123450000},
};
