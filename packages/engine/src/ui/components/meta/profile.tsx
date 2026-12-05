import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Avatar } from "../base/avatar";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./profile.en.strings.ts";

export interface ProfileProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Player display name; empty uses Player. */
  name: string;
  /** Stable player handle or discriminator, as the game words it; empty hides it. */
  handle: string;
  /** Loaded portrait texture (og.load.texture); zero uses the base Avatar fallback icon. */
  portrait: Texture | 0;
  /** Level on the portrait's hex badge; zero hides it. */
  level: number;
  /** Presence: online, away, busy or offline (any other word reads offline), a light on the portrait's rim; empty hides it. */
  status: string;
  /** The frame the game awarded round the portrait (gold, epic, legendary, mythic); empty or omitted is plain. */
  frame?: string;
  /** Game-formatted rank or title (Gold II); empty hides the rank emblem. */
  rank: string;
  /** The rank emblem's icon (rank, medal, crown, trophy); empty or omitted uses rank. */
  rankIcon?: string;
  /** A line under the rank (Season 4 · Top 8%); empty or omitted hides it. */
  rankDetail?: string;
  /** Player biography or activity; wraps, empty hides it. */
  bio: string;
  /** Keyed { id, label, value, detail, icon } readouts. The game formats every value and decides the order; value large, popping as it changes; detail a line under it (empty hides it); icon an atlas icon beside the label (empty none). Empty says No stats yet. */
  stats: ReadonlyArray<{ id: string; label: string; value: string; detail: string; icon?: string }>;
  /** Keyed { id, label, disabled, reason, pending, primary } actions (friend, invite, report). primary marks the one gold action; pending disables it and reads Sending; disabled disables it; reason the game's words under it, and its description (empty none). Empty hides the actions. The game owns permissions and effects. */
  actions: ReadonlyArray<{ id: string; label: string; disabled: boolean; reason: string; pending: boolean; primary?: boolean }>;
  /** Hide statistics and show Stats are private; no private values are mounted. Default false. */
  privateStats?: boolean;
  /** Loading profile data; hides stale identity, statistics and actions behind the loader. Default false. */
  loading?: boolean;
  /** Error message; hides stale data and offers retry. Empty means no error. */
  error: string;
  /** No profile found: says so and hides stale identity, statistics and actions. Default false. */
  empty?: boolean;
  /** Fires when the player presses an action that is neither disabled nor pending; key is the action's id. */
  onAction?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * A player's profile: their name, portrait, level, presence, rank, bio and
 * stats, with the game's actions on them (add friend, invite, report).
 * A player card: a banner, which takes the room the stats leave, with the hero portrait in its awarded frame (the
 * level on a hex badge, a status light), the name huge in the display face
 * over the handle and bio, and the rank emblem on an octagon with its
 * title; under it the stats as tiles with big figures that pop when the
 * game changes them, and the actions as plates (one gold). Private stats,
 * loading, an error and no profile each have their state.
 *
 * Also known as: player card, user card, account page, player stats, career stats, player info.
 */
