import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../base/empty-state";
import { ArenaPlayerCard } from "./player-card";
import "./arena.en.strings.ts";

export interface RosterCharacter {
  /** The character's key, reported back with choose. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** The character's portrait texture (og.load.texture, 0 shows the icon instead). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set. */
  icon?: string;
  /** A key for the pack (tank, damage, support…); not read by this component, which shows roleLabel. */
  role?: string;
  /** The role's word, under the name and in the showcase; empty: none. */
  roleLabel?: string;
  /** The player cannot pick it yet: Locked over a dimmed tile, and it cannot be chosen. Default false. */
  locked?: boolean;
  /** Who already holds it (empty: free): Taken by … over a dimmed tile, and it cannot be chosen. */
  takenBy?: string;
}

export interface RosterPlayer {
  /** The player's key. */
  id: string;
  /** 1 to 4, the mark P1…P4 on the tile they stand on. Default 0. */
  slot?: number;
  /** The player's name; empty shows Player 1…Player 4 on their card. */
  name?: string;
  /** The character id the player is on (empty: none): their mark on its tile, its portrait and name on their card. */
  at?: string;
  /** The player has locked in (their light turns on and pops). Default false. */
  ready?: boolean;
  /** The local player's card, lit and tagged You. Default false. */
  local?: boolean;
}

export interface ArenaRosterProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The screen's heading; empty takes the kit's (Choose your champion). */
  title?: string;
  /** The roster in the game's order; none shows No characters available. */
  characters?: ReadonlyArray<RosterCharacter>;
  /** The local player's character (selected, shown large beside the grid); empty is none. */
  selected?: string;
  /** Who is choosing, as player cards under the grid; none hides the row. */
  players?: ReadonlyArray<RosterPlayer>;
  /** Its place is narrow (under about 380 px): the showcase hides and the tiles tighten. The place decides, not the screen. Default false. */
  compact?: boolean;
  /** Fires when the player presses a character's tile, with the event and its id; locked and taken tiles are disabled. */
  onChoose?: (e: UiEvent, id: string) => void;
}

function Face(props: { c: () => RosterCharacter | undefined; imageClass: string; iconClass: string }) {
  return (
    <Show when={(props.c()?.portrait ?? 0) != 0} fallback={
      <View class="size-full flex-row items-center justify-center">
        <Icon class={props.iconClass} name={props.c()?.icon || "person"} />
      </View>
    }>
      <Image class={`size-full object-cover ${props.imageClass}`} src={props.c()?.portrait ?? 0} />
    </Show>
  );
}

/**
 * Lets each player choose a character before a match, from the `characters`
 * on offer and the `players` choosing, with locked and taken ones marked.
 * A character select: the roster as a grid of portrait tiles (the role in
 * words, the P1…P4 marks of whoever stands on it, Locked or Taken by …
 * on one that cannot be picked), the local player's choice large beside
 * it with its name and role, and the players choosing as cards whose
 * lights pop as they lock in. A tile reports choose with its key; the game
 * decides what can be picked.
 *
 * Also known as: character select, hero select, champion select, fighter select, class select, roster screen.
 */
