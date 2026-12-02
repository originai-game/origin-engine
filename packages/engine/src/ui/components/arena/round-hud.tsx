import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { HudTimer } from "../hud/hud-timer";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudDivider, HudLabel, HudPlate } from "../hud/hud-plate";
import "./arena.en.strings.ts";

export interface ArenaRoundHudProps {
  class?: string;
  /** The round being played, as the game counts it. */
  round?: number;
  /** How many rounds the match has (Round 3 of 7); 0 hides the total. */
  rounds?: number;
  /** The first team's name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second team's name; empty takes the kit's (Red team). */
  nameB?: string;
  /** The first team's score (rounds won) as the game counts it. */
  scoreA?: number;
  /** The second team's score as the game counts it. */
  scoreB?: number;
  /** The local player's team, a or b (its plate is marked You); empty is a spectator. */
  localTeam?: string;
  /** Seconds left in the round as the game counts them (a HudTimer); negative hides it. Default -1. */
  timeLeft?: number;
  /** The round's whole time, for the timer's ring (0: no ring). */
  timeTotal?: number;
  /** The round's end as the game decided it, for the local side: won, lost, draw, or none (no banner). Default none. */
  outcome?: string;
  /** The banner's id: a new value replays its entrance. */
  at?: number;
  /** A line under the banner as the game words it (Flawless, Match point); empty hides it. */
  detail?: string;
}

/**
 * The round HUD along the top of a match: one compact strip centred on
 * the screen (HudPlate ribbon), each team's name small over its score set
 * large in its team ink with a lit bar under it, the round and its timer
 * (HudTimer, as the game counts it) between them, the local team marked
 * You. When the game ends a round it sets outcome: a frameless callout
 * (HudPlate minimal) says Round won, Round lost or Round drawn in a huge
 * slanted gradient word (a status announced at once), its entrance
 * replayed for a new id. The game counts the score and the time and
 * decides the outcome; read only. The team inks are the default blue and
 * red (the game's seed-team colours have no class surface).
 */
const NAME = "@Layout.text max-w-full text-2xs leading-tight font-bold uppercase tracking-label text-fg-muted whitespace-nowrap truncate text-shadow-tag";
const SCORE = "@Layout.content min-w-icon-lg text-center font-display text-display-md leading-none font-bold italic tabular-nums whitespace-nowrap text-shadow-tag @max-reflow/round-hud-body:text-2xl group-data-compact/round-hud:text-2xl";
const YOU = `@Layout.content py-0 px-1 text-2xs leading-normal font-bold tracking-label uppercase text-hud-accent-fg rounded-control bg-hud-accent whitespace-nowrap`;
const TEAM = "@Layout.text flex-col gap-y-0.5 max-w-pane-xs";
const BAR = "self-stretch h-indicator rounded-capsule shadow-glow-sm";

/**
 * The round's HUD for two teams: each team's name and score (the local
 * team's marked You), the round and its total, the round's timer, and a
 * callout when the game decides the round's outcome. Read only.
 */
