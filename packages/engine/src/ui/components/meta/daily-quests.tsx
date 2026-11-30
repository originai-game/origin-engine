import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { ProgressBar } from "../hud/progress-bar";
import { Spinner } from "../base/spinner";
import "./general.en.strings.ts";

export interface DailyQuestsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The list's heading; empty takes the group's (Daily quests). */
  title: string;
  /** When the quests refresh, as the game words it (Resets in 4h 12m); empty hides it. The game counts it down. */
  refresh: string;
  /** Today's quests in the game's order: keyed rows of { id, name, icon, progress, progressText, reward, rewardIcon, state }: progress 0 to 1 and progressText (3 / 5); reward the prize in words (50) with its icon; state active, done (its reward waiting) or claimed. */
  quests: ReadonlyArray<{ id: string; name: string; icon: string; progress: number; progressText: string; reward: string; rewardIcon: string; state: string }>;
  /** Today's quests are on their way: a spinner stands in. */
  loading?: boolean;
  /** The claim event, with the row's key where it comes from a row. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

/**
 * Today's quests: a band with the title and when they refresh (the game
 * counts it down), then one entry per quest: its icon in an octagon socket,
 * its name over a leaning bar with the count beside it, and its prize in a
 * dark box at the end. A done quest is lit gold, its prize box glows and
 * a gold Claim stands beside it; a claimed one dims behind a Claimed stamp.
 * On a narrow list the socket goes and the prize and Claim take a line of
 * their own. The game owns progress, rewards and the clock; the list
 * reports claim (a quest's key).
 */
