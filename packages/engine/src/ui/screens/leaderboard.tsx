import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, createVirtualizer, formatDuration, formatNumber, t, untrack } from "@origingame/engine/ui";
import { EmptyState } from "../components/base/empty-state";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import { ListWindow } from "../controls/list";
import { Tab, Tabs } from "../controls/tabs";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./leaderboard.en.strings.ts";

/** Locale-safe rank badge (#1, #2, #1,284). */
function ordinal(n: number): string {
  return `#${formatNumber(n)}`;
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
 * A leaderboard: global, friends and league tabs; the top three on a podium
 * (the champion raised in the middle, gold, silver and bronze medallions,
 * portraits and big scores); the rest as a ranked list with the player's own
 * row lit and the league's promotion and demotion lines; and the player's
 * row pinned at the foot. The game owns the rows and the ranks.
 */
export function LeaderboardScreen(props: LeaderboardScreenProps) {
  const podium = () => props.rows.filter((r) => r.rank >= 1 && r.rank <= 3);
  const rest = () => props.rows.filter((r) => r.rank > 3);
  const podiumOrder = () => [2, 1, 3].map((rank) => podium().find((r) => r.rank === rank)).filter((r): r is LeaderboardRow => r !== undefined);
  const virtual = createVirtualizer({
    count: () => rest().length,
    size: 60,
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
          actions={
            props.period !== ""
              ? () => (
                  <Button size="sm" leadingIcon="clock" onPress={(e) => props.onPeriod?.(e)}>
                    <Text>{props.period}</Text>
                  </Button>
                )
              : undefined
          }
        />
      )}
      footer={() => (
        <View class="flex-col w-full gap-sm">
        <Show when={props.me.rank > 0}>
          <View
            class={`w-full max-w-pane-xl flex-row items-center mx-auto gap-lg px-lg py-sm corner-cut ${packClass("Leaderboard", "me")}`}
            label={`${t("screen.leaderboard.you")} ${ordinal(props.me.rank)}`}
          >
            <Text class={`min-w-xl text-center ${packClass("Leaderboard", "rank")}`} data-rank={props.me.rank <= 3 ? props.me.rank : undefined}>
              {t("screen.leaderboard.MeRank", { value: ordinal(props.me.rank) })}
            </Text>
            <View class="@Layout.fill min-w-0 gap-xxs">
              <Text class="text-sm font-bold text-accent">{t("screen.leaderboard.you")}</Text>
              <Text class="font-display text-2xl font-bold truncate text-fg">{props.me.name}</Text>
            </View>
            <Text class={`text-display-md @max-reflow/leaderboard-stage:text-title ${packClass("Leaderboard", "score")}`}>
              {t("screen.leaderboard.MeScore", { value: props.me.score })}
            </Text>
          </View>
        </Show>
        <ScreenFooter class="max-w-pane-xl mx-auto" hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />
        </View>
      )}
    >
      <Tabs
        class="w-fit max-w-full mx-auto @max-reflow/leaderboard-body:w-full"
        label={t("screen.leaderboard.title")}
        value={props.tab}
        onValueChange={(v, d) => props.onTab?.(d.event!, v)}
      >
        <Tab class="@max-reflow/leaderboard-body:@Layout.fill" value="global">
          <Text class="truncate">{t("screen.leaderboard.global")}</Text>
        </Tab>
        <Tab class="@max-reflow/leaderboard-body:@Layout.fill" value="friends">
          <Text class="truncate">{t("screen.leaderboard.friends")}</Text>
        </Tab>
        <Tab class="@max-reflow/leaderboard-body:@Layout.fill" value="league">
          <Text class="truncate">{t("screen.leaderboard.league")}</Text>
        </Tab>
      </Tabs>
      <Show when={props.tab === "league"}>
        <View class={`w-full flex-row items-center flex-wrap gap-md px-lg py-sm corner-cut ${packClass("Leaderboard", "league")}`}>
          <Icon class="size-icon-xl text-gold" name="trophy" />
          <Text class="font-display text-3xl font-bold uppercase text-gold">{props.league.name}</Text>
          <Text class="@Layout.viewport text-base text-fg-muted">
            {t("screen.leaderboard.Lines", { league_demote: props.league.demote, league_promote: props.league.promote })}
          </Text>
          <View class="flex-row items-center gap-xs">
            <Icon class="size-icon text-fg-muted" name="clock" />
            <Text class="font-display text-xl font-bold tabular-nums text-fg">{t("screen.leaderboard.Ends", { league_ends: formatDuration(props.league.ends) })}</Text>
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
        <View class="@Layout.fill min-h-0 w-full flex-row items-stretch gap-xl @max-lg/leaderboard-body:flex-col @max-lg/leaderboard-body:gap-md">
        <Show when={podium().length > 0}>
          <View class={`w-pane-md max-w-full @max-lg/leaderboard-body:w-full flex-row items-end justify-center gap-md pt-md self-center @max-reflow/leaderboard-body:gap-sm ${packClass("List", "cascade")}`} role="list" label={t("screen.leaderboard.podium")}>
            <For each={podiumOrder()} key={(r) => r.id}>
              {(r) => (
                <View
                  class={`group/podium w-4xl @max-reflow/leaderboard-body:@Layout.fill @max-reflow/leaderboard-body:w-auto items-center gap-xs ${packClass("List", "item")}`}
                  role="listitem"
                  tabIndex={0}
                  label={`${ordinal(r().rank)} ${r().name}`}
                  selected={r().id === props.selected}
                  onPress={(e) => props.onRow?.(e, r().id)}
                  data-rank={r().rank}
                  data-you={r().you}
                >
                  <View class={`relative size-xl ${r().rank === 1 ? "size-xxl" : ""} @max-reflow/leaderboard-body:size-lg items-center justify-center overflow-hidden clip-octagon ${packClass("Leaderboard", "portrait")}`} data-rank={r().rank}>
                    <Art class="absolute inset-0 object-cover" kind="emblem" src={r().texture} />
                    <Show when={r().texture === 0}>
                      <Icon class="size-icon-xl" name={r().rank === 1 ? "crown" : "person"} />
                    </Show>
                  </View>
                  <Text class="font-display text-xl font-bold text-fg text-center truncate max-w-full text-shadow-bg">{r().name}</Text>
                  <Text class={`text-2xl ${packClass("Leaderboard", "score")}`}>{t("screen.leaderboard.RowScore", { value: r().score })}</Text>
                  <View
                    class={`w-full items-center justify-start pt-sm corner-cut ${r().rank === 1 ? "h-3xl" : r().rank === 2 ? "h-xxl" : "h-xl"} @max-lg/leaderboard-body:h-lg ${packClass("Leaderboard", "step")}`}
                    data-rank={r().rank}
                  >
                    <Text class={`font-display text-display-md font-bold leading-flat ${packClass("Leaderboard", "place")}`} data-rank={r().rank}>
                      {formatNumber(r().rank)}
                    </Text>
                  </View>
                </View>
              )}
            </For>
          </View>
        </Show>
        <Scroll class="@Layout.fill min-w-0 min-h-0 mask-scroll-y" onScroll={virtual.onScroll}>
          <View class={`gap-xs ${packClass("List", "cascade")}`} focusGroup="stop" onLayout={virtual.offset("list")}>
            <Show when={props.board}>
              <View>{props.board?.()}</View>
            </Show>
            <ListWindow each={rest()} virtual={virtual}>
              {(r, index, measure) => {
                const isLeague = () => props.tab === "league";
                const inPromote = () => isLeague() && props.league.promote > 0 && r().rank <= props.league.promote;
                const inDemote = () => isLeague() && props.league.demote > 0 && r().rank >= props.league.demote;
                const prevRow = () => (index() > 0 ? rest()[index() - 1] : undefined);
                const nextRow = () => (index() + 1 < rest().length ? rest()[index() + 1] : undefined);
                const showPromoteCut = () => inPromote() && nextRow() !== undefined && nextRow()!.rank > props.league.promote;
                const showDemoteCut = () => inDemote() && (prevRow() === undefined || prevRow()!.rank < props.league.demote);
                return (
                  <View class="flex-col gap-xs" onLayout={measure}>
                    <Show when={showDemoteCut()}>
                      <View class="flex-row items-center gap-sm py-xxs px-sm" role="separator">
                        <View class="@Layout.fill h-line-thick bg-danger/60" />
                        <Text class="text-sm font-bold text-danger whitespace-nowrap">{t("screen.leaderboard.demoteZone")}</Text>
                        <View class="@Layout.fill h-line-thick bg-danger/60" />
                      </View>
                    </Show>
                    <View
                      class={`group/row flex-row items-center gap-lg pe-lg ps-sm py-xs corner-cut ${packClass("Leaderboard", "row")} ${entrance()}`}
                      role="button"
                      tabIndex={0}
                      label={`${ordinal(r().rank)} ${r().name}`}
                      selected={r().id === props.selected}
                      onPress={(e) => props.onRow?.(e, r().id)}
                      data-you={r().you}
                      data-selected={r().id === props.selected}
                      data-promote={inPromote()}
                      data-demote={inDemote()}
                    >
                      <Text class={`min-w-xl text-center ${packClass("Leaderboard", "rank")}`}>{t("screen.leaderboard.RowRank", { value: ordinal(r().rank) })}</Text>
                      <View class={`size-lg @max-reflow/leaderboard-body:size-md items-center justify-center overflow-hidden clip-octagon ${packClass("Leaderboard", "portrait")}`}>
                        <Art class="absolute inset-0 object-cover" kind="emblem" src={r().texture} />
                        <Show when={r().texture === 0}>
                          <Icon class="size-icon-lg" name="person" />
                        </Show>
                      </View>
                      <View class="flex-row items-center gap-sm @Layout.fill min-w-0">
                        <Text class="font-display text-xl font-bold whitespace-nowrap truncate text-fg">{r().name}</Text>
                        <Show when={r().you}>
                          <Text class="text-sm font-bold text-accent">{t("screen.leaderboard.you")}</Text>
                        </Show>
                      </View>
                      <Text class={`text-title @max-reflow/leaderboard-body:text-xl ${packClass("Leaderboard", "score")}`}>
                        {t("screen.leaderboard.RowScore", { value: r().score })}
                      </Text>
                    </View>
                    <Show when={showPromoteCut()}>
                      <View class="flex-row items-center gap-sm py-xxs px-sm" role="separator">
                        <View class="@Layout.fill h-line-thick bg-success/60" />
                        <Text class="text-sm font-bold text-success whitespace-nowrap">{t("screen.leaderboard.promoteZone")}</Text>
                        <View class="@Layout.fill h-line-thick bg-success/60" />
                      </View>
                    </Show>
                  </View>
                );
              }}
            </ListWindow>
          </View>
        </Scroll>
        </View>
      </Show>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<LeaderboardScreenProps>> = {
  default: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"Aren","rank":1284,"score":402110},"period":"This week","rows":[{"id":"nyx","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"ferro","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"lumen","name":"Lumen","rank":3,"score":948020,"texture":0,"you":false},{"id":"quill","name":"Quill","rank":4,"score":902210,"texture":0,"you":false},{"id":"sable","name":"Sable","rank":5,"score":887400,"texture":0,"you":false},{"id":"orrin","name":"Orrin","rank":6,"score":861950,"texture":0,"you":false},{"id":"vesper","name":"Vesper","rank":7,"score":840330,"texture":0,"you":false},{"id":"kaito","name":"Kaito","rank":8,"score":822010,"texture":0,"you":false},{"id":"rook","name":"Rook","rank":9,"score":815600,"texture":0,"you":false},{"id":"isla","name":"Isla","rank":10,"score":809240,"texture":0,"you":false},{"id":"bram","name":"Bram","rank":11,"score":798010,"texture":0,"you":false},{"id":"wren","name":"Wren","rank":12,"score":790450,"texture":0,"you":false}],"selected":"","tab":"global"},
  league: {"league":{"demote":6,"ends":86400,"name":"Gold league","promote":4},"me":{"name":"Aren","rank":5,"score":887400},"period":"This week","rows":[{"id":"nyx","name":"Nyx","rank":1,"score":982140,"texture":0,"you":false},{"id":"ferro","name":"Ferro","rank":2,"score":951300,"texture":0,"you":false},{"id":"lumen","name":"Lumen","rank":3,"score":948020,"texture":0,"you":false},{"id":"quill","name":"Quill","rank":4,"score":902210,"texture":0,"you":false},{"id":"me","name":"Aren","rank":5,"score":887400,"texture":0,"you":true},{"id":"orrin","name":"Orrin","rank":6,"score":861950,"texture":0,"you":false},{"id":"vesper","name":"Vesper","rank":7,"score":840330,"texture":0,"you":false}],"selected":"me","tab":"league"},
  empty: {"league":{"demote":25,"ends":259200,"name":"Gold league","promote":10},"me":{"name":"Aren","rank":0,"score":0},"period":"This week","rows":[],"selected":"","tab":"friends"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Profile","back":"Back","tabNext":"Next tab","tabPrev":"Previous tab"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"leaderboard","layer":"menu","focus":"Body/List","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
