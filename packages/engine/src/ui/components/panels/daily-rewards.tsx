import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
import "./general.en.strings.ts";

export interface DailyRewardsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The calendar's heading; empty takes the group's (Daily rewards). */
  title: string;
  /** When the next day's reward opens, as the game words it (Next reward in 9h 40m); empty hides it. The game counts it down. */
  refresh: string;
  /** The calendar's days in order: { id, label, icon, amount, state, milestone }; label the day's name (Day 4); amount the reward as the game words it (×300) under its slot; state claimed, missed, today or upcoming (any other word draws as upcoming); milestone a grand prize with a legendary rim and a Grand Prize kicker. Days that do not fit scroll sideways. */
  days: ReadonlyArray<{ id: string; label: string; icon: string; amount: string; state: string; milestone: boolean }>;
  /** Today's reward is waiting: the foot band carries a gold Claim, which today's slot and `confirm` also press; otherwise nothing is claimable. Default false. */
  canClaim?: boolean;
  /** Its place is narrow: the slots shrink. The place decides, not the screen. Default false. */
  compact?: boolean;
  /** Fires when the player presses Claim, today's slot or `confirm` (while canClaim); key is today's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

/**
 * A login reward calendar: each day's reward and whether it was claimed, missed
 * or is still to come, with today's reward to claim.
 * A window holding a reward track: one column per day, its name as a kicker
 * over its reward slot and figure, standing on a framed track whose fill
 * runs to today with a diamond at each day. Claimed days carry a gilt mark
 * on a quiet slot, a missed one a red cross on a sunk slot, today's slot
 * the gilt rim and glow of the chosen one, a grand prize its legendary rim
 * and a Grand Prize kicker. The foot band carries when the next reward
 * opens and the keyed gold Claim. More days than fit scroll sideways. The
 * game owns the days and what a claim grants.
 *
 * Also known as: login calendar, daily login, login rewards, daily bonus, sign-in rewards, streak rewards.
 */
export function DailyRewards(props: DailyRewardsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.rewards.name"));
  const todayIndex = () => props.days.findIndex((d) => d.state === "today");
  const today = () => props.days[todayIndex()];
  const claim = (e: UiEvent) => {
    const d = today();
    if (d && props.canClaim === true) props.onClaim?.(e, d.id);
  };
  return (
    <Panel
      onAction={props.canClaim === true ? { confirm: claim } : undefined}
      class={`@container/daily-rewards-body @Layout.content w-full max-h-full ${props.class ?? ""}`}
      variant="flush"
      icon="calendar"
      title={title()}
      footer={props.refresh || (props.canClaim === true && today()) ? () => (
        <>
          <Show when={props.refresh}>
            <View class="flex-row items-center gap-xs min-w-0" role="timer" label={props.refresh}>
              <Icon class={`size-icon @Layout.content ${packClass("DailyRewards", "refresh-icon")}`} name="hourglass" />
              <Text class={`truncate ${packClass("DailyRewards", "refresh")}`}>{props.refresh}</Text>
            </View>
          </Show>
          <View class="@Layout.fill" />
          <Show when={props.canClaim === true && today()}>
            <Button variant="primary" size="md" action="confirm" class={packClass("DailyRewards", "claim")} label={t("general.rewards.day", { day: today()!.label, reward: today()!.amount, state: t("general.rewards.claim") })} onPress={claim}>
              <Text>{t("general.rewards.claim")}</Text>
            </Button>
          </Show>
        </>
      ) : undefined}
    >
      <Scroll class="w-full mask-scroll-x" scrollbar={false} contentClass={`flex-row items-stretch px-4 pt-5 pb-4 gap-0 min-w-full justify-center ${packClass("List", "cascade")}`} label={title()}>
        <For each={props.days} key={(d) => d.id}>
          {(d, i) => {
            const isToday = () => d().state === "today";
            const claimable = () => isToday() && props.canClaim === true;
            const stateText = () =>
              claimable()
                ? t("general.rewards.claim")
                : d().state === "claimed"
                  ? t("general.rewards.claimed")
                  : d().state === "missed"
                    ? t("general.rewards.missed")
                    : isToday()
                      ? t("general.rewards.today")
                      : t("general.rewards.upcoming");
            const reached = (k: number) => todayIndex() >= 0 && k <= todayIndex();
            return (
              <View
                class={`group/cell @Layout.content flex-col items-center gap-2 ${props.compact === true ? "w-art" : "w-action"} ${packClass("List", "item")}`}
                role="listitem"
                current={isToday()}
                label={t("general.rewards.day", { day: d().label, reward: d().amount, state: stateText() })}
                data-state={d().state}
              >
                <Show when={d().milestone} fallback={<View class="h-xs" />}>
                  <Text class={`h-xs whitespace-nowrap ${packClass("DailyRewards", "milestone")}`}>{t("general.rewards.milestone")}</Text>
                </Show>
                <Text class={`max-w-full truncate ${packClass("DailyRewards", "day-label")}`} data-today={isToday()}>{d().label}</Text>
                <View class="relative">
                  <GameTile
                    size={props.compact === true ? "sm" : "md"}
                    icon={d().icon}
                    name={d().label}
                    rarity={d().milestone ? "legendary" : "common"}
                    selected={isToday()}
                    disabled={d().state === "claimed" || d().state === "missed"}
                    {...(claimable() ? { onPress: claim } : {})}
                  />
                  <Show when={d().state === "claimed"}>
                    <View class={`absolute -top-xs -start-xs size-sm items-center justify-center pointer-events-none`}>
                      <View class={`size-icon-xs ${packClass("DailyRewards", "stamp")}`} />
                    </View>
                  </Show>
                  <Show when={d().state === "missed"}>
                    <View class="absolute inset-0 items-center justify-center pointer-events-none">
                      <Icon class={`size-icon-xl ${packClass("DailyRewards", "missed")}`} name="close" />
                    </View>
                  </Show>
                </View>
                <Text class={`max-w-full truncate ${packClass("DailyRewards", "amount")}`} data-today={isToday()}>{d().amount}</Text>
                <View class="relative flex-row items-center w-full h-sm mt-1">
                  <View class={`@Layout.fill h-meter-thick ${i() === 0 ? "opacity-0" : packClass("DailyRewards", "rail")}`} data-lit={reached(i())} />
                  <View class={`@Layout.content size-icon-xxs data-today:size-icon-sm ${packClass("DailyRewards", "node")}`} data-lit={reached(i())} data-today={isToday()} />
                  <View class={`@Layout.fill h-meter-thick ${i() === props.days.length - 1 ? "opacity-0" : packClass("DailyRewards", "rail")}`} data-lit={reached(i() + 1)} />
                </View>
              </View>
            );
          }}
        </For>
      </Scroll>
    </Panel>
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
export const actions = { confirm: "Claim" } as const;
