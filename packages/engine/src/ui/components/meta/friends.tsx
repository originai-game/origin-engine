import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import "./general.en.strings.ts";

function statusDotClass(status: string): string {
  switch (status) {
    case "online": return "bg-success";
    case "ingame": return "bg-info";
    case "away": return "bg-warn";
    default: return "bg-fg-subtle opacity-dim";
  }
}

function statusTextClass(status: string): string {
  switch (status) {
    case "online": return "text-success";
    case "ingame": return "text-info";
    case "away": return "text-warn";
    default: return "text-fg-muted";
  }
}

export interface FriendsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The panel's heading; empty takes the group's (Friends). */
  title: string;
  /** Friend requests waiting for an answer: keyed rows of { id, name, avatar, note }: avatar an icon of the style's atlas; note a second line as the game words it (3 mutual friends), empty hides it. Empty hides the section. */
  requests: ReadonlyArray<{ id: string; name: string; avatar: string; note: string }>;
  /** The friends in the game's order: keyed rows of { id, name, avatar, status, activity, canInvite, invited }: status online, ingame, away or offline, shown in words and by a mark; activity what they are doing (Ranked match, Last seen 2 d ago), empty hides it; canInvite the game will send an invite; invited one is pending. */
  friends: ReadonlyArray<{ id: string; name: string; avatar: string; status: string; activity: string; canInvite: boolean; invited: boolean }>;
  /** The friend the game marks as chosen (data-selected, aria-current); empty is none. */
  selected: string;
  /** The accept event, with the row's key where it comes from a row. */
  onAccept?: (e: UiEvent, key?: string) => void;
  /** The add event, with the row's key where it comes from a row. */
  onAdd?: (e: UiEvent, key?: string) => void;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The decline event, with the row's key where it comes from a row. */
  onDecline?: (e: UiEvent, key?: string) => void;
  /** The invite event, with the row's key where it comes from a row. */
  onInvite?: (e: UiEvent, key?: string) => void;
}

/**
 * The friends panel: a band with the title and Add friend, the friend
 * requests with Accept and Decline, then the friends with an avatar, the
 * name, the status in words beside a mark (online, in game, away, offline),
 * what they are doing and Invite. The game owns the list, presence and
 * whether an invite may go; the panel reports add, accept and decline (a
 * request's key), choose and invite (a friend's key). It fills its height
 * and scrolls inside it.
 */
