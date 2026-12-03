import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, apiEvent, formatCompact, packClass, useWorld, type HostProps, type UiEvent } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Badge as UiBadge, type BadgeTone } from "../controls/badge";
import { Button, type ButtonProps } from "../controls/button";
import { Counter } from "../controls/counter";
import { InputGlyph } from "../controls/input-glyph";
import { Progress } from "../controls/progress";
import { Tab, Tabs } from "../controls/tabs";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "rare");

/** Semantic content only: all results families use the geometry below. */
export interface ResultBadge {
  text: string;
  /** Semantic badge tone paired with readable ink (e.g. `"gold"` for `BEST`). */
  tone?: BadgeTone | undefined;
  attrs?: HostProps | undefined;
}

export interface ResultMetric {
  id: string;
  label: string;
  value: string;
  note?: string | undefined;
  badge?: ResultBadge | undefined;
  attrs?: HostProps | undefined;
  count?: { value: number; format: "percent" | "grouped"; decimals?: number | undefined } | undefined;
}

export interface ResultBoard {
  label: string;
  empty: string;
  columns: ReadonlyArray<{ id: string; label: string; primary?: boolean }>;
  rows: ReadonlyArray<{
    id: string;
    label: string;
    attrs?: HostProps | undefined;
    cells: ReadonlyArray<{ text: string; attrs?: HostProps | undefined; badges?: ReadonlyArray<ResultBadge> }>;
  }>;
  note?: string | undefined;
}

export interface ResultsStageProps {
  /** Classes after the shared panel's own classes. */
  class?: string | undefined;
  title: string;
  attrs?: HostProps | undefined;
  grade?: string | undefined;
  gradeLabel?: string | undefined;
  badges?: ReadonlyArray<ResultBadge> | undefined;
  progression?: { level: number; label: string; gained: string; value: number } | undefined;
  metrics?: ReadonlyArray<ResultMetric> | undefined;
  board?: ResultBoard | undefined;
  rewards?: ReadonlyArray<{ id: string; name: string; amount: number; texture: Texture | 0; icon?: string; rarity?: string }> | undefined;
  rewardsLabel?: string | undefined;
  rewardAmount?: ((amount: string) => string) | undefined;
  tabs?: ReadonlyArray<{ value: string; label: string }> | undefined;
  tab?: string | undefined;
  onTab?: ((event: UiEvent, value: string) => void) | undefined;
  celebration?: (() => JSX.Element) | undefined;
  /** A selected non-summary tab's document, not another results layout. */
  detail?: (() => JSX.Element) | undefined;
  actions: ReadonlyArray<ButtonProps & { id: string; text: string; hint?: string }>;
}

function ResultBadgePill(props: ResultBadge) {
  if (props.tone) {
    return (
      <UiBadge tone={props.tone} class={`uppercase tracking-label ${props.attrs?.class ?? ""}`}>
        {props.text}
      </UiBadge>
    );
  }
  return (
    <Text
      {...(props.attrs ?? {})}
      class={`@Layout.text text-xs font-bold tracking-label uppercase ${packClass("Chip", "frame")} ${props.attrs?.class ?? ""}`}
    >
      {props.text}
    </Text>
  );
}

/**
 * Canonical commercial results stage: hugs content height (eliminating dead
 * bottom voids), presents a ceremonial stamped hero Grade emblem, rarity-framed
 * reward tiles, input glyphs on Continue/actions, and staggered reveal
 * choreography across verdict → metrics → progression → rewards → actions.
 */
