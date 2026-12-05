import { For, Icon, Scroll, Show, Text, formatNumber, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { IconButton } from "../../controls/icon-button";
import { Panel } from "../../controls/panel";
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
   * canInvite the game will send an invite (Invite is offered while the friend is chosen); invited one is pending (the row reads Invited).
   * Any other status reads as offline; away and offline friends dim. Empty says No friends yet.
   */
  friends: ReadonlyArray<{ id: string; name: string; avatar: string; level: string; status: string; activity: string; canInvite: boolean; invited: boolean }>;
  /** The friend the game marks as chosen (data-selected, aria-current); empty is none. */
  selected: string;
  /** Online count as the game words it (12 online); empty or omitted (the default) hides it. */
  online?: string;
  /** Fires when the player presses Accept on a request; key is the request's id. */
  onAccept?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Add friend on the band: the event only. */
  onAdd?: (e: UiEvent) => void;
  /** Fires when the player presses or confirms a friend's row; key is the friend's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a request's decline cross; key is the request's id. */
  onDecline?: (e: UiEvent, key?: string) => void;
  /** Fires when the player invites the chosen friend (the Invite hint or the details action, offered while it canInvite and is not invited); key is the friend's id. */
  onInvite?: (e: UiEvent, key?: string) => void;
}

const PRESENCE = new Set(["online", "ingame", "away", "offline"]);

/**
 * The player's friends: each one's presence, level and what they are doing,
 * with invites to play, friend requests to answer and Add friend.
 * A friends window: the online count as the band's kicker and Add friend at
 * its end; friend requests first, each a row with Accept and Decline; then
 * the friends in two sections under kickered rules, online (playing, online
 * and away) and offline, each friend a row: a framed portrait with the
 * level on a tab at its foot, the name, a presence mark and its word in
 * presence's colour, and what they are doing. The chosen friend carries the
 * selection bar; away and offline friends dim. The foot band keys Open
 * (confirm) and, while the chosen friend can be invited, Invite (details,
 * X or pad Y); an invited friend reads Invited. The game owns the list,
 * presence and whether an invite may go.
 *
 * Also known as: friend list, buddy list, social panel, contacts, squad, roster.
 */
