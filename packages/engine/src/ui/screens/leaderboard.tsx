import type { Texture } from "@origingame/engine";
import { Scroll, Show, Text, packClass, type UiEvent, View, createVirtualizer, formatDuration, formatNumber, t, untrack } from "@origingame/engine/ui";
import { EmptyState } from "../components/base/empty-state";
import { Art } from "../controls/art";
import { Badge, type BadgeTone } from "../controls/badge";
import { Button } from "../controls/button";
import { ListWindow } from "../controls/list";
import { Tab, Tabs } from "../controls/tabs";
import { ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./leaderboard.en.strings.ts";

/** Locale-safe rank badge (#1, #2, #1,284). */
function ordinal(n: number): string {
  return `#${formatNumber(n)}`;
}

function rankTone(rank: number): BadgeTone {
  if (rank === 1) return "gold";
  if (rank === 2) return "silver";
  if (rank === 3) return "bronze";
  return "neutral";
}

export interface LeaderboardRow {
  id: string;
  name: string;
  rank: number;
  score: number;
  texture: Texture | 0;
  you: boolean;
}

export interface LeaderboardMe {
  rank: number;
  name: string;
  score: number;
}

export interface LeaderboardLeague {
  name: string;
  promote: number;
  demote: number;
  ends: number;
}

export interface LeaderboardScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** global, friends or league. */
  tab: string;
  /** The period, as text (This week). */
  period: string;
  /** The top rows: { rank, name, score, you (bool), texture }. */
  rows: ReadonlyArray<LeaderboardRow>;
  /** The stable collection key selected now. */
  selected: string;
  /** The player's row: { rank, name, score }. */
  me: LeaderboardMe;
  /** The league: { name, promote (rank), demote (rank), ends (seconds) }. */
  league: LeaderboardLeague;
  /** Content the caller supplies (was the board snippet). */
  board?: (() => JSX.Element) | undefined;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** The period event, with the row's key where it comes from a row. */
  onPeriod?: (e: UiEvent, key?: string) => void;
  /** The row event, with the row's key where it comes from a row. */
  onRow?: (e: UiEvent, key?: string) => void;
  /** A tab pressed, with its key (global, friends or league): the game sets `tab`. */
  onTab?: (e: UiEvent, key?: string) => void;
}

/**
 * A leaderboard: global, friends and league tabs, the period, the top rows
 * with the player's own marked, the player's row pinned, and the league's
 * promotion and demotion lines. The game owns the rows. Its heading stands
 * on the dimmed game under the screen's veil.
 */