export function ResultsStage(props: ResultsStageProps) {
  const world = useWorld();
  const tracks = () =>
    props.board?.columns
      .map((column) => (column.primary ? "minmax(8rem,2fr)" : "minmax(4rem,1fr)"))
      .join(" ");
  const metricCols = () =>
    props.metrics?.length === 3
      ? "grid-cols-3 @max-reflow/results-stage:grid-cols-1"
      : "grid-cols-2 @max-reflow/results-stage:grid-cols-1";

  return (
    <View
      {...(props.attrs ?? {})}
      label={props.attrs?.label ?? props.title}
      name="Panel"
      class={`group/results-stage @container/results-stage @Layout.content flex-col w-full max-h-full gap-lg p-panel @max-reflow/results-stage:p-md text-fg ${packClass("Panel", "frame")} ${props.attrs?.class ?? ""} ${props.class ?? ""}`}
    >
      <Scroll class="w-full max-h-full mask-scroll-y" contentClass="gap-lg pe-xs pb-xs">
        <View class="@Layout.content flex-row flex-wrap items-center justify-between gap-lg transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm">
          <View class="@Layout.fill min-w-0 gap-sm">
            <Text
              role="heading"
              class="@Layout.text font-display text-display-xl @max-reflow/results-stage:text-display-md font-bold leading-flat tracking-xs uppercase group-data-outcome-won/results-stage:text-gold-hi group-data-outcome-lost/results-stage:text-danger"
            >
              {props.title}
            </Text>
            <Show when={props.badges?.length}>
              <View class="flex-row flex-wrap gap-sm">
                <For each={props.badges ?? []}>{(badge) => <ResultBadgePill {...badge()} />}</For>
              </View>
            </Show>
          </View>
          <Show when={props.grade}>
            <View class="relative @Layout.content items-center justify-center gap-xs animate-stamp">
              <View
                class={`size-xxl rounded-panel items-center justify-center border border-gold/70 shadow-glow bg-surface-raised ${packClass("Results", "grade")} group-data-outcome-lost/results-stage:border-danger-border`}
              >
                <Text
                  role="heading"
                  label={props.gradeLabel}
                  class="@Layout.text text-center text-display-2xl @max-reflow/results-stage:text-display-lg font-display font-bold leading-flat text-gold group-data-outcome-lost/results-stage:text-danger group-data-not-cleared/results-stage:text-foe-ink"
                >
                  {props.grade}
                </Text>
              </View>
              <Show when={props.gradeLabel}>
                <UiBadge tone="gold" variant="soft" class="uppercase tracking-kicker">
                  {props.gradeLabel}
                </UiBadge>
              </Show>
            </View>
          </Show>
        </View>

        <Show when={props.progression} keyed>
          {(progression) => (
            <View class="@Layout.content flex-row items-center gap-md p-sm rounded-card bg-well/60 border border-border-muted transition duration-base delay-fast ease-out starting:opacity-0 starting:translate-y-xs">
              <View
                class={`@Layout.content min-w-control-lg min-h-control-lg px-sm rounded-card bg-accent text-accent-fg items-center justify-center shadow-glow-sm`}
                label={progression().label}
              >
                <Text class="@Layout.text text-center text-title leading-flat font-bold tabular-nums">
                  {progression().level}
                </Text>
              </View>
              <View class="@Layout.fill min-w-0 gap-xs">
                <View class="flex-row flex-wrap justify-between gap-sm">
                  <Text class="text-xs font-semibold uppercase tracking-kicker text-fg-muted">{progression().label}</Text>
                  <Text class="font-bold tabular-nums text-gold">{progression().gained}</Text>
                </View>
                <Progress class="w-full" size="md" value={progression().value} />
              </View>
            </View>
          )}
        </Show>

        <Show when={props.celebration}>
          <View class="@Layout.content">{props.celebration?.()}</View>
        </Show>

        <Show when={props.onTab}>
          <Tabs
            class="@Layout.content w-full"
            label={props.title}
            value={props.tab}
            onValueChange={(value, details) => props.onTab?.(details.event ?? apiEvent(world, "select"), value)}
          >
            <For each={props.tabs ?? []}>
              {(tab) => (
                <Tab class="@Layout.fill" value={tab().value} label={tab().label}>
                  <Text>{tab().label}</Text>
                </Tab>
              )}
            </For>
          </Tabs>
        </Show>

        <Show
          when={props.tab === undefined || props.tab === "summary"}
          fallback={<View class="@Layout.content">{props.detail?.()}</View>}
        >
          <Show when={props.metrics?.length}>
            <View class={`@Layout.grid @Layout.content ${metricCols()} gap-md ${packClass("List", "cascade")}`}>
              <For each={props.metrics ?? []} key={(metric) => metric.id}>
                {(metric) => (
                  <View
                    {...(metric().attrs ?? {})}
                    role="group"
                    label={metric().label}
                    class={`@Layout.text gap-sm ${packClass("Results", "metric")} ${packClass("List", "item")} ${metric().attrs?.class ?? ""}`}
                  >
                    <View class="flex-row flex-wrap items-center justify-between gap-sm">
                      <Text class="@Layout.text text-xs font-semibold tracking-label uppercase text-fg-muted">
                        {metric().label}
                      </Text>
                      <Show when={metric().badge} keyed>
                        {(badge) => <ResultBadgePill {...badge()} />}
                      </Show>
                    </View>
                    <Show
                      when={metric().count !== undefined}
                      fallback={
                        <Text
                          class={`@Layout.text text-display-md @max-reflow/results-stage:text-title leading-flat font-bold tabular-nums ${packClass("Count", "roll")}`}
                        >
                          {metric().value}
                        </Text>
                      }
                    >
                      <Counter
                        class="@Layout.text text-display-md @max-reflow/results-stage:text-title leading-flat font-bold"
                        value={metric().count?.value ?? 0}
                        from="0"
                        format={metric().count?.format}
                        decimals={metric().count?.decimals}
                      />
                    </Show>
                    <Show when={metric().note}>
                      <Text class="@Layout.text text-xs text-fg-muted">{metric().note}</Text>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Show>

          <Show when={props.board} keyed>
            {(board) => (
              <View class="@Layout.content gap-sm">
                <Show
                  when={board().rows.length}
                  fallback={
                    <Text role="status" class="@Layout.text text-center text-fg-muted p-md">
                      {board().empty}
                    </Text>
                  }
                >
                  <View
                    class="@Layout.grid gap-md px-sm @max-reflow/results-stage:hidden"
                    style={{ gridTemplateColumns: tracks() }}
                  >
                    <For each={board().columns}>
                      {(column) => (
                        <Text class="@Layout.text text-xs font-semibold tracking-label uppercase text-fg-muted">
                          {column().label}
                        </Text>
                      )}
                    </For>
                  </View>
                  <View role="list" label={board().label} class="@Layout.content gap-xs">
                    <For each={board().rows} key={(row) => row.id}>
                      {(row) => (
                        <View
                          {...(row().attrs ?? {})}
                          role="listitem"
                          label={row().label}
                          class={`@Layout.grid @max-reflow/results-stage:flex @max-reflow/results-stage:flex-col items-start gap-md ${packClass("Results", "row")} ${row().attrs?.class ?? ""}`}
                          style={{ gridTemplateColumns: tracks() }}
                        >
                          <For each={row().cells}>
                            {(cell, index) => (
                              <View class="@Layout.text w-full min-w-0 gap-xs">
                                <Text class="hidden @max-reflow/results-stage:flex text-xs text-fg-muted">
                                  {board().columns[index()]?.label}
                                </Text>
                                <Text
                                  {...(cell().attrs ?? {})}
                                  class={`@Layout.text font-semibold tabular-nums ${cell().attrs?.class ?? ""}`}
                                >
                                  {cell().text}
                                </Text>
                                <Show when={cell().badges?.length}>
                                  <View class="flex-row flex-wrap gap-xs">
                                    <For each={cell().badges ?? []}>
                                      {(badge) => <ResultBadgePill {...badge()} />}
                                    </For>
                                  </View>
                                </Show>
                              </View>
                            )}
                          </For>
                        </View>
                      )}
                    </For>
                  </View>
                </Show>
                <Show when={board().note}>
                  <Text class="@Layout.text text-sm">{board().note}</Text>
                </Show>
              </View>
            )}
          </Show>

          <Show when={props.rewards?.length}>
            <View class="@Layout.content gap-sm pb-xs">
              <Text class="text-xs font-semibold tracking-label uppercase text-fg-muted">{props.rewardsLabel}</Text>
              <View class={`flex-row flex-wrap gap-md ${packClass("List", "cascade")}`}>
                <For each={props.rewards ?? []} key={(reward) => reward.id}>
                  {(reward) => {
                    const tier = () => rarityOf(reward().rarity);
                    return (
                      <View class={`@Layout.text w-card max-w-full items-center gap-xs pb-xs ${packClass("List", "item")} ${packClass("Reward", "pop")}`}>
                        <View class={`relative size-art max-w-full overflow-hidden items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                          <Art class="absolute inset-0 object-cover" kind="itemIcon" src={reward().texture} />
                          <Show when={!reward().texture && reward().icon}>
                            <Icon class="relative size-icon-art text-fg" name={reward().icon ?? ""} />
                          </Show>
                          <View class={`absolute bottom-xxs end-xxs pointer-events-none ${packClass("Tile", "badge")}`}>
                            <Text class={`text-xs font-bold tabular-nums text-gold whitespace-nowrap ${packClass("Count", "roll")}`}>
                              {props.rewardAmount?.(formatCompact(reward().amount)) ?? formatCompact(reward().amount)}
                            </Text>
                          </View>
                        </View>
                        <Text class="@Layout.text w-full text-center text-caption leading-snug font-semibold line-clamp-2">
                          {reward().name}
                        </Text>
                      </View>
                    );
                  }}
                </For>
              </View>
            </View>
          </Show>
        </Show>
      </Scroll>

      <View
        name="Footer"
        class={`@Layout.content flex-row flex-wrap justify-end gap-sm pt-sm border-t border-border-muted transition duration-base delay-base ease-out starting:opacity-0 starting:translate-y-sm ${props.actions.length <= 2 ? "@max-reflow/results-stage:flex-nowrap" : ""} ${packClass("Results", "actions")}`}
      >
        <For each={props.actions} key={(action) => action.id}>
          {(action) => (
            <Button
              {...action()}
              class={`@Layout.text ${props.actions.length <= 2 ? "@max-reflow/results-stage:flex-1 @max-reflow/results-stage:min-w-0" : ""} ${action().class ?? ""}`}
            >
              <Show when={action().hint}>
                <InputGlyph class="pointer-coarse:hidden" action={action().hint} size="sm" />
              </Show>
              <Text class="@Layout.text truncate whitespace-nowrap">{action().text}</Text>
            </Button>
          )}
        </For>
      </View>
    </View>
  );
}
