import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, createVirtualizer, formatDuration, formatNumber, t, untrack } from "@origingame/engine/ui";
import { EmptyState } from "../components/base/empty-state";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ListWindow } from "../controls/list";
import { Tab, Tabs } from "../controls/tabs";
import { HintBar } from "../controls/hint-bar";
import { Panel } from "../controls/panel";
import { ScreenStage } from "../layout/screen-stage";
import "./leaderboard.en.strings.ts";

/** Locale-safe rank badge (#1, #2, #1,284). */
function ordinal(n: number): string {
  return `#${formatNumber(n)}`;
}

export interface LeaderboardRow {
  /** Stable key, given to `onRow` and matched by `selected`. */
  id: string;
  /** The player's name. */
  name: string;
  /** Their place, 1-based: 1 to 3 on gilt, silver and bronze diamonds; 0 or less: unranked, listed after the ranked rows in the game's order, with no place figure and outside the league's zones. */
  rank: number;
  /** Their score, a number formatted for the locale. */
  score: number;
  /** Their portrait or emblem (og.load.texture); 0: a person icon (a crown for the champion). */
  texture: Texture | 0;
  /** This row is the player's own: lit and tagged You. */
  you: boolean;
}

export interface LeaderboardMe {
  /** The player's place, 1-based; 0 or less: no pinned row. */
  rank: number;
  /** The player's name. */
  name: string;
  /** The player's score. */
  score: number;
}

export interface LeaderboardLeague {
  /** The league's name (Gold league). */
  name: string;
  /** The last rank that is promoted: rows at or above it are in the promotion zone; 0: none. */
  promote: number;
  /** The first rank that is demoted: rows at or below it are in the demotion zone; 0: none. */
  demote: number;
  /** Seconds until the league's period ends. */
  ends: number;
}

export interface LeaderboardScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The tab shown: global, friends or league (league adds its banner and zones). */
  tab: string;
  /** The period, as text on a button on the band (This week); empty: no button. */
  period: string;
  /** The rows the game has loaded: { id, rank, name, score, you (bool), texture }; empty with no `board`: an empty state. */
  rows: ReadonlyArray<LeaderboardRow>;
  /** The `id` of the row drawn selected; empty: none. */
  selected: string;
  /** The player's standing, pinned on the foot band: { rank, name, score }. */
  me: LeaderboardMe;
  /** The league, shown on the league tab: { name, promote (rank), demote (rank), ends (seconds) }. */
  league: LeaderboardLeague;
  /** Content at the top of the scrolling list, above the ranked rows; absent: none. */
  board?: (() => JSX.Element) | undefined;
  /** Fires on the Back hint or the `back` action. */
  onBack?: (e: UiEvent) => void;
  /** Fires on the period button, for the game to change `period`. */
  onPeriod?: (e: UiEvent) => void;
  /** Fires when a row is pressed, with its `id`. */
  onRow?: (e: UiEvent, key?: string) => void;
  /** A tab pressed, with its key (global, friends or league): the game sets `tab`. */
  onTab?: (e: UiEvent, key?: string) => void;
}

/**
 * Ranks players by score and lets the player switch between global, friends
 * and league boards and pick a player: given the rows, their own and the league.
 * A leaderboard: one window with global, friends and league tabs on its
 * strip; every player a ranked row with rules between (the top three on
 * gold, silver and bronze diamonds, the player's own row lit), the league's
 * banner and its promotion and demotion lines, unranked rows (rank 0 or
 * less) after them with no place; and the player's standing pinned on the
 * foot band. The game owns the rows and the ranks.
 *
 * Also known as: high scores, rankings, ladder, scoreboard, top players, league table, hall of fame.
 */