export function DailyQuests(props: DailyQuestsProps) {
  return (
    <View class={`@container/daily-quests-body @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== '' ? props.title : t("general.quests.name")} busy={props.loading}>
      <View class={`flex-row flex-wrap items-center min-h-control border-b border-border-muted w-full py-1 px-4 gap-3`}>
        <Text class={`@Layout.viewport font-display text-base font-bold leading-tight text-fg`}>
          {props.title !== '' ? props.title : t("general.quests.name")}
        </Text>
        <Show when={props.refresh}>
          <View class={`flex-row items-center tracking-xs text-fg-muted max-w-full bg-glass rounded-card py-0.5 px-2 gap-1 `} role="timer" label={props.refresh}>
            <Icon class="size-icon-sm" name="clock" />
            <Text class="text-end text-fg ">{props.refresh}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.loading} fallback={
          <Show when={props.quests.length} fallback={
              <View class="@Layout.fill justify-center items-center w-full gap-2" role="status">
                <Icon class="size-icon-art" name="flag" />
                <Text class="">{t("general.quests.empty")}</Text>
              </View>
          }>
            <Scroll class="" contentClass="gap-2">
              <View class={`w-full pt-0 pb-1 px-0 gap-1 ${packClass("List", "cascade")}`} label={props.title !== '' ? props.title : t("general.quests.name")}>
                <For each={props.quests}>
                  {(q) => (
                  <View class={`group/row flex-row items-center rounded-card bg-layer-2 text-fg transition duration-control w-full pe-3 ps-2 py-2 gap-3 @max-reflow/daily-quests-body:gap-y-1 @max-reflow/daily-quests-body:flex-wrap @max-reflow/daily-quests-body:p-2 hover:bg-layer-3 data-state-done:bg-layer-1 data-selected:text-fg disabled:text-fg-subtle data-done:text-fg-subtle data-down:opacity-dim ${packClass("List", "item")}`} label={q().name} data-state-claimed={(q().state) === 'claimed'} data-state-done={(q().state) === 'done'}>
                    <View class={`group/well relative rounded-card bg-well shadow-sunk gap-2 size-16 @max-reflow/daily-quests-body:hidden group-data-state-claimed/row:opacity-muted`} data-state-claimed={(q().state) === 'claimed'} data-state-done={(q().state) === 'done'}>
                      <View class="absolute inset-0 pointer-events-none rounded-card inset-ring-regular inset-ring-rim group-data-state-done/well:inset-ring-gold group-data-state-claimed/well:inset-ring-sheen" />
                      <View class="absolute justify-center items-center text-fg inset-0 gap-2 group-data-state-done/well:text-gold">
                        <Icon class="size-icon-lg" name={q().state === 'claimed' ? 'check' : q().icon} />
                      </View>
                    </View>
                    <View class="@Layout.fill gap-1">
                      <Text class={`text-fg text-start font-semibold text-lg group-data-state-claimed/row:text-fg-subtle`}>
                        {q().name}
                      </Text>
                      <View class="group/progress flex-row items-center w-full gap-1" data-state-claimed={(q().state) === 'claimed'} data-state-done={(q().state) === 'done'}>
                        <ProgressBar class="bg-layer-3 group-data-state-claimed/row:opacity-muted" value={q().progress} valueText={q().progressText} tone={q().state === 'claimed' ? 'success' : ''} />
                        <Text class="@Layout.content whitespace-nowrap font-bold tabular-nums text-fg group-data-state-done/progress:text-gold group-data-state-claimed/row:text-fg-subtle">
                          {q().progressText}
                        </Text>
                      </View>
                    </View>
                    <View class="flex-row items-center max-w-9/20 gap-1 @max-reflow/daily-quests-body:max-w-full @max-reflow/daily-quests-body:w-full @max-reflow/daily-quests-body:justify-between">
                      <View class={`text-fg @Layout.content max-w-full min-h-control items-center justify-center bg-layer-3 rounded-card py-0.5 px-2 gap-0 @max-reflow/daily-quests-body:flex-row @max-reflow/daily-quests-body:gap-x-1 @max-reflow/daily-quests-body:@Layout.pane @max-reflow/daily-quests-body:py-0.5 @max-reflow/daily-quests-body:px-3 data-state-done:text-gold data-state-done:bg-transparent group-data-state-claimed/row:text-fg-subtle`} label={t("general.quests.reward", { reward: q().reward })} data-state-claimed={(q().state) === 'claimed'} data-state-done={(q().state) === 'done'}>
                        <Icon class="size-icon-lg" name={q().rewardIcon} />
                        <Text class="text-center text-xl font-bold tabular-nums">{q().reward}</Text>
                      </View>
                      <Show when={q().state === 'done'}>
                        <Button variant="primary" class={`min-h-control animate-pop`} onPress={(e) => props.onClaim?.(e, q().id)}>
                          <Text>{t("general.quests.claim")}</Text>
                        </Button>
                      </Show>
                      <Show when={q().state === 'claimed'}>
                        <View class={`flex-row items-center font-bold tracking-label uppercase text-success gap-0.5 animate-stamp`}>
                          <Icon class="size-icon-sm" name="check" />
                          <Text class="whitespace-nowrap ">{t("general.quests.claimed")}</Text>
                        </View>
                      </Show>
                    </View>
                  </View>
                  )}
                </For>
              </View>
            </Scroll>
          </Show>
      }>
        <View class="@Layout.fill justify-center items-center w-full gap-2" role="status">
          <Spinner name={t("general.quests.loading")} />
          <Text class="">{t("general.quests.loading")}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<DailyQuestsProps>> = {
  default: {"title":"","refresh":"Resets in 4h 12m","quests":[{"id":"win","name":"Win 3 matches","icon":"trophy","progress":0.67,"progressText":"2 / 3","reward":"50","rewardIcon":"gem","state":"active"},{"id":"gather","name":"Gather 20 herbs","icon":"leaf","progress":1,"progressText":"20 / 20","reward":"500","rewardIcon":"coin","state":"done"},{"id":"login","name":"Log in","icon":"check","progress":1,"progressText":"1 / 1","reward":"100","rewardIcon":"coin","state":"claimed"}],"loading":false},
  empty: {"title":"","refresh":"Resets in 23h 59m","quests":[],"loading":false},
  loading: {"title":"","refresh":"","quests":[],"loading":true},
  overflow: {"title":"Daily Challenges of the Adventurers Guild","refresh":"Resets in 0h 01m, hurry before the next rotation","quests":[{"id":"q1","name":"Defeat twenty-five elite guardians in the Sunken Cathedral without healing","icon":"sword","progress":0.2,"progressText":"5 / 25","reward":"1,000,000 gold and a chest","rewardIcon":"coin","state":"active"},{"id":"q2","name":"Craft","icon":"gear","progress":0,"progressText":"0 / 1","reward":"5","rewardIcon":"gem","state":"active"},{"id":"q3","name":"Fish","icon":"drop","progress":1,"progressText":"10 / 10","reward":"20","rewardIcon":"gem","state":"done"},{"id":"q4","name":"Explore","icon":"map","progress":0.5,"progressText":"1 / 2","reward":"200","rewardIcon":"coin","state":"active"},{"id":"q5","name":"Trade","icon":"bag","progress":1,"progressText":"3 / 3","reward":"30","rewardIcon":"gem","state":"claimed"}],"loading":false},
};