export function Friends(props: FriendsProps) {
  const title = () => (props.title !== "" ? props.title : t("general.friends.name"));
  const presence = (s: string) => (PRESENCE.has(s) ? s : "offline");
  const presenceWords = (s: string) =>
    s === "ingame" ? t("general.friends.ingame") : s === "online" ? t("general.friends.online") : s === "away" ? t("general.friends.away") : t("general.friends.offline");
  const online = () => props.friends.filter((f) => presence(f.status) !== "offline");
  const offline = () => props.friends.filter((f) => presence(f.status) === "offline");
  const chosen = () => props.friends.find((f) => f.id === props.selected);
  const invitable = () => chosen()?.canInvite === true && chosen()?.invited !== true;
  const invite = (e: UiEvent) => { const f = chosen(); if (f && f.canInvite && !f.invited) props.onInvite?.(e, f.id); };
  const section = (label: string, count: number) => (
    <View class="flex-col gap-y-1.5 w-full pt-sm">
      <View class="flex-row items-center gap-x-2">
        <Text class={packClass("Friends", "section")}>{label}</Text>
        <Text class={packClass("Friends", "section-count")}>{formatNumber(count)}</Text>
      </View>
      <View class={`w-full ${packClass("Friends", "rule")}`} />
    </View>
  );
  const portrait = (avatar: string, level: string) => (
    <View class="@Layout.content relative size-lg">
      <View class={`size-full items-center justify-center overflow-hidden ${packClass("Friends", "portrait")}`}>
        <Icon class="size-icon-xl" name={avatar} />
      </View>
      <Show when={level}>
        <View class={`absolute -bottom-sm start-1/2 -translate-x-1/2 rtl:translate-x-1/2 px-1 ${packClass("Friends", "level")}`}>
          <Text class="whitespace-nowrap">{level}</Text>
        </View>
      </Show>
    </View>
  );
  const row = (f: () => FriendsProps["friends"][number]) => {
    const p = () => presence(f().status);
    const isChosen = () => f().id === props.selected;
    return (
      <View
        class={`flex-row items-center gap-x-3 w-full min-h-row ${packClass("Friends", "row")} ${packClass("Friends", "row", isChosen() ? "selected" : p() === "away" || p() === "offline" ? "away" : undefined)} ${packClass("List", "item")}`}
        role="listitem"
        tabIndex={0}
        selected={isChosen()}
        current={isChosen()}
        data-selected={isChosen()}
        label={`${f().name}, ${presenceWords(p())}`}
        onPress={(e) => props.onChoose?.(e, f().id)}
      >
        {portrait(f().avatar, f().level)}
        <View class="@Layout.fill min-w-0 gap-y-1.5">
          <Text class={`truncate ${packClass("Friends", "name")}`}>{f().name}</Text>
          <View class="flex-row items-center gap-x-2 min-w-0">
            <View class={`@Layout.content size-dot-lg ${packClass("Friends", "mark", p())}`} />
            <Text class={`@Layout.content whitespace-nowrap ${packClass("Friends", "status")} ${packClass("Friends", "presence-ink", p())}`}>{presenceWords(p())}</Text>
            <Show when={f().activity}>
              <Text class={`@Layout.fill truncate ${packClass("Friends", "activity")}`}>{f().activity}</Text>
            </Show>
          </View>
        </View>
        <Show when={f().invited}>
          <View class={`@Layout.content flex-row items-center gap-x-1.5 ${packClass("Friends", "invited")}`} cue="stamp" cueKey={`${f().id}-invited`} label={t("general.friends.invitedName", { name: f().name })}>
            <Icon class="size-icon-sm" name="hourglass" />
            <Text class="whitespace-nowrap">{t("general.friends.invited")}</Text>
          </View>
        </Show>
      </View>
    );
  };
  return (
    <Panel
      class={`@container/friends-body w-full max-h-full ${props.class ?? ""}`}
      icon="friends"
      title={title()}
      subtitle={props.online ?? ""}
      headerActions={() => (
        <Button size="sm" leadingIcon="plus" onPress={(e) => props.onAdd?.(e)}>
          <Text>{t("general.friends.add")}</Text>
        </Button>
      )}
      footer={props.friends.length ? () => (
        <HintBar
          class="ms-auto"
          hints={[
            { action: "confirm", label: t("general.friends.open") },
            ...(invitable() ? [{ action: "details", label: t("general.friends.invite"), onPress: invite }] : []),
          ]}
        />
      ) : undefined}
    >
      <Scroll class="@Layout.viewport mask-scroll-y" contentClass="w-full gap-y-1 p-xs" onAction={{ details: invite }}>
        <Show when={props.requests.length}>
          <View class="w-full gap-y-1" role="list" label={t("general.friends.requests")}>
            {section(t("general.friends.requests"), props.requests.length)}
            <For each={props.requests} key={(r) => r.id}>
              {(r) => (
                <View class={`flex-row items-center gap-x-3 w-full min-h-row ${packClass("Friends", "row")} ${packClass("List", "item")}`} role="listitem" label={r().name}>
                  {portrait(r().avatar, "")}
                  <View class="@Layout.fill min-w-0 gap-y-1.5">
                    <Text class={`truncate ${packClass("Friends", "name")}`}>{r().name}</Text>
                    <Show when={r().note}>
                      <Text class={`truncate ${packClass("Friends", "activity")}`}>{r().note}</Text>
                    </Show>
                  </View>
                  <View class="@Layout.content flex-row items-center gap-x-2">
                    <IconButton variant="neutral" icon="close" label={t("general.friends.declineName", { name: r().name })} onPress={(e) => props.onDecline?.(e, r().id)} />
                    <Button variant="primary" size="sm" label={t("general.friends.acceptName", { name: r().name })} onPress={(e) => props.onAccept?.(e, r().id)}>
                      <Icon class="size-icon" name="check" />
                      <Text class="@max-reflow/friends-body:hidden">{t("general.friends.accept")}</Text>
                    </Button>
                  </View>
                </View>
              )}
            </For>
          </View>
        </Show>
        <Show when={props.friends.length} fallback={<EmptyState icon="friends" title={t("general.friends.empty")} />}>
          <Show when={online().length}>
            <View class="w-full gap-y-1" role="list" label={t("general.friends.online")}>
              {section(t("general.friends.online"), online().length)}
              <For each={online()} key={(f) => f.id}>{(f) => row(f)}</For>
            </View>
          </Show>
          <Show when={offline().length}>
            <View class="w-full gap-y-1" role="list" label={t("general.friends.offline")}>
              {section(t("general.friends.offline"), offline().length)}
              <For each={offline()} key={(f) => f.id}>{(f) => row(f)}</For>
            </View>
          </Show>
        </Show>
      </Scroll>
    </Panel>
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
export const actions = { confirm: "Open" } as const;
