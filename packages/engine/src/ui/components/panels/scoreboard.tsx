import { For, Icon, Image, Scroll, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Panel } from "../../controls/panel";
import { EmptyState } from "../base/empty-state";
import "./arena.en.strings.ts";

export interface ScoreboardRow {
  /** The player's key. */
  id: string;
  /** a or b: the band it stands in; any other value is not shown. */
  team?: string;
  /** What a reader calls them; also drawn on the row. */
  name?: string;
  /** The player's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** The player's (or their champion's) icon, shown while no portrait is set; empty takes a person. */
  icon?: string;
  /** Kills as the game counts them. Default 0. */
  kills?: number;
  /** Deaths as the game counts them. Default 0. */
  deaths?: number;
  /** Assists as the game counts them. Default 0. */
  assists?: number;
  /** The score as the game counts it, rolling as it changes. Default 0. */
  score?: number;
  /** The local player's row (lit, tagged You). Default false. */
  local?: boolean;
  /** The row is dimmed and named Disconnected (over You). Default false. */
  disconnected?: boolean;
  /** The game names this player the match's best: a gilt mark before the name and the score in gold. Default false. */
  mvp?: boolean;
}

export interface ScoreboardProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The board's heading; empty takes the kit's (Scoreboard). */
  title?: string;
  /** What each row shows: kda (kills, deaths, assists and score; the default) or score (score only; also any other word). */
  columns?: string;
  /** The first team's name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second team's name; empty takes the kit's (Red team). */
  nameB?: string;
  /** The first team's score as the game words it (rounds, points); empty hides it. */
  scoreA?: string;
  /** The second team's score as the game words it; empty hides it. */
  scoreB?: string;
  /** Every player in the game's order, split into bands by team; none shows an empty board. */
  rows?: ReadonlyArray<ScoreboardRow>;
  /** The two teams stand side by side where the panel is wide enough; otherwise one band above the other. Default false. */
  split?: boolean;
}

const STAT = `min-w-xl text-center whitespace-nowrap ${packClass("Scoreboard", "stat")} ${packClass("Count", "roll")}`;
const HEAD = `min-w-xl text-center whitespace-nowrap ${packClass("Scoreboard", "caption")}`;

function Band(props: { team: "a" | "b"; name: string; kda: boolean; rows: ReadonlyArray<ScoreboardRow> }) {
  return (
    <View class="@container/scoreboard-band flex-col min-w-0" role="table" label={props.name}>
      <View class={`flex-row items-center gap-x-3 w-full ${packClass("Scoreboard", "band-head", props.team)}`} role="row">
        <View class={`@Layout.content size-dot-lg ${packClass("Scoreboard", "team-mark", props.team)}`} aria-hidden="true" />
        <Text class={`@Layout.fill truncate ${packClass("Scoreboard", "team", props.team)}`} role="columnheader">{props.name}</Text>
        <Show when={props.kda}>
          <Text class={`${HEAD} @max-reflow/scoreboard-band:hidden`} role="columnheader" label={t("arena.score.killsName")}>{t("arena.score.kills")}</Text>
          <Text class={`${HEAD} @max-reflow/scoreboard-band:hidden`} role="columnheader" label={t("arena.score.deathsName")}>{t("arena.score.deaths")}</Text>
          <Text class={`${HEAD} @max-reflow/scoreboard-band:hidden`} role="columnheader" label={t("arena.score.assistsName")}>{t("arena.score.assists")}</Text>
        </Show>
        <Text class={`min-w-3xl text-end whitespace-nowrap ${packClass("Scoreboard", "caption")}`} role="columnheader">{t("arena.score.score")}</Text>
      </View>
      <View class={`w-full ${packClass("Scoreboard", "rule")}`} aria-hidden="true" />
      <View class={`flex-col gap-y-0.5 pt-1.5 ${packClass("List", "cascade")}`}>
        <For each={props.rows} key={(r) => r.id}>
          {(r, i) => (
            <View
              class={`flex-row items-center gap-x-3 min-h-row ${packClass("Scoreboard", "row")} ${r().disconnected ? packClass("Scoreboard", "row", "out") : r().local ? packClass("Scoreboard", "row", "local") : ""} ${packClass("List", "item")}`}
              role="row"
              current={r().local === true}
            >
              <View class="@Layout.fill flex-row items-center gap-x-3 min-w-0" role="rowheader" label={r().name}>
                <Text class={`@Layout.content min-w-icon text-center ${packClass("Scoreboard", "place")}`} aria-hidden="true">{formatNumber(i() + 1)}</Text>
                <View class={`@Layout.content size-md overflow-hidden flex-row items-center justify-center ${packClass("Scoreboard", "portrait", props.team)}`}>
                  <Show when={(r().portrait ?? 0) != 0} fallback={<Icon class={`size-icon-lg ${packClass("Scoreboard", "portrait-icon")}`} name={r().icon || "person"} />}>
                    <Image class="size-full object-cover" src={r().portrait ?? 0} />
                  </Show>
                </View>
                <Show when={r().mvp === true}>
                  <View class={`@Layout.content size-dot-lg ${packClass("Scoreboard", "mvp")}`} label={t("arena.score.mvp")} />
                </Show>
                <View class="@Layout.fill flex-col gap-y-1 min-w-0">
                  <Text class={`@Layout.text truncate ${packClass("Scoreboard", "name")}`}>{r().name}</Text>
                  <Show when={r().local === true || r().disconnected === true}>
                    <Text class={packClass("Scoreboard", "tag", r().disconnected ? "out" : "you")}>{r().disconnected ? t("arena.score.disconnected") : t("arena.you")}</Text>
                  </Show>
                </View>
              </View>
              <Show when={props.kda}>
                <Text class={`${STAT} @max-reflow/scoreboard-band:hidden`} role="cell" label={t("arena.score.killsName")}>{formatNumber(r().kills ?? 0)}</Text>
                <Text class={`${STAT} ${packClass("Scoreboard", "stat", "deaths")} @max-reflow/scoreboard-band:hidden`} role="cell" label={t("arena.score.deathsName")}>{formatNumber(r().deaths ?? 0)}</Text>
                <Text class={`${STAT} @max-reflow/scoreboard-band:hidden`} role="cell" label={t("arena.score.assistsName")}>{formatNumber(r().assists ?? 0)}</Text>
              </Show>
              <Text class={`min-w-3xl text-end whitespace-nowrap ${packClass("Scoreboard", "score", r().mvp ? "mvp" : undefined)} ${packClass("Count", "roll")}`} role="cell">{formatNumber(r().score ?? 0)}</Text>
            </View>
          )}
        </For>
      </View>
    </View>
  );
}

