import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Flourish } from "../hud/flourish";
import "./general.en.strings.ts";

export interface DailyRewardsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The calendar's heading; empty takes the group's (Daily rewards). */
  title: string;
  /** When the next day's reward opens, as the game words it (Next reward in 9h 40m); empty hides it. The game counts it down. */
  refresh: string;
  /** The calendar's days in order: { id, label, icon, amount, state, milestone }; label the day's name (Day 4); amount the reward as the game words it (×300) under its icon; state claimed, missed, today or upcoming (any other word draws as upcoming); milestone a grand prize under a Grand Prize banner. More than ten days scroll. */
  days: ReadonlyArray<{ id: string; label: string; icon: string; amount: string; state: string; milestone: boolean }>;
  /** Today's reward is waiting: today's tile carries a gold Claim; otherwise nothing is claimable. Default false. */
  canClaim?: boolean;
  /** Its place is narrow: the tiles shrink and today's stops spanning two columns. The place decides, not the screen. Default false. */
  compact?: boolean;
  /** Fires when the player presses Claim on today's tile (shown while canClaim); key is today's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

/**
 * A login reward calendar: each day's reward and whether it was claimed, missed
 * or is still to come, with today's reward to claim.
 * A login calendar with a claim moment: today's tile is twice the size,
 * lit gold with a breathing aura, its reward icon large over a big amount
 * and a gold Claim; claimed days wear a green stamp over their dimmed
 * reward; missed days a red cross; a grand prize is framed in epic light
 * with its own banner. The game owns the days and what a claim grants.
 *
 * Also known as: login calendar, daily login, login rewards, daily bonus, sign-in rewards, streak rewards.
 */