export function Friends(props: FriendsProps) {
  return (
    <View class={`@container/friends-body @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== '' ? props.title : t("general.friends.name")}>
      <View class={`flex-row flex-wrap items-center min-h-control border-b border-border-muted w-full py-1 px-4 gap-3`}>
        <Text class={`@Layout.viewport font-display text-base font-bold leading-tight text-fg`}>
          {props.title !== '' ? props.title : t("general.friends.name")}
        </Text>
        <Button class={`min-h-control`} onPress={(e) => props.onAdd?.(e)}>
          <Icon class="size-icon-sm" name="plus" />
          <Text>{t("general.friends.add")}</Text>
        </Button>
      </View>
      <Scroll class="mask-scroll-y" contentClass="gap-3">
        <Show when={props.requests.length}>
          <View class="w-full gap-1" label={t("general.friends.requests")}>
            <Text class={`tracking-label uppercase text-gold font-bold text-caption py-0.5 px-1`}>
              {t("general.friends.requests")}
            </Text>
            <View class={`w-full p-0 gap-1 ${packClass("List", "cascade")}`}>
              <For each={props.requests}>
                {(r) => (
                <View class={`flex-row flex-wrap items-center text-fg transition duration-control w-full py-1 px-2 gap-2 ${packClass("Row", "frame")} ${packClass("List", "item")}`} label={r().name}>
                  <View class={`flex-row items-center justify-center text-gold gap-0 size-icon-xxl rounded-full ${packClass("Avatar", "frame")}`}>
                    <Icon class="size-icon-lg " name={r().avatar} />
                  </View>
                  <View class="@Layout.fill gap-0">
                    <Text class={`font-semibold text-lg text-fg text-start whitespace-nowrap text-ellipsis overflow-hidden`}>
                      {r().name}
                    </Text>
                    <Show when={r().note}>
                      <Text class={`text-caption text-fg-muted text-start whitespace-nowrap text-ellipsis overflow-hidden`}>
                        {r().note}
                      </Text>
                    </Show>
                  </View>
                  <View class="flex-row items-center ms-auto gap-1">
                    <Button variant="primary" size="sm" class="min-w-control" label={t("general.friends.acceptName", { name: r().name })} onPress={(e) => props.onAccept?.(e, r().id)}>
                      <Icon class="size-icon-sm" name="check" />
                      <Text class="@max-reflow/friends-body:hidden">{t("general.friends.accept")}</Text>
                    </Button>
                    <Button size="sm" class="min-w-control" label={t("general.friends.declineName", { name: r().name })} onPress={(e) => props.onDecline?.(e, r().id)}>
                      <Icon class="size-icon-sm" name="close" />
                      <Text class="@max-reflow/friends-body:hidden">{t("general.friends.decline")}</Text>
                    </Button>
                  </View>
                </View>
                )}
              </For>
            </View>
          </View>
        </Show>
        <View class="w-full gap-1" label={t("general.friends.list")}>
          <Show when={props.requests.length && props.friends.length}>
            <Text class={`tracking-label uppercase text-gold font-bold text-caption py-0.5 px-1`}>
              {t("general.friends.list")}
            </Text>
          </Show>
          <Show when={props.friends.length} fallback={
              <EmptyState icon="person" title={t("general.friends.empty")} />
          }>
            <View class={`w-full p-0 gap-1 ${packClass("List", "cascade")}`} label={t("general.friends.list")}>
              <For each={props.friends}>
                {(f) => (
                <View class={`flex-row items-center w-full gap-2 ${packClass("List", "item")}`}>
                  <Button variant="ghost" class={`justify-start gap-1 @Layout.action text-fg transition duration-control py-1 px-2 hover:bg-transparent ${f().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")}`} current={f().id === props.selected} label={f().name} onPress={(e) => props.onChoose?.(e, f().id)}>
                    <View class="flex-row items-center w-full gap-2">
                      <View class="relative">
                        <View class={`flex-row items-center justify-center text-fg gap-0 size-icon-xxl rounded-full ${packClass("Avatar", "frame")} ${f().status === "away" || f().status === "offline" ? "opacity-dim" : ""}`}>
                          <Icon class="size-icon-lg " name={f().avatar} />
                        </View>
                        <View class={`absolute -end-xxs -bottom-xxs rotate-45 inset-ring-hairline inset-ring-surface size-dot-lg ${statusDotClass(f().status)}`} />
                      </View>
                      <View class="@Layout.fill gap-0">
                        <Text class={`font-semibold text-lg text-fg text-start whitespace-nowrap text-ellipsis overflow-hidden`}>
                          {f().name}
                        </Text>
                        <View class="flex-row items-baseline w-full gap-2">
                          <Text class={`tracking-xs whitespace-nowrap font-bold ${statusTextClass(f().status)}`}>
                            {f().status === 'ingame' ? t("general.friends.ingame") : f().status === 'online' ? t("general.friends.online") : f().status === 'away' ? t("general.friends.away") : t("general.friends.offline")}
                          </Text>
                          <Show when={f().activity}>
                            <Text class={`text-caption text-fg-muted text-start whitespace-nowrap text-ellipsis overflow-hidden `}>
                              {f().activity}
                            </Text>
                          </Show>
                        </View>
                      </View>
                    </View>
                  </Button>
                  <Show when={f().invited} fallback={
                    <Show when={f().canInvite}>
                      <Button size="sm" class="min-w-control" label={t("general.friends.inviteName", { name: f().name })} onPress={(e) => props.onInvite?.(e, f().id)}>
                        <Icon class="size-icon-sm" name="plus" />
                        <Text class="@max-reflow/friends-body:hidden">
                          {t("general.friends.invite")}
                        </Text>
                      </Button>
                    </Show>
                  }>
                    <Badge tone="neutral" variant="soft" class="gap-1">
                      <Icon class="size-icon-xs" name="clock" />
                      <Text class="@max-reflow/friends-body:hidden">
                        {t("general.friends.invited")}
                      </Text>
                    </Badge>
                  </Show>
                </View>
                )}
              </For>
            </View>
          </Show>
        </View>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<FriendsProps>> = {
  default: {"title":"","requests":[{"id":"r1","name":"Idris","avatar":"person","note":"2 mutual friends"}],"friends":[{"id":"aerin","name":"Aerin","avatar":"person","status":"ingame","activity":"Ranked match","canInvite":false,"invited":false},{"id":"lys","name":"Lys","avatar":"person","status":"online","activity":"In the lobby","canInvite":true,"invited":false},{"id":"maren","name":"Maren","avatar":"person","status":"away","activity":"","canInvite":true,"invited":true},{"id":"sela","name":"Sela","avatar":"person","status":"offline","activity":"Last seen 2 d ago","canInvite":false,"invited":false}],"selected":"lys"},
  empty: {"title":"","requests":[],"friends":[],"selected":""},
  requests: {"title":"","requests":[{"id":"r1","name":"Idris","avatar":"person","note":"2 mutual friends"},{"id":"r2","name":"Ysolde","avatar":"person","note":""}],"friends":[],"selected":""},
  overflow: {"title":"Companions and Allies Across the Realm","requests":[{"id":"r1","name":"Bartholomew Fitzgerald-Montgomery the Third","avatar":"person","note":"Sent you a request a very long time ago, with many mutual friends"}],"friends":[{"id":"f1","name":"Maximilian the Unbreakable Lord of the Northern Wastes","avatar":"person","status":"ingame","activity":"Ranked match — Season 12 grand final, round 3 of 5","canInvite":false,"invited":false},{"id":"f2","name":"Ana","avatar":"person","status":"online","activity":"","canInvite":true,"invited":false},{"id":"f3","name":"Bo","avatar":"person","status":"online","activity":"Lobby","canInvite":true,"invited":false},{"id":"f4","name":"Cy","avatar":"person","status":"away","activity":"","canInvite":true,"invited":false},{"id":"f5","name":"Di","avatar":"person","status":"offline","activity":"Last seen 1 h ago","canInvite":false,"invited":false},{"id":"f6","name":"Ed","avatar":"person","status":"offline","activity":"Last seen 3 d ago","canInvite":false,"invited":false},{"id":"f7","name":"Flo","avatar":"person","status":"offline","activity":"","canInvite":false,"invited":false},{"id":"f8","name":"Gus","avatar":"person","status":"offline","activity":"","canInvite":false,"invited":false}],"selected":"f2"},
};
