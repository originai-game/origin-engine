import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import "./general.en.strings.ts";

export interface DailyQuestsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The board's heading; empty takes the group's (Daily quests). */
  title: string;
  /** When the quests refresh, as the game words it (Resets in 4h 12m); empty hides it. The game counts it down. */
  refresh: string;
  /** Today's quests in the game's order: keyed { id, name, icon, progress, progressText, reward, rewardIcon, state }: progress 0 to 1 and progressText (3 / 5); reward the prize in words (50) with its icon; state active, done (its reward waiting) or claimed (any other word reads as active). progress is clamped. Empty says No quests today. */
  quests: ReadonlyArray<{ id: string; name: string; icon: string; progress: number; progressText: string; reward: string; rewardIcon: string; state: string }>;
  /** Today's quests are on their way: the loader stands in; default false. */
  loading?: boolean;
  /** Fires when the player presses Claim on a done quest; key is the quest's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's daily quests: each one's task and progress, its reward and
 * whether it waits to be claimed, with when the quests refresh.
 * A quest board: the title with the reset clock, then one bevelled quest
 * plate per quest entering in turn: its icon on an octagon socket, the
 * name in the display face over a thick bar with the count large beside
 * it, and the prize as a reward tile with a big amount. A done quest
 * lights gold, its tile glows and a gold Claim stands beside it; a claimed
 * one dims under a stamp. The game owns progress, rewards and the clock.
 *
 * Also known as: daily missions, daily challenges, dailies, quest board, daily tasks, objectives.
 */