export function ArenaRoster(props: ArenaRosterProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.roster.title");
  const characters = () => props.characters ?? [];
  const players = () => props.players ?? [];
  const chosen = () => characters().find((c) => c.id == props.selected);
  return (
    <View class={`@container/roster-body group/roster w-full h-full max-w-full flex-col gap-y-4 ${packClass("ArenaRoster", "root")} ${props.class ?? ""}`} label={heading()} data-compact={props.compact === true}>
      <Text role="heading" level={2} class={packClass("ArenaRoster", "heading")}>{heading()}</Text>
      <Show when={characters().length} fallback={<EmptyState icon="person" title={t("arena.roster.empty")} />}>
        <View class="@Layout.fill flex-row items-stretch gap-x-5 min-h-0 w-full">
          <Show when={chosen() && props.compact !== true}>
            <View class={`@Layout.content w-6xl flex-col gap-y-2 @max-reflow/roster-body:hidden ${packClass("ArenaRoster", "showcase")}`} role="status" label={t("arena.roster.chosen")}>
              <View class={`relative w-full aspect-7/10 overflow-hidden ${packClass("ArenaRoster", "showcase-art")}`} cue="pop" cueKey={props.selected}>
                <Face c={chosen} imageClass="" iconClass={`size-icon-display ${packClass("ArenaRoster", "showcase-icon")}`} />
              </View>
              <Text class={`w-full text-center ${packClass("ArenaRoster", "chosen")}`}>{chosen()?.name}</Text>
              <Show when={(chosen()?.roleLabel ?? "") != ""}>
                <Text class={`w-full text-center ${packClass("ArenaRoster", "role")}`}>{chosen()?.roleLabel}</Text>
              </Show>
            </View>
          </Show>
          <Scroll class={`@Layout.fill ${packClass("ArenaRoster", "list")}`} contentClass="w-full p-1 pb-4">
            <View class={`@Layout.grid grid-cols-fill-card gap-2 ${packClass("List", "cascade")}`} role="listbox" label={t("arena.roster.characters")}>
              <For each={characters()} key={(c) => c.id}>
                {(c) => {
                  const off = () => Boolean(c().locked || (c().takenBy ?? "") != "");
                  const here = () => players().filter((p) => p.at == c().id);
                  const why = () => c().locked ? t("arena.roster.locked") : (c().takenBy ?? "") != "" ? t("arena.roster.taken", { name: c().takenBy }) : "";
                  return (
                    <View
                      class={`group/tile relative flex-col min-w-0 overflow-hidden ${packClass("ArenaRoster", "card")} ${off() ? packClass("ArenaRoster", "card", "disabled") : packClass("ArenaRoster", "card", "open")}`}
                      role="option"
                      label={c().name}
                      description={why() || (c().roleLabel ?? "")}
                      selected={c().id == props.selected}
                      disabled={off()}
                      onPress={(e) => props.onChoose?.(e, c().id)}
                    >
                      <View class="relative w-full aspect-square overflow-hidden">
                        <Face c={c} imageClass={off() ? packClass("ArenaRoster", "image", "disabled") : ""} iconClass={`size-icon-display group-data-compact/roster:size-icon-art ${off() ? packClass("ArenaRoster", "icon", "disabled") : packClass("ArenaRoster", "icon", "open")}`} />
                        <Show when={off()}>
                          <View class={`absolute inset-0 flex-col items-center justify-center gap-y-1 px-1 ${packClass("ArenaRoster", "veil")}`}>
                            <Icon class="size-icon-lg" name={c().locked ? "lock" : "person"} />
                            <Text class={`max-w-full text-center ${packClass("ArenaRoster", "why")}`}>{why()}</Text>
                          </View>
                        </Show>
                        <Show when={here().length > 0}>
                          <View class="absolute top-xs start-xs end-xs flex-row flex-wrap gap-1">
                            <For each={here()} key={(p) => p.id}>
                              {(p) => (
                                <Text class={packClass("ArenaRoster", "slot", p().ready ? "ready" : "waiting")} label={p().ready ? t("arena.roster.slotReady", { slot: p().slot ?? 0 }) : t("arena.roster.slotName", { slot: p().slot ?? 0 })} cue="pop" cueKey={p().ready ? 1 : 0}>
                                  {t("arena.roster.slot", { slot: p().slot ?? 0 })}
                                </Text>
                              )}
                            </For>
                          </View>
                        </Show>
                      </View>
                      <View class={`w-full flex-col items-center px-1.5 py-1 ${packClass("ArenaRoster", "plate")}`}>
                        <Text class={`w-full text-center truncate ${packClass("ArenaRoster", "name")}`}>{c().name}</Text>
                        <Show when={(c().roleLabel ?? "") != ""}>
                          <Text class={`w-full text-center truncate ${packClass("ArenaRoster", "tile-role")}`}>{c().roleLabel}</Text>
                        </Show>
                      </View>
                    </View>
                  );
                }}
              </For>
            </View>
          </Scroll>
        </View>
        <Show when={players().length > 0}>
          <View class={`@Layout.content flex-row flex-wrap justify-center gap-2 w-full ${packClass("List", "cascade")}`} role="list" label={t("arena.lobby.players")}>
            <For each={players()} key={(p) => p.id}>
              {(p) => {
                const on = () => characters().find((c) => c.id == p().at);
                return (
                  <ArenaPlayerCard
                    class={`w-7xl max-w-full ${packClass("List", "item")}`}
                    name={(p().name ?? "") != "" ? p().name : t("arena.roster.slotName", { slot: p().slot ?? 0 })}
                    portrait={on()?.portrait ?? 0}
                    icon={on()?.icon ?? "person"}
                    rank={on()?.name ?? ""}
                    rankIcon={on()?.icon ?? ""}
                    state={p().ready ? "ready" : "waiting"}
                    stateText={p().ready ? t("arena.lobby.ready") : ""}
                    local={p().local === true}
                  />
                );
              }}
            </For>
          </View>
        </Show>
      </Show>
    </View>
  );
}

