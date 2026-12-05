import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { IconButton } from "../../controls/icon-button";
import { EmptyState } from "../base/empty-state";
import "./general.en.strings.ts";

export interface FriendsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The panel's heading; empty takes the group's (Friends). */
  title: string;
  /** Friend requests waiting for an answer: keyed { id, name, avatar, note }: avatar an atlas icon; note a second line as the game words it (3 mutual friends). Empty hides the strip. */
  requests: ReadonlyArray<{ id: string; name: string; avatar: string; note: string }>;
  /**
   * The friends in the game's order: keyed { id, name, avatar, level, status, activity, canInvite, invited }: level the game's level words (Lv 42), empty hides it;
   * status online, ingame, away or offline, shown in words and by a light; activity what they are doing (Ranked match), empty hides it;
   * canInvite the game will send an invite (shows Invite); invited one is pending (shows Invited in its place).
   * Any other status reads as offline; away and offline friends dim. Empty says No friends yet, with Add friend.
   */
  friends: ReadonlyArray<{ id: string; name: string; avatar: string; level: string; status: string; activity: string; canInvite: boolean; invited: boolean }>;
  /** The friend the game marks as chosen (data-selected, aria-current); empty is none. */
  selected: string;
  /** Online count as the game words it (12 online); empty or omitted (the default) hides it. */
  online?: string;
  /** Fires when the player presses Accept on a request; key is the request's id. */
  onAccept?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Add friend, in the header or in an empty list; no key. */
  onAdd?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a friend's card; key is the friend's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a request's decline cross; key is the request's id. */
  onDecline?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Invite on a friend (shown while canInvite and not invited); key is the friend's id. */
  onInvite?: (e: UiEvent, key?: string) => void;
}

const PRESENCE = new Set(["online", "ingame", "away", "offline"]);

/**
 * The player's friends: each one's presence, level and what they are doing,
 * with invites to play, friend requests to answer and Add friend.
 * A squad screen: the title with the online count and Add friend, the
 * friend requests as gold-edged cards with a gold Accept and a steel
 * Decline, then a grid of portrait cards entering one after another: a
 * large portrait with a status light on its rim and the level on its
 * foot, the name in the display face, presence in words and colour, what
 * they are doing, and a quick Invite. Away and offline friends dim. The
 * game owns the list, presence and whether an invite may go.
 *
 * Also known as: friend list, buddy list, social panel, contacts, squad, roster.
 */
