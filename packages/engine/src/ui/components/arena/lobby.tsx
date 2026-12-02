import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./arena.en.strings.ts";

export interface LobbySlot {
  /** The seat's key, reported back with invite. */
  id: string;
  /** The seat's player; empty when open. */
  name?: string;
  /** The seat's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** The seat's player's icon, shown while no portrait is set. */
  icon?: string;
  /** The seat is free. */
  open?: boolean;
  /** The seat's player hosts. */
  host?: boolean;
  /** The seat's player is ready, in words (Ready or Not ready). */
  ready?: boolean;
  /** The seat is the local player's. */
  local?: boolean;
}

export interface ArenaLobbyProps {
  /** Classes applied last to the root. */
  class?: string;
  /** The lobby's heading (the match's name); empty takes the kit's (Lobby). */
  title?: string;
  /** A line beside the heading as the game words it (Ranked · 2 v 2, Waiting for the host); empty hides it. */
  detail?: string;
  /** The lobby's seats in the game's order. */
  slots?: ReadonlyArray<LobbySlot>;
  /** Open seats offer Invite (false: they read Open slot only). */
  canInvite?: boolean;
  /** The local player is ready: the button reads Cancel ready (unready) instead of Ready up (ready). */
  isReady?: boolean;
  /** The ready button is offered (false: disabled). */
  canReady?: boolean;
  /** The local player hosts: Start match is shown. */
  isHost?: boolean;
  /** Start match is offered (false: disabled; the game decides when the match can start). */
  canStart?: boolean;
  /** Invite to an open seat. */
  onInvite?: (e: UiEvent, id: string) => void;
  /** Ready up. */
  onReady?: (e: UiEvent) => void;
  /** Cancel ready. */
  onUnready?: (e: UiEvent) => void;
  /** The host starts the match. */
  onStart?: (e: UiEvent) => void;
}

/**
 * The pre-match lobby: a heading and the match's line, one row per seat
 * (portrait, name, Host, You, and Ready or Not ready in words), an open
 * seat reading Open slot with an Invite button (invite, the seat's key),
 * and the local player's actions: Ready up (ready; also the details
 * action, X or pad Y) or Cancel ready (unready), and for the host Start
 * match (start), disabled until the game allows it. The game owns seats,
 * readiness and when a match may start. Approximations: the portraits'
 * octagon edge is rounded, the scroll fade at the list's foot is
 * dropped, and a long word wraps without breaking.
 */
const CARD = `w-full max-h-full flex-col gap-y-3 ${packClass("Panel", "frame")}`;
const BUTTON = `flex-row flex-wrap items-center justify-center gap-x-1 min-w-action max-w-full ${packClass("ArenaLobby", "button")} @max-reflow/lobby-body:@Layout.action`;
const KEYCAP = `@Layout.content pointer-coarse:hidden ${packClass("ArenaLobby", "keycap")}`;
const PORTRAIT = `@Layout.content size-touch p-0.75 @max-reflow/lobby-body:size-control ${packClass("Avatar", "frame")}`;
const SEAT = "flex-row flex-wrap items-center gap-x-2 gap-y-1 min-h-control py-1.5 px-sm @max-reflow/lobby-body:min-h-control-sm @max-reflow/lobby-body:py-1";

/**
 * A match lobby: its heading and detail line, the seats in the game's order
 * (open seats offer Invite), the local player's Ready up or Cancel ready,
 * and Start match for the host. The game decides who is ready and when the
 * match can start.
 */