const ROSTER: RosterCharacter[] = [
  { id: "brenna", name: "Brenna", portrait: 0, icon: "shield", role: "tank", roleLabel: "Vanguard" },
  { id: "vex", name: "Vex", portrait: 0, icon: "sword", role: "damage", roleLabel: "Striker" },
  { id: "sela", name: "Sela", portrait: 0, icon: "heart", role: "support", roleLabel: "Mender" },
  { id: "idris", name: "Idris", portrait: 0, icon: "bolt", role: "damage", roleLabel: "Arcanist", takenBy: "Kai" },
  { id: "maren", name: "Maren", portrait: 0, icon: "leaf", role: "support", roleLabel: "Warden" },
  { id: "oarsman", name: "Oarsman", portrait: 0, icon: "skull", role: "tank", roleLabel: "Bulwark", locked: true },
  { id: "ashen", name: "Ashen Pyre", portrait: 0, icon: "fire", role: "damage", roleLabel: "Pyromancer" },
  { id: "tamsin", name: "Tamsin", portrait: 0, icon: "music", role: "support", roleLabel: "Bard" },
  { id: "gorrum", name: "Gorrum", portrait: 0, icon: "bomb", role: "tank", roleLabel: "Sapper" },
  { id: "kestrel", name: "Kestrel", portrait: 0, icon: "flag", role: "damage", roleLabel: "Ranger", locked: true },
];

export const fixtures: Record<string, Partial<ArenaRosterProps>> = {
  default: { title: "", selected: "vex", characters: ROSTER, players: [
    { id: "p1", slot: 1, name: "Rhea", at: "vex", ready: false, local: true },
    { id: "p2", slot: 2, name: "Kai", at: "idris", ready: true },
    { id: "p3", slot: 3, name: "Ana", at: "sela", ready: true },
    { id: "p4", slot: 4, name: "Jo", at: "", ready: false },
  ] },
  none: { title: "Ranked · Pick your fighter", selected: "", characters: ROSTER.slice(0, 6), players: [] },
  full: { title: "", selected: "brenna", characters: ROSTER.slice(0, 5), players: [
    { id: "p1", slot: 1, name: "Rhea", at: "brenna", ready: true, local: true },
    { id: "p2", slot: 2, name: "Kai", at: "brenna", ready: false },
    { id: "p3", slot: 3, name: "Ana", at: "sela", ready: true },
    { id: "p4", slot: 4, name: "Jo", at: "maren", ready: true },
  ] },
  disabled: { title: "", selected: "", characters: ROSTER.slice(0, 4).map((c, i) => ({ ...c, locked: i % 2 == 1, takenBy: i % 2 == 0 ? (i == 0 ? "Kai" : "Ana") : "" })), players: [{ id: "p1", slot: 1, name: "Rhea", at: "", ready: false, local: true }] },
  compact: { compact: true, selected: "sela", characters: ROSTER.slice(0, 6), players: [{ id: "p1", slot: 1, at: "sela", ready: true, local: true }] },
  overflow: { title: "Championship Series · Grand Finals · Choose your champion for the deciding match", selected: "ysolde", characters: [...ROSTER, { id: "ysolde", name: "Ysolde the Unbroken, Warden of the Ninefold Gate", portrait: 0, icon: "crown", role: "tank", roleLabel: "Guardian of the Eastern Marches" }, { id: "quill", name: "Quill", portrait: 0, icon: "star", role: "support", roleLabel: "Oracle", takenBy: "Maximilian Vandenberghe" }], players: [
    { id: "p1", slot: 1, name: "Maximilian Vandenberghe-Okonkwo", at: "ysolde", ready: false, local: true },
    { id: "p2", slot: 2, name: "Abernathy-Whitcombe", at: "ysolde", ready: true },
    { id: "p3", slot: 3, at: "ysolde", ready: false },
    { id: "p4", slot: 4, at: "ysolde", ready: true },
  ] },
};
