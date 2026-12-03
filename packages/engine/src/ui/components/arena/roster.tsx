import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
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
  /** A key for the pack (tank, damage, support…). */
  role?: string;
  /** The role's word. */
  roleLabel?: string;
  /** The player cannot pick it yet. */
  locked?: boolean;
  /** Who already holds it (empty: free). */
  takenBy?: string;
}

export interface RosterPlayer {
  /** The player's key. */
  id: string;
  /** 1 to 4, the mark P1…P4. */
  slot?: number;
  /** The character id the player is on (empty: none). */
  at?: string;
  /** The player has locked in (a check beside the mark). */
  ready?: boolean;
}

export interface ArenaRosterProps {
  class?: string;
  /** The screen's heading; empty takes the kit's (Choose your champion). */
  title?: string;
  /** The roster in the game's order. */
  characters?: ReadonlyArray<RosterCharacter>;
  /** The local player's character (selected, named under the grid); empty is none. */
  selected?: string;
  /** Who is choosing. */
  players?: ReadonlyArray<RosterPlayer>;
  /** Its place is narrow (under about 380 px): the tiles, padding and chosen name tighten. The place decides, not the screen. */
  compact?: boolean;
  /** The local player chooses a character. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * Character selection: a heading, a grid of character cells (portrait or
 * icon, name, the role in words) and, on each cell, the marks of the
 * players standing on it (P1…P4, a check once ready). A free cell reports
 * choose with its key; a locked or taken one is disabled and names why
 * (Locked, Taken by …). The local player's character is selected and
 * named under the grid. The game decides what can be picked; the roster
 * only reports the choice. Approximations: the portraits' ratio edges are
 * rounded, the chosen tile's accent wash is a flat tint and keeps no rim
 * (a cut takes one fill), a locked or taken portrait's greying filter
 * is an opacity, and the scroll fade at the grid's foot is dropped.
 */
const CARD = `w-full max-h-full flex-col gap-y-3 ${packClass("Panel", "frame")}`;

/**
 * A character select: the roster as a grid of tiles, the local player's
 * choice selected and named under it, and who is choosing. It reports
 * onChoose; the game decides what may be chosen.
 */
export function ArenaRoster(props: ArenaRosterProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.roster.title");
  const characters = () => props.characters ?? [];
  const players = () => props.players ?? [];
  const chosen = () => characters().find((c) => c.id == props.selected);
  return (
    <View class={`@container/roster-body @Layout.pane max-w-pane-xl group/roster ${CARD} ${props.class ?? ""}`} label={heading()} data-compact={props.compact === true}>
      <Text class={packClass("ArenaRoster", "heading")}>{heading()}</Text>
      <Show when={characters().length} fallback={
        <EmptyState icon="person" title={t("arena.roster.empty")} />
      }>
        <Scroll class={packClass("ArenaRoster", "list")}>
          <View class="@Layout.grid grid-cols-fill-card gap-1.5 p-0.5 pb-4 group-data-compact/roster:grid-cols-fill-card group-data-compact/roster:gap-1" role="listbox" label={t("arena.roster.characters")}>
            <For each={characters()} key={(c) => c.id}>
              {(c) => {
                const isDisabled = () => Boolean(c().locked || (c().takenBy ?? "") != "");
                const slotPlayers = () => (players() ?? []).filter((p) => p.at == c().id);
                return (
                <View
                  class={`flex-col gap-y-1 p-1.5 min-w-0 overflow-hidden ${packClass("ArenaRoster", "card")} ${c().id == props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${isDisabled() ? packClass("ArenaRoster", "card", "disabled") : packClass("ArenaRoster", "card", "open")}`}
                  role="option"
                  label={c().name}
                  description={c().locked ? t("arena.roster.locked") : ((c().takenBy ?? "") != "" ? t("arena.roster.taken", { name: c().takenBy }) : (c().roleLabel ?? ""))}
                  selected={c().id == props.selected}
                  disabled={isDisabled()}
                  onPress={(e) => props.onChoose?.(e, c().id)}
                >
                  <Show when={slotPlayers().length > 0}>
                    <View class="flex-row flex-wrap items-center justify-center gap-0.5 w-full">
                      <For each={slotPlayers()} key={(p) => p.id}>
                        {(p) => (
                          <Badge
                            tone={p().ready ? "success" : "neutral"}
                            variant="solid"
                            class="gap-x-0.5"
                            label={p().ready ? t("arena.roster.slotReady", { slot: p().slot ?? 0 }) : t("arena.roster.slotName", { slot: p().slot ?? 0 })}
                          >
                            <Text class={packClass("ArenaRoster", "slot")}>{t("arena.roster.slot", { slot: p().slot ?? 0 })}</Text>
                            <Show when={p().ready}>
                              <Icon class="size-icon-xs" name="check" />
                            </Show>
                          </Badge>
                        )}
                      </For>
                    </View>
                  </Show>
                  <View class="relative w-full h-control-sm overflow-hidden group-data-compact/roster:h-sm">
                    <Show when={(c().portrait ?? 0) != 0} fallback={
                      <View class="size-full flex-row items-center justify-center">
                        <Icon class={`size-icon-art ${isDisabled() ? packClass("ArenaRoster", "icon", "disabled") : packClass("ArenaRoster", "icon", "open")} group-data-compact/roster:size-icon-xl`} name={c().icon ?? ""} />
                      </View>
                    }>
                      <Image class={`size-full object-cover ${isDisabled() ? packClass("ArenaRoster", "image", "disabled") : ""}`} src={c().portrait ?? 0} />
                    </Show>
                  </View>
                  <Text class={`w-full min-w-0 max-w-full px-1 text-center whitespace-nowrap truncate ${packClass("ArenaRoster", "name")}`}>{c().name}</Text>
                  <Show when={isDisabled()}>
                    <Badge tone="neutral" variant="soft" class="self-center max-w-full overflow-hidden">
                      <Text class="min-w-0 max-w-full whitespace-nowrap truncate">
                        {c().locked ? t("arena.roster.locked") : t("arena.roster.taken", { name: c().takenBy })}
                      </Text>
                    </Badge>
                  </Show>
                </View>
                );
              }}
            </For>
          </View>
        </Scroll>
        <Show when={(props.selected ?? "") != "" && chosen()}>
          <View class={`@Layout.content flex-row flex-wrap items-center gap-x-2 gap-y-0.5 py-2 px-3 ${packClass("Well", "frame")} group-data-compact/roster:gap-y-1 group-data-compact/roster:py-1`} role="status">
            <Badge tone="accent" variant="solid">{t("arena.roster.chosen")}</Badge>
            <Text class={`@Layout.text min-w-0 max-w-full whitespace-nowrap truncate ${packClass("ArenaRoster", "chosen")}`}>{chosen()?.name}</Text>
            <Text class={`@Layout.text min-w-0 max-w-full whitespace-nowrap truncate ${packClass("ArenaRoster", "role")}`}>{chosen()?.roleLabel}</Text>
          </View>
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaRosterProps>> = {
  default: {"title":"","selected":"vex","characters":[{"id":"brenna","name":"Brenna","portrait":0,"icon":"shield","role":"tank","roleLabel":"Vanguard","locked":false,"takenBy":""},{"id":"vex","name":"Vex","portrait":0,"icon":"sword","role":"damage","roleLabel":"Striker","locked":false,"takenBy":""},{"id":"sela","name":"Sela","portrait":0,"icon":"heart","role":"support","roleLabel":"Mender","locked":false,"takenBy":""},{"id":"idris","name":"Idris","portrait":0,"icon":"bolt","role":"damage","roleLabel":"Arcanist","locked":false,"takenBy":"Kai"},{"id":"maren","name":"Maren","portrait":0,"icon":"leaf","role":"support","roleLabel":"Warden","locked":false,"takenBy":""},{"id":"oarsman","name":"Oarsman","portrait":0,"icon":"skull","role":"tank","roleLabel":"Bulwark","locked":true,"takenBy":""}],"players":[{"id":"p1","slot":1,"at":"vex","ready":false},{"id":"p2","slot":2,"at":"sela","ready":true}]},
  none: {"title":"Ranked · Pick your fighter","selected":"","characters":[{"id":"brenna","name":"Brenna","portrait":0,"icon":"shield","role":"tank","roleLabel":"Vanguard","locked":false,"takenBy":""},{"id":"vex","name":"Vex","portrait":0,"icon":"sword","role":"damage","roleLabel":"Striker","locked":false,"takenBy":""},{"id":"sela","name":"Sela","portrait":0,"icon":"heart","role":"support","roleLabel":"Mender","locked":false,"takenBy":""}],"players":[]},
  full: {"title":"","selected":"brenna","characters":[{"id":"brenna","name":"Brenna","portrait":0,"icon":"shield","role":"tank","roleLabel":"Vanguard","locked":false,"takenBy":""},{"id":"vex","name":"Vex","portrait":0,"icon":"sword","role":"damage","roleLabel":"Striker","locked":false,"takenBy":""},{"id":"sela","name":"Sela","portrait":0,"icon":"heart","role":"support","roleLabel":"Mender","locked":false,"takenBy":""},{"id":"idris","name":"Idris","portrait":0,"icon":"bolt","role":"damage","roleLabel":"Arcanist","locked":false,"takenBy":""}],"players":[{"id":"p1","slot":1,"at":"brenna","ready":true},{"id":"p2","slot":2,"at":"brenna","ready":false},{"id":"p3","slot":3,"at":"sela","ready":true},{"id":"p4","slot":4,"at":"idris","ready":true}]},
  disabled: {"title":"","selected":"","characters":[{"id":"brenna","name":"Brenna","portrait":0,"icon":"shield","role":"tank","roleLabel":"Vanguard","locked":false,"takenBy":"Kai"},{"id":"vex","name":"Vex","portrait":0,"icon":"sword","role":"damage","roleLabel":"Striker","locked":true,"takenBy":""},{"id":"sela","name":"Sela","portrait":0,"icon":"heart","role":"support","roleLabel":"Mender","locked":false,"takenBy":"Ana"},{"id":"idris","name":"Idris","portrait":0,"icon":"bolt","role":"damage","roleLabel":"Arcanist","locked":true,"takenBy":""}],"players":[{"id":"p1","slot":1,"at":"","ready":false}]},
  overflow: {"title":"Championship Series · Grand Finals · Choose your champion for the deciding match","selected":"c7","characters":[{"id":"c1","name":"Brenna","portrait":0,"icon":"shield","role":"tank","roleLabel":"Vanguard","locked":false,"takenBy":""},{"id":"c2","name":"Vex","portrait":0,"icon":"sword","role":"damage","roleLabel":"Striker","locked":false,"takenBy":""},{"id":"c3","name":"Sela","portrait":0,"icon":"heart","role":"support","roleLabel":"Mender","locked":false,"takenBy":"Maximilian Vandenberghe"},{"id":"c4","name":"Idris","portrait":0,"icon":"bolt","role":"damage","roleLabel":"Arcanist","locked":false,"takenBy":""},{"id":"c5","name":"Maren","portrait":0,"icon":"leaf","role":"support","roleLabel":"Warden","locked":false,"takenBy":""},{"id":"c6","name":"Oarsman","portrait":0,"icon":"skull","role":"tank","roleLabel":"Bulwark","locked":true,"takenBy":""},{"id":"c7","name":"Ysolde the Unbroken, Warden of the Ninefold Gate","portrait":0,"icon":"crown","role":"tank","roleLabel":"Guardian of the Eastern Marches","locked":false,"takenBy":""},{"id":"c8","name":"Lurker","portrait":0,"icon":"drop","role":"damage","roleLabel":"Assassin","locked":false,"takenBy":""},{"id":"c9","name":"Ashen Pyre","portrait":0,"icon":"fire","role":"damage","roleLabel":"Pyromancer","locked":true,"takenBy":""},{"id":"c10","name":"Tamsin","portrait":0,"icon":"music","role":"support","roleLabel":"Bard","locked":false,"takenBy":""},{"id":"c11","name":"Gorrum","portrait":0,"icon":"bomb","role":"tank","roleLabel":"Sapper","locked":false,"takenBy":""},{"id":"c12","name":"Quill","portrait":0,"icon":"star","role":"support","roleLabel":"Oracle","locked":false,"takenBy":""},{"id":"c13","name":"Rook","portrait":0,"icon":"key","role":"damage","roleLabel":"Duelist","locked":false,"takenBy":""},{"id":"c14","name":"Hollow","portrait":0,"icon":"gem","role":"damage","roleLabel":"Hexer","locked":true,"takenBy":""},{"id":"c15","name":"Wren","portrait":0,"icon":"apple","role":"support","roleLabel":"Herbalist","locked":false,"takenBy":""},{"id":"c16","name":"Kestrel","portrait":0,"icon":"flag","role":"damage","roleLabel":"Ranger","locked":false,"takenBy":""}],"players":[{"id":"p1","slot":1,"at":"c7","ready":false},{"id":"p2","slot":2,"at":"c7","ready":true},{"id":"p3","slot":3,"at":"c7","ready":false},{"id":"p4","slot":4,"at":"c7","ready":true}]},
};
