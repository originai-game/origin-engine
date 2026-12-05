import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import "./general.en.strings.ts";

export interface AchievementsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The screen's heading; empty takes the group's (Achievements). */
  title: string;
  /** The overall count as the game words it (34 / 120); empty hides it with its ring. */
  summary: string;
  /** The overall share unlocked, a 0..1 fraction (clamped), for the summary ring (shown only with summary). */
  done: number;
  /**
   * The achievements in the game's order: { id, name, about, icon, state, progress, progressText, date, hidden, rarity, tier, claimable, claimed }.
   * state locked, progress or unlocked; progress 0 to 1 fills the medal's ring; rarity the share of players who hold it as the game words it (1.2%);
   * tier common, rare, epic or legendary frames the medal (any other word is common); hidden keeps a locked one secret.
   * about says what earns it; progressText (64 / 100) shows while in progress; date the unlock date as the game words it (empty says Unlocked);
   * claimable and not claimed shows Claim; claimed wears a Claimed stamp. Empty says No achievements yet.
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

/**
 * The player's achievements: each one's name, what earns it, its progress or
 * unlock date, its tier and how rare it is among players, with rewards to claim.
 * A trophy room: the overall count large beside a gold ring, then a grid of
 * medal cards entering one after another. Each card is a medal (its icon on
 * an octagon in its tier's frame) inside a progress ring that fills as the
 * game reports progress, the name in the display face, the progress or
 * unlock date, and the share of players who hold it on a tier-coloured
 * plate. A claimable medal glows and carries a gold Claim; a claimed one
 * wears a stamp; a locked one is greyed, a hidden one a lock.
 *
 * Also known as: trophies, trophy room, badges, accomplishments, feats, medals.
 */
export function Achievements(props: AchievementsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.achievements.name"));
  return (
    <View class={`@container/achievements-body @Layout.content w-full max-h-full gap-md ${packClass("Achievements", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={title()}>
      <View class={`flex-row flex-wrap items-center w-full gap-lg pb-sm ${packClass("Achievements", "header")}`}>
        <Text class={`@Layout.fill ${packClass("Achievements", "title")}`}>{title()}</Text>
        <Show when={props.summary}>
          <View class="flex-row items-center gap-md" role="progressbar" label={title()} valueMin={0} valueMax={100} valueNow={props.done * 100} valueText={props.summary}>
            <View class="relative size-xl items-center justify-center">
              <View class={`absolute inset-0 ${packClass("Achievements", "ring-track")}`} />
              <View class={`absolute inset-0 ${packClass("Achievements", "ring", "gold")}`} wipe={Math.min(Math.max(props.done, 0), 1)} />
              <Icon class="size-icon-xxl" name="trophy" />
            </View>
            <Text class={`whitespace-nowrap ${packClass("Achievements", "summary")} ${packClass("Count", "roll")}`} cue="beat" cueKey={props.summary}>{props.summary}</Text>
          </View>
        </Show>
      </View>
      <Show
        when={props.achievements.length}
        fallback={<View class="@Layout.fill min-h-5xl justify-center items-center w-full"><EmptyState icon="trophy" title={t("general.achievements.empty")} /></View>}
      >
        <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass="p-xs pb-lg">
          <View class={`@Layout.grid grid-cols-4 @max-lg/achievements-body:grid-cols-3 @max-md/achievements-body:grid-cols-2 @max-xs/achievements-body:grid-cols-1 w-full gap-md ${packClass("List", "cascade")}`} role="list" label={title()}>
            <For each={props.achievements} key={(a) => a.id}>
              {(a) => {
                const secret = () => a().hidden && a().state !== "unlocked";
                const tier = () => (TIERS.has(a().tier) ? a().tier : "common");
                const ready = () => a().claimable && !a().claimed;
                const ring = () => (a().state === "unlocked" ? 1 : a().state === "progress" ? Math.min(Math.max(a().progress, 0), 1) : 0);
                return (
                  <View
                    class={`group/medal relative items-center text-center gap-xs px-md pt-md pb-sm ${packClass("Achievements", "card")} ${packClass("Achievements", "card", ready() ? "ready" : a().state === "locked" ? "locked" : undefined)} ${packClass("List", "item")}`}
                    role="listitem"
                    label={secret() ? t("general.achievements.hidden") : a().name}
                    data-tier={tier()}
                    data-claimed={a().claimed}
                  >
                    <View class="relative size-xl items-center justify-center">
                      <View class={`absolute inset-0 ${packClass("Achievements", "ring-track")}`} />
                      <View class={`absolute inset-0 ${packClass("Achievements", "ring", tier())}`} wipe={ring()} />
                      <View class={`size-4/5 items-center justify-center ${packClass("Achievements", "medal", a().state === "locked" ? "locked" : tier())}`}>
                        <Icon class="size-3/5" name={secret() ? "lock" : a().icon} />
                      </View>
                      <Show when={a().claimed}>
                        <View class={`absolute -bottom-xs start-1/2 -translate-x-1/2 rtl:translate-x-1/2 px-sm py-xxs ${packClass("Achievements", "claimed")}`}>
                          <Text class="whitespace-nowrap">{t("general.achievements.claimed")}</Text>
                        </View>
                      </Show>
                    </View>
                    <View class="w-full items-center gap-xxs">
                      <Text class={`max-w-full line-clamp-2 text-center ${packClass("Achievements", "name")}`}>{secret() ? t("general.achievements.hidden") : a().name}</Text>
                      <Text class={`max-w-full line-clamp-2 text-center ${packClass("Achievements", "description")}`}>{secret() ? t("general.achievements.hiddenAbout") : a().about}</Text>
                    </View>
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
                      <Text class={packClass("Achievements", "progress-text")} label={t("general.achievements.progress")}>{a().progressText}</Text>
                    </Show>
                    <View class="flex-row items-center justify-center flex-wrap gap-xs mt-auto">
                      <View class={`px-sm py-xxs ${packClass("Achievements", "tier", tier())}`}>
                        <Text class="whitespace-nowrap">{tierLabel(tier())}</Text>
                      </View>
                      <Show when={a().rarity}>
                        <Text class={`whitespace-nowrap ${packClass("Achievements", "rarity")}`} label={t("general.achievements.rarity", { percent: a().rarity })}>
                          {t("general.achievements.rarity", { percent: a().rarity })}
                        </Text>
                      </Show>
                    </View>
                    <Show when={ready()}>
                      <Button variant="primary" class={`w-full ${packClass("Achievements", "claim")}`} label={t("general.achievements.claim")} onPress={(e) => props.onClaim?.(e, a().id)}>
                        <Text>{t("general.achievements.claim")}</Text>
                      </Button>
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
