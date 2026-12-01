import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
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
const MARK = "flex-row items-center gap-x-0.5 py-0 px-1 whitespace-nowrap text-xs leading-normal font-bold text-key-fg bg-linear-to-b from-key-hi to-key-lo shadow-key rounded-control data-ready:bg-none data-ready:bg-success data-ready:text-success-fg";
/** A tag in a state's own colour (an accent or gold fill and its ink): the pack's neutral chip does not dress it. */
const ACCENT_TAG = `@Layout.content max-w-full self-center text-xs leading-normal font-bold tracking-label uppercase text-center text-fg rounded-control bg-raised-pressed`;
const TAG = `${ACCENT_TAG} ${packClass("Chip", "frame")}`;
const CELL = "flex-col gap-y-0.5 pb-2 rounded-panel bg-glass-hi hover:bg-raised-hi data-selected:bg-surface-hover data-selected:inset-shadow-bar data-disabled:text-fg-muted data-disabled:bg-glass-hi";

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
    <View class={`@container/roster-body @Layout.pane max-w-full group/roster ${CARD} ${props.class ?? ""}`} label={heading()} data-compact={props.compact === true}>
      <Text class="text-title @max-reflow/roster-body:text-base leading-tight font-bold uppercase tracking-sm text-fg">{heading()}</Text>
      <Show when={characters().length} fallback={
        <Text class="p-4 text-center text-base text-fg-muted" role="status">{t("arena.roster.empty")}</Text>
      }>
        <Scroll class="">
          <View class="@Layout.grid grid-cols-fill-card gap-1 p-0.5 pb-4 group-data-compact/roster:grid-cols-fill-card group-data-compact/roster:gap-1" role="listbox" label={t("arena.roster.characters")}>
            <For each={characters()} key={(c) => c.id}>
              {(c) => (
                <View
                  class={CELL}
                  role="option"
                  label={c().name}
                  description={c().locked ? t("arena.roster.locked") : ((c().takenBy ?? "") != "" ? t("arena.roster.taken", { name: c().takenBy }) : (c().roleLabel ?? ""))}
                  selected={c().id == props.selected}
                  disabled={c().locked || (c().takenBy ?? "") != ""}
                  data-selected={c().id == props.selected}
                  data-disabled={c().locked || (c().takenBy ?? "") != ""}
                  data-locked={c().locked === true}
                  data-taken={(c().takenBy ?? "") != ""}
                  onPress={(e) => props.onChoose?.(e, c().id)}
                >
                  <View class="relative w-full h-control-sm overflow-hidden group-data-compact/roster:h-sm">
                    <Show when={(c().portrait ?? 0) != 0} fallback={
                      <View class="size-full flex-row items-center justify-center">
                        <Icon class={`size-icon-art text-fg data-disabled:text-fg-muted group-data-compact/roster:size-icon-xl`} name={c().icon ?? ""} data-disabled={c().locked || (c().takenBy ?? "") != ""} />
                      </View>
                    }>
                      <Image class="size-full data-disabled:opacity-dim" src={c().portrait ?? 0} data-disabled={c().locked || (c().takenBy ?? "") != ""} />
                    </Show>
                    <Show when={(players() ?? []).some((p) => p.at == c().id)}>
                      <View class="absolute start-xs end-xs top-xs flex-row flex-wrap gap-x-0.5 gap-y-0.5">
                        <For each={(players() ?? []).filter((p) => p.at == c().id)} key={(p) => p.id}>
                          {(p) => (
                            <View
                              class={MARK}
                              data-ready={p().ready === true}
                              label={p().ready ? t("arena.roster.slotReady", { slot: p().slot ?? 0 }) : t("arena.roster.slotName", { slot: p().slot ?? 0 })}
                            >
                              <Text class="text-xs leading-normal font-bold">{t("arena.roster.slot", { slot: p().slot ?? 0 })}</Text>
                              <Show when={p().ready}>
                                <Icon class="size-icon-sm" name="check" />
                              </Show>
                            </View>
                          )}
                        </For>
                      </View>
                    </Show>
                  </View>
                  <Text class="px-1 text-center text-reading leading-tight font-bold text-inherit">{c().name}</Text>
                  <Show when={c().locked || (c().takenBy ?? "") != ""}>
                    <Text class={`${TAG} ${c().locked ? "text-fg-muted" : "text-fg-muted"}`}>{c().locked ? t("arena.roster.locked") : t("arena.roster.taken", { name: c().takenBy })}</Text>
                  </Show>
                </View>
              )}
            </For>
          </View>
        </Scroll>
        <Show when={(props.selected ?? "") != "" && chosen()}>
          <View class="@Layout.content flex-row flex-wrap items-center gap-x-1 gap-y-0.5 py-2 px-3 rounded-card bg-layer-2 group-data-compact/roster:gap-y-1 group-data-compact/roster:py-1 px-2" role="status">
            <Text class={`${ACCENT_TAG} bg-hud-accent text-hud-accent-fg shadow-none`}>{t("arena.roster.chosen")}</Text>
            <Text class="@Layout.text text-3xl @max-reflow/roster-body:text-xl leading-tight font-bold uppercase text-fg group-data-compact/roster:text-xl">{chosen()?.name}</Text>
            <Text class="@Layout.text max-w-full text-xs leading-snug font-semibold tracking-label uppercase text-fg-muted">{chosen()?.roleLabel}</Text>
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