/**
 * How every player in a two-team match is doing, from `rows` with each
 * player's kills, deaths, assists and score, under each team's name and score.
 * A scoreboard window: the team scores facing each other on the band, then
 * a band per team (its name in its colour over a rule, the columns' kickers)
 * and a ranked row per player with its place, portrait socket, name, kills,
 * deaths, assists (or score alone) and score in tabular figures, rolling as
 * the game's figures change. The local player's row carries the selection
 * wash and a You kicker, a disconnected one dims, the match's best wears a
 * gilt mark and a gold score. Side by side or one above the other; narrow
 * bands keep the score and drop K/D/A. Read only; the game orders the rows.
 *
 * Also known as: score table, kda table, leaderboard, match stats, tab scoreboard, team stats.
 */
export function Scoreboard(props: ScoreboardProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.score.title");
  const rows = () => props.rows ?? [];
  const nameA = () => props.nameA || t("arena.team.a");
  const nameB = () => props.nameB || t("arena.team.b");
  const kda = () => (props.columns ?? "kda") == "kda";
  const scored = () => (props.scoreA ?? "") != "" || (props.scoreB ?? "") != "";
  return (
    <Panel
      class={`@container/scoreboard-panel w-full max-w-pane-xl max-h-full ${props.class ?? ""}`}
      icon="trophy"
      title={heading()}
      headerActions={scored() ? () => (
        <View class="flex-row items-center gap-x-3" label={t("arena.score.teamScore")}>
          <Text class={`${packClass("Scoreboard", "team-score", "a")} ${packClass("Count", "roll")}`} label={`${nameA()} ${props.scoreA ?? ""}`} cue="beat" cueKey={props.scoreA}>{props.scoreA ?? ""}</Text>
          <View class={`size-dot-lg ${packClass("Scoreboard", "versus-mark")}`} aria-hidden="true" />
          <Text class={`${packClass("Scoreboard", "team-score", "b")} ${packClass("Count", "roll")}`} label={`${nameB()} ${props.scoreB ?? ""}`} cue="beat" cueKey={props.scoreB}>{props.scoreB ?? ""}</Text>
        </View>
      ) : undefined}
    >
      <Show when={rows().length} fallback={<EmptyState icon="trophy" title={t("arena.score.empty")} />}>
        <Scroll class="@Layout.fill min-h-0 mask-scroll-y" contentClass="w-full" data-split={props.split === true}>
          <View class="@Layout.grid grid-cols-1 items-start gap-x-8 gap-y-6 w-full @3xl/scoreboard-panel:data-split:grid-cols-2" data-split={props.split === true}>
            <Band team="a" name={nameA()} kda={kda()} rows={rows().filter((r) => r.team == "a")} />
            <Band team="b" name={nameB()} kda={kda()} rows={rows().filter((r) => r.team == "b")} />
          </View>
        </Scroll>
      </Show>
    </Panel>
  );
}

