import { useDockedHudSlot } from "../../layout/hud-stage";
import { Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import { HudCounter, HudDivider, HudLabel, HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface ShooterRoundProps {
  class?: string;
  /** The round in play; 0 hides the word. */
  round?: number;
  /** The round's time left as the game words it (1:42); empty hides it. */
  clock?: string;
  /** The player's side's score. */
  ours?: number;
  /** The other side's score; negative hides the score. */
  theirs?: number;
  /** The game says time is short: the plate's lit edge and the clock turn to danger. */
  urgent?: boolean;
}

const SCORE = "min-w-icon-lg text-center @max-reflow/shooter-round:text-2xl group-data-compact/dock-shooter-round:text-2xl";

/**
 * The competitive score strip at the top centre: the player's side's score
 * in its blue, the round and its time left in the middle, the other side's
 * score in its red, on one compact ribbon as wide as its figures and lit
 * along its top (danger, with the clock, when the game says time is short).
 * The game owns the clock and the score; read only.
 */
export function ShooterRound(props: ShooterRoundProps) {
  const dock = useDockedHudSlot();
  const score = () => (props.theirs ?? -1) >= 0;
  return (
    <View
      class={`@Layout.content group/dock-shooter-round @container/shooter-round group/round flex-row justify-center max-w-full text-fg ${props.class ?? ""}`}
      role="group"
      label={score() ? t("shooter.round.score", { ours: props.ours ?? 0, theirs: props.theirs ?? 0 }) : t("shooter.round.name")}
      data-urgent={props.urgent} data-compact={dock?.().compact}
    >
      <HudPlate variant="ribbon" accent="top" tone={props.urgent ? "danger" : "accent"} class="gap-x-4 group-data-compact/dock-shooter-round:gap-x-2">
        <Show when={score()}>
          <View class="@Layout.content flex-col items-center gap-y-0.5">
            <HudCounter class={`${SCORE} text-ally-ink`}>{formatNumber(props.ours ?? 0)}</HudCounter>
            <View class="w-full h-indicator rounded-capsule bg-ally shadow-glow-sm shadow-ally" />
          </View>
          <HudDivider />
        </Show>
        <Show when={(props.round ?? 0) > 0 || (props.clock ?? "") != ""}>
          <View class="@Layout.text flex-col items-center gap-y-0.5">
            <Show when={(props.round ?? 0) > 0}>
              <HudLabel class="@Layout.text truncate">{t("shooter.round.label", { round: props.round ?? 0 })}</HudLabel>
            </Show>
            <Show when={(props.clock ?? "") != ""}>
              <Text
                class="@Layout.content font-display text-xl leading-none font-bold tabular-nums whitespace-nowrap text-fg text-shadow-tag data-urgent:text-danger data-urgent:animate-pulse @max-reflow/shooter-round:text-base group-data-compact/dock-shooter-round:text-base"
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
            <HudCounter class={`${SCORE} text-foe-ink`}>{formatNumber(props.theirs ?? 0)}</HudCounter>
            <View class="w-full h-indicator rounded-capsule bg-foe shadow-glow-sm shadow-foe" />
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
