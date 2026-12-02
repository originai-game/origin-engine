import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudLabel, HudPlate } from "../hud/hud-plate";

export interface RhythmScoreHudProps {
  class?: string;
  /** The score as the game counts it, shown with grouping. */
  score: number;
  /** The accuracy as the game words it (98.42%); empty hides it. */
  accuracy: string;
  /** The grade the run is on course for as the game names it (S, AA); empty hides it. */
  grade: string;
  /** The player's best on this chart; 0 hides it. Ahead or behind it shows as a signed gap beside it (on data-trend). Default 0. */
  best?: number;
}

/**
 * The run's figures over the play field, set against the screen's end on a
 * frameless soft shade (HudPlate minimal):
 * the score as the hero figure, the accuracy with the grade it is on course
 * for, and the player's best with the gap to it. The game owns every
 * figure; read only. Pair it with RhythmGauge for life and fever and
 * RhythmSongProgress for the song's progress.
 */
export function RhythmScoreHud(props: RhythmScoreHudProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/score-hud-body group/score-hud @Layout.content flex-col items-end gap-0 w-full max-w-pane-xs ${props.class ?? ""}`} role="group" label={t("rhythm.hud.name")} data-compact={slot?.().compact}>
      <HudPlate variant="tactical" class="items-end max-w-full gap-y-0.5 pe-3">
        <HudLabel>{t("rhythm.hud.score")}</HudLabel>
        <HudCounter class={`pe-1 text-8xl italic @max-reflow/score-hud-body:text-5xl group-data-compact/score-hud:text-5xl ${packClass("Count", "roll")}`}>
          {formatNumber(props.score)}
        </HudCounter>
        <Show when={props.accuracy !== "" || props.grade !== ""}>
          <View class="flex-row flex-wrap items-baseline justify-end gap-x-2 max-w-full">
            <Show when={props.accuracy !== ""}>
              <Text
                class={`font-display text-title @max-reflow/score-hud-body:text-base font-bold tabular-nums whitespace-nowrap ${packClass("Hud", "text")}`}
                label={t("rhythm.hud.accuracyName", { accuracy: props.accuracy })}
              >
                {props.accuracy}
              </Text>
            </Show>
            <Show when={props.grade !== ""}>
              <Text
                class={`pe-1 font-display text-display-lg @max-reflow/score-hud-body:text-title leading-none font-bold italic whitespace-nowrap text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag`}
                label={t("rhythm.hud.gradeName", { grade: props.grade })}
              >
                {props.grade}
              </Text>
            </Show>
          </View>
        </Show>
        <Show when={(props.best ?? 0) > 0}>
          <View class="flex-row flex-wrap items-baseline justify-end gap-x-1.5 max-w-full">
            <HudLabel>{t("rhythm.hud.best")}</HudLabel>
            <Text class={`text-sm font-bold tabular-nums whitespace-nowrap ${packClass("Hud", "text")} text-fg-muted`}>
              {formatNumber(props.best ?? 0)}
            </Text>
            <Text
              class={` text-xs font-bold tabular-nums whitespace-nowrap text-success data-trend-down:text-danger ${packClass("Chip", "frame")}`}
              data-trend-up={props.score >= (props.best ?? 0)}
              data-trend-down={props.score < (props.best ?? 0)}
            >
              {props.score >= (props.best ?? 0) ? t("rhythm.hud.ahead", { gap: props.score - (props.best ?? 0) }) : t("rhythm.hud.behind", { gap: (props.best ?? 0) - props.score })}
            </Text>
          </View>
        </Show>
      </HudPlate>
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