export const fixtures: Record<string, Partial<ScoreboardProps>> = {
  default: { title: "", columns: "kda", nameA: "", nameB: "", scoreA: "7", scoreB: "5", split: false, rows: [
    { id: "kai", team: "a", name: "Kai", icon: "shield", kills: 12, deaths: 4, assists: 6, score: 2840, mvp: true },
    { id: "you", team: "a", name: "Rhea", icon: "sword", kills: 9, deaths: 5, assists: 11, score: 2410, local: true },
    { id: "ana", team: "a", name: "Ana", icon: "heart", kills: 3, deaths: 7, assists: 14, score: 1720 },
    { id: "rook", team: "b", name: "Rook", icon: "bolt", kills: 10, deaths: 8, assists: 3, score: 2290 },
    { id: "wren", team: "b", name: "Wren", icon: "leaf", kills: 6, deaths: 9, assists: 7, score: 1650, disconnected: true },
    { id: "quill", team: "b", name: "Quill", icon: "star", kills: 4, deaths: 10, assists: 9, score: 1310 },
  ] },
  split: { title: "Foundry · Round 12", columns: "kda", nameA: "Iron Wolves", nameB: "Ember Court", scoreA: "12", scoreB: "10", split: true, rows: [
    { id: "kai", team: "a", name: "Kai", icon: "shield", kills: 21, deaths: 9, assists: 8, score: 4210, mvp: true },
    { id: "you", team: "a", name: "Rhea", icon: "sword", kills: 18, deaths: 11, assists: 14, score: 3980, local: true },
    { id: "ana", team: "a", name: "Ana", icon: "heart", kills: 6, deaths: 12, assists: 22, score: 2890 },
    { id: "rook", team: "b", name: "Rook", icon: "bolt", kills: 19, deaths: 14, assists: 5, score: 3710 },
    { id: "wren", team: "b", name: "Wren", icon: "leaf", kills: 11, deaths: 15, assists: 9, score: 2440 },
    { id: "quill", team: "b", name: "Quill", icon: "star", kills: 7, deaths: 17, assists: 13, score: 2010 },
  ] },
  score: { title: "", columns: "score", nameA: "Iron Wolves", nameB: "Ember Court", scoreA: "2", scoreB: "3", split: false, rows: [
    { id: "kai", team: "a", name: "Kai", icon: "shield", score: 34 },
    { id: "you", team: "a", name: "Rhea", icon: "sword", score: 28, local: true },
    { id: "rook", team: "b", name: "Rook", icon: "bolt", score: 41 },
    { id: "wren", team: "b", name: "Wren", icon: "leaf", score: 19 },
  ] },
  disconnected: { title: "", columns: "kda", scoreA: "0", scoreB: "1", rows: [
    { id: "you", team: "a", name: "Rhea", icon: "sword", kills: 2, deaths: 1, assists: 0, score: 420, local: true },
    { id: "kai", team: "a", name: "Kai", icon: "shield", kills: 0, deaths: 0, assists: 0, score: 0, disconnected: true },
    { id: "rook", team: "b", name: "Rook", icon: "bolt", kills: 1, deaths: 2, assists: 0, score: 310, disconnected: true },
    { id: "wren", team: "b", name: "Wren", icon: "leaf", kills: 0, deaths: 0, assists: 1, score: 90, disconnected: true },
  ] },
  overflow: { title: "Championship Series · Grand Finals · Map 5 of 5 · Overtime", columns: "kda", nameA: "The Unbroken Wardens of the Ninefold Gate", nameB: "Ember Court Invitational Reserve", scoreA: "12", scoreB: "12", split: true, rows: [
    { id: "a1", team: "a", name: "Maximilian Vandenberghe-Okonkwo", icon: "crown", kills: 128, deaths: 3, assists: 214, score: 184320 },
    { id: "a2", team: "a", name: "Rhea", icon: "sword", kills: 31, deaths: 22, assists: 40, score: 9840, local: true },
    { id: "a3", team: "a", name: "Ana", icon: "heart", kills: 12, deaths: 30, assists: 51, score: 7210 },
    { id: "a4", team: "a", name: "Kai", icon: "shield", kills: 20, deaths: 25, assists: 18, score: 6600, disconnected: true },
    { id: "a5", team: "a", name: "Jo", icon: "music", kills: 9, deaths: 28, assists: 33, score: 5120 },
    { id: "b1", team: "b", name: "Abernathy-Whitcombe", icon: "bolt", kills: 44, deaths: 19, assists: 20, score: 11250 },
    { id: "b2", team: "b", name: "Wren", icon: "leaf", kills: 25, deaths: 27, assists: 30, score: 8030 },
    { id: "b3", team: "b", name: "Rook", icon: "key", kills: 18, deaths: 24, assists: 22, score: 6900 },
    { id: "b4", team: "b", name: "Moreau", icon: "fire", kills: 15, deaths: 29, assists: 26, score: 6010 },
    { id: "b5", team: "b", name: "Laurent", icon: "gem", kills: 7, deaths: 33, assists: 41, score: 4880, disconnected: true },
  ] },
};