export function Profile(props: ProfileProps) {
  return (
    <View class={`@container/profile-body @Layout.fill w-full gap-md ${packClass("Profile", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={t("profile.title")} busy={props.loading}>
      <Show when={!props.loading} fallback={
        <View class="@Layout.fill items-center justify-center gap-md" role="status">
          <Spinner size="lg" name={t("profile.loading")} />
          <Text class={packClass("Profile", "loading")}>{t("profile.loading")}</Text>
        </View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error} retryLabel={t("profile.retry")} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={!props.empty} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState icon="account" title={t("profile.empty")} /></View>}>
            <Scroll class="@Layout.fill mask-scroll-y" contentClass="gap-lg p-xs min-h-full">
              <View class={`relative @Layout.fill w-full min-h-6xl flex-row items-center gap-xl px-3xl py-xl overflow-hidden @max-reflow/profile-body:flex-col @max-reflow/profile-body:text-center ${packClass("Profile", "banner")}`}>
                <View class={`absolute inset-0 pointer-events-none ${packClass("Profile", "banner-light")}`} />
                <Avatar size="lg" showName={false} name={props.name || t("profile.player")} portrait={props.portrait} level={props.level} status={props.status} frame={props.frame ?? ""} />
                <View class="relative @Layout.fill min-w-0 gap-xs @max-reflow/profile-body:items-center">
                  <Text class={`max-w-full ${packClass("Profile", "name")}`}>{props.name || t("profile.player")}</Text>
                  <Show when={props.handle}>
                    <Text class={packClass("Profile", "handle")}>{props.handle}</Text>
                  </Show>
                  <Show when={props.bio}>
                    <Text class={`max-w-pane-md ${packClass("Profile", "bio")}`}>{props.bio}</Text>
                  </Show>
                </View>
                <Show when={props.rank}>
                  <View class="relative @Layout.content items-center gap-xs w-action" label={props.rank}>
                    <View class={`size-4xl items-center justify-center ${packClass("Profile", "rank-emblem")}`}>
                      <Icon class="size-xxl" name={props.rankIcon || "rank"} />
                    </View>
                    <Text class={`text-center ${packClass("Profile", "rank")}`}>{props.rank}</Text>
                    <Show when={props.rankDetail}>
                      <Text class={`text-center ${packClass("Profile", "rank-detail")}`}>{props.rankDetail}</Text>
                    </Show>
                  </View>
                </Show>
              </View>

              <Show when={!props.privateStats} fallback={<EmptyState icon="lock" title={t("profile.private")} />}>
                <Show when={props.stats.length} fallback={<EmptyState icon="star" title={t("profile.noStats")} />}>
                  <View class={`@Layout.grid grid-cols-4 @max-lg/profile-body:grid-cols-3 @max-md/profile-body:grid-cols-2 w-full gap-md ${packClass("List", "cascade")}`} role="list" label={t("profile.stats")}>
                    <For each={props.stats} key={(s) => s.id}>
                      {(s) => (
                        <View class={`items-start gap-xs p-lg ${packClass("Profile", "stat")} ${packClass("List", "item")}`} role="listitem" label={`${s().label}: ${s().value}`}>
                          <View class="flex-row items-center gap-xs w-full">
                            <Show when={s().icon}><Icon class={`size-icon-lg ${packClass("Profile", "stat-icon")}`} name={s().icon ?? ""} /></Show>
                            <Text class={`truncate ${packClass("Profile", "stat-label")}`}>{s().label}</Text>
                          </View>
                          <Text class={`max-w-full ${packClass("Profile", "stat-value")} ${packClass("Count", "roll")}`} cue="pop" cueKey={s().value}>{s().value}</Text>
                          <Show when={s().detail}>
                            <Text class={packClass("Profile", "stat-detail")}>{s().detail}</Text>
                          </Show>
                        </View>
                      )}
                    </For>
                  </View>
                </Show>
              </Show>
            </Scroll>
            <Show when={props.actions.length}>
              <View class="flex-row flex-wrap items-start justify-end w-full gap-md" role="toolbar" label={t("profile.title")}>
                <For each={props.actions} key={(a) => a.id}>
                  {(a) => (
                    <View class="items-center gap-xxs max-w-full">
                      <Button size="lg" variant={a().primary ? "primary" : "neutral"} class="min-w-action max-w-full" disabled={a().disabled || a().pending} busy={a().pending} description={a().reason || undefined} onPress={(e) => props.onAction?.(e, a().id)}>
                        <Text class="whitespace-normal">{a().pending ? t("profile.sending") : a().label}</Text>
                      </Button>
                      <Show when={a().reason}>
                        <Text class={`text-center max-w-action ${packClass("Profile", "action-reason")}`}>{a().reason}</Text>
                      </Show>
                    </View>
                  )}
                </For>
              </View>
            </Show>
          </Show>
        </Show>
      </Show>
    </View>
  );
}

const stats: ProfileProps["stats"] = [
  { id: "wins", label: "Wins", value: "1,284", detail: "This season", icon: "trophy" },
  { id: "rate", label: "Win rate", value: "62%", detail: "Ranked", icon: "target" },
  { id: "kda", label: "KDA", value: "4.7", detail: "Last 20 matches", icon: "sword" },
  { id: "best", label: "Best streak", value: "19", detail: "Consecutive wins", icon: "flame" },
];

export const fixtures: Record<string, Partial<ProfileProps>> = {
  default: { name: "Brenna Vale", handle: "@brenna#2041", portrait: 0, level: 87, status: "online", frame: "legendary", rank: "Gold II", rankIcon: "rank", rankDetail: "Season 4 · Top 8%", bio: "Support main. Here for the team.", stats, actions: [{ id: "invite", label: "Invite to party", disabled: false, reason: "", pending: false, primary: true }, { id: "friend", label: "Add friend", disabled: false, reason: "", pending: false }, { id: "report", label: "Report", disabled: false, reason: "", pending: false }], privateStats: false, loading: false, error: "", empty: false },
  private: { name: "Sela", handle: "@sela", level: 23, status: "offline", rank: "", bio: "", stats: [], actions: [{ id: "friend", label: "Add friend", disabled: false, reason: "", pending: false, primary: true }], privateStats: true, error: "" },
  pending: { name: "Idris", handle: "@idris", level: 8, status: "away", rank: "Bronze I", bio: "", stats: stats.slice(0, 2), actions: [{ id: "friend", label: "Add friend", disabled: false, reason: "", pending: true, primary: true }, { id: "invite", label: "Invite", disabled: true, reason: "Player is in a match", pending: false }], error: "" },
  loading: { loading: true, stats: [], actions: [], error: "" },
  error: { error: "Profile could not be loaded. Check your connection.", stats: [], actions: [] },
  empty: { empty: true, stats: [], actions: [], error: "" },
  overflow: { name: "Maximilian Vandenberghe-Okonkwo", handle: "@the-unforgotten-champion-of-the-eastern-isles", level: 999, status: "busy", frame: "mythic", rank: "Grandmaster", rankIcon: "crown", rankDetail: "Northern Championship Series", bio: "A player biography that takes several lines on a phone and never hides the player actions or pushes statistics beyond the screen width.", stats: [{ id: "damage", label: "Highest accumulated damage in a single championship", value: "123,456,789,012", detail: "All seasons combined", icon: "attack" }, ...stats], actions: [{ id: "friend", label: "Send a companion request", disabled: false, reason: "", pending: false, primary: true }, { id: "invite", label: "Invite to the championship lobby", disabled: true, reason: "This player does not accept invitations from non-friends", pending: false }], error: "" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { action: "Take a profile action by key", retry: "Retry loading the profile" } as const;
