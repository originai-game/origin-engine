import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { GameTile } from "../base/game-tile";
import { Spinner } from "../base/spinner";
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
 * A window of ruled quest rows entering in turn: the quest's icon in a
 * slot, its name over a framed meter with the count beside it, and the
 * prize as a reward slot with its figure at the row's end. A done quest's
 * row lights, its slot takes the gilt rim and a gold Claim stands beside
 * it; a claimed one goes quiet with a gilt mark on its slot. The foot band
 * carries the reset clock and the keyed Claim. The game owns progress,
 * rewards and the clock.
 *
 * Also known as: daily missions, daily challenges, dailies, quest board, daily tasks, objectives.
 */
export function DailyQuests(props: DailyQuestsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.quests.name"));
  const claimable = () => props.quests.some((q) => q.state === "done");
  return (
    <Panel
      class={`@container/daily-quests-body @Layout.content w-full max-w-pane-lg max-h-full ${props.class ?? ""}`}
      variant="flush"
      icon="quest"
      title={title()}
      busy={props.loading}
      footer={props.refresh || claimable() ? () => (
        <>
          <Show when={props.refresh}>
            <View class="flex-row items-center gap-xs min-w-0" role="timer" label={props.refresh}>
              <Icon class={`size-icon @Layout.content ${packClass("DailyQuests", "refresh-icon")}`} name="hourglass" />
              <Text class={`truncate ${packClass("DailyQuests", "refresh")}`}>{props.refresh}</Text>
            </View>
          </Show>
          <View class="@Layout.fill" />
          <Show when={claimable()}>
            <HintBar hints={[{ action: "confirm", label: t("general.quests.claim") }]} />
          </Show>
        </>
      ) : undefined}
    >
      <Show when={!props.loading} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center" role="status"><Spinner size="lg" name={t("general.quests.loading")} /></View>}>
        <Show when={props.quests.length} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center"><Text class={packClass("DailyQuests", "empty")}>{t("general.quests.empty")}</Text></View>}>
          <Scroll class="@Layout.viewport mask-scroll-y" contentClass={`px-3 py-3 gap-0 ${packClass("List", "cascade")}`} label={title()}>
            <For each={props.quests} key={(q) => q.id}>
              {(q, i) => {
                const done = () => q().state === "done";
                const claimed = () => q().state === "claimed";
                const progress = () => Math.min(Math.max(q().progress, 0), 1);
                return (
                  <View class={`w-full ${packClass("List", "item")}`}>
                    <Show when={i() > 0}>
                      <View class={`mx-3 ${packClass("DailyQuests", "rule")}`} />
                    </Show>
                    <View
                      class={`group/row flex-row items-center w-full gap-md px-3 py-3 @max-reflow/daily-quests-body:flex-wrap ${packClass("DailyQuests", "row")}`}
                      role="group"
                      label={q().name}
                      data-done={done()}
                      data-claimed={claimed()}
                    >
                      <GameTile class="@max-reflow/daily-quests-body:hidden" size="sm" icon={claimed() ? "check" : q().icon} name={q().name} />
                      <View class="@Layout.fill min-w-0 gap-2">
                        <Text class={`text-start ${packClass("DailyQuests", "name")}`}>{q().name}</Text>
                        <View class="flex-row items-center w-full gap-md">
                          <Progress class="@Layout.fill" size="md" value={progress() * 100} label={q().name} />
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("DailyQuests", "progress-text")} ${packClass("Count", "roll")}`}>{q().progressText}</Text>
                        </View>
                      </View>
                      <View class="@Layout.content flex-row items-center gap-md">
                        <View class="relative" label={t("general.quests.reward", { reward: q().reward })}>
                          <GameTile size="sm" icon={q().rewardIcon} rarity={done() ? "legendary" : "common"} name={q().reward} selected={done()} disabled={claimed()}>
                            <Text class={`absolute bottom-xxs end-xs ${packClass("DailyQuests", "reward-amount")}`}>{q().reward}</Text>
                          </GameTile>
                          <Show when={claimed()}>
                            <View class={`absolute -top-xs -start-xs size-sm items-center justify-center pointer-events-none`} label={t("general.quests.claimed")} cue="stamp" cueKey={`${q().id}-claimed`}>
                              <View class={`size-icon-xs ${packClass("DailyQuests", "claimed")}`} />
                            </View>
                          </Show>
                        </View>
                        <Show when={done()}>
                          <Button variant="primary" size="md" class={packClass("DailyQuests", "claim")} label={`${t("general.quests.claim")}: ${q().name}`} onPress={(e) => props.onClaim?.(e, q().id)}>
                            <Text>{t("general.quests.claim")}</Text>
                          </Button>
                        </Show>
                      </View>
                    </View>
                  </View>
                );
              }}
            </For>
          </Scroll>
        </Show>
      </Show>
    </Panel>
  );
}

export const fixtures: Record<string, Partial<DailyQuestsProps>> = {
  default: { title: "", refresh: "Resets in 4h 12m", quests: [{ id: "win", name: "Win 3 matches", icon: "trophy", progress: 0.67, progressText: "2 / 3", reward: "50", rewardIcon: "gem", state: "active" }, { id: "gather", name: "Gather 20 herbs", icon: "regen", progress: 1, progressText: "20 / 20", reward: "500", rewardIcon: "coins", state: "done" }, { id: "boss", name: "Defeat the Ember Wyrm", icon: "skull", progress: 0.2, progressText: "1 / 5", reward: "×1", rewardIcon: "chest", state: "active" }, { id: "login", name: "Log in", icon: "calendar", progress: 1, progressText: "1 / 1", reward: "100", rewardIcon: "coin", state: "claimed" }], loading: false },
  empty: { title: "", refresh: "Resets in 23h 59m", quests: [], loading: false },
  loading: { title: "", refresh: "", quests: [], loading: true },
  overflow: { title: "Daily Challenges of the Adventurers Guild", refresh: "Resets in 0h 01m, hurry before the next rotation", quests: [{ id: "q1", name: "Defeat twenty-five elite guardians in the Sunken Cathedral without healing", icon: "sword", progress: 0.2, progressText: "5 / 25", reward: "1,000,000", rewardIcon: "coins", state: "active" }, { id: "q3", name: "Fish", icon: "target", progress: 1, progressText: "10 / 10", reward: "20", rewardIcon: "gem", state: "done" }, { id: "q5", name: "Trade", icon: "trade", progress: 1, progressText: "3 / 3", reward: "30", rewardIcon: "gem", state: "claimed" }], loading: false },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Claim" } as const;
