import { For, Icon, Scroll, Show, Text, createMemo, createSignal, formatNumber, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import "./general.en.strings.ts";

export interface AchievementsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The screen's heading; empty takes the group's (Achievements). */
  title: string;
  /** The overall count as the game words it (34 / 120), at the band's end; empty hides it with the foot band's meter. */
  summary: string;
  /** The overall share unlocked, a 0..1 fraction (clamped), for the foot band's meter (shown only with summary). */
  done: number;
  /**
   * The achievements in the game's order: { id, name, about, icon, state, progress, progressText, date, hidden, rarity, tier, claimable, claimed }.
   * state locked, progress or unlocked (it also sorts it under the strip's tabs); progress 0 to 1 fills its meter; rarity the share of players who hold it as the game words it (1.2%);
   * tier common, rare, epic or legendary, named in its ink beside the name (any other word is common); hidden keeps a locked one secret.
   * about says what earns it; progressText (64 / 100) shows while in progress; date the unlock date as the game words it (empty says Unlocked);
   * claimable and not claimed shows Claim; claimed wears a gilt mark. Empty says No achievements yet.
   */
  achievements: ReadonlyArray<{ id: string; name: string; about: string; icon: string; state: string; progress: number; progressText: string; date: string; hidden: boolean; rarity: string; tier: string; claimable: boolean; claimed: boolean }>;
  /** Fires when the player presses Claim on an achievement that is claimable and not yet claimed; key is the achievement's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
}

function tierLabel(tier: string): string {
  if (tier === "legendary") return t("general.achievements.tierLegendary");
  if (tier === "epic") return t("general.achievements.tierEpic");
  if (tier === "rare") return t("general.achievements.tierRare");
  return t("general.achievements.tierCommon");
}

const TIERS = new Set(["common", "rare", "epic", "legendary"]);

const FILTERS = ["all", "unlocked", "progress", "locked"] as const;

function filterLabel(filter: string): string {
  if (filter === "unlocked") return t("general.achievements.unlocked");
  if (filter === "progress") return t("general.achievements.progress");
  if (filter === "locked") return t("general.achievements.locked");
  return t("general.achievements.all");
}

/**
 * The player's achievements: each one's name, what earns it, its progress or
 * unlock date, its tier and how rare it is among players, with rewards to claim.
 * A window whose band carries the overall count at its end and whose strip
 * sorts them (All, Unlocked, In progress, Locked, each with its count);
 * then ruled rows entering one after another: an emblem slot (rimmed gilt
 * once earned, sunk while locked, a lock when hidden), the name with its
 * tier in the tier's ink, what earns it, and at the end a framed meter with
 * the count while in progress, or the unlock date, and the share of players
 * who hold it. A claimable one carries a gold Claim; a claimed one a gilt
 * mark. The foot band carries the overall meter.
 *
 * Also known as: trophies, trophy room, badges, accomplishments, feats, medals.
 */
export function Achievements(props: AchievementsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.achievements.name"));
  const filter = createSignal<string>("all");
  const stateOf = (a: AchievementsProps["achievements"][number]) => (a.state === "unlocked" || a.state === "progress" ? a.state : "locked");
  const shown = createMemo(() => (filter() === "all" ? props.achievements : props.achievements.filter((a) => stateOf(a) === filter())));
  const count = (f: string) => (f === "all" ? props.achievements.length : props.achievements.filter((a) => stateOf(a) === f).length);
  const done = () => Math.min(Math.max(props.done, 0), 1);
  return (
    <Panel
      class={`@container/achievements-body @Layout.content w-full max-h-full ${props.class ?? ""}`}
      variant="flush"
      icon="trophy"
      title={title()}
      headerActions={props.summary ? () => (
        <View class="flex-row items-center gap-sm" label={title()}>
          <Icon class={`size-icon-xl ${packClass("Achievements", "summary-icon")}`} name="trophy" />
          <Text class={`whitespace-nowrap ${packClass("Achievements", "summary")} ${packClass("Count", "roll")}`} cue="beat" cueKey={props.summary}>{props.summary}</Text>
        </View>
      ) : undefined}
      strip={props.achievements.length ? () => (
        <Tabs scrollable label={title()} value={filter()} onValueChange={(v) => filter.set(v)}>
          <For each={FILTERS}>
            {(f) => (
              <Tab value={f()} badge={formatNumber(count(f()))}>
                <Text>{filterLabel(f())}</Text>
              </Tab>
            )}
          </For>
        </Tabs>
      ) : undefined}
      footer={props.summary ? () => (
        <>
          <Progress class="w-pane-xs max-w-1/2" value={done() * 100} label={title()} />
          <Text class={`whitespace-nowrap ${packClass("Achievements", "foot-figure")}`}>{props.summary}</Text>
        </>
      ) : undefined}
    >
      <Show
        when={props.achievements.length}
        fallback={<View class="@Layout.fill min-h-5xl justify-center items-center w-full"><Text class={packClass("Achievements", "empty")}>{t("general.achievements.empty")}</Text></View>}
      >
        <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass={`w-full px-3 py-3 gap-0 ${packClass("List", "cascade")}`}>
          <View class="w-full gap-0" role="list" label={title()}>
            <For each={shown()} key={(a) => a.id}>
              {(a, i) => {
                const secret = () => a().hidden && a().state !== "unlocked";
                const tier = () => (TIERS.has(a().tier) ? a().tier : "common");
                const ready = () => a().claimable && !a().claimed;
                const progress = () => Math.min(Math.max(a().progress, 0), 1);
                return (
                  <View class={`w-full ${packClass("List", "item")}`}>
                    <Show when={i() > 0}>
                      <View class={`mx-3 ${packClass("Achievements", "rule")}`} />
                    </Show>
                    <View
                      class={`group/row flex-row flex-wrap items-center gap-x-md gap-y-sm px-3 py-3 ${packClass("Achievements", "card")}`}
                      role="listitem"
                      label={secret() ? t("general.achievements.hidden") : a().name}
                      data-tier={tier()}
                      data-locked={stateOf(a()) === "locked"}
                      data-ready={ready()}
                      data-claimed={a().claimed}
                    >
                      <View class="relative @Layout.content">
                        <View class={`size-slot items-center justify-center ${packClass("Achievements", "medal", stateOf(a()))}`}>
                          <Icon class="size-icon-art" name={secret() ? "lock" : a().icon} />
                        </View>
                        <Show when={a().claimed}>
                          <View class="absolute -top-xs -start-xs size-sm items-center justify-center pointer-events-none" label={t("general.achievements.claimed")}>
                            <View class={`size-icon-xs ${packClass("Achievements", "claimed")}`} />
                          </View>
                        </Show>
                      </View>
                      <View class="@Layout.fill min-w-pane-xs gap-1">
                        <View class="flex-row flex-wrap items-baseline gap-x-sm gap-y-0">
                          <Text class={`min-w-0 ${packClass("Achievements", "name")}`}>{secret() ? t("general.achievements.hidden") : a().name}</Text>
                          <Text class={`whitespace-nowrap ${packClass("Achievements", "tier", tier())}`}>{tierLabel(tier())}</Text>
                        </View>
                        <Text class={`max-w-full ${packClass("Achievements", "description")}`}>{secret() ? t("general.achievements.hiddenAbout") : a().about}</Text>
                      </View>
                      <View class="@Layout.content w-pane-xs max-w-full @max-reflow/achievements-body:w-full gap-1.5">
                        <Show
                          when={a().state === "progress"}
                          fallback={
                            <Text class={`${packClass("Achievements", "status")} ${packClass("Achievements", "status", a().state === "unlocked" ? "unlocked" : undefined)}`}>
                              {a().state === "unlocked"
                                ? a().date ? t("general.achievements.unlockedOn", { date: a().date }) : t("general.achievements.unlocked")
                                : t("general.achievements.locked")}
                            </Text>
                          }
                        >
                          <View class="flex-row items-center gap-sm">
                            <Progress class="@Layout.fill" value={progress() * 100} label={t("general.achievements.progress")} />
                            <Text class={`whitespace-nowrap ${packClass("Achievements", "progress-text")}`}>{a().progressText}</Text>
                          </View>
                        </Show>
                        <Show when={a().rarity}>
                          <Text class={`whitespace-nowrap ${packClass("Achievements", "rarity")}`} label={t("general.achievements.rarity", { percent: a().rarity })}>
                            {t("general.achievements.rarity", { percent: a().rarity })}
                          </Text>
                        </Show>
                      </View>
                      <Show when={ready()}>
                        <Button variant="primary" size="sm" class={packClass("Achievements", "claim")} label={t("general.achievements.claim")} onPress={(e) => props.onClaim?.(e, a().id)}>
                          <Text>{t("general.achievements.claim")}</Text>
                        </Button>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </View>
        </Scroll>
      </Show>
    </Panel>
  );
}

const list: AchievementsProps["achievements"] = [
  { id: "first", name: "First Steps", about: "Finish the tutorial.", icon: "flag", state: "unlocked", progress: 1, progressText: "", date: "12 Nov 2026", hidden: false, rarity: "92.1%", tier: "common", claimable: true, claimed: false },
  { id: "hunter", name: "Monster Hunter", about: "Defeat 100 monsters.", icon: "sword", state: "progress", progress: 0.64, progressText: "64 / 100", date: "", hidden: false, rarity: "18.4%", tier: "rare", claimable: false, claimed: false },
  { id: "rich", name: "Tycoon", about: "Hold a million gold at once.", icon: "coins", state: "progress", progress: 0.31, progressText: "312K / 1M", date: "", hidden: false, rarity: "1.2%", tier: "legendary", claimable: false, claimed: false },
  { id: "secret", name: "The Truth", about: "Find what lies beneath.", icon: "skull", state: "locked", progress: 0, progressText: "", date: "", hidden: true, rarity: "0.4%", tier: "epic", claimable: false, claimed: false },
  { id: "pet", name: "Best Friends", about: "Pet the dog.", icon: "heart", state: "unlocked", progress: 1, progressText: "", date: "3 Nov 2026", hidden: false, rarity: "71.0%", tier: "common", claimable: false, claimed: true },
  { id: "dragon", name: "Dragonslayer", about: "Defeat the Ember Wyrm on Heroic.", icon: "trophy", state: "unlocked", progress: 1, progressText: "", date: "28 Oct 2026", hidden: false, rarity: "3.7%", tier: "epic", claimable: true, claimed: false },
  { id: "chef", name: "Camp Cook", about: "Cook 50 meals.", icon: "flame", state: "locked", progress: 0, progressText: "", date: "", hidden: false, rarity: "12%", tier: "rare", claimable: false, claimed: false },
  { id: "bard", name: "Bard", about: "Play every song.", icon: "music", state: "unlocked", progress: 1, progressText: "", date: "2 Feb 2026", hidden: false, rarity: "3%", tier: "legendary", claimable: false, claimed: true },
];

export const fixtures: Record<string, Partial<AchievementsProps>> = {
  default: { title: "", summary: "34 / 120", done: 0.28, achievements: list },
  empty: { title: "", summary: "", done: 0, achievements: [] },
  overflow: { title: "Feats and Accomplishments of the Realm", summary: "1,204 / 9,999", done: 0.12, achievements: [{ id: "a1", name: "An Achievement With an Exceptionally Long Name That Wraps Across Lines", about: "A description that goes on for a good while so it has to wrap onto a second and maybe a third line in narrow layouts.", icon: "trophy", state: "progress", progress: 0.33, progressText: "3,333 / 10,000", date: "", hidden: false, rarity: "0.01%", tier: "legendary", claimable: false, claimed: false }, ...list.slice(0, 3)] },
};
