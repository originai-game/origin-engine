import { Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./arena.en.strings.ts";

export interface PlayerCardProps {
  /** Classes applied last to the root. */
  class?: string;
  /** The player's name; empty with state open. */
  name?: string | undefined;
  /** The player's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon shown while no portrait is set; empty takes a person. */
  icon?: string;
  /** The rank as the game words it (Gold II, 1840 SR); empty hides it and its icon. */
  rank?: string;
  /** The rank's icon before its words; empty takes a star. */
  rankIcon?: string;
  /** The player's side: a, b, or empty (or any other word) for none (its colour on the portrait's rim). */
  team?: string;
  /** ready, waiting (default), declined, offline, or open (an empty seat, a sunk well): the ready mark's and the word's colour. */
  state?: string;
  /** The state in words (Ready, Not ready, Waiting); empty hides the word, the mark stays. */
  stateText?: string;
  /** The player hosts: a crown emblem on the portrait's corner. Default false. */
  host?: boolean;
  /** The local player's seat: the selection wash and a You kicker. Default false. */
  local?: boolean;
  /** A portrait-led upright seat (ready checks, player strips) instead of the wide one. Default false. */
  compact?: boolean;
  /** Fires when the player presses Invite, with the event; an open seat offers Invite only when this is given. */
  onInvite?: ((e: UiEvent) => void) | undefined;
}

/**
 * One player in a lobby, ready check or team list: their `name`, portrait,
 * rank, team and whether they are ready, or an open seat to invite someone to.
 * A player's seat as a plate: the portrait in a socket rimmed in its team's
 * colour with a crown emblem on its corner for the host, the name, the rank
 * as a kicker, and the ready mark, a diamond that turns gilt and pops when
 * the game turns it ready, beside the state's word. The local player's seat
 * carries the selection wash. An open seat is a sunk well that offers
 * Invite when the game allows it. The game owns every state; read only
 * apart from Invite.
 *
 * Also known as: player slot, seat card, lobby card, party member, player tile, teammate card.
 */
export function PlayerCard(props: PlayerCardProps) {
  const open = () => props.state == "open";
  const team = () => (props.team == "a" || props.team == "b" ? props.team : "none");
  const state = () => props.state ?? "waiting";
  return (
    <View
      class={`group/card relative flex-row items-center gap-x-3 min-w-0 data-compact:flex-col data-compact:gap-x-0 data-compact:gap-y-2 data-compact:w-4xl ${packClass("PlayerCard", "frame")} ${open() ? packClass("PlayerCard", "frame", "open") : props.local ? packClass("PlayerCard", "frame", "local") : ""} ${props.class ?? ""}`}
      role="listitem"
      label={open() ? t("arena.card.searching") : props.name}
      description={props.stateText}
      current={props.local === true}
      data-compact={props.compact === true}
      data-open={open()}
    >
      <View class="@Layout.content relative size-slot group-data-compact/card:size-xxl">
        <View class={`size-full overflow-hidden flex-row items-center justify-center ${packClass("PlayerCard", "portrait", open() ? "open" : team())}`}>
          <Show when={!open() && (props.portrait ?? 0) != 0} fallback={
            <Icon class={`size-icon-art ${open() ? packClass("PlayerCard", "searching-icon") : packClass("PlayerCard", "portrait-icon")}`} name={open() ? "person" : (props.icon || "person")} />
          }>
            <Image class="size-full object-cover" src={props.portrait ?? 0} />
          </Show>
        </View>
        <Show when={!open() && props.host}>
          <View class="absolute -top-xs -start-xs size-icon-lg items-center justify-center" label={t("arena.lobby.host")}>
            <View class={`absolute inset-xxs ${packClass("PlayerCard", "host")}`} />
            <Icon class={`relative size-icon-xs ${packClass("PlayerCard", "host-icon")}`} name="crown" />
          </View>
        </Show>
      </View>
      <View class="@Layout.fill flex-col gap-y-1.5 min-w-0 group-data-compact/card:items-center group-data-compact/card:w-full">
        <Show when={!open()} fallback={
          <Text class={`@Layout.text ${packClass("PlayerCard", "searching")}`}>{t("arena.card.searching")}</Text>
        }>
          <Text class={`@Layout.text w-full truncate group-data-compact/card:text-center ${packClass("PlayerCard", "name")}`}>{props.name}</Text>
          <Show when={(props.rank ?? "") != "" || props.local}>
            <View class="flex-row items-center gap-x-1.5 min-w-0 max-w-full">
              <Show when={(props.rank ?? "") != ""}>
                <Icon class={`@Layout.content size-icon-sm ${packClass("PlayerCard", "rank-icon")}`} name={props.rankIcon || "star"} />
                <Text class={`@Layout.text truncate ${packClass("PlayerCard", "rank")}`}>{props.rank}</Text>
              </Show>
              <Show when={props.local}>
                <Text class={`@Layout.content whitespace-nowrap ${packClass("PlayerCard", "you")}`}>{t("arena.you")}</Text>
              </Show>
            </View>
          </Show>
        </Show>
      </View>
      <Show when={!open()}>
        <View class="@Layout.content flex-row items-center gap-x-2.5">
          <Show when={(props.stateText ?? "") != ""}>
            <Text class={`whitespace-nowrap ${packClass("PlayerCard", "state", state())}`}>{props.stateText}</Text>
          </Show>
          <View class={`size-icon-xxs ${packClass("PlayerCard", "mark", state())}`} cue="pop" cueKey={state() == "ready" ? 1 : 0} aria-hidden="true" />
        </View>
      </Show>
      <Show when={open() && props.onInvite}>
        <Button size="sm" variant="neutral" leadingIcon="plus" class="@Layout.content" label={t("arena.lobby.invite")} onPress={(e) => props.onInvite?.(e)}>
          {t("arena.lobby.invite")}
        </Button>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<PlayerCardProps>> = {
  default: { name: "Rhea", portrait: 0, icon: "sword", rank: "Gold II", rankIcon: "star", team: "a", state: "ready", stateText: "Ready", host: true, local: true },
  waiting: { name: "Kai", portrait: 0, icon: "shield", rank: "Platinum III", team: "b", state: "waiting", stateText: "Not ready", host: false, local: false },
  declined: { name: "Ana", portrait: 0, icon: "heart", rank: "", team: "a", state: "declined", stateText: "Declined", compact: true },
  open: { name: "", state: "open", onInvite: () => {} },
  overflow: { name: "Maximilian Vandenberghe-Okonkwo", icon: "crown", rank: "Grandmaster · 3,912 SR · Top 0.1%", rankIcon: "trophy", team: "b", state: "offline", stateText: "Disconnected", host: true },
};
