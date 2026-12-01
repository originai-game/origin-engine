import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ProgressBar } from "../hud/progress-bar";
import "./general.en.strings.ts";

export interface AchievementsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The list's heading; empty takes the group's (Achievements). */
  title: string;
  /** The overall count as the game words it (34 / 120); empty hides it with its bar. */
  summary: string;
  /** The overall share unlocked, 0 to 1, for the summary bar. */
  done: number;
  /** The achievements in the game's order. */
  achievements: ReadonlyArray<{ id: string; name: string; about: string; icon: string; state: string; progress: number; progressText: string; date: string; hidden: boolean; rarity: string; tier: string; claimable: boolean; claimed: boolean }>;
  /** The claim event, with the row's key where it comes from a row. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

function tierTone(tier: string): BadgeTone {
  if (tier === "legendary") return "legendary";
  if (tier === "epic") return "epic";
  if (tier === "rare") return "info";
  return "neutral";
}

/**
 * The achievement list: header band, summary progress bar, and pack-slotted
 * achievement rows with tiered medals, scroll-fade mask, and claim actions.
 */
export function Achievements(props: AchievementsProps) {
  return (
    <View
      class={`@container/achievements-body @Layout.pane w-full max-h-full gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : t("general.achievements.name")}
    >
      <View class="flex-row flex-wrap items-center min-h-control border-b border-border-muted w-full py-1 px-4 gap-3">
        <Text class="@Layout.fill font-display text-base font-bold leading-tight text-fg">
          {props.title !== "" ? props.title : t("general.achievements.name")}
        </Text>
      </View>
      <Show when={props.summary}>
        <View class="flex-row items-center w-full pt-2 pb-1 px-4 gap-3 @max-reflow/achievements-body:py-1 @max-reflow/achievements-body:px-3">
          <Text class="text-display-lg font-bold tabular-nums text-fg whitespace-nowrap leading-flat @max-reflow/achievements-body:text-display-sm">
            {props.summary}
          </Text>
          <ProgressBar value={props.done} valueText={props.summary} />
        </View>
      </Show>
      <Show
        when={props.achievements.length}
        fallback={
          <View class="justify-center items-center w-full py-6" role="status">
            <EmptyState icon="trophy" title={t("general.achievements.empty")} />
          </View>
        }
      >
        <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-2">
          <View class={`w-full pt-0 pb-1 px-0 gap-1.5 ${packClass("List", "cascade")}`} label={props.title !== "" ? props.title : t("general.achievements.name")}>
            <For each={props.achievements}>
              {(a) => {
                const secret = () => a().hidden && a().state !== "unlocked";
                return (
                  <View
                    class={`group/row flex-row items-center text-fg transition duration-control w-full pe-3 ps-2 py-2 gap-3 @max-reflow/achievements-body:items-start @max-reflow/achievements-body:gap-y-1.5 @max-reflow/achievements-body:flex-wrap @max-reflow/achievements-body:p-2 hover:bg-surface-hover ${a().claimable && !a().claimed ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`}
                    label={secret() ? t("general.achievements.hidden") : a().name}
                    data-ready={a().claimable && !a().claimed}
                    data-hidden={secret()}
                    data-claimed={a().claimed}
                    data-tier-epic={a().tier === "epic"}
                    data-tier-legendary={a().tier === "legendary"}
                    data-tier-rare={a().tier === "rare"}
                    data-state-locked={a().state === "locked"}
                    data-state-unlocked={a().state === "unlocked"}
                  >
                    <View
                      class={`relative items-center justify-center rounded-card size-xl @max-reflow/achievements-body:size-lg text-fg-muted group-data-claimed/row:opacity-muted ${packClass("Tile", "frame")} ${a().state === "locked" ? "opacity-dim" : packClass("Tile", "rarity", a().tier || "common")}`}
                    >
                      <Icon class="size-icon-lg" name={secret() ? "lock" : a().icon} />
                    </View>
                    <View class="@Layout.fill gap-0.5">
                      <Text class="text-fg text-start font-bold text-base group-data-state-locked/row:text-fg-muted">
                        {secret() ? t("general.achievements.hidden") : a().name}
                      </Text>
                      <Show when={secret() || a().about}>
                        <Text class="text-caption text-fg-muted text-start">
                          {secret() ? t("general.achievements.hiddenAbout") : a().about}
                        </Text>
                      </Show>
                      <View class="flex-row flex-wrap items-center w-full gap-1.5 pt-0.5">
                        <Show
                          when={a().state === "progress"}
                          fallback={
                            <View class="flex-row items-center tracking-xs text-caption text-fg-muted gap-0.5 data-state-unlocked:text-success" data-state-unlocked={a().state === "unlocked"}>
                              <Icon class="size-icon-xs" name={a().state === "unlocked" ? "check" : "lock"} />
                              <Text>
                                {a().state === "unlocked"
                                  ? a().date
                                    ? t("general.achievements.unlockedOn", { date: a().date })
                                    : t("general.achievements.unlocked")
                                  : t("general.achievements.locked")}
                              </Text>
                            </View>
                          }
                        >
                          <View class="w-6xl max-w-full">
                            <ProgressBar class="bg-layer-3" value={a().progress} valueText={a().progressText} />
                          </View>
                          <Text class="whitespace-nowrap text-caption font-bold tabular-nums text-fg" label={t("general.achievements.progress")}>
                            {a().progressText}
                          </Text>
                        </Show>
                        <Show when={a().tier}>
                          <Badge tone={tierTone(a().tier)} variant="soft">
                            {a().tier === "legendary"
                              ? t("general.achievements.tierLegendary")
                              : a().tier === "epic"
                                ? t("general.achievements.tierEpic")
                                : a().tier === "rare"
                                  ? t("general.achievements.tierRare")
                                  : t("general.achievements.tierCommon")}
                          </Badge>
                        </Show>
                      </View>
                    </View>
                    <Show when={a().rarity}>
                      <View
                        class="group/rarity @Layout.content items-end text-end @max-reflow/achievements-body:flex-row @max-reflow/achievements-body:items-baseline @max-reflow/achievements-body:w-full @max-reflow/achievements-body:gap-x-1 @max-reflow/achievements-body:ps-15"
                        role="group"
                        label={t("general.achievements.rarity", { percent: a().rarity })}
                        data-tier-legendary={a().tier === "legendary"}
                      >
                        <Text class="whitespace-nowrap text-lg font-bold tabular-nums text-fg group-data-tier-legendary/rarity:text-gold">
                          {a().rarity}
                        </Text>
                        <Text class="whitespace-nowrap text-2xs tracking-label uppercase text-fg-subtle">
                          {t("general.achievements.players")}
                        </Text>
                      </View>
                    </Show>
                    <Show
                      when={a().claimed}
                      fallback={
                        <Show when={a().claimable}>
                          <Button variant="primary" size="sm" class="@max-reflow/achievements-body:w-full animate-pop" onPress={(e) => props.onClaim?.(e, a().id)}>
                            <Text>{t("general.achievements.claim")}</Text>
                          </Button>
                        </Show>
                      }
                    >
                      <Badge tone="success" variant="soft" class="@max-reflow/achievements-body:w-full @max-reflow/achievements-body:justify-center animate-stamp">
                        <Icon class="size-icon-xs" name="check" />
                        <Text class="whitespace-nowrap">{t("general.achievements.claimed")}</Text>
                      </Badge>
                    </Show>
                  </View>
                );
              }}
            </For>
          </View>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<AchievementsProps>> = {
  default: {"title":"","summary":"3 / 5","done":0.6,"achievements":[{"id":"first","name":"First Steps","about":"Finish the tutorial.","icon":"flag","state":"unlocked","progress":1,"progressText":"","date":"12 Nov 2026","hidden":false,"rarity":"92.1%","tier":"common","claimable":true,"claimed":false},{"id":"hunter","name":"Monster Hunter","about":"Defeat 100 monsters.","icon":"sword","state":"progress","progress":0.64,"progressText":"64 / 100","date":"","hidden":false,"rarity":"18.4%","tier":"rare","claimable":false,"claimed":false},{"id":"rich","name":"Tycoon","about":"Hold a million gold at once.","icon":"coin","state":"locked","progress":0,"progressText":"","date":"","hidden":false,"rarity":"1.2%","tier":"legendary","claimable":false,"claimed":false},{"id":"secret","name":"The Truth","about":"Find what lies beneath.","icon":"skull","state":"locked","progress":0,"progressText":"","date":"","hidden":true,"rarity":"0.4%","tier":"epic","claimable":false,"claimed":false},{"id":"pet","name":"Best Friends","about":"Pet the dog.","icon":"heart","state":"unlocked","progress":1,"progressText":"","date":"3 Nov 2026","hidden":false,"rarity":"71.0%","tier":"common","claimable":false,"claimed":true}]},
  empty: {"title":"","summary":"","done":0,"achievements":[]},
  overflow: {"title":"Feats and Accomplishments of the Realm","summary":"1,204 / 9,999","done":0.12,"achievements":[{"id":"a1","name":"An Achievement With an Exceptionally Long Name That Wraps Across Lines","about":"A description that goes on for a good while so it has to wrap onto a second and maybe a third line in narrow layouts.","icon":"trophy","state":"progress","progress":0.33,"progressText":"3,333 / 10,000","date":"","hidden":false,"rarity":"0.01%","tier":"legendary","claimable":false,"claimed":false},{"id":"a2","name":"Collector","about":"Collect every gem.","icon":"gem","state":"unlocked","progress":1,"progressText":"","date":"1 Jan 2026","hidden":false,"rarity":"5.5%","tier":"epic","claimable":true,"claimed":false},{"id":"a3","name":"Secret","about":"","icon":"star","state":"progress","progress":0.5,"progressText":"1 / 2","date":"","hidden":true,"rarity":"","tier":"rare","claimable":false,"claimed":false},{"id":"a4","name":"Sprinter","about":"Run 10 km.","icon":"bolt","state":"progress","progress":0.9,"progressText":"9 / 10 km","date":"","hidden":false,"rarity":"44%","tier":"common","claimable":false,"claimed":false},{"id":"a5","name":"Chef","about":"Cook 50 meals.","icon":"apple","state":"locked","progress":0,"progressText":"","date":"","hidden":false,"rarity":"12%","tier":"common","claimable":false,"claimed":false},{"id":"a6","name":"Angler","about":"Catch 30 fish.","icon":"drop","state":"locked","progress":0,"progressText":"","date":"","hidden":false,"rarity":"9%","tier":"rare","claimable":false,"claimed":false},{"id":"a7","name":"Bard","about":"Play every song.","icon":"music","state":"unlocked","progress":1,"progressText":"","date":"2 Feb 2026","hidden":false,"rarity":"3%","tier":"epic","claimable":false,"claimed":true}]},
};
