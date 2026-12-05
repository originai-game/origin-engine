import { useDockedHudSlot } from "../../layout/hud-stage";
import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { HudDivider, HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface ShooterRoundProps {
  /** Classes after its own on the strip's root (a placement). */
  class?: string;
  /** The round in play (Round 3); 0 or less hides the word. Default 0. */
  round?: number;
  /** The round's time left as the game words it (1:42); empty hides it. */
  clock?: string;
  /** The player's side's score, a count. Default 0. */
  ours?: number;
  /** The other side's score; negative hides the score (both sides'). Default -1. */
  theirs?: number;
  /** The game says time is short: the plate's lit edge and the clock turn to danger. Default false. */
  urgent?: boolean;
}

const SCORE = `min-w-xl text-center whitespace-nowrap ${packClass("ShooterRound", "score")}`;

/**
 * The match's round, the time left in it and both sides' scores, from
 * `round`, `clock`, `ours` and `theirs`. The competitive score strip at the
 * top centre: the player's side's score in its blue, the round and its time
 * left in the middle, the other side's score in its red, on one compact
 * ribbon as wide as its figures and lit along its top (danger, with the
 * clock, when the game says time is short). The game owns the clock and the
 * score; read only.
 *
 * Also known as: scoreboard strip, round timer, match timer, team score, score bar, round counter.
 */
export function ShooterRound(props: ShooterRoundProps) {
  const dock = useDockedHudSlot();
  const score = () => (props.theirs ?? -1) >= 0;
  return (
    <View
      class={`@Layout.content group/dock-shooter-round @container/shooter-round group/round flex-row justify-center max-w-full ${packClass("ShooterRound", "root")} ${props.class ?? ""}`}
      role="group"
      label={score() ? t("shooter.round.score", { ours: props.ours ?? 0, theirs: props.theirs ?? 0 }) : t("shooter.round.name")}
      data-urgent={props.urgent} data-compact={dock?.().compact}
    >
      <HudPlate variant="ribbon" accent="top" tone={props.urgent ? "danger" : "accent"} class="gap-x-6 px-6 py-1.5 group-data-compact/dock-shooter-round:gap-x-2">
        <Show when={score()}>
          <View class="@Layout.content flex-col items-center gap-y-0.5">
            <Text class={`${SCORE} ${packClass("ShooterRound", "ours")}`} cue="beat" cueKey={props.ours ?? 0}>{formatNumber(props.ours ?? 0)}</Text>
            <View class={`w-full h-meter ${packClass("ShooterRound", "ours-bar")}`} />
          </View>
          <HudDivider />
        </Show>
        <Show when={(props.round ?? 0) > 0 || (props.clock ?? "") != ""}>
          <View class="@Layout.text flex-col items-center gap-y-0.5">
            <Show when={(props.round ?? 0) > 0}>
              <Text class={`@Layout.text truncate whitespace-nowrap ${packClass("ShooterRound", "label")}`}>{t("shooter.round.label", { round: props.round ?? 0 })}</Text>
            </Show>
            <Show when={(props.clock ?? "") != ""}>
              <Text
                class={`@Layout.content ${packClass("ShooterRound", "clock")} whitespace-nowrap`}
                role="timer"
                data-urgent={props.urgent}
              >
                {props.clock}
              </Text>
            </Show>
          </View>
        </Show>
        <Show when={score()}>
          <HudDivider />
          <View class="@Layout.content flex-col items-center gap-y-0.5">
            <Text class={`${SCORE} ${packClass("ShooterRound", "theirs")}`} cue="beat" cueKey={props.theirs ?? 0}>{formatNumber(props.theirs ?? 0)}</Text>
            <View class={`w-full h-meter ${packClass("ShooterRound", "theirs-bar")}`} />
          </View>
        </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterRoundProps>> = {
  default: {"round":2,"clock":"1:42","ours":7,"theirs":5,"urgent":false},
  urgent: {"round":12,"clock":"0:09","ours":12,"theirs":12,"urgent":true},
  clock: {"round":0,"clock":"14:58","ours":0,"theirs":-1,"urgent":false},
  overflow: {"round":123,"clock":"1:02:44","ours":12345,"theirs":67890,"urgent":false},
};
