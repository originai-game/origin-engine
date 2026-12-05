import { For, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { EmptyState } from "../base/empty-state";
import { PlayerCard } from "./player-card";
import "./arena.en.strings.ts";

export interface LobbySlot {
  /** The seat's key, reported back with invite. */
  id: string;
  /** The seat's side: a or b puts it in that team's column; empty seats every seat in one roster. Once any seat has a team, a seat without a or b is not shown. */
  team?: string;
  /** The seat's player; empty when open. */
  name?: string;
  /** The seat's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** The seat's player's icon, shown while no portrait is set. */
  icon?: string;
  /** The player's rank as the game words it (Gold II); empty hides the emblem. */
  rank?: string;
  /** The rank emblem's icon; empty takes a star. */
  rankIcon?: string;
  /** The seat is free: a searching plate. Default false. */
  open?: boolean;
  /** The seat's player hosts. Default false. */
  host?: boolean;
  /** The seat's player is ready (its light turns on and pops); otherwise it reads Not ready. Default false. */
  ready?: boolean;
  /** The seat is the local player's: lit and tagged You. Default false. */
  local?: boolean;
}

export interface LobbyProps {
  /** Classes applied last to the root. */
  class?: string;
  /** The lobby's heading (the match's name); empty takes the kit's (Lobby). */
  title?: string;
  /** A line under the heading as the game words it (Ranked · 2 v 2, Waiting for the host); empty hides it. */
  detail?: string;
  /** The first team's name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second team's name; empty takes the kit's (Red team). */
  nameB?: string;
  /** The time before the match starts as the game words it (0:12); empty hides the countdown. */
  countdown?: string;
  /** The lobby's seats in the game's order. */
  slots?: ReadonlyArray<LobbySlot>;
  /** Open seats offer Invite (false: they only search). Default false. */
  canInvite?: boolean;
  /** The local player is ready: the button reads Cancel ready (unready) instead of Ready up (ready). Default false. */
  isReady?: boolean;
  /** The ready button is offered (false: disabled). Default false. */
  canReady?: boolean;
  /** The local player hosts: Start match is shown. Default false. */
  isHost?: boolean;
  /** Start match is offered (false: disabled; the game decides when the match can start). Default false. */
  canStart?: boolean;
  /** Fires when the player presses Invite on an open seat, with the event and the seat's id. */
  onInvite?: (e: UiEvent, id: string) => void;
  /** Fires when the player presses Ready up (or uses the details action) while not ready and canReady, with the event. */
  onReady?: (e: UiEvent) => void;
  /** Fires when the player presses Cancel ready (or uses the details action) while ready and canReady, with the event. */
  onUnready?: (e: UiEvent) => void;
  /** Fires when the host presses Start match while canStart, with the event. */
  onStart?: (e: UiEvent) => void;
}

const ACTION = "@Layout.content min-w-action max-w-full @max-xxl/lobby-body:@Layout.fill @max-xxl/lobby-body:min-w-0";

function Column(props: { team: "a" | "b" | "none"; name: string; slots: ReadonlyArray<LobbySlot>; canInvite: boolean; onInvite?: ((e: UiEvent, id: string) => void) | undefined }) {
  const side = () => (props.team === "none" ? undefined : props.team);
  return (
    <View class="@Layout.fill flex-col gap-y-2 min-w-0 @max-xxl/lobby-body:@Layout.content" role="group" label={props.name}>
      <Show when={props.team != "none"}>
        <View class="flex-col gap-y-1.5 w-full">
          <View class="flex-row items-center gap-x-2 w-full">
            <View class={`@Layout.content size-dot-lg ${packClass("Lobby", "team-mark", side())}`} />
            <Text role="heading" level={3} class={`@Layout.fill truncate ${packClass("Lobby", "team", side())}`}>{props.name}</Text>
            <Text class={`@Layout.content whitespace-nowrap ${packClass("Lobby", "team-count")}`}>{t("arena.lobby.seats", { taken: props.slots.filter((s) => !s.open).length, total: props.slots.length })}</Text>
          </View>
          <View class={`w-full ${packClass("Lobby", "rule")}`} />
        </View>
      </Show>
      <View class={`${props.team == "none" ? "grid grid-cols-2 gap-2 @max-xxl/lobby-body:grid-cols-1" : "flex-col gap-y-2"} ${packClass("List", "cascade")}`} role="list" label={props.name}>
        <For each={props.slots} key={(s) => s.id}>
          {(s) => (
            <PlayerCard
              class={packClass("List", "item")}
              name={s().name ?? ""}
              portrait={s().portrait ?? 0}
              icon={s().icon ?? ""}
              rank={s().rank ?? ""}
              rankIcon={s().rankIcon ?? ""}
              team={props.team == "none" ? "" : props.team}
              state={s().open ? "open" : s().ready ? "ready" : "waiting"}
              stateText={s().open ? "" : s().ready ? t("arena.lobby.ready") : t("arena.lobby.notReady")}
              host={s().host === true}
              local={s().local === true}
              onInvite={s().open && props.canInvite ? (e) => props.onInvite?.(e, s().id) : undefined}
            />
          )}
        </For>
      </View>
    </View>
  );
}

/**
 * Shows who has joined a match and who is ready before it starts, from the
 * seats in `slots` by team, and lets the player ready up, invite and, as host, start.
 * A lobby window: the match's name on the band with its mode and map line
 * as the kicker and the countdown at the band's end when the game runs
 * one; the seats as plates in team columns facing across a VS (or one
 * roster when the seats have no team), each with its portrait, rank, the
 * host's crown emblem and a ready diamond that turns gilt and pops when the
 * game turns it on; an open seat is a sunk well offering Invite. The foot
 * band counts who is ready and holds Ready up or Cancel ready (keyed to the
 * details action, X or pad Y) and, for the host, Start match. The game
 * decides who is ready and when the match can start.
 *
 * Also known as: pregame lobby, match lobby, party lobby, waiting room, team lobby, game room.
 */
export function Lobby(props: LobbyProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.lobby.title");
  const slots = () => props.slots ?? [];
  const teamed = () => slots().some((s) => s.team == "a" || s.team == "b");
  const shown = () => (teamed() ? slots().filter((s) => s.team == "a" || s.team == "b") : slots());
  const nameA = () => props.nameA || t("arena.team.a");
  const nameB = () => props.nameB || t("arena.team.b");
  const ready = (e: UiEvent) => { if (props.canReady) (props.isReady ? props.onUnready : props.onReady)?.(e); };
  return (
    <Panel
      class={`@container/lobby-body w-full h-full max-w-full ${props.class ?? ""}`}
      icon="team"
      title={heading()}
      subtitle={props.detail ?? ""}
      headerActions={(props.countdown ?? "") != "" ? () => (
        <View class="flex-row items-center gap-x-3" role="timer" label={t("arena.lobby.startsIn")}>
          <Text class={`whitespace-nowrap ${packClass("Lobby", "countdown-label")}`}>{t("arena.lobby.startsIn")}</Text>
          <Text class={packClass("Lobby", "countdown")} cue="beat" cueKey={props.countdown} sound="countdown">{props.countdown}</Text>
        </View>
      ) : undefined}
      footer={() => (
        <View class="flex-row flex-wrap items-center gap-x-4 gap-y-2 w-full" onAction={{ details: ready }}>
          <Show when={shown().length}>
            <View class="@Layout.content flex-row items-center gap-x-2">
              <Text class={packClass("Lobby", "ready-count")}>{t("arena.lobby.readyCount", { ready: shown().filter((s) => !s.open && s.ready).length, total: shown().filter((s) => !s.open).length })}</Text>
            </View>
          </Show>
          <View class="@Layout.content ms-auto flex-row flex-wrap justify-end gap-3 max-w-full @max-xxl/lobby-body:w-full" role="group" label={heading()}>
            <Show when={props.isHost}>
              <Button size="lg" variant={props.canStart ? "primary" : "neutral"} class={ACTION} label={t("arena.lobby.start")} disabled={!(props.canStart ?? false)} onPress={(e) => props.onStart?.(e)}>
                <Text>{t("arena.lobby.start")}</Text>
              </Button>
            </Show>
            <Button
              size="lg"
              variant={props.isReady || (props.isHost && props.canStart) ? "neutral" : "primary"}
              class={ACTION}
              action="details"
              label={props.isReady ? t("arena.lobby.unready") : t("arena.lobby.readyUp")}
              pressed={props.isReady === true}
              disabled={!(props.canReady ?? false)}
              onPress={ready}
            >
              <Text>{props.isReady ? t("arena.lobby.unready") : t("arena.lobby.readyUp")}</Text>
            </Button>
          </View>
        </View>
      )}
    >
      <Show when={slots().length} fallback={<EmptyState icon="people" title={t("arena.lobby.empty")} />}>
        <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="flex-row items-start gap-x-5 w-full pb-2 @max-xxl/lobby-body:flex-col @max-xxl/lobby-body:items-stretch @max-xxl/lobby-body:gap-y-4">
          <Show when={teamed()} fallback={
            <Column team="none" name={t("arena.lobby.players")} slots={slots()} canInvite={props.canInvite === true} onInvite={props.onInvite} />
          }>
            <Column team="a" name={nameA()} slots={slots().filter((s) => s.team == "a")} canInvite={props.canInvite === true} onInvite={props.onInvite} />
            <View class="@Layout.content self-stretch flex-col items-center justify-center gap-y-2 pt-8 @max-xxl/lobby-body:flex-row @max-xxl/lobby-body:pt-0" aria-hidden="true">
              <View class={`size-dot-lg ${packClass("Lobby", "vs-mark")}`} />
              <Text class={packClass("Lobby", "vs")}>{t("arena.versus.vs")}</Text>
              <View class={`size-dot-lg ${packClass("Lobby", "vs-mark")}`} />
            </View>
            <Column team="b" name={nameB()} slots={slots().filter((s) => s.team == "b")} canInvite={props.canInvite === true} onInvite={props.onInvite} />
          </Show>
        </Scroll>
      </Show>
    </Panel>
  );
}


export const fixtures: Record<string, Partial<LobbyProps>> = {
  default: { title: "", detail: "Ranked · 3 v 3 · Foundry", nameA: "", nameB: "", countdown: "0:24", canInvite: true, isReady: false, canReady: true, isHost: true, canStart: false, slots: [
    { id: "a1", team: "a", name: "Rhea", portrait: 0, icon: "sword", rank: "Gold II", host: true, ready: false, local: true },
    { id: "a2", team: "a", name: "Kai", portrait: 0, icon: "shield", rank: "Platinum III", rankIcon: "gem", ready: true },
    { id: "a3", team: "a", open: true },
    { id: "b1", team: "b", name: "Rook", portrait: 0, icon: "bolt", rank: "Gold I", ready: true },
    { id: "b2", team: "b", name: "Wren", portrait: 0, icon: "leaf", rank: "Silver I", ready: false },
    { id: "b3", team: "b", open: true },
  ] },
  ready: { title: "Iron Wolves vs Ember Court", detail: "Custom · 3 v 3", nameA: "Iron Wolves", nameB: "Ember Court", countdown: "0:05", canInvite: false, isReady: true, canReady: true, isHost: true, canStart: true, slots: [
    { id: "a1", team: "a", name: "Rhea", icon: "sword", rank: "Gold II", host: true, ready: true, local: true },
    { id: "a2", team: "a", name: "Kai", icon: "shield", rank: "Platinum III", rankIcon: "gem", ready: true },
    { id: "a3", team: "a", name: "Ana", icon: "heart", rank: "Gold IV", ready: true },
    { id: "b1", team: "b", name: "Rook", icon: "bolt", rank: "Gold I", ready: true },
    { id: "b2", team: "b", name: "Wren", icon: "leaf", rank: "Silver I", ready: true },
    { id: "b3", team: "b", name: "Quill", icon: "star", rank: "Gold III", ready: true },
  ] },
  party: { title: "Party", detail: "Waiting for the host", countdown: "", canInvite: false, isReady: true, canReady: true, isHost: false, canStart: false, slots: [
    { id: "s1", name: "Kai", icon: "shield", rank: "Platinum III", host: true, ready: false },
    { id: "s2", name: "Rhea", icon: "sword", rank: "Gold II", ready: true, local: true },
    { id: "s3", name: "Ana", icon: "heart", rank: "Gold IV", ready: true },
    { id: "s4", open: true },
  ] },
  disabled: { title: "", detail: "Matchmaking is down for maintenance", canInvite: false, isReady: false, canReady: false, isHost: true, canStart: false, slots: [
    { id: "s1", name: "Rhea", icon: "sword", rank: "Gold II", host: true, ready: false, local: true },
    { id: "s2", open: true },
  ] },
  overflow: { title: "Championship Series · Grand Finals · Deciding match lobby", detail: "Custom · 5 v 5 · Draft pick · Tournament rules · Spectators allowed", nameA: "The Unbroken Wardens of the Ninefold Gate", nameB: "Ember Court Invitational Reserve", countdown: "12:59", canInvite: true, isReady: false, canReady: true, isHost: true, canStart: false, slots: [
    { id: "a1", team: "a", name: "Maximilian Vandenberghe-Okonkwo", icon: "crown", rank: "Grandmaster · 3,912 SR", rankIcon: "trophy", host: true, ready: true },
    { id: "a2", team: "a", name: "Rhea", icon: "sword", rank: "Diamond I", ready: false, local: true },
    { id: "a3", team: "a", name: "Ana", icon: "heart", rank: "Diamond II", ready: true },
    { id: "a4", team: "a", name: "Kai", icon: "shield", rank: "Diamond III", ready: false },
    { id: "a5", team: "a", open: true },
    { id: "b1", team: "b", name: "Abernathy-Whitcombe", icon: "bolt", rank: "Grandmaster", ready: true },
    { id: "b2", team: "b", name: "Wren", icon: "leaf", rank: "Master", ready: false },
    { id: "b3", team: "b", name: "Jo", icon: "music", rank: "Master", ready: true },
    { id: "b4", team: "b", open: true },
    { id: "b5", team: "b", open: true },
  ] },
};
