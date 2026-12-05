import { For, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { ArenaPlayerCard } from "./player-card";
import "./ready.en.strings.ts";

export interface ReadyPlayer {
  /** The player's key: a card keeps its node while it stays in the list. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** ready, declined, offline, or pending (empty or any other word), each in words on the card. Order belongs to the game. */
  state?: string;
  /** The player's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon shown while no portrait is set; empty takes a person. */
  icon?: string;
  /** The player's side: a or b colours the portrait rim; empty for none. */
  team?: string;
  /** The local player's card, lit and tagged You. Default false. */
  local?: boolean;
}

export interface ArenaReadyProps {
  /** Classes applied last to the root. */
  class?: string;
  /** Heading; empty uses Ready check (Match found reads well too). */
  title?: string;
  /** Match or reason line; empty hides it. */
  detail?: string;
  /** Game-owned time remaining (12); empty hides it. This component never starts or expires a timer. */
  timeText?: string;
  /** The players asked, as upright cards; none shows No players yet and disables both actions. */
  players?: ReadonlyArray<ReadyPlayer>;
  /** Local response: ready, declined or pending (empty). Both buttons remain available to change a response while canRespond. */
  response?: string;
  /** The game allows a local response. False disables both actions. Default true. */
  canRespond?: boolean;
  /** The check has ended; no more responses. timeText is hidden and Ready check ended shows. Default false. */
  closed?: boolean;
  /** Waiting for participants; stale cards are hidden and responses disabled. Default false. */
  loading?: boolean;
  /** Fires when the player presses Ready, with the event; disabled while the player cannot respond. */
  onAccept?: (e: UiEvent) => void;
  /** Fires when the player presses Decline, with the event; disabled while the player cannot respond. */
  onDecline?: (e: UiEvent) => void;
}

const ACTION = "@Layout.content min-w-6xl min-h-header max-w-full @max-reflow/ready-body:@Layout.action @max-reflow/ready-body:min-w-0";

/**
 * Asks every player to accept a found match before it starts, from `players`
 * and their answers and the game's time left, with Ready and Decline.
 * A ready check as a match-found moment: the heading and line over a big
 * countdown (it beats as the game's time ticks), the players as upright
 * portrait cards whose lights pop when the game turns them ready, and a
 * big gold Ready beside Decline. It never starts or expires a timer; the
 * game closes the check and owns every answer.
 *
 * Also known as: ready check, match found, accept match, queue pop, match accept, confirm match.
 */
export function ArenaReady(props: ArenaReadyProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("ready.title");
  const players = () => props.players ?? [];
  const canAct = () => (props.canRespond ?? true) && !props.closed && !props.loading && players().length > 0;
  const word = (s: string) => s == "ready" ? t("ready.accepted") : s == "declined" ? t("ready.declined") : s == "offline" ? t("ready.offline") : t("ready.pending");
  return (
    <View class={`@container/ready-body w-full max-w-pane-xl max-h-full flex-col items-center gap-y-4 ${packClass("ArenaReady", "root")} ${props.class ?? ""}`} label={heading()} busy={props.loading}>
      <Text role="heading" level={2} class={`text-center ${packClass("ArenaReady", "heading")}`} sound="notify">{heading()}</Text>
      <Show when={(props.detail ?? "") != ""}>
        <Text class={`text-center ${packClass("ArenaReady", "detail")}`}>{props.detail}</Text>
      </Show>
      <Show when={props.closed} fallback={
        <Show when={(props.timeText ?? "") != ""}>
          <View class={`flex-row items-center justify-center ${packClass("ArenaReady", "clock")}`}>
            <Text class={packClass("ArenaReady", "time")} role="timer" cue="beat" cueKey={props.timeText} sound="tick">{props.timeText}</Text>
          </View>
        </Show>
      }>
        <Text class={`text-center ${packClass("ArenaReady", "closed")}`} role="status" cue="stamp">{t("ready.closed")}</Text>
      </Show>
      <Show when={props.loading} fallback={
        <Show when={players().length} fallback={<Text class={`text-center ${packClass("ArenaReady", "note")}`} role="status">{t("ready.empty")}</Text>}>
          <View class={`flex-row flex-wrap justify-center gap-3 w-full ${packClass("List", "cascade")}`} role="list" label={t("ready.players")}>
            <For each={players()} key={(p) => p.id}>
              {(p) => (
                <ArenaPlayerCard
                  class={packClass("List", "item")}
                  compact={true}
                  name={p().name}
                  portrait={p().portrait ?? 0}
                  icon={p().icon ?? ""}
                  team={p().team ?? ""}
                  state={p().state == "ready" ? "ready" : p().state == "declined" ? "declined" : p().state == "offline" ? "offline" : "waiting"}
                  stateText={word(p().state ?? "")}
                  local={p().local === true}
                />
              )}
            </For>
          </View>
        </Show>
      }>
        <Text class={`text-center ${packClass("ArenaReady", "note")}`} role="status">{t("ready.loading")}</Text>
      </Show>
      <Toolbar class="@Layout.content self-center flex-row flex-wrap justify-center gap-3 max-w-full" label={heading()}>
        <Button size="lg" variant="primary" class={ACTION} label={t("ready.accept")} pressed={props.response == "ready"} disabled={!canAct()} onPress={(e) => props.onAccept?.(e)} data-selected={props.response == "ready"}>
          <Text class={packClass("ArenaReady", "button")}>{t("ready.accept")}</Text>
        </Button>
        <Button size="lg" variant="neutral" class={ACTION} label={t("ready.decline")} pressed={props.response == "declined"} disabled={!canAct()} onPress={(e) => props.onDecline?.(e)} data-selected={props.response == "declined"}>
          <Text class={packClass("ArenaReady", "button")}>{t("ready.decline")}</Text>
        </Button>
      </Toolbar>
    </View>
  );
}

const FIVE: ReadyPlayer[] = [
  { id: "rhea", name: "Rhea", state: "ready", icon: "sword", team: "a", local: true },
  { id: "kai", name: "Kai", state: "ready", icon: "shield", team: "a" },
  { id: "ana", name: "Ana", state: "pending", icon: "heart", team: "a" },
  { id: "rook", name: "Rook", state: "ready", icon: "bolt", team: "b" },
  { id: "wren", name: "Wren", state: "pending", icon: "leaf", team: "b" },
];

export const fixtures: Record<string, Partial<ArenaReadyProps>> = {
  default: { title: "Match found", detail: "Ranked · Foundry", timeText: "12", players: FIVE, response: "", canRespond: true, closed: false, loading: false },
  selected: { title: "Match found", timeText: "7", players: FIVE.map((p) => ({ ...p, state: p.id == "wren" ? "pending" : "ready" })), response: "ready" },
  declined: { detail: "Ranked · Foundry", timeText: "4", players: FIVE.map((p) => (p.id == "ana" ? { ...p, state: "declined" } : p.id == "wren" ? { ...p, state: "offline" } : p)), response: "ready" },
  disabled: { canRespond: false, detail: "Only joined players can respond", timeText: "9", players: FIVE },
  closed: { closed: true, detail: "One player declined. Returning to queue.", response: "declined", players: FIVE.map((p) => (p.id == "ana" ? { ...p, state: "declined" } : p)) },
  loading: { loading: true, timeText: "15" },
  overflow: { title: "Championship Series · Grand Final ready check", detail: "A response is needed from every player before the tournament can continue", timeText: "30", players: [{ id: "long", name: "Maximilian Vandenberghe-Okonkwo", state: "pending", icon: "crown", team: "a" }, { id: "offline", name: "Abernathy-Whitcombe", state: "offline", icon: "bolt", team: "b" }, ...FIVE] },
};