export function DailyQuests(props: DailyQuestsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.quests.name"));
  return (
    <View class={`@container/daily-quests-body @Layout.content w-full max-w-pane-lg max-h-full gap-md ${packClass("DailyQuests", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={title()} busy={props.loading}>
      <View class={`flex-row flex-wrap items-center w-full gap-md pb-sm ${packClass("DailyQuests", "header")}`}>
        <Icon class="size-icon-xxl" name="quest" />
        <Text class={`@Layout.viewport ${packClass("DailyQuests", "title")}`}>{title()}</Text>
        <Show when={props.refresh}>
          <View class={`flex-row items-center gap-xs ${packClass("Chip", "frame")}`} role="timer" label={props.refresh}>
            <Icon class="size-icon" name="hourglass" />
            <Text class={packClass("DailyQuests", "refresh")}>{props.refresh}</Text>
          </View>
        </Show>
      </View>
      <Show when={!props.loading} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center" role="status"><Spinner size="lg" name={t("general.quests.loading")} /></View>}>
        <Show when={props.quests.length} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center"><EmptyState icon="quest" title={t("general.quests.empty")} /></View>}>
          <Scroll class="@Layout.viewport mask-scroll-y" contentClass={`gap-sm p-xs ${packClass("List", "cascade")}`} label={title()}>
            <For each={props.quests} key={(q) => q.id}>
              {(q) => {
                const done = () => q().state === "done";
                const claimed = () => q().state === "claimed";
                const progress = () => Math.min(Math.max(q().progress, 0), 1);
                return (
                  <View
                    class={`relative flex-row items-center w-full gap-md p-sm @max-reflow/daily-quests-body:flex-wrap ${packClass("DailyQuests", "row")} ${packClass("DailyQuests", "row", done() ? "done" : claimed() ? "claimed" : undefined)} ${packClass("List", "item")}`}
                    role="group"
                    label={q().name}
                  >
                    <View class={`@Layout.content size-xl items-center justify-center @max-reflow/daily-quests-body:hidden ${packClass("DailyQuests", "icon-well", done() ? "done" : undefined)}`}>
                      <Icon class="size-icon-art" name={claimed() ? "check" : q().icon} />
                    </View>
                    <View class="@Layout.fill min-w-0 gap-xs">
                      <Text class={`text-start ${packClass("DailyQuests", "name")}`}>{q().name}</Text>
                      <View class="flex-row items-center w-full gap-md" role="progressbar" label={q().name} valueMin={0} valueMax={100} valueNow={progress() * 100} valueText={q().progressText}>
                        <View class={`@Layout.fill h-meter-lg overflow-hidden ${packClass("DailyQuests", "track")}`}>
                          <View class={`h-full ${packClass("DailyQuests", "fill", done() || claimed() ? "done" : undefined)}`} style={{ width: `${progress() * 100}%` }} />
                        </View>
                        <Text class={`@Layout.content whitespace-nowrap ${packClass("DailyQuests", "progress-text", done() ? "done" : undefined)} ${packClass("Count", "roll")}`}>{q().progressText}</Text>
                      </View>
                    </View>
                    <View class="@Layout.content flex-row items-center gap-sm">
                      <View class={`relative w-art h-xl items-center justify-center gap-0 ${packClass("Tile", "frame")} ${done() ? packClass("Tile", "rarity", "legendary") : ""} ${packClass("DailyQuests", "reward", claimed() ? "claimed" : undefined)}`} label={t("general.quests.reward", { reward: q().reward })}>
                        <Icon class="size-icon-xxl" name={q().rewardIcon} />
                        <Text class={packClass("DailyQuests", "reward-amount")}>{q().reward}</Text>
                        <Show when={claimed()}>
                          <View class="absolute inset-0 items-center justify-center pointer-events-none">
                            <View class={`px-sm py-xxs ${packClass("DailyQuests", "claimed")}`} cue="stamp" cueKey={`${q().id}-claimed`}>
                              <Text class="whitespace-nowrap">{t("general.quests.claimed")}</Text>
                            </View>
                          </View>
                        </Show>
                      </View>
                      <Show when={done()}>
                        <Flourish kind="highlight">
                          <Button variant="primary" size="lg" class={packClass("DailyQuests", "claim")} label={`${t("general.quests.claim")}: ${q().name}`} onPress={(e) => props.onClaim?.(e, q().id)}>
                            <Text>{t("general.quests.claim")}</Text>
                          </Button>
                        </Flourish>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </Scroll>
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<DailyQuestsProps>> = {
  default: { title: "", refresh: "Resets in 4h 12m", quests: [{ id: "win", name: "Win 3 matches", icon: "trophy", progress: 0.67, progressText: "2 / 3", reward: "50", rewardIcon: "gem", state: "active" }, { id: "gather", name: "Gather 20 herbs", icon: "regen", progress: 1, progressText: "20 / 20", reward: "500", rewardIcon: "coins", state: "done" }, { id: "boss", name: "Defeat the Ember Wyrm", icon: "skull", progress: 0.2, progressText: "1 / 5", reward: "×1", rewardIcon: "chest", state: "active" }, { id: "login", name: "Log in", icon: "calendar", progress: 1, progressText: "1 / 1", reward: "100", rewardIcon: "coin", state: "claimed" }], loading: false },
  empty: { title: "", refresh: "Resets in 23h 59m", quests: [], loading: false },
  loading: { title: "", refresh: "", quests: [], loading: true },
  overflow: { title: "Daily Challenges of the Adventurers Guild", refresh: "Resets in 0h 01m, hurry before the next rotation", quests: [{ id: "q1", name: "Defeat twenty-five elite guardians in the Sunken Cathedral without healing", icon: "sword", progress: 0.2, progressText: "5 / 25", reward: "1,000,000", rewardIcon: "coins", state: "active" }, { id: "q3", name: "Fish", icon: "target", progress: 1, progressText: "10 / 10", reward: "20", rewardIcon: "gem", state: "done" }, { id: "q5", name: "Trade", icon: "trade", progress: 1, progressText: "3 / 3", reward: "30", rewardIcon: "gem", state: "claimed" }], loading: false },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { claim: "Claim a done quest's reward by key" } as const;