export function LeaderboardScreen(props: LeaderboardScreenProps) {
  const ranked = () => [...props.rows.filter((r) => r.rank > 0).sort((x, y) => x.rank - y.rank), ...props.rows.filter((r) => r.rank <= 0)];
  const virtual = createVirtualizer({
    count: () => ranked().length,
    size: 60,
    overscan: 6,
    datasetKey: () => props.tab,
  });
  const entrance = () => untrack(() => (virtual.scrolled() ? "" : packClass("List", "item")));
  const medal = (rank: number) => (rank >= 1 && rank <= 3 ? rank : undefined);
  const cut = (zone: "promote" | "demote") => (
    <View class="flex-row items-center gap-sm py-xxs px-sm" role="separator">
      <View class={`@Layout.fill ${packClass("Leaderboard", "cut-rule")}`} data-zone={zone} />
      <Text class={`whitespace-nowrap ${packClass("Leaderboard", "cut")}`} data-zone={zone}>
        {zone === "promote" ? t("screen.leaderboard.promoteZone") : t("screen.leaderboard.demoteZone")}
      </Text>
      <View class={`@Layout.fill ${packClass("Leaderboard", "cut-rule")}`} data-zone={zone} />
    </View>
  );
  return (
    <ScreenStage
      stageClass="@container/leaderboard-stage"
      screen="leaderboard"
      measure="xl"
      veil="full"
      class={`disabled:text-fg-subtle ${props.class ?? ""}`}
      mainClass="@container/leaderboard-body @Layout.fill"
      onAction={{ back: (e) => props.onBack?.(e) }}
    >
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={t("screen.leaderboard.title")}
        icon="leaderboard"
        headerActions={
          props.period !== ""
            ? () => (
                <Button size="sm" leadingIcon="clock" onPress={(e) => props.onPeriod?.(e)}>
                  <Text>{props.period}</Text>
                </Button>
              )
            : undefined
        }
        strip={() => (
          <Tabs
            class="border-b-0 max-w-full"
            label={t("screen.leaderboard.title")}
            value={props.tab}
            onValueChange={(v, d) => props.onTab?.(d.event!, v)}
          >
            <Tab value="global"><Text class="truncate">{t("screen.leaderboard.global")}</Text></Tab>
            <Tab value="friends"><Text class="truncate">{t("screen.leaderboard.friends")}</Text></Tab>
            <Tab value="league"><Text class="truncate">{t("screen.leaderboard.league")}</Text></Tab>
          </Tabs>
        )}
        footer={() => (
          <>
            <Show when={props.me.rank > 0}>
              <View
                class="@Layout.fill min-w-0 flex-row items-center gap-md"
                label={`${t("screen.leaderboard.you")} ${ordinal(props.me.rank)}`}
              >
                <Text class={`@Layout.content ${packClass("Leaderboard", "rank")}`} data-rank={medal(props.me.rank)}>
                  {t("screen.leaderboard.MeRank", { value: ordinal(props.me.rank) })}
                </Text>
                <Text class="@Layout.content @Type.kicker">{t("screen.leaderboard.you")}</Text>
                <Text class={`@Layout.text truncate ${packClass("Leaderboard", "name")}`}>{props.me.name}</Text>
                <Text class={`ms-auto text-2xl ${packClass("Leaderboard", "score")}`}>
                  {t("screen.leaderboard.MeScore", { value: props.me.score })}
                </Text>
              </View>
            </Show>
            <HintBar class="ms-auto" hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />
          </>
        )}
        bodyClass="gap-sm"
      >
        <Show when={props.tab === "league"}>
          <View class={`@Layout.content w-full flex-row items-center flex-wrap gap-x-md gap-y-xs px-md py-sm ${packClass("Leaderboard", "league")}`}>
            <Icon class={`size-icon-lg ${packClass("Leaderboard", "league-icon")}`} name="trophy" />
            <Text class={packClass("Leaderboard", "league-name")}>{props.league.name}</Text>
            <Text class={`@Layout.viewport text-sm ${packClass("Leaderboard", "league-line")}`}>
              {t("screen.leaderboard.Lines", { league_demote: props.league.demote, league_promote: props.league.promote })}
            </Text>
            <View class="flex-row items-center gap-xs">
              <Icon class={`size-icon-sm ${packClass("Leaderboard", "league-line")}`} name="clock" />
              <Text class={`text-lg ${packClass("Leaderboard", "score")}`}>{t("screen.leaderboard.Ends", { league_ends: formatDuration(props.league.ends) })}</Text>
            </View>
          </View>
        </Show>
        <Show
          when={props.rows.length > 0 || props.board !== undefined}
          fallback={
            <View class="@Layout.fill items-center justify-center">
              <EmptyState icon="trophy" title={t("screen.leaderboard.empty")} />
            </View>
          }
        >
          <Scroll class="@Layout.fill min-w-0 min-h-0 mask-scroll-y" onScroll={virtual.onScroll}>
            <View class={`gap-0 ${packClass("List", "cascade")}`} focusGroup="stop" onLayout={virtual.offset("list")}>
              <Show when={props.board}>
                <View>{props.board?.()}</View>
              </Show>
              <ListWindow each={ranked()} virtual={virtual}>
                {(r, index, measure) => {
                  const isLeague = () => props.tab === "league";
                  const inPromote = () => isLeague() && props.league.promote > 0 && r().rank > 0 && r().rank <= props.league.promote;
                  const inDemote = () => isLeague() && props.league.demote > 0 && r().rank >= props.league.demote;
                  const prevRow = () => (index() > 0 ? ranked()[index() - 1] : undefined);
                  const nextRow = () => (index() + 1 < ranked().length ? ranked()[index() + 1] : undefined);
                  const showPromoteCut = () => inPromote() && nextRow() !== undefined && (nextRow()!.rank > props.league.promote || nextRow()!.rank <= 0);
                  const showDemoteCut = () => inDemote() && (prevRow() === undefined || prevRow()!.rank < props.league.demote);
                  return (
                    <View class="flex-col" onLayout={measure}>
                      <Show when={showDemoteCut()} fallback={<Show when={index() > 0}><View class={`mx-sm ${packClass("Settings", "rule")}`} /></Show>}>
                        {cut("demote")}
                      </Show>
                      <View
                        class={`group/row flex-row items-center gap-md pe-md ps-sm py-xs min-h-row ${packClass("Leaderboard", "row")} ${entrance()}`}
                        role="button"
                        tabIndex={0}
                        label={r().rank > 0 ? `${ordinal(r().rank)} ${r().name}` : r().name}
                        selected={r().id === props.selected}
                        onPress={(e) => props.onRow?.(e, r().id)}
                        data-you={r().you}
                        data-selected={r().id === props.selected}
                        data-promote={inPromote()}
                        data-demote={inDemote()}
                        data-rank={medal(r().rank)}
                      >
                        <View class="relative w-xl @Layout.content items-center justify-center">
                          <Show when={medal(r().rank)}>
                            <View class={`absolute size-md ${packClass("Leaderboard", "medal")}`} data-rank={medal(r().rank)} />
                          </Show>
                          <Text class={`relative text-center ${packClass("Leaderboard", "rank")}`} data-rank={medal(r().rank)}>
                            {r().rank > 0 ? t("screen.leaderboard.RowRank", { value: medal(r().rank) ? formatNumber(r().rank) : ordinal(r().rank) }) : ""}
                          </Text>
                        </View>
                        <View class={`size-lg @max-reflow/leaderboard-body:size-md @Layout.content items-center justify-center overflow-hidden ${packClass("Leaderboard", "portrait")}`} data-rank={medal(r().rank)}>
                          <Art class="absolute inset-0 object-cover" kind="emblem" src={r().texture} />
                          <Show when={r().texture === 0}>
                            <Icon class="size-icon" name={r().rank === 1 ? "crown" : "person"} />
                          </Show>
                        </View>
                        <View class="flex-row items-center gap-sm @Layout.fill min-w-0">
                          <Text class={`whitespace-nowrap truncate ${packClass("Leaderboard", "name")}`}>{r().name}</Text>
                          <Show when={r().you}>
                            <Text class="@Layout.content @Type.kicker">{t("screen.leaderboard.you")}</Text>
                          </Show>
                        </View>
                        <Text class={`text-2xl @max-reflow/leaderboard-body:text-xl ${packClass("Leaderboard", "score")}`}>
                          {t("screen.leaderboard.RowScore", { value: r().score })}
                        </Text>
                      </View>
                      <Show when={showPromoteCut()}>{cut("promote")}</Show>
                    </View>
                  );
                }}
              </ListWindow>
            </View>
          </Scroll>
        </Show>
      </Panel>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<LeaderboardScreenProps>> = {
  default: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"Aren","rank":1284,"score":402110},"period":"This week","rows":[{"id":"nyx","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"ferro","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"lumen","name":"Lumen","rank":3,"score":948020,"texture":0,"you":false},{"id":"quill","name":"Quill","rank":4,"score":902210,"texture":0,"you":false},{"id":"sable","name":"Sable","rank":5,"score":887400,"texture":0,"you":false},{"id":"orrin","name":"Orrin","rank":6,"score":861950,"texture":0,"you":false},{"id":"vesper","name":"Vesper","rank":7,"score":840330,"texture":0,"you":false},{"id":"kaito","name":"Kaito","rank":8,"score":822010,"texture":0,"you":false},{"id":"rook","name":"Rook","rank":9,"score":815600,"texture":0,"you":false},{"id":"isla","name":"Isla","rank":10,"score":809240,"texture":0,"you":false},{"id":"bram","name":"Bram","rank":11,"score":798010,"texture":0,"you":false},{"id":"wren","name":"Wren","rank":12,"score":790450,"texture":0,"you":false}],"selected":"","tab":"global"},
  league: {"league":{"demote":6,"ends":86400,"name":"Gold league","promote":4},"me":{"name":"Aren","rank":5,"score":887400},"period":"This week","rows":[{"id":"nyx","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"ferro","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"lumen","name":"Lumen","rank":3,"score":948020,"texture":0,"you":false},{"id":"quill","name":"Quill","rank":4,"score":902210,"texture":0,"you":false},{"id":"me","name":"Aren","rank":5,"score":887400,"texture":0,"you":true},{"id":"orrin","name":"Orrin","rank":6,"score":861950,"texture":0,"you":false},{"id":"vesper","name":"Vesper","rank":7,"score":840330,"texture":0,"you":false}],"selected":"me","tab":"league"},
  empty: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"Aren","rank":0,"score":0},"period":"This week","rows":[],"selected":"","tab":"friends"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Select","back":"Back","tabNext":"Next tab","tabPrev":"Previous tab"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"leaderboard","layer":"menu","focus":"Body/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