export function ArenaRoundHud(props: ArenaRoundHudProps) {
  const slot = useDockedHudSlot();
  const nameA = () => (props.nameA ?? "") != "" ? props.nameA : t("arena.team.a");
  const nameB = () => (props.nameB ?? "") != "" ? props.nameB : t("arena.team.b");
  const ended = () => props.outcome == "won" || props.outcome == "lost" || props.outcome == "draw";
  return (
    <View class={`@container/round-hud-body group/round-hud @Layout.content w-full flex-col items-center gap-y-xl max-w-full pointer-events-none text-fg data-compact:gap-y-2 ${props.class ?? ""}`} role="group" label={t("arena.round.name")} data-compact={slot?.().compact}>
      <HudPlate variant="ribbon" accent="top" class="gap-x-4 items-stretch @max-reflow/round-hud-body:gap-x-2 group-data-compact/round-hud:gap-x-2">
        <View class={`${TEAM} items-end`} role="group" label={nameA()} data-local={props.localTeam == "a"}>
          <View class="flex-row items-center justify-end gap-x-1 max-w-full @Layout.text">
            <Show when={props.localTeam == "a"}>
              <Text class={YOU}>{t("arena.you")}</Text>
            </Show>
            <Text class={`${NAME} text-end`}>{nameA()}</Text>
          </View>
          <Text class={`${SCORE} text-team1`} description={t("arena.score.teamScore")}>
            {formatNumber(props.scoreA ?? 0)}
          </Text>
          <View class={`${BAR} bg-team1 shadow-team1`} />
        </View>
        <HudDivider />
        <View class="@Layout.content flex-col items-center justify-center gap-y-0.5">
          <HudLabel class="text-center">
            {(props.rounds ?? 0) > 0 ? t("arena.round.roundOf", { round: props.round ?? 0, rounds: props.rounds ?? 0 }) : t("arena.round.round", { round: props.round ?? 0 })}
          </HudLabel>
          <Show when={(props.timeLeft ?? -1) >= 0}>
            <HudTimer seconds={Math.max(props.timeLeft ?? 0, 0)} total={props.timeTotal ?? 0} countdown={true} warnAt={10} paused={false} label="" />
          </Show>
        </View>
        <HudDivider />
        <View class={`${TEAM} items-start`} role="group" label={nameB()} data-local={props.localTeam == "b"}>
          <View class="flex-row items-center gap-x-1 max-w-full @Layout.text">
            <Text class={`${NAME} text-start`}>{nameB()}</Text>
            <Show when={props.localTeam == "b"}>
              <Text class={YOU}>{t("arena.you")}</Text>
            </Show>
          </View>
          <Text class={`${SCORE} text-team2`} description={t("arena.score.teamScore")}>
            {formatNumber(props.scoreB ?? 0)}
          </Text>
          <View class={`${BAR} bg-team2 shadow-team2`} />
        </View>
      </HudPlate>
      <View class="w-full flex-row justify-center" role="status" live="assertive">
        <Show when={ended() ? `${props.outcome}:${props.at ?? 0}` : false} keyed>
          <HudPlate variant="minimal" class="items-center max-w-full px-12 animate-stamp">
            <Text
              class={`max-w-full pe-2 text-center font-display text-8xl @max-reflow/round-hud-body:text-5xl leading-none font-bold italic uppercase tracking-xs text-gold bg-linear-to-b from-gold-hi to-gold bg-clip-text text-shadow-tag data-lost:text-danger data-lost:from-danger-hi data-lost:to-danger data-draw:text-fg data-draw:from-fg data-draw:to-fg-muted`}
              data-lost={props.outcome == "lost"}
              data-draw={props.outcome == "draw"}
            >
              {props.outcome == "won" ? t("arena.round.won") : props.outcome == "lost" ? t("arena.round.lost") : t("arena.round.draw")}
            </Text>
            <Show when={(props.detail ?? "") != ""}>
              <Text class={`max-w-full text-center text-sm font-bold tracking-kicker uppercase ${packClass("Hud", "text")}`}>{props.detail}</Text>
            </Show>
          </HudPlate>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaRoundHudProps>> = {
  default: {"round":4,"rounds":7,"nameA":"","nameB":"","scoreA":2,"scoreB":1,"localTeam":"a","timeLeft":74,"timeTotal":120,"outcome":"none","at":0,"detail":""},
  won: {"round":5,"rounds":7,"nameA":"","nameB":"","scoreA":3,"scoreB":1,"localTeam":"a","timeLeft":-1,"timeTotal":0,"outcome":"won","at":1,"detail":"Match point"},
  lost: {"round":5,"rounds":7,"nameA":"","nameB":"","scoreA":2,"scoreB":3,"localTeam":"a","timeLeft":-1,"timeTotal":0,"outcome":"lost","at":2,"detail":""},
  draw: {"round":6,"rounds":0,"nameA":"","nameB":"","scoreA":3,"scoreB":3,"localTeam":"","timeLeft":0,"timeTotal":120,"outcome":"draw","at":3,"detail":"Time ran out"},
  critical: {"round":7,"rounds":7,"nameA":"","nameB":"","scoreA":3,"scoreB":3,"localTeam":"b","timeLeft":4.2,"timeTotal":120,"outcome":"none","at":0,"detail":""},
  overflow: {"round":128,"rounds":250,"nameA":"The Unbroken Wardens of the Ninefold Gate","nameB":"Ember Court Invitational Reserve","scoreA":1204,"scoreB":998,"localTeam":"a","timeLeft":3599,"timeTotal":3600,"outcome":"won","at":4,"detail":"Flawless victory in overtime after the defenders held both points to the final second"},
};