export function LeaderboardScreen(props: LeaderboardScreenProps) {
  const virtual = createVirtualizer({
    count: () => props.rows.length,
    size: 52,
    overscan: 6,
    datasetKey: () => props.tab,
  });
  const entrance = () => untrack(() => (virtual.scrolled() ? "" : packClass("List", "item")));
  return (
    <ScreenStage
      stageClass="@container/leaderboard-stage"
      screen="leaderboard"
      veil="full"
      class={`disabled:text-fg-subtle ${props.class ?? ""}`}
      mainClass="@container/leaderboard-body @Layout.fill gap-md"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <ScreenHeader
          class="w-full max-w-pane-xl mx-auto"
          title={t("screen.leaderboard.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
          actions={
            props.period !== ""
              ? () => (
                  <Button size="sm" onPress={(e) => props.onPeriod?.(e)}>
                    <Text>{props.period}</Text>
                  </Button>
                )
              : undefined
          }
        />
      )}
      footer={() => (
        <View class={`w-full max-w-pane-xl flex-row flex-wrap items-center mx-auto gap-md ${packClass("Plate", "frame")}`}>
          <Badge tone={rankTone(props.me.rank)} variant={props.me.rank <= 3 ? "solid" : "soft"} class="min-w-lg justify-center tabular-nums">
            {t("screen.leaderboard.MeRank", { value: ordinal(props.me.rank) })}
          </Badge>
          <Text class="text-base font-semibold whitespace-nowrap overflow-hidden text-fg">
            {props.me.name}
          </Text>
          <Badge tone="accent" variant="soft" class="me-auto">
            {t("screen.leaderboard.you")}
          </Badge>
          <Text class="tabular-nums text-fg text-display-md font-bold whitespace-nowrap text-end @max-reflow/leaderboard-stage:text-title">
            {t("screen.leaderboard.MeScore", { value: props.me.score })}
          </Text>
        </View>
      )}
    >
      <Tabs
        variant="pills"
        class="w-fit max-w-full mx-auto @max-reflow/leaderboard-body:w-full"
        label={t("screen.leaderboard.title")}
        value={props.tab}
        onValueChange={(v, d) => props.onTab?.(d.event!, v)}
      >
        <Tab class="uppercase tracking-wide @max-reflow/leaderboard-body:tracking-sm @max-reflow/leaderboard-body:@Layout.fill @max-reflow/leaderboard-body:px-1" value="global">
          <Text class="truncate">{t("screen.leaderboard.global")}</Text>
        </Tab>
        <Tab class="uppercase tracking-wide @max-reflow/leaderboard-body:tracking-sm @max-reflow/leaderboard-body:@Layout.fill @max-reflow/leaderboard-body:px-1" value="friends">
          <Text class="truncate">{t("screen.leaderboard.friends")}</Text>
        </Tab>
        <Tab class="uppercase tracking-wide @max-reflow/leaderboard-body:tracking-sm @max-reflow/leaderboard-body:@Layout.fill @max-reflow/leaderboard-body:px-1" value="league">
          <Text class="truncate">{t("screen.leaderboard.league")}</Text>
        </Tab>
      </Tabs>
      <Show when={props.tab === "league"}>
        <View class={`w-full flex-row items-center flex-wrap gap-3 ${packClass("Panel", "frame", "tight")}`}>
          <Text class="text-title font-bold tracking-sm uppercase text-gold">
            {props.league.name}
          </Text>
          <Text class="@Layout.viewport text-caption text-fg-muted">
            {t("screen.leaderboard.Lines", { league_demote: props.league.demote, league_promote: props.league.promote })}
          </Text>
          <Badge tone="neutral" variant="soft" class="tabular-nums">
            {t("screen.leaderboard.Ends", { league_ends: formatDuration(props.league.ends) })}
          </Badge>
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
        <View class="@Layout.grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-md px-md py-1 text-xs font-bold uppercase tracking-label text-stage-muted border-b border-stage-border">
          <Text class="min-w-lg text-center text-stage-muted @max-reflow/leaderboard-body:min-w-md">{t("screen.leaderboard.colRank")}</Text>
          <Text class="text-stage-muted">{t("screen.leaderboard.colPlayer")}</Text>
          <Text class="text-end text-stage-muted">{t("screen.leaderboard.colScore")}</Text>
        </View>
        <Scroll class="w-full mask-scroll-y" onScroll={virtual.onScroll}>
          <View class={`gap-1 ${packClass("List", "cascade")}`} focusGroup="stop" onLayout={virtual.offset("list")}>
            <Show when={props.board}>
              <View>{props.board?.()}</View>
            </Show>
            <ListWindow each={props.rows} virtual={virtual}>
              {(r, index, measure) => {
                const isLeague = () => props.tab === "league";
                const inPromote = () => isLeague() && props.league.promote > 0 && r().rank <= props.league.promote;
                const inDemote = () => isLeague() && props.league.demote > 0 && r().rank >= props.league.demote;
                const prevRow = () => (index() > 0 ? props.rows[index() - 1] : undefined);
                const nextRow = () => (index() + 1 < props.rows.length ? props.rows[index() + 1] : undefined);
                const showPromoteCut = () =>
                  inPromote() && nextRow() !== undefined && nextRow()!.rank > props.league.promote;
                const showDemoteCut = () =>
                  inDemote() && (prevRow() === undefined || prevRow()!.rank < props.league.demote);
                return (
                  <View class="flex-col gap-1" onLayout={measure}>
                    <Show when={showDemoteCut()}>
                      <View class="flex-row items-center gap-2 py-0.5 px-2" role="separator">
                        <View class="@Layout.fill h-line bg-danger/60" />
                        <Text class="px-2 py-0.5 rounded-capsule bg-danger-surface text-2xs font-bold uppercase tracking-label text-danger-ink whitespace-nowrap">
                          {t("screen.leaderboard.demoteZone")}
                        </Text>
                        <View class="@Layout.fill h-line bg-danger/60" />
                      </View>
                    </Show>
                    <Button
                      variant="ghost"
                      selected={r().id === props.selected}
                      class={`group/row text-fg transition duration-control @Layout.grid grid-cols-[auto_auto_minmax(0,1fr)_auto] items-center gap-x-md pe-md ps-sm py-xs hover:bg-surface-hover active:scale-nudge data-promote:border-s-thick data-promote:border-success data-demote:border-s-thick data-demote:border-danger ${r().you || r().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${entrance()}`}
                      onPress={(e) => props.onRow?.(e, r().id)}
                      data-mine-you={r().you}
                      data-promote={inPromote()}
                      data-demote={inDemote()}
                      data-place-1={r().rank === 1}
                    >
                      <Badge
                        tone={rankTone(r().rank)}
                        variant={r().rank <= 3 ? "solid" : "soft"}
                        class="min-w-lg justify-center tabular-nums @max-reflow/leaderboard-body:min-w-md"
                      >
                        {t("screen.leaderboard.RowRank", { value: ordinal(r().rank) })}
                      </Badge>
                      <Art class="size-icon-lg rounded-control @max-reflow/leaderboard-body:size-icon" kind="emblem" src={r().texture} />
                      <View class="flex-row items-center gap-2 @Layout.text">
                        <Text class="text-base font-semibold whitespace-nowrap truncate text-fg">
                          {r().name}
                        </Text>
                        <Show when={r().you}>
                          <Badge tone="accent" variant="soft">
                            {t("screen.leaderboard.you")}
                          </Badge>
                        </Show>
                      </View>
                      <Text class="tabular-nums text-fg text-title font-bold whitespace-nowrap text-end group-data-place-1/row:text-gold group-data-mine-you/row:text-fg @max-reflow/leaderboard-body:text-base">
                        {t("screen.leaderboard.RowScore", { value: r().score })}
                      </Text>
                    </Button>
                    <Show when={showPromoteCut()}>
                      <View class="flex-row items-center gap-2 py-0.5 px-2" role="separator">
                        <View class="@Layout.fill h-line bg-success/60" />
                        <Text class="px-2 py-0.5 rounded-capsule bg-success-surface text-2xs font-bold uppercase tracking-label text-success-ink whitespace-nowrap">
                          {t("screen.leaderboard.promoteZone")}
                        </Text>
                        <View class="@Layout.fill h-line bg-success/60" />
                      </View>
                    </Show>
                  </View>
                );
              }}
            </ListWindow>
          </View>
        </Scroll>
      </Show>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<LeaderboardScreenProps>> = {
  default: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"You","rank":1284,"score":402110},"period":"This week","rows":[{"id":"item-0","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"item-1","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"item-2","name":"Lumen","rank":3,"score":948020,"texture":0,"you":false},{"id":"item-3","name":"Quill","rank":4,"score":902210,"texture":0,"you":false}],"selected":"","tab":"global"},
  league: {"league":{"demote":4,"ends":86400,"name":"Gold league","promote":2},"me":{"name":"You","rank":3,"score":948020},"period":"This week","rows":[{"id":"item-0","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"item-1","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"item-2","name":"You","rank":3,"score":948020,"texture":0,"you":true},{"id":"item-3","name":"Quill","rank":4,"score":902210,"texture":0,"you":false}],"selected":"item-2","tab":"league"},
  empty: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"You","rank":0,"score":0},"period":"This week","rows":[],"selected":"","tab":"friends"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Profile","back":"Back","tabNext":"Next tab","tabPrev":"Previous tab"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"leaderboard","layer":"menu","focus":"Body/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
