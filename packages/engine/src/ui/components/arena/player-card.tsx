import { Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./arena.en.strings.ts";

export interface ArenaPlayerCardProps {
  /** Classes applied last to the root. */
  class?: string;
  /** The player's name; empty with state open. */
  name?: string | undefined;
  /** The player's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon shown while no portrait is set; empty takes a person. */
  icon?: string;
  /** The rank as the game words it (Gold II, 1840 SR); empty hides the emblem. */
  rank?: string;
  /** The rank emblem's icon; empty takes a star. */
  rankIcon?: string;
  /** The player's side: a, b, or empty (or any other word) for none (its colour on the portrait rim). */
  team?: string;
  /** ready, waiting (default), declined, offline, or open (an empty seat, a searching plate): the light's and the word's colour. */
  state?: string;
  /** The state in words (Ready, Not ready, Waiting); empty hides the word, the light stays. */
  stateText?: string;
  /** The player hosts: a Host tag with a crown. Default false. */
  host?: boolean;
  /** The local player's card, lit and tagged You. Default false. */
  local?: boolean;
  /** A portrait-led upright card (ready checks, player strips) instead of the wide seat. Default false. */
  compact?: boolean;
  /** Fires when the player presses Invite, with the event; an open seat offers Invite only when this is given. */
  onInvite?: ((e: UiEvent) => void) | undefined;
}

/**
 * One player in a lobby, ready check or team list: their `name`, portrait,
 * rank, team and whether they are ready, or an open seat to invite someone to.
 * A player's seat card: the portrait in its team's rim, the name, the rank
 * on a hex emblem, Host and You tags, and a ready light that pops when the
 * game turns it ready. An open seat is a dim searching plate that offers
 * Invite when the game allows it. The game owns every state; read only
 * apart from Invite.
 *
 * Also known as: player slot, seat card, lobby card, party member, player tile, teammate card.
 */
export function ArenaPlayerCard(props: ArenaPlayerCardProps) {
  const open = () => props.state == "open";
  const team = () => (props.team == "a" || props.team == "b" ? props.team : "none");
  const state = () => props.state ?? "waiting";
  return (
    <View
      class={`group/card relative flex-row items-center gap-x-3 min-w-0 data-compact:flex-col data-compact:gap-x-0 data-compact:gap-y-2 data-compact:w-4xl ${packClass("ArenaPlayerCard", "frame")} ${open() ? packClass("ArenaPlayerCard", "frame", "open") : props.local ? packClass("ArenaPlayerCard", "frame", "local") : ""} ${props.class ?? ""}`}
      role="listitem"
      label={open() ? t("arena.card.searching") : props.name}
      description={props.stateText}
      current={props.local === true}
      data-compact={props.compact === true}
      data-open={open()}
    >
      <View class="@Layout.content relative size-art group-data-compact/card:size-xxl">
        <View class={`size-full ${packClass("ArenaPlayerCard", "portrait", team())}`}>
          <View class={`size-full overflow-hidden flex-row items-center justify-center ${packClass("ArenaPlayerCard", "portrait-ground")}`}>
            <Show when={!open() && (props.portrait ?? 0) != 0} fallback={
              <Icon class={`size-icon-display group-data-compact/card:size-icon-art ${open() ? packClass("ArenaPlayerCard", "searching-icon") : packClass("ArenaPlayerCard", "portrait-icon")}`} name={open() ? "person" : (props.icon || "person")} />
            }>
              <Image class="size-full object-cover" src={props.portrait ?? 0} />
            </Show>
          </View>
        </View>
        <Show when={!open()}>
          <View
            class={`absolute bottom-0 end-0 size-icon ${packClass("ArenaPlayerCard", "light", state())}`}
            cue="pop"
            cueKey={state() == "ready" ? 1 : 0}
            aria-hidden="true"
          />
        </Show>
      </View>
      <View class="@Layout.fill flex-col gap-y-1 group-data-compact/card:items-center group-data-compact/card:w-full">
        <Show when={!open()} fallback={
          <Text class={`@Layout.text ${packClass("ArenaPlayerCard", "searching")}`}>{t("arena.card.searching")}</Text>
        }>
          <Text class={`@Layout.text w-full truncate group-data-compact/card:text-center ${packClass("ArenaPlayerCard", "name")}`}>{props.name}</Text>
          <Show when={(props.rank ?? "") != ""}>
            <View class="flex-row items-center gap-x-1.5 min-w-0">
              <View class={`@Layout.content size-icon-xl flex-row items-center justify-center ${packClass("ArenaPlayerCard", "emblem")}`}>
                <Icon class={`size-icon-sm ${packClass("ArenaPlayerCard", "emblem-icon")}`} name={props.rankIcon || "star"} />
              </View>
              <Text class={`@Layout.text truncate ${packClass("ArenaPlayerCard", "rank")}`}>{props.rank}</Text>
            </View>
          </Show>
          <Show when={props.host || props.local}>
            <View class="flex-row flex-wrap gap-1">
              <Show when={props.host}>
                <View class={`flex-row items-center gap-x-1 ${packClass("ArenaPlayerCard", "tag", "host")}`}>
                  <Icon class="size-icon-xs" name="crown" />
                  <Text>{t("arena.lobby.host")}</Text>
                </View>
              </Show>
              <Show when={props.local}>
                <Text class={packClass("ArenaPlayerCard", "tag", "you")}>{t("arena.you")}</Text>
              </Show>
            </View>
          </Show>
        </Show>
      </View>
      <Show when={!open() && (props.stateText ?? "") != ""}>
        <Text
          class={`@Layout.content whitespace-nowrap ${packClass("ArenaPlayerCard", "state", state())}`}
          cue="pop"
          cueKey={state() == "ready" ? 1 : 0}
        >
          {props.stateText}
        </Text>
      </Show>
      <Show when={open() && props.onInvite}>
        <Button size="sm" variant="neutral" leadingIcon="plus" class="@Layout.content" label={t("arena.lobby.invite")} onPress={(e) => props.onInvite?.(e)}>
          {t("arena.lobby.invite")}
        </Button>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaPlayerCardProps>> = {
  default: { name: "Rhea", portrait: 0, icon: "sword", rank: "Gold II", rankIcon: "star", team: "a", state: "ready", stateText: "Ready", host: true, local: true },
  waiting: { name: "Kai", portrait: 0, icon: "shield", rank: "Platinum III", team: "b", state: "waiting", stateText: "Not ready", host: false, local: false },
  declined: { name: "Ana", portrait: 0, icon: "heart", rank: "", team: "a", state: "declined", stateText: "Declined", compact: true },
  open: { name: "", state: "open", onInvite: () => {} },
  overflow: { name: "Maximilian Vandenberghe-Okonkwo", icon: "crown", rank: "Grandmaster · 3,912 SR · Top 0.1%", rankIcon: "trophy", team: "b", state: "offline", stateText: "Disconnected", host: true },
};
