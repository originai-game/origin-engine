import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, formatNumber, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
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
  /** Loaded portrait texture (og.load.texture); zero shows a person icon. */
  portrait: Texture | 0;
  /** Level on a tab at the portrait's foot; zero hides it. */
  level: number;
  /** Presence: online, away, busy or offline (any other word reads offline), a mark and its word under the portrait; empty hides it. */
  status: string;
  /** The frame the game awarded: the portrait socket's rim (gold, epic, legendary, mythic); empty or omitted is plain. */
  frame?: string;
  /** Game-formatted rank or title (Gold II); empty hides it and its emblem. */
  rank: string;
  /** The rank emblem's icon (rank, medal, crown, trophy); empty or omitted uses rank. */
  rankIcon?: string;
  /** A line under the rank (Season 4 · Top 8%); empty or omitted hides it. */
  rankDetail?: string;
  /** Player biography or activity; wraps, empty hides it. */
  bio: string;
  /** Keyed { id, label, value, detail, icon } readouts, one ruled line each. The game formats every value and decides the order; value a figure at the line's end, popping as it changes; detail a line under the label (empty hides it); icon an atlas icon before the label (empty none). Empty says No stats yet. */
  stats: ReadonlyArray<{ id: string; label: string; value: string; detail: string; icon?: string }>;
  /** Keyed { id, label, disabled, reason, pending, primary } actions (friend, invite, report) on the foot band. primary marks the one gold action, keyed to the details action; pending disables it and reads Sending; disabled disables it; reason the game's words at the band's start, and its description (empty none). Empty hides the actions. The game owns permissions and effects. */
  actions: ReadonlyArray<{ id: string; label: string; disabled: boolean; reason: string; pending: boolean; primary?: boolean }>;
  /** Keyed { id, icon, name, rarity } badges and achievements the player shows off, as slots rimmed in their rarity (common to mythic; any other word frames as common) under the stats; empty or omitted hides them. */
  showcase?: ReadonlyArray<{ id: string; icon: string; name: string; rarity?: string }>;
  /** Hide statistics and show Stats are private; no private values are mounted. Default false. */
  privateStats?: boolean;
  /** Loading profile data; hides stale identity, statistics and actions behind the loader. Default false. */
  loading?: boolean;
  /** Error message; hides stale data and offers retry. Empty means no error. */
  error: string;
  /** No profile found: says so and hides stale identity, statistics and actions. Default false. */
  empty?: boolean;
  /** Fires when the player presses an action that is neither disabled nor pending, or uses the details action for the primary one; key is the action's id. */
  onAction?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error: the event only. */
  onRetry?: (e: UiEvent) => void;
}

const PRESENCE = new Set(["online", "away", "busy", "offline"]);
const FRAMES = new Set(["gold", "epic", "legendary", "mythic"]);
const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

/**
 * A player's profile: their name, portrait, level, presence, rank, bio and
 * stats, with the game's actions on them (add friend, invite, report).
 * A profile window: the name on the band with the handle as its kicker;
 * the portrait in a socket rimmed by the frame the game awarded, the level
 * on a tab at its foot, presence as a mark and its word, the rank beside a
 * gilt emblem with its detail as a kicker, and the bio; beside them (under
 * them when narrow) the stats as a ruled list, the label at the start and
 * the figure at the end, popping as the game changes it, then the
 * showcase's slots. The actions stand on the foot band, the primary one
 * keyed (the details action, X or pad Y), the game's reasons at its start.
 * Private stats, loading, an error and no profile each have their state.
 *
 * Also known as: player card, user card, account page, player stats, career stats, player info.
 */
