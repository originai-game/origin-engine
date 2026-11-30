import { useDockedHudSlot } from "../../layout/hud-stage";
import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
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

/**
 * The round on a plate lit along its top, its time left beside it, and the
 * score with the player's side in its blue against the other's red. The
 * game owns the clock and the score; read only. The plate wears the
 * pack's cut and keeps no rim or urgent glow (a cut takes one fill).
 */
export function ShooterRound(props: ShooterRoundProps) {
  const dock = useDockedHudSlot();
  const score = () => (props.theirs ?? -1) >= 0;
  return (
    <View
      class={`@Layout.content group/dock-shooter-round @container/shooter-round group/round flex-row items-center gap-x-3 max-w-full text-fg data-compact:flex-wrap data-compact:justify-start data-compact:gap-y-0.5 ${props.class ?? ""}`}
      role="group"
      label={score() ? t("shooter.round.score", { ours: props.ours ?? 0, theirs: props.theirs ?? 0 }) : t("shooter.round.name")}
      data-urgent={props.urgent} data-compact={dock?.().compact}
    >
      <Show when={(props.round ?? 0) > 0 || (props.clock ?? "") != ""}>
        <View
          class={`@Layout.text flex-row items-baseline gap-1 @max-reflow/shooter-round:flex-wrap group-data-compact/dock-shooter-round:flex-wrap ${packClass("Plate", "frame", "tight")}`}
        >
          <Show when={(props.round ?? 0) > 0}>
            <Text class="@Layout.text text-xs font-semibold tracking-label uppercase whitespace-nowrap truncate opacity-quiet">
              {t("shooter.round.label", { round: props.round ?? 0 })}
            </Text>
          </Show>
          <Show when={(props.clock ?? "") != ""}>
            <Text
              class={`@Layout.content text-base leading-tight font-bold tabular-nums whitespace-nowrap data-urgent:text-danger @max-reflow/shooter-round:text-caption group-data-compact/dock-shooter-round:text-caption`}
              role="timer"
              data-urgent={props.urgent}
            >
              {props.clock}
            </Text>
          </Show>
        </View>
      </Show>
      <View class="@Layout.fill @max-reflow/shooter-round:hidden group-data-compact/dock-shooter-round:hidden" />
      <Show when={score()}>
        <View class={`@Layout.content flex-row items-baseline gap-1 ${packClass("Plate", "frame", "tight")}`}>
          <Text class="text-title leading-none font-bold tabular-nums whitespace-nowrap text-ally-ink @max-reflow/shooter-round:text-base group-data-compact/dock-shooter-round:text-base">
            {formatNumber(props.ours ?? 0)}
          </Text>
          <View class="self-center w-dot-lg h-line-thick bg-fg" />
          <Text class="text-title leading-none font-bold tabular-nums whitespace-nowrap text-foe-ink @max-reflow/shooter-round:text-base group-data-compact/dock-shooter-round:text-base">
            {formatNumber(props.theirs ?? 0)}
          </Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterRoundProps>> = {
  default: {"round":2,"clock":"1:42","ours":7,"theirs":5,"urgent":false},
  urgent: {"round":12,"clock":"0:09","ours":12,"theirs":12,"urgent":true},
  clock: {"round":0,"clock":"14:58","ours":0,"theirs":-1,"urgent":false},
  overflow: {"round":123,"clock":"1:02:44","ours":12345,"theirs":67890,"urgent":false},
};