export function DailyRewards(props: DailyRewardsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.rewards.name"));
  const grid = () => (
    <View class={`@Layout.grid grid-cols-5 @max-lg/daily-rewards-body:grid-cols-4 @max-md/daily-rewards-body:grid-cols-3 @max-xs/daily-rewards-body:grid-cols-2 w-full p-xs gap-md ${packClass("List", "cascade")}`} role="list" label={title()}>
      <For each={props.days} key={(d) => d.id}>
        {(d) => {
          const today = () => d().state === "today";
          const claimable = () => today() && props.canClaim === true;
          const stateText = () =>
            claimable()
              ? t("general.rewards.claim")
              : d().state === "claimed"
                ? t("general.rewards.claimed")
                : d().state === "missed"
                  ? t("general.rewards.missed")
                  : today()
                    ? t("general.rewards.today")
                    : t("general.rewards.upcoming");
          const big = () => today() && props.compact !== true;
          return (
            <View
              class={`group/cell relative flex-col items-center text-center overflow-hidden ${big() ? "col-span-2 row-span-2" : ""} ${packClass("DailyRewards", "cell")} ${packClass("DailyRewards", "cell", today() ? "today" : d().milestone ? "milestone" : d().state === "upcoming" ? undefined : d().state)} ${packClass("List", "item")}`}
              role="listitem"
              current={today()}
              label={t("general.rewards.day", { day: d().label, reward: d().amount, state: stateText() })}
            >
              <Show when={today()}>
                <View class={`absolute inset-0 pointer-events-none ${packClass("DailyRewards", "today-glow")}`} />
              </Show>
              <View class={`relative w-full flex-row items-center justify-center gap-xs py-xs px-sm ${packClass("DailyRewards", "day")}`}>
                <Text class={`truncate ${packClass("DailyRewards", "day-label")}`}>{d().label}</Text>
              </View>
              <Show when={d().milestone}>
                <View class={`relative mt-xs px-md py-xxs ${packClass("DailyRewards", "milestone")}`}>
                  <Text class="whitespace-nowrap">{t("general.rewards.milestone")}</Text>
                </View>
              </Show>
              <View class="relative @Layout.fill w-full items-center justify-center gap-xs py-sm px-sm">
                <Show
                  when={claimable()}
                  fallback={<Icon class={`${big() ? "size-4xl" : "size-xl"} ${packClass("DailyRewards", "icon")}`} name={d().icon} />}
                >
                  <Flourish kind="highlight">
                    <Icon class={`${big() ? "size-4xl" : "size-xl"} ${packClass("DailyRewards", "icon")}`} name={d().icon} />
                  </Flourish>
                </Show>
                <Text class={`max-w-full truncate ${packClass("DailyRewards", "amount")} ${big() ? packClass("DailyRewards", "amount", "today") : ""}`}>{d().amount}</Text>
              </View>
              <Show when={d().state === "claimed"}>
                <View class={`absolute inset-0 items-center justify-center pointer-events-none`}>
                  <View class={`px-md py-xs ${packClass("DailyRewards", "stamp")}`}>
                    <Icon class="size-icon-lg" name="check" />
                  </View>
                </View>
              </Show>
              <Show when={d().state === "missed"}>
                <View class="absolute inset-0 items-center justify-center pointer-events-none">
                  <Icon class={`size-xl ${packClass("DailyRewards", "missed")}`} name="close" />
                </View>
              </Show>
              <Show
                when={claimable()}
                fallback={
                  <Show when={today()}>
                    <Text class={`relative w-full py-xs ${packClass("DailyRewards", "status")}`}>{stateText()}</Text>
                  </Show>
                }
              >
                <View class="relative w-full p-sm">
                  <Button variant="primary" size="lg" class="w-full" label={t("general.rewards.day", { day: d().label, reward: d().amount, state: stateText() })} onPress={(e) => props.onClaim?.(e, d().id)}>
                    <Text>{t("general.rewards.claim")}</Text>
                  </Button>
                </View>
              </Show>
            </View>
          );
        }}
      </For>
    </View>
  );

  return (
    <View
      class={`@container/daily-rewards-body @Layout.content w-full max-h-full gap-md ${packClass("DailyRewards", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={title()}
    >
      <View class={`flex-row flex-wrap items-center w-full gap-md pb-sm ${packClass("DailyRewards", "header")}`}>
        <Text class={`@Layout.viewport ${packClass("DailyRewards", "title")}`}>{title()}</Text>
        <Show when={props.refresh}>
          <View class={`flex-row items-center gap-xs ${packClass("Chip", "frame")}`} role="timer" label={props.refresh}>
            <Icon class="size-icon" name="hourglass" />
            <Text class={packClass("DailyRewards", "refresh")}>{props.refresh}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.days.length > 10} fallback={grid()}>
        <Scroll class="w-full max-h-full mask-scroll-y">{grid()}</Scroll>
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
      { id: "d4", label: "Day 4", icon: "coins", amount: "×300", state: "today", milestone: false },
      { id: "d5", label: "Day 5", icon: "key", amount: "×1", state: "upcoming", milestone: false },
      { id: "d6", label: "Day 6", icon: "gem", amount: "×50", state: "upcoming", milestone: false },
      { id: "d7", label: "Day 7", icon: "chest", amount: "Legend chest", state: "upcoming", milestone: true },
    ],
    canClaim: true,
  },
  claimed: {
    title: "",
    refresh: "Next reward in 23h 10m",
    days: [
      { id: "d1", label: "Day 1", icon: "coin", amount: "×100", state: "claimed", milestone: false },
      { id: "d2", label: "Day 2", icon: "potion", amount: "×3", state: "claimed", milestone: false },
      { id: "d3", label: "Day 3", icon: "gem", amount: "×20", state: "claimed", milestone: false },
      { id: "d4", label: "Day 4", icon: "coins", amount: "×300", state: "today", milestone: false },
      { id: "d5", label: "Day 5", icon: "key", amount: "×1", state: "upcoming", milestone: false },
    ],
    canClaim: false,
  },
  compact: {
    title: "",
    refresh: "",
    compact: true,
    days: [
      { id: "d1", label: "Day 1", icon: "coin", amount: "×100", state: "claimed", milestone: false },
      { id: "d2", label: "Day 2", icon: "potion", amount: "×3", state: "today", milestone: false },
      { id: "d3", label: "Day 3", icon: "gem", amount: "×20", state: "upcoming", milestone: false },
    ],
    canClaim: true,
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
      { id: "d9", label: "Day 9", icon: "potion", amount: "×5", state: "upcoming", milestone: false },
      { id: "d10", label: "Day 10", icon: "trophy", amount: "×1", state: "upcoming", milestone: true },
      { id: "d11", label: "Day 11", icon: "coin", amount: "×250", state: "upcoming", milestone: false },
      { id: "d12", label: "Day 12", icon: "gem", amount: "×60", state: "upcoming", milestone: false },
      { id: "d13", label: "Day 13", icon: "energy", amount: "×9", state: "upcoming", milestone: false },
      { id: "d14", label: "Day 14", icon: "crown", amount: "×1", state: "upcoming", milestone: true },
    ],
    canClaim: true,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { claim: "Claim today's reward" } as const;