export function Profile(props: ProfileProps) {
  const name = () => props.name || t("profile.player");
  const ready = () => !props.loading && !props.error && !props.empty;
  const presence = () => (PRESENCE.has(props.status) ? props.status : "offline");
  const presenceWords = () => (presence() === "online" ? t("profile.online") : presence() === "away" ? t("profile.away") : presence() === "busy" ? t("profile.busy") : t("profile.offline"));
  const primary = () => props.actions.find((a) => a.primary);
  const press = (e: UiEvent) => { const a = primary(); if (a && !a.disabled && !a.pending) props.onAction?.(e, a.id); };
  const reasons = () => props.actions.filter((a) => a.reason).map((a) => a.reason).join(" · ");
  return (
    <Panel
      class={`@container/profile-body @Layout.fill w-full ${props.class ?? ""}`}
      icon="account"
      title={ready() ? name() : t("profile.title")}
      subtitle={ready() ? props.handle : ""}
      label={t("profile.title")}
      busy={props.loading}
      footer={ready() && props.actions.length ? () => (
        <View class="flex-row flex-wrap items-center gap-3 w-full" role="toolbar" label={t("profile.title")}>
          <Show when={reasons()}>
            <Text class={`@Layout.fill min-w-pane-xs max-w-full ${packClass("Profile", "action-reason")}`}>{reasons()}</Text>
          </Show>
          <View class="flex-row flex-wrap items-center justify-end gap-3 ms-auto max-w-full">
            <For each={props.actions} key={(a) => a.id}>
              {(a) => (
                <Button variant={a().primary ? "primary" : "neutral"} action={a().primary ? "details" : undefined} class="max-w-full" disabled={a().disabled || a().pending} busy={a().pending} description={a().reason || undefined} onPress={(e) => props.onAction?.(e, a().id)}>
                  <Text class="whitespace-normal">{a().pending ? t("profile.sending") : a().label}</Text>
                </Button>
              )}
            </For>
          </View>
        </View>
      ) : undefined}
    >
      <Show when={!props.loading} fallback={
        <View class="@Layout.fill items-center justify-center gap-md" role="status">
          <Spinner size="lg" name={t("profile.loading")} />
          <Text class={packClass("Profile", "loading")}>{t("profile.loading")}</Text>
        </View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error} retryLabel={t("profile.retry")} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={!props.empty} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState icon="account" title={t("profile.empty")} /></View>}>
            <Scroll class="@Layout.fill mask-scroll-y" contentClass="flex-row items-start gap-xl p-xs w-full @max-xxl/profile-body:flex-col @max-xxl/profile-body:items-stretch" onAction={{ details: press }}>
              <View class="@Layout.content w-pane-xs max-w-full flex-col gap-y-4 @max-xxl/profile-body:w-full @max-xxl/profile-body:flex-row @max-xxl/profile-body:items-start @max-reflow/profile-body:flex-col" label={name()}>
                <View class="@Layout.content relative w-4xl max-w-full aspect-square self-center @max-xxl/profile-body:w-art @max-reflow/profile-body:w-4xl">
                  <View class={`size-full items-center justify-center overflow-hidden ${packClass("Profile", "portrait", FRAMES.has(props.frame ?? "") ? props.frame : undefined)}`}>
                    <Show when={props.portrait} fallback={<Icon class={`size-icon-display ${packClass("Profile", "portrait-icon")}`} name="person" />}>
                      <Image class="size-full object-cover object-top" src={props.portrait} />
                    </Show>
                  </View>
                  <Show when={props.level > 0}>
                    <View class={`absolute -bottom-sm start-1/2 -translate-x-1/2 rtl:translate-x-1/2 px-2 py-0.5 ${packClass("Profile", "level")}`} label={t("profile.level", { level: props.level })}>
                      <Text class="whitespace-nowrap">{formatNumber(props.level)}</Text>
                    </View>
                  </Show>
                </View>
                <View class="@Layout.fill min-w-0 flex-col gap-y-3 pt-2 @max-xxl/profile-body:pt-0">
                  <Show when={props.status}>
                    <View class="flex-row items-center gap-x-2">
                      <View class={`@Layout.content size-dot-lg ${packClass("Profile", "mark", presence())}`} />
                      <Text class={`${packClass("Profile", "presence")} ${packClass("Profile", "presence-ink", presence())}`}>{presenceWords()}</Text>
                    </View>
                  </Show>
                  <Show when={props.rank}>
                    <View class="flex-row items-center gap-x-3 min-w-0" label={props.rank}>
                      <View class="@Layout.content relative size-lg items-center justify-center">
                        <View class={`absolute inset-xs ${packClass("Profile", "rank-emblem")}`} />
                        <Icon class={`relative size-icon-lg ${packClass("Profile", "rank-icon")}`} name={props.rankIcon || "rank"} />
                      </View>
                      <View class="@Layout.fill min-w-0 gap-y-1.5">
                        <Text class={`@Layout.text ${packClass("Profile", "rank")}`}>{props.rank}</Text>
                        <Show when={props.rankDetail}>
                          <Text class={`@Layout.text ${packClass("Profile", "rank-detail")}`}>{props.rankDetail}</Text>
                        </Show>
                      </View>
                    </View>
                  </Show>
                  <Show when={props.bio}>
                    <Text class={`max-w-full ${packClass("Profile", "bio")}`}>{props.bio}</Text>
                  </Show>
                </View>
              </View>
              <View class="@Layout.fill min-w-0 flex-col gap-y-5 w-full">
                <Show when={!props.privateStats} fallback={<EmptyState icon="lock" title={t("profile.private")} />}>
                  <Show when={props.stats.length} fallback={<EmptyState icon="star" title={t("profile.noStats")} />}>
                    <View class="w-full flex-col" role="list" label={t("profile.stats")}>
                      <Text class={`pb-2 ${packClass("Profile", "section")}`}>{t("profile.stats")}</Text>
                      <View class={`w-full ${packClass("Profile", "rule")}`} />
                      <For each={props.stats} key={(s) => s.id}>
                        {(s) => (
                          <View class={`w-full flex-col ${packClass("List", "item")}`} role="listitem" label={`${s().label}: ${s().value}`}>
                            <View class="flex-row items-center gap-x-3 w-full min-h-row py-1.5">
                              <Show when={s().icon}><Icon class={`@Layout.content size-icon ${packClass("Profile", "stat-icon")}`} name={s().icon ?? ""} /></Show>
                              <View class="@Layout.fill min-w-0 gap-y-1">
                                <Text class={packClass("Profile", "stat-label")}>{s().label}</Text>
                                <Show when={s().detail}>
                                  <Text class={packClass("Profile", "stat-detail")}>{s().detail}</Text>
                                </Show>
                              </View>
                              <Text class={`@Layout.content max-w-1/2 text-end ${packClass("Profile", "stat-value")} ${packClass("Count", "roll")}`} cue="pop" cueKey={s().value}>{s().value}</Text>
                            </View>
                            <View class={`w-full ${packClass("Profile", "rule")}`} />
                          </View>
                        )}
                      </For>
                    </View>
                  </Show>
                </Show>
                <Show when={(props.showcase ?? []).length}>
                  <View class="w-full flex-col gap-y-2" role="list" label={t("profile.showcase")}>
                    <Text class={packClass("Profile", "section")}>{t("profile.showcase")}</Text>
                    <View class={`w-full ${packClass("Profile", "rule")}`} />
                    <View class={`flex-row flex-wrap gap-sm pt-xs ${packClass("List", "cascade")}`}>
                      <For each={props.showcase ?? []} key={(b) => b.id}>
                        {(b) => (
                          <GameTile class={packClass("List", "item")} icon={b().icon} name={b().name} label={b().name} rarity={RARITIES.has(b().rarity ?? "") ? b().rarity : "common"} />
                        )}
                      </For>
                    </View>
                  </View>
                </Show>
              </View>
            </Scroll>
          </Show>
        </Show>
      </Show>
    </Panel>
  );
}

