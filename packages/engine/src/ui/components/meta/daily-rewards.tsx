import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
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
 * A login reward calendar: hugs its content height (no dead bottom void),
 * displays a crisp corner check badge with subtle dimming on claimed days so
 * reward icons remain clearly visible, and highlights milestone days as Grand Prize.
 */
export function DailyRewards(props: DailyRewardsProps) {
  const isSevenDayWeek = () =>
    props.days.length === 7 && props.days[6]?.milestone === true && !props.days.slice(0, 6).some((d) => d.milestone);

  const renderGrid = () => (
    <View class="@Layout.grid grid-cols-4 @max-md/daily-rewards-body:grid-cols-3 @max-xs/daily-rewards-body:grid-cols-2 auto-rows-auto content-start w-full pt-xxs pb-xs px-0 gap-sm">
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
              class={`flex-row items-center justify-center w-full py-xs px-sm gap-xs ${packClass("DailyRewards", "status")}`}
            >
              <Show when={d().state !== "upcoming"}>
                <Icon class="size-icon-xs" name={d().state === "claimed" ? "check" : d().state === "missed" ? "close" : "star"} />
              </Show>
              <Text class="text-center whitespace-nowrap truncate group-data-narrow/dailyrewards:hidden">
                {stateText()}
              </Text>
            </View>
          );
          const milestoneSpan = () =>
            d().milestone
              ? isSevenDayWeek()
                ? "col-span-2 @max-md/daily-rewards-body:col-span-full"
                : "col-span-full"
              : "";
          return (
            <View
              class={`group/cell relative flex-col w-full min-h-xxl overflow-hidden p-0 ${packClass("DailyRewards", "cell")} ${packClass("Plate", "frame", "flush")} ${milestoneSpan()} ${packClass("DailyRewards", "cell-state")} data-claimable:focus-visible:@Focus.ring`}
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
              <View class={`flex-row items-center justify-center gap-sm w-full py-xs px-sm ${packClass("DailyRewards", "day")}`}>
                <Text class={`${packClass("DailyRewards", "day-label")} text-center truncate`}>
                  {d().label}
                </Text>
                <Show when={d().milestone}>
                  <Badge tone="gold" variant="solid" class="@Layout.content">
                    <Text class="whitespace-nowrap">{t("general.rewards.milestone")}</Text>
                  </Badge>
                </Show>
              </View>
              <View class="relative @Layout.fill min-h-lg w-full items-center justify-center py-sm">
                <View class={`items-center justify-center ${packClass("DailyRewards", "art")}`}>
                  <Icon class={`${packClass("DailyRewards", "icon")} size-icon-xxl @max-reflow/daily-rewards-body:size-icon-xl`} name={d().icon} />
                </View>
                <Show when={d().state === "claimed"}>
                  <View class="absolute top-xs end-xs justify-center items-center size-icon-lg rounded-capsule bg-success text-success-fg shadow-sm pointer-events-none">
                    <Icon class="size-icon-xs" name="check" />
                  </View>
                </Show>
              </View>
              <Text class={`${packClass("DailyRewards", "amount")} pb-sm text-center px-sm truncate`}>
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
  );

  return (
    <View
      class={`@container/daily-rewards-body group/dailyrewards @Layout.content w-full max-h-full gap-sm ${packClass("DailyRewards", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : t("general.rewards.name")}
      data-narrow={props.compact === true}
    >
      <View class={`flex-row flex-wrap items-center min-h-control ${packClass("DailyRewards", "header")} w-full py-xs px-lg gap-md`}>
        <Text class={`@Layout.viewport ${packClass("DailyRewards", "title")}`}>
          {props.title !== "" ? props.title : t("general.rewards.name")}
        </Text>
        <Show when={props.refresh}>
          <View
            class={`flex-row items-center ${packClass("DailyRewards", "refresh")} max-w-full gap-xs ${packClass("Chip", "frame")}`}
            role="timer"
            label={props.refresh}
          >
            <Icon class="size-icon-xs" name="clock" />
            <Text class={`text-end ${packClass("DailyRewards", "refresh-time")}`}>{props.refresh}</Text>
          </View>
        </Show>
      </View>
      <Show
        when={props.days.length > 7}
        fallback={renderGrid()}
      >
        <Scroll class="w-full max-h-full mask-scroll-y" contentClass="gap-sm">
          {renderGrid()}
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<DailyRewardsProps>> = {
  default: {
    title: "",
    refresh: "Next reward in 9h 40m",
    days: [
      { id: "d1", label: "Day 1", icon: "coin", amount: "×100", state: "claimed", milestone: false },
      { id: "d2", label: "Day 2", icon: "potion", amount: "×3", state: "claimed", milestone: false },
      { id: "d3", label: "Day 3", icon: "gem", amount: "×20", state: "missed", milestone: false },
      { id: "d4", label: "Day 4", icon: "coin", amount: "×300", state: "today", milestone: false },
      { id: "d5", label: "Day 5", icon: "key", amount: "×1", state: "upcoming", milestone: false },
      { id: "d6", label: "Day 6", icon: "gem", amount: "×50", state: "upcoming", milestone: false },
      { id: "d7", label: "Day 7", icon: "crown", amount: "Legend chest", state: "upcoming", milestone: true },
    ],
    canClaim: true,
  },
  disabled: {
    title: "",
    refresh: "Next reward in 23h 10m",
    days: [
      { id: "d1", label: "Day 1", icon: "coin", amount: "×100", state: "claimed", milestone: false },
      { id: "d2", label: "Day 2", icon: "potion", amount: "×3", state: "claimed", milestone: false },
      { id: "d3", label: "Day 3", icon: "gem", amount: "×20", state: "claimed", milestone: true },
      { id: "d4", label: "Day 4", icon: "coin", amount: "×300", state: "upcoming", milestone: false },
    ],
    canClaim: false,
  },
  overflow: {
    title: "Fourteen Days of Treasure from the Royal Vaults",
    refresh: "",
    days: [
      { id: "d1", label: "Day 1", icon: "coin", amount: "×1,000,000", state: "claimed", milestone: false },
      { id: "d2", label: "Day 2", icon: "potion", amount: "A very long reward name", state: "claimed", milestone: false },
      { id: "d3", label: "Day 3", icon: "gem", amount: "×20", state: "claimed", milestone: false },
      { id: "d4", label: "Day 4", icon: "coin", amount: "×300", state: "claimed", milestone: false },
      { id: "d5", label: "Day 5", icon: "key", amount: "×1", state: "claimed", milestone: true },
      { id: "d6", label: "Day 6", icon: "gem", amount: "×50", state: "missed", milestone: false },
      { id: "d7", label: "Day 7", icon: "crown", amount: "×1", state: "today", milestone: false },
      { id: "d8", label: "Day 8", icon: "coin", amount: "×200", state: "upcoming", milestone: false },
      { id: "d9", label: "Day 9", icon: "apple", amount: "×5", state: "upcoming", milestone: false },
      { id: "d10", label: "Day 10", icon: "trophy", amount: "×1", state: "upcoming", milestone: true },
      { id: "d11", label: "Day 11", icon: "coin", amount: "×250", state: "upcoming", milestone: false },
      { id: "d12", label: "Day 12", icon: "gem", amount: "×60", state: "upcoming", milestone: false },
      { id: "d13", label: "Day 13", icon: "leaf", amount: "×9", state: "upcoming", milestone: false },
      { id: "d14", label: "Day 14", icon: "crown", amount: "×1", state: "upcoming", milestone: true },
    ],
    canClaim: true,
  },
};