export function ArenaLobby(props: ArenaLobbyProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.lobby.title");
  const slots = () => props.slots ?? [];
  return (
    <View class={`@container/lobby-body @Layout.pane max-w-full ${CARD} ${props.class ?? ""}`} label={heading()}>
      <View class="flex-row flex-wrap items-baseline gap-x-3 gap-y-1">
        <Text class={`@Layout.text ${packClass("ArenaLobby", "heading")}`}>{heading()}</Text>
        <Show when={(props.detail ?? "") != ""}>
          <Text class={`@Layout.text ${packClass("ArenaLobby", "detail")}`}>{props.detail}</Text>
        </Show>
      </View>
      <Show when={slots().length} fallback={
        <EmptyState icon="people" title={t("arena.lobby.empty")} />
      }>
        <Scroll class={packClass("ArenaLobby", "list")}>
          <View class="flex-col gap-y-1" role="list" label={t("arena.lobby.players")}>
            <For each={slots()} key={(s) => s.id}>
              {(s) => (
                <View
                  class={`${SEAT} ${s().open ? packClass("Row", "frame", "muted") : s().local ? packClass("Row", "frame", "selected") : packClass("Row", "frame")}`}
                  role="listitem"
                  label={s().open ? t("arena.lobby.open") : s().name}
                >
                  <View class={`${PORTRAIT} ${s().open ? packClass("ArenaLobby", "portrait", "open") : ""}`}>
                    <View class={`size-full ${packClass("ArenaLobby", "portrait-ground")} flex-row items-center justify-center overflow-hidden`}>
                      <Show when={(s().portrait ?? 0) != 0 && !s().open} fallback={
                        <Icon class={s().open ? `size-icon-lg ${packClass("ArenaLobby", "portrait-icon", "open")}` : `size-icon-lg ${packClass("ArenaLobby", "portrait-icon", "taken")}`} name={s().open ? "plus" : (s().icon ?? "")} />
                      }>
                        <Image class="size-full object-cover" src={s().portrait ?? 0} />
                      </Show>
                    </View>
                  </View>
                  <View class="@Layout.fill flex-col gap-y-0.5 @max-reflow/lobby-body:w-xxl">
                    <Text class={`text-start ${packClass("ArenaLobby", "name")} ${s().open ? packClass("ArenaLobby", "name", "open") : packClass("ArenaLobby", "name", "taken")}`}>{s().open ? t("arena.lobby.open") : s().name}</Text>
                    <Show when={s().host || s().local}>
                      <View class="flex-row flex-wrap gap-x-1 gap-y-0.5">
                        <Show when={s().host}>
                          <Badge tone="gold" variant="solid">{t("arena.lobby.host")}</Badge>
                        </Show>
                        <Show when={s().local}>
                          <Badge tone="accent" variant="solid">{t("arena.you")}</Badge>
                        </Show>
                      </View>
                    </Show>
                  </View>
                  <Show when={!s().open}>
                    <View
                      class={`flex-row items-center gap-x-1 whitespace-nowrap ${packClass("ArenaLobby", "state")} @max-reflow/lobby-body:ms-auto ${s().ready ? packClass("ArenaLobby", "state", "ready") : packClass("ArenaLobby", "state", "waiting")}`}
                    >
                      <Icon class="size-icon-sm" name={s().ready ? "check" : "clock"} />
                      <Text class="whitespace-nowrap">{s().ready ? t("arena.lobby.ready") : t("arena.lobby.notReady")}</Text>
                    </View>
                  </Show>
                  <Show when={s().open && props.canInvite}>
                    <Button
                      size="sm"
                      variant="neutral"
                      leadingIcon="plus"
                      class="@Layout.content @max-reflow/lobby-body:ms-auto"
                      label={t("arena.lobby.invite")}
                      onPress={(e) => props.onInvite?.(e, s().id)}
                    >
                      {t("arena.lobby.invite")}
                    </Button>
                  </Show>
                </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>
      <Toolbar class="@Layout.content flex-row flex-wrap justify-end gap-x-1 gap-y-1" label={heading()}>
        <Show when={props.isReady} fallback={
          <Button class={BUTTON} label={t("arena.lobby.readyUp")} disabled={!(props.canReady ?? false)} onPress={(e) => props.onReady?.(e)} onAction={{ details: (e) => { if (props.canReady) props.onReady?.(e); } }}>
            <Text class={KEYCAP} glyph="details" />
            <Text class={packClass("ArenaLobby", "button-label")}>{t("arena.lobby.readyUp")}</Text>
          </Button>
        }>
          <Button class={BUTTON} label={t("arena.lobby.unready")} disabled={!(props.canReady ?? false)} onPress={(e) => props.onUnready?.(e)} onAction={{ details: (e) => { if (props.canReady) props.onUnready?.(e); } }}>
            <Text class={KEYCAP} glyph="details" />
            <Text class={packClass("ArenaLobby", "button-label")}>{t("arena.lobby.unready")}</Text>
          </Button>
        </Show>
        <Show when={props.isHost}>
          <Button variant="primary"
            class={BUTTON}
            label={t("arena.lobby.start")}
            disabled={!(props.canStart ?? false)}
            onPress={(e) => props.onStart?.(e)}
          >
            <Text class={packClass("ArenaLobby", "button-label")}>{t("arena.lobby.start")}</Text>
          </Button>
        </Show>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaLobbyProps>> = {
  default: {"title":"","detail":"Ranked · 2 v 2","canInvite":true,"isReady":false,"canReady":true,"isHost":true,"canStart":false,"slots":[{"id":"s1","name":"Rhea","portrait":0,"icon":"sword","open":false,"host":true,"ready":false,"local":true},{"id":"s2","name":"Kai","portrait":0,"icon":"shield","open":false,"host":false,"ready":true,"local":false},{"id":"s3","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false},{"id":"s4","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false}]},
  full: {"title":"","detail":"","canInvite":true,"isReady":true,"canReady":true,"isHost":true,"canStart":true,"slots":[{"id":"s1","name":"Rhea","portrait":0,"icon":"sword","open":false,"host":true,"ready":true,"local":true},{"id":"s2","name":"Kai","portrait":0,"icon":"shield","open":false,"host":false,"ready":true,"local":false},{"id":"s3","name":"Ana","portrait":0,"icon":"heart","open":false,"host":false,"ready":true,"local":false},{"id":"s4","name":"Rook","portrait":0,"icon":"bolt","open":false,"host":false,"ready":true,"local":false}]},
  guest: {"title":"","detail":"Waiting for the host","canInvite":false,"isReady":true,"canReady":true,"isHost":false,"canStart":false,"slots":[{"id":"s1","name":"Kai","portrait":0,"icon":"shield","open":false,"host":true,"ready":false,"local":false},{"id":"s2","name":"Rhea","portrait":0,"icon":"sword","open":false,"host":false,"ready":true,"local":true},{"id":"s3","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false}]},
  disabled: {"title":"","detail":"Matchmaking is down for maintenance","canInvite":false,"isReady":false,"canReady":false,"isHost":true,"canStart":false,"slots":[{"id":"s1","name":"Rhea","portrait":0,"icon":"sword","open":false,"host":true,"ready":false,"local":true},{"id":"s2","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false}]},
  overflow: {"title":"Championship Series · Grand Finals · Deciding match lobby","detail":"Custom · 5 v 5 · Draft pick · Tournament rules · Spectators allowed","canInvite":true,"isReady":false,"canReady":true,"isHost":true,"canStart":false,"slots":[{"id":"s1","name":"Maximilian Vandenberghe-Okonkwo","portrait":0,"icon":"crown","open":false,"host":true,"ready":true,"local":false},{"id":"s2","name":"Rhea","portrait":0,"icon":"sword","open":false,"host":false,"ready":false,"local":true},{"id":"s3","name":"Ana","portrait":0,"icon":"heart","open":false,"host":false,"ready":true,"local":false},{"id":"s4","name":"Kai","portrait":0,"icon":"shield","open":false,"host":false,"ready":false,"local":false},{"id":"s5","name":"Jo","portrait":0,"icon":"music","open":false,"host":false,"ready":true,"local":false},{"id":"s6","name":"Abernathy-Whitcombe","portrait":0,"icon":"bolt","open":false,"host":false,"ready":true,"local":false},{"id":"s7","name":"Wren","portrait":0,"icon":"leaf","open":false,"host":false,"ready":false,"local":false},{"id":"s8","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false},{"id":"s9","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false},{"id":"s10","name":"","portrait":0,"icon":"","open":true,"host":false,"ready":false,"local":false}]},
};