const stats: ProfileProps["stats"] = [
  { id: "wins", label: "Wins", value: "1,284", detail: "This season", icon: "trophy" },
  { id: "rate", label: "Win rate", value: "62%", detail: "Ranked", icon: "target" },
  { id: "kda", label: "KDA", value: "4.7", detail: "Last 20 matches", icon: "sword" },
  { id: "best", label: "Best streak", value: "19", detail: "Consecutive wins", icon: "flame" },
];

export const fixtures: Record<string, Partial<ProfileProps>> = {
  default: { name: "Brenna Vale", handle: "@brenna#2041", portrait: 0, level: 87, status: "online", frame: "legendary", rank: "Gold II", rankIcon: "rank", rankDetail: "Season 4 · Top 8%", bio: "Support main. Here for the team.", stats, showcase: [{ id: "s4", icon: "trophy", name: "Season 4 Gold", rarity: "legendary" }, { id: "raid", icon: "crown", name: "Abbey raider", rarity: "epic" }, { id: "streak", icon: "flame", name: "Hot streak", rarity: "rare" }, { id: "first", icon: "medal", name: "First win", rarity: "common" }], actions: [{ id: "invite", label: "Invite to party", disabled: false, reason: "", pending: false, primary: true }, { id: "friend", label: "Add friend", disabled: false, reason: "", pending: false }, { id: "report", label: "Report", disabled: false, reason: "", pending: false }], privateStats: false, loading: false, error: "", empty: false },
  private: { name: "Sela", handle: "@sela", level: 23, status: "offline", rank: "", bio: "", stats: [], actions: [{ id: "friend", label: "Add friend", disabled: false, reason: "", pending: false, primary: true }], privateStats: true, error: "" },
  pending: { name: "Idris", handle: "@idris", level: 8, status: "away", rank: "Bronze I", bio: "", stats: stats.slice(0, 2), actions: [{ id: "friend", label: "Add friend", disabled: false, reason: "", pending: true, primary: true }, { id: "invite", label: "Invite", disabled: true, reason: "Player is in a match", pending: false }], error: "" },
  loading: { loading: true, stats: [], actions: [], error: "" },
  error: { error: "Profile could not be loaded. Check your connection.", stats: [], actions: [] },
  empty: { empty: true, stats: [], actions: [], error: "" },
  overflow: { name: "Maximilian Vandenberghe-Okonkwo", handle: "@the-unforgotten-champion-of-the-eastern-isles", level: 999, status: "busy", frame: "mythic", rank: "Grandmaster", rankIcon: "crown", rankDetail: "Northern Championship Series", bio: "A player biography that takes several lines on a phone and never hides the player actions or pushes statistics beyond the screen width.", stats: [{ id: "damage", label: "Highest accumulated damage in a single championship", value: "123,456,789,012", detail: "All seasons combined", icon: "attack" }, ...stats], actions: [{ id: "friend", label: "Send a companion request", disabled: false, reason: "", pending: false, primary: true }, { id: "invite", label: "Invite to the championship lobby", disabled: true, reason: "This player does not accept invitations from non-friends", pending: false }], error: "" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Choose" } as const;
