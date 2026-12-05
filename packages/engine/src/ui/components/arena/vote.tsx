import { For, Icon, Image, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./vote.en.strings.ts";

export interface VoteOption {
  /** Its stable key, reported back with choose. */
  id: string;
  /** What the map or mode is called. */
  name: string;
  /** The map's picture (og.load.texture; 0 shows the icon on the card's art ground). */
  image?: Texture | 0;
  /** An icon of the style's atlas, shown while no image is set; empty is none. */
  icon?: string;
  /** A line about it (Close quarters · 2 v 2); empty hides it. */
  detail?: string;
  /** The votes so far, a count; the game counts them. Default 0. */
  votes?: number;
  /** Its share of the votes cast, 0 to 1, as the game counts it (the card's fill bar); negative hides the bar. */
  share?: number;
  /** It cannot be chosen: the card is marked refused and disabled. Default false. */
  disabled?: boolean;
  /** Why it cannot be chosen (Not installed), with a lock, shown only while disabled; empty hides it. */
  reason?: string;
}

export interface ArenaVoteProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Map vote. */
  title?: string;
  /** Voting rules or a disabled reason, supplied by the game; empty hides it. */
  detail?: string;
  /** Game-owned time remaining (18); empty hides it. Hidden once closed. */
  timeText?: string;
  /** The choices. choose reports the stable id, never the index. */
  options?: ReadonlyArray<VoteOption>;
  /** The local vote's option id; empty means no vote. A press reports choose but does not change it locally. */
  selected?: string;
  /** The winning option id, supplied by the game. Shown only when closed; empty means no announced result. */
  winner?: string;
  /** Whether the local player can vote or change a vote. Default true. */
  canVote?: boolean;
  /** Voting is over; cards remain readable but disabled, and Voting ended replaces the time. Default false. */
  closed?: boolean;
  /** Waiting for options; hides stale cards and disables voting. Default false. */
  loading?: boolean;
  /** Fires when the player presses an option's card, with the event and its id; disabled while they cannot vote, once closed, or for a refused option. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * Lets players vote for the next map or mode and see the tally, from
 * `options` with their votes and share, the player's vote and the winner.
 * A map or mode vote as a row of big map cards: each card's art (or icon)
 * with its name and line on a plate, the live vote count in a big figure
 * that rolls and beats as the game's tally changes, and a bar of its share.
 * The player's vote is ringed and tagged, the winner stamps in gold once
 * the game closes the vote, a refused card shows why. A countdown beats
 * as the game's time ticks. It reports onChoose with the option's id; the
 * game counts the votes and names the winner.
 *
 * Also known as: map vote, mode vote, next map, map select, poll, vote screen.
 */
export function ArenaVote(props: ArenaVoteProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("vote.title");
  const options = () => props.options ?? [];
  return (
    <View class={`@container/vote-body w-full max-w-pane-xl max-h-full flex-col items-center gap-y-4 ${packClass("ArenaVote", "root")} ${props.class ?? ""}`} label={heading()} busy={props.loading}>
      <View class="@Layout.content flex-row flex-wrap items-center justify-center gap-x-6 gap-y-2 w-full">
        <View class="@Layout.text flex-col items-center gap-y-1">
          <Text role="heading" level={2} class={`text-center ${packClass("ArenaVote", "heading")}`}>{heading()}</Text>
          <Show when={(props.detail ?? "") != ""}>
            <Text class={`text-center ${packClass("ArenaVote", "detail")}`}>{props.detail}</Text>
          </Show>
        </View>
        <Show when={props.closed} fallback={
          <Show when={(props.timeText ?? "") != ""}>
            <View class={`@Layout.content flex-row items-center justify-center ${packClass("ArenaVote", "clock")}`}>
              <Text class={packClass("ArenaVote", "time")} role="timer" cue="beat" cueKey={props.timeText}>{props.timeText}</Text>
            </View>
          </Show>
        }>
          <Text class={packClass("ArenaVote", "closed")} role="status" cue="stamp">{t("vote.closed")}</Text>
        </Show>
      </View>
      <Show when={props.loading} fallback={
        <Show when={options().length} fallback={<EmptyState icon="map" title={t("vote.empty")} />}>
          <Toolbar class={`@Layout.grid grid-cols-3 gap-4 w-full items-stretch p-0 bg-none bg-transparent shadow-none inset-ring-0 border-0 @max-reflow/vote-body:grid-cols-1 ${packClass("List", "cascade")}`} label={t("vote.options")}>
            <For each={options()} key={(o) => o.id}>
              {(o) => {
                const mine = () => props.selected == o().id;
                const won = () => props.closed === true && props.winner == o().id;
                const off = () => !(props.canVote ?? true) || props.closed === true || o().disabled === true;
                return (
                  <View
                    class={`group/vote relative flex-col overflow-hidden min-w-0 ${packClass("ArenaVote", "option")} ${won() ? packClass("ArenaVote", "option", "winner") : mine() ? packClass("ArenaVote", "option", "mine") : ""} ${o().disabled ? packClass("ArenaVote", "option", "refused") : ""} ${packClass("List", "item")}`}
                    role="button"
                    label={o().name}
                    description={[o().detail ?? "", t("vote.votes", { count: o().votes ?? 0 })].filter((s) => s != "").join(" · ")}
                    pressed={mine()}
                    disabled={off()}
                    onPress={(e) => props.onChoose?.(e, o().id)}
                    data-selected={mine()}
                    cue={won() ? "stamp" : undefined}
                    sound={won() ? "reward" : undefined}
                  >
                    <View class={`relative w-full aspect-16/9 overflow-hidden flex-row items-center justify-center ${packClass("ArenaVote", "art")}`}>
                      <Show when={(o().image ?? 0) != 0} fallback={
                        <Show when={(o().icon ?? "") != ""}>
                          <Icon class={`size-icon-display ${packClass("ArenaVote", "icon")}`} name={o().icon ?? ""} />
                        </Show>
                      }>
                        <Image class="absolute inset-0 size-full object-cover" src={o().image ?? 0} />
                      </Show>
                      <View class={`absolute top-sm end-sm flex-col items-end ${packClass("ArenaVote", "tally-plate")}`}>
                        <Text class={`${packClass("ArenaVote", "tally")} ${packClass("Count", "roll")}`} cue="beat" cueKey={o().votes ?? 0}>{String(o().votes ?? 0)}</Text>
                      </View>
                      <Show when={mine() || won()}>
                        <Text class={`absolute top-sm start-sm ${packClass("ArenaVote", "tag", won() ? "winner" : "mine")}`}>{won() ? t("vote.winner") : t("vote.selected")}</Text>
                      </Show>
                    </View>
                    <Show when={(o().share ?? -1) >= 0}>
                      <View class={`relative w-full h-meter-lg overflow-hidden ${packClass("ArenaVote", "share-track")}`} aria-hidden="true">
                        <View class={`absolute inset-y-0 start-0 transition-[width] duration-base ${packClass("ArenaVote", "share-fill")}`} style={{ width: `${Math.min(Math.max(o().share ?? 0, 0), 1) * 100}%` }} />
                      </View>
                    </Show>
                    <View class={`flex-col gap-y-0.5 px-3 py-2 w-full ${packClass("ArenaVote", "plate")}`}>
                      <Text class={`w-full truncate ${packClass("ArenaVote", "name")}`}>{o().name}</Text>
                      <Show when={(o().detail ?? "") != ""}>
                        <Text class={`w-full truncate ${packClass("ArenaVote", "option-detail")}`}>{o().detail}</Text>
                      </Show>
                      <Show when={o().disabled && (o().reason ?? "") != ""}>
                        <View class={`flex-row items-center gap-x-1 ${packClass("ArenaVote", "reason")}`}>
                          <Icon class="size-icon-sm" name="lock" />
                          <Text class="truncate">{o().reason}</Text>
                        </View>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </Toolbar>
        </Show>
      }>
        <View class="flex-row items-center justify-center p-4 gap-2" role="status">
          <Spinner name={t("vote.loading")} />
          <Text class={packClass("ArenaVote", "note")}>{t("vote.loading")}</Text>
        </View>
      </Show>
    </View>
  );
}

const MAPS: VoteOption[] = [
  { id: "foundry", name: "Foundry", image: 0, icon: "fire", detail: "Close quarters · 2 v 2", votes: 3, share: 0.6 },
  { id: "grove", name: "Moonlit Grove", image: 0, icon: "leaf", detail: "Open lanes · 2 v 2", votes: 2, share: 0.4 },
  { id: "citadel", name: "Citadel", image: 0, icon: "crown", detail: "Tournament map", votes: 0, share: 0, disabled: true, reason: "Not installed" },
];

export const fixtures: Record<string, Partial<ArenaVoteProps>> = {
  default: { title: "", detail: "Choose the next map. You can change your vote.", timeText: "18", options: MAPS, selected: "foundry", winner: "", canVote: true, closed: false, loading: false },
  closed: { closed: true, winner: "grove", detail: "Moonlit Grove won the vote.", options: MAPS.map((o) => o.id == "grove" ? { ...o, votes: 5, share: 0.625 } : o.id == "foundry" ? { ...o, share: 0.375 } : o), selected: "foundry" },
  mode: { title: "Next mode", detail: "Majority wins", timeText: "6", selected: "", options: [
    { id: "ctf", name: "Capture the Flag", icon: "flag", detail: "First to 3 captures", votes: 4, share: 0.5 },
    { id: "koth", name: "King of the Hill", icon: "crown", detail: "Hold the point", votes: 3, share: 0.375 },
    { id: "elim", name: "Elimination", icon: "skull", detail: "No respawns", votes: 1, share: 0.125 },
  ] },
  disabled: { canVote: false, detail: "Spectators cannot vote", selected: "", options: MAPS, timeText: "11" },
  loading: { loading: true },
  empty: { options: [], selected: "", detail: "Waiting for the host to choose maps" },
  overflow: { title: "Championship Series · Deciding map selection", detail: "An extended description of the rules that must stay readable on a phone", options: [{ id: "isles", name: "The Shattered Isles of the Unforgotten Ancients", icon: "map", detail: "An extended description that must remain readable without pushing a vote count off the phone", votes: 1234567, share: 0.92 }, { id: "grove", name: "Moonlit Grove", icon: "leaf", detail: "Open lanes", votes: 99, share: 0.08 }], selected: "isles" },
};