export function Friends(props: FriendsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.friends.name"));
  const presence = (s: string) => (PRESENCE.has(s) ? s : "offline");
  const presenceWords = (s: string) =>
    s === "ingame" ? t("general.friends.ingame") : s === "online" ? t("general.friends.online") : s === "away" ? t("general.friends.away") : t("general.friends.offline");
  return (
    <View class={`@container/friends-body @Layout.content w-full max-h-full gap-md ${packClass("Friends", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={title()}>
      <View class={`flex-row flex-wrap items-center w-full gap-md pb-sm ${packClass("Friends", "header")}`}>
        <Text class={packClass("Friends", "title")}>{title()}</Text>
        <Show when={props.online}>
          <View class="flex-row items-center gap-xs">
            <View class={`size-dot-lg ${packClass("Friends", "light", "online")}`} />
            <Text class={packClass("Friends", "online")}>{props.online}</Text>
          </View>
        </Show>
        <View class="@Layout.fill" />
        <Button onPress={(e) => props.onAdd?.(e)}>
          <Icon class="size-icon-lg" name="friends" />
          <Text>{t("general.friends.add")}</Text>
        </Button>
      </View>
      <Scroll class="@Layout.viewport mask-scroll-y" contentClass="gap-lg p-xs">
        <Show when={props.requests.length}>
          <View class="w-full gap-sm" label={t("general.friends.requests")}>
            <Text class={packClass("Friends", "section")}>{t("general.friends.requests")}</Text>
            <View class={`@Layout.grid grid-cols-2 @max-md/friends-body:grid-cols-1 w-full gap-md ${packClass("List", "cascade")}`}>
              <For each={props.requests} key={(r) => r.id}>
                {(r) => (
                  <View class={`flex-row items-center gap-md p-sm ${packClass("Friends", "request")} ${packClass("List", "item")}`} label={r().name}>
                    <View class={`@Layout.content size-xl items-center justify-center ${packClass("Avatar", "frame", "circle")} ${packClass("Friends", "request-avatar")}`}>
                      <Icon class="size-icon-art" name={r().avatar} />
                    </View>
                    <View class="@Layout.fill min-w-0 gap-xxs">
                      <Text class={`truncate ${packClass("Friends", "name")}`}>{r().name}</Text>
                      <Show when={r().note}>
                        <Text class={`truncate ${packClass("Friends", "note")}`}>{r().note}</Text>
                      </Show>
                    </View>
                    <View class="@Layout.content flex-row items-center gap-xs">
                      <IconButton variant="neutral" icon="close" label={t("general.friends.declineName", { name: r().name })} onPress={(e) => props.onDecline?.(e, r().id)} />
                      <Button variant="primary" label={t("general.friends.acceptName", { name: r().name })} onPress={(e) => props.onAccept?.(e, r().id)}>
                        <Icon class="size-icon" name="check" />
                        <Text class="@max-reflow/friends-body:hidden">{t("general.friends.accept")}</Text>
                      </Button>
                    </View>
                  </View>
                )}
              </For>
            </View>
          </View>
        </Show>
        <View class="w-full gap-sm" label={t("general.friends.list")}>
          <Show when={props.requests.length && props.friends.length}>
            <Text class={packClass("Friends", "section")}>{t("general.friends.list")}</Text>
          </Show>
          <Show when={props.friends.length} fallback={<EmptyState icon="friends" title={t("general.friends.empty")} actionLabel={t("general.friends.add")} onActivate={(e) => props.onAdd?.(e)} />}>
            <View class={`@Layout.grid grid-cols-5 @max-lg/friends-body:grid-cols-4 @max-md/friends-body:grid-cols-3 @max-xs/friends-body:grid-cols-2 w-full gap-md ${packClass("List", "cascade")}`} role="list" label={t("general.friends.list")}>
              <For each={props.friends} key={(f) => f.id}>
                {(f) => {
                  const p = () => presence(f().status);
                  const chosen = () => f().id === props.selected;
                  return (
                    <View class={`relative items-center gap-sm p-sm ${packClass("Friends", "card")} ${packClass("Friends", "card", chosen() ? "selected" : p() === "away" || p() === "offline" ? "away" : undefined)} ${packClass("List", "item")}`} role="listitem" data-selected={chosen()}>
                      <Button variant="ghost" class="w-full p-0 flex-col items-center gap-sm" current={chosen()} label={`${f().name}, ${presenceWords(p())}`} onPress={(e) => props.onChoose?.(e, f().id)}>
                        <View class="relative size-xxl">
                          <View class={`size-full items-center justify-center ${packClass("Avatar", "frame", "circle")} ${packClass("Friends", "avatar")}`}>
                            <Icon class="size-icon-display" name={f().avatar} />
                          </View>
                          <View class={`absolute top-0 end-0 size-1/4 ${packClass("Friends", "light", p())}`} />
                          <Show when={f().level}>
                            <View class={`absolute -bottom-xs start-1/2 -translate-x-1/2 rtl:translate-x-1/2 px-sm ${packClass("Friends", "level")}`}>
                              <Text class="whitespace-nowrap">{f().level}</Text>
                            </View>
                          </Show>
                        </View>
                        <View class="w-full items-center gap-0 pt-xs">
                          <Text class={`max-w-full truncate ${packClass("Friends", "name")}`}>{f().name}</Text>
                          <Text class={`${packClass("Friends", "status")} ${packClass("Friends", "presence-ink", p())}`}>{presenceWords(p())}</Text>
                          <Show when={f().activity}>
                            <Text class={`max-w-full truncate ${packClass("Friends", "activity")}`}>{f().activity}</Text>
                          </Show>
                        </View>
                      </Button>
                      <Show when={f().invited} fallback={
                        <Show when={f().canInvite}>
                          <Button size="sm" class="w-full" label={t("general.friends.inviteName", { name: f().name })} onPress={(e) => props.onInvite?.(e, f().id)}>
                            <Icon class="size-icon" name="team" />
                            <Text>{t("general.friends.invite")}</Text>
                          </Button>
                        </Show>
                      }>
                        <View class={`w-full flex-row items-center justify-center gap-xs py-xs ${packClass("Friends", "invited")}`} cue="stamp" cueKey={`${f().id}-invited`}>
                          <Icon class="size-icon" name="hourglass" />
                          <Text>{t("general.friends.invited")}</Text>
                        </View>
                      </Show>
                    </View>
                  );
                }}
              </For>
            </View>
          </Show>
        </View>
      </Scroll>
    </View>
  );
}

const friends: FriendsProps["friends"] = [
  { id: "aerin", name: "Aerin", avatar: "hero", level: "Lv 58", status: "ingame", activity: "Ranked match", canInvite: false, invited: false },
  { id: "lys", name: "Lys", avatar: "hero", level: "Lv 41", status: "online", activity: "In the lobby", canInvite: true, invited: false },
  { id: "torv", name: "Torvald", avatar: "hero", level: "Lv 33", status: "online", activity: "Forging", canInvite: true, invited: false },
  { id: "maren", name: "Maren", avatar: "hero", level: "Lv 12", status: "away", activity: "", canInvite: true, invited: true },
  { id: "sela", name: "Sela", avatar: "hero", level: "Lv 27", status: "offline", activity: "Last seen 2 d ago", canInvite: false, invited: false },
];

export const fixtures: Record<string, Partial<FriendsProps>> = {
  default: { title: "", online: "3 online", requests: [{ id: "r1", name: "Idris", avatar: "hero", note: "2 mutual friends" }], friends, selected: "lys" },
  empty: { title: "", requests: [], friends: [], selected: "" },
  requests: { title: "", requests: [{ id: "r1", name: "Idris", avatar: "hero", note: "2 mutual friends" }, { id: "r2", name: "Ysolde", avatar: "hero", note: "" }], friends: [], selected: "" },
  overflow: { title: "Companions and Allies Across the Realm", online: "128 online", requests: [{ id: "r1", name: "Bartholomew Fitzgerald-Montgomery the Third", avatar: "hero", note: "Sent you a request a very long time ago, with many mutual friends" }], friends: [{ id: "f1", name: "Maximilian the Unbreakable Lord of the Northern Wastes", avatar: "hero", level: "Lv 999", status: "ingame", activity: "Ranked match — Season 12 grand final, round 3 of 5", canInvite: false, invited: false }, ...friends], selected: "lys" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { add: "Add a friend", choose: "Open a friend by key", invite: "Invite a friend by key", accept: "Accept a request by key", decline: "Decline a request by key" } as const;
