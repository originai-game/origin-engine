import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Flourish } from "../hud/flourish";
import "./general.en.strings.ts";

export interface DailyRewardsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The calendar's heading; empty takes the group's (Daily rewards). */
  title: string;
  /** When the next day's reward opens, as the game words it; empty hides it. */
  refresh: string;
  /** The calendar's days in order. */
  days: ReadonlyArray<{ id: string; label: string; icon: string; amount: string; state: string; milestone: boolean }>;
  /** Today's reward is waiting: the day whose state is today is a Claim button; otherwise no day is a button. */
  canClaim?: boolean;
  /** Its place is narrow (under about 300 px): the days (their state words go) tighten. The place decides, not the screen. */
  compact?: boolean;
  /** The claim event, with the row's key where it comes from a row. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

/**
 * A login reward calendar: a responsive grid of pack-slotted day tiles where
 * grand milestone days span two columns on narrow/mobile grids for clean
 * alignment, with deduplicated tile chrome and crisp status indicators.
 */
export function DailyRewards(props: DailyRewardsProps) {
  return (
    <View
      class={`@container/daily-rewards-body group/dailyrewards @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : t("general.rewards.name")}
      data-narrow={props.compact === true}
    >
      <View class="flex-row flex-wrap items-center min-h-control border-b border-border-muted w-full py-1 px-4 gap-3">
        <Text class="@Layout.viewport font-display text-base font-bold leading-tight text-fg">
          {props.title !== "" ? props.title : t("general.rewards.name")}
        </Text>
        <Show when={props.refresh}>
          <View
            class={`flex-row items-center tracking-xs text-fg-muted max-w-full gap-1 ${packClass("Chip", "frame")}`}
            role="timer"
            label={props.refresh}
          >
            <Icon class="size-icon-xs" name="clock" />
            <Text class="text-end text-fg">{props.refresh}</Text>
          </View>
        </Show>
      </View>
      <Scroll class="w-full @Layout.fill mask-scroll-y" contentClass="gap-2">
        <View class={`@Layout.grid grid-cols-fill-card @max-reflow/daily-rewards-body:grid-cols-2 w-full pt-0.5 pb-1 px-0 gap-2 ${packClass("List", "cascade")}`}>
          <For each={props.days}>
            {(d) => {
              const claimable = () => d().state === "today" && props.canClaim === true;
              const stateText = () =>
                claimable()
                  ? t("general.rewards.claim")
                  : d().state === "claimed"
                    ? t("general.rewards.claimed")
                    : d().state === "missed"
                      ? t("general.rewards.missed")
                      : d().state === "today"
                        ? t("general.rewards.today")
                        : t("general.rewards.upcoming");
              const footContent = () => (
                <View
                  class="flex-row items-center justify-center w-full py-1 px-1.5 gap-1 tracking-label uppercase font-bold text-caption text-fg-subtle bg-well group-data-state-claimed/cell:bg-success group-data-state-claimed/cell:text-success-fg group-data-state-missed/cell:bg-danger group-data-state-missed/cell:text-danger-fg group-data-state-today/cell:bg-gold group-data-state-today/cell:text-gold-fg"
                >
                  <Show when={d().state !== "upcoming"}>
                    <Icon class="size-icon-xs" name={d().state === "claimed" ? "check" : d().state === "missed" ? "close" : "star"} />
                  </Show>
                  <Text class="text-center whitespace-nowrap truncate group-data-narrow/dailyrewards:hidden">
                    {stateText()}
                  </Text>
                </View>
              );
              return (
                <View
                  class={`group/cell relative flex-col w-full min-h-card overflow-hidden p-0 transition duration-control ${packClass("Plate", "frame", "flush")} ${packClass("List", "item")} data-milestone:inset-ring-regular data-milestone:inset-ring-epic @max-reflow/daily-rewards-body:data-milestone:col-span-2 data-state-today:inset-ring-regular data-state-today:inset-ring-gold data-claimable:hover:bg-surface-hover data-claimable:active:scale-press data-claimable:focus-visible:@Focus.ring`}
                  role={claimable() ? "button" : "group"}
                  tabIndex={claimable() ? 0 : undefined}
                  current={d().state === "today"}
                  label={t("general.rewards.day", { day: d().label, reward: d().amount, state: stateText() })}
                  onPress={claimable() ? (e) => props.onClaim?.(e, d().id) : undefined}
                  data-claimable={claimable()}
                  data-state-claimed={d().state === "claimed"}
                  data-state-missed={d().state === "missed"}
                  data-state-today={d().state === "today"}
                  data-milestone={d().milestone}
                >
                  <View class="flex-row items-center justify-center gap-1.5 w-full py-1 px-2 bg-well group-data-milestone/cell:bg-epic group-data-milestone/cell:text-epic-fg group-data-state-today/cell:bg-gold group-data-state-today/cell:text-gold-fg">
                    <Text class="tracking-label uppercase text-center font-bold text-caption truncate">
                      {d().label}
                    </Text>
                    <Show when={d().milestone}>
                      <Badge tone="gold" variant="solid" class="@Layout.content">
                        {t("general.rewards.milestone")}
                      </Badge>
                    </Show>
                  </View>
                  <View class="relative @Layout.fill min-h-slot w-full items-center justify-center py-2">
                    <View class="items-center justify-center group-data-state-claimed/cell:opacity-dim group-data-state-missed/cell:opacity-dim">
                      <Icon class="text-fg size-icon-art @max-reflow/daily-rewards-body:size-icon-xl group-data-milestone/cell:text-epic-hi group-data-state-today/cell:text-gold" name={d().icon} />
                    </View>
                    <Show when={d().state === "claimed"}>
                      <View class="absolute m-auto justify-center items-center bg-success text-success-fg shadow-plate ring-thick ring-fill -rotate-8 inset-0 size-icon-xxl rounded-capsule @max-reflow/daily-rewards-body:size-control animate-stamp">
                        <Icon class="size-icon-lg @max-reflow/daily-rewards-body:size-icon-sm" name="check" />
                      </View>
                    </Show>
                  </View>
                  <Text class="text-lg font-bold tabular-nums text-fg pb-1.5 text-center px-1.5 truncate group-data-state-claimed/cell:text-fg-muted group-data-state-missed/cell:text-fg-muted">
                    {d().amount}
                  </Text>
                  <Show when={claimable()} fallback={footContent()}>
                    <Flourish kind="highlight" class="w-full">
                      {footContent()}
                    </Flourish>
                  </Show>
                </View>
              );
            }}
          </For>
        </View>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<DailyRewardsProps>> = {
  default: {"title":"","refresh":"Next reward in 9h 40m","days":[{"id":"d1","label":"Day 1","icon":"coin","amount":"x100","state":"claimed","milestone":false},{"id":"d2","label":"Day 2","icon":"potion","amount":"x3","state":"claimed","milestone":false},{"id":"d3","label":"Day 3","icon":"gem","amount":"x20","state":"missed","milestone":false},{"id":"d4","label":"Day 4","icon":"coin","amount":"x300","state":"today","milestone":false},{"id":"d5","label":"Day 5","icon":"key","amount":"x1","state":"upcoming","milestone":false},{"id":"d6","label":"Day 6","icon":"gem","amount":"x50","state":"upcoming","milestone":false},{"id":"d7","label":"Day 7","icon":"crown","amount":"Legend chest","state":"upcoming","milestone":true}],"canClaim":true},
  disabled: {"title":"","refresh":"Next reward in 23h 10m","days":[{"id":"d1","label":"Day 1","icon":"coin","amount":"x100","state":"claimed","milestone":false},{"id":"d2","label":"Day 2","icon":"potion","amount":"x3","state":"claimed","milestone":false},{"id":"d3","label":"Day 3","icon":"gem","amount":"x20","state":"claimed","milestone":true},{"id":"d4","label":"Day 4","icon":"coin","amount":"x300","state":"upcoming","milestone":false}],"canClaim":false},
  overflow: {"title":"Fourteen Days of Treasure from the Royal Vaults","refresh":"","days":[{"id":"d1","label":"Day 1","icon":"coin","amount":"x1,000,000","state":"claimed","milestone":false},{"id":"d2","label":"Day 2","icon":"potion","amount":"A very long reward name","state":"claimed","milestone":false},{"id":"d3","label":"Day 3","icon":"gem","amount":"x20","state":"claimed","milestone":false},{"id":"d4","label":"Day 4","icon":"coin","amount":"x300","state":"claimed","milestone":false},{"id":"d5","label":"Day 5","icon":"key","amount":"x1","state":"claimed","milestone":true},{"id":"d6","label":"Day 6","icon":"gem","amount":"x50","state":"missed","milestone":false},{"id":"d7","label":"Day 7","icon":"crown","amount":"x1","state":"today","milestone":false},{"id":"d8","label":"Day 8","icon":"coin","amount":"x200","state":"upcoming","milestone":false},{"id":"d9","label":"Day 9","icon":"apple","amount":"x5","state":"upcoming","milestone":false},{"id":"d10","label":"Day 10","icon":"trophy","amount":"x1","state":"upcoming","milestone":true},{"id":"d11","label":"Day 11","icon":"coin","amount":"x250","state":"upcoming","milestone":false},{"id":"d12","label":"Day 12","icon":"gem","amount":"x60","state":"upcoming","milestone":false},{"id":"d13","label":"Day 13","icon":"leaf","amount":"x9","state":"upcoming","milestone":false},{"id":"d14","label":"Day 14","icon":"crown","amount":"x1","state":"upcoming","milestone":true}],"canClaim":true},
};
