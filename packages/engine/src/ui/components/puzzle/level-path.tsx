import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import "./puzzle.en.strings.ts";

export interface PuzzleLevelPathProps {
  class?: string;
  /** The chapters in path order, keyed rows of { id, label, earned, total }: earned and total the chapter's stars as the game counts them. */
  chapters?: ReadonlyArray<{ id: string; label: string; earned: number; total: number }>;
  /** The levels in path order, keyed rows of { id, chapter, number, state, stars, maxStars, x }: chapter a chapter's id; state locked, open, current or done; stars earned (0 to 3) of maxStars (1 to 3); x the node's place across the path, 0 (start) to 1 (end), as the game lays the path out. */
  levels?: ReadonlyArray<{ id: string; chapter: string; number: number; state: string; stars: number; maxStars: number; x: number }>;
  /** The level the player has picked (its details shown elsewhere); empty is none. */
  selected: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The details event, with the row's key where it comes from a row. */
  onDetails?: (e: UiEvent, key?: string) => void;
}

/**
 * A scrolling level path over the game's own map art, which the component
 * leaves at full brightness: chapters in order, each a glass header with
 * its name, its stars and a gold line of them, then its levels as discs on
 * a road, each at the place across the path the game gives (x). The road
 * is lit gold up to the level to play and pale past it. A disc shows its
 * number, a lock when it is locked, its stars on a dark capsule at its
 * foot once done, and the Play plate under the current one, the road running
 * on behind it; the chosen
 * one is ringed and says Selected, an open one says Open. Reports choose
 * (a level's key; a locked level is disabled and sends nothing) and, with
 * X or pad Y on the focused disc, details. The game decides what is open
 * and counts the stars. The path opens scrolled to the level to play,
 * each chapter's header held at the top while its levels scroll under it.
 */
export function PuzzleLevelPath(props: PuzzleLevelPathProps) {
  return (
    <View class={`@container/level-path-body @Layout.fill w-full max-w-full gap-2 ${packClass("Plate", "frame")} ${props.class ?? ""}`} label={t("puzzle.path.name")}>
      <Show when={(props.levels ?? []).length && (props.chapters ?? []).length} fallback={
          <View class={`@Layout.fill justify-center items-center p-6 gap-2`} role="status">
            <Text class={`text-base leading-4.5 text-fg text-center bg-tile py-2 px-3`}>
              {t("puzzle.path.empty")}
            </Text>
          </View>
      }>
        <Scroll contentClass="pt-2 pb-6 px-2 gap-2">
          <For each={props.chapters}>
            {(c) => (
            <View class="mb-4 gap-0" label={c().label}>
              <View class={`sticky top-0 z-1 w-full gap-1 ${packClass("Plate", "frame")}`}>
                <View class="flex-row items-center w-full gap-1">
                  <Text class={`@Layout.fill font-display text-3xl font-bold leading-tight text-start whitespace-nowrap overflow-hidden @max-reflow/level-path-body:text-xl`}>
                    {c().label}
                  </Text>
                  <View class={`flex-row items-center text-caption bg-tile inset-shadow-lit text-fg transition duration-control py-0.5 px-2 gap-0.5 rounded-capsule`} label={t("puzzle.path.chapterStarsName", { earned: c().earned, total: c().total })}>
                    <Icon class={`text-gold size-icon-xs`} name="star" />
                    <Text class="text-base font-bold tabular-nums whitespace-nowrap ">
                      {t("puzzle.path.chapterStars", { earned: c().earned, total: c().total })}
                    </Text>
                  </View>
                </View>
                <View class={`w-full h-meter-thin bg-track gap-2`}>
                  <View class="absolute top-0 left-0 h-full bg-linear-to-r from-gold to-gold-hi shadow-glow shadow-gold" style={{ width: `${(100 * (c().total > 0 ? (c().earned >= c().total ? 1 : c().earned / c().total) : 0))}%` }} />
                </View>
              </View>
              <View class="gap-0" role="listbox" label={c().label}>
                <For each={props.levels}>
                  {(l, i) => (
                  <Show when={l().chapter === c().id}>
                    <View class="group/lane w-full px-18" data-starred={l().state === 'done'} data-worded={l().state === 'current' || l().state === 'open' || l().id === props.selected} data-state-current={(l().state) === 'current'} data-state-locked={(l().state) === 'locked'} data-state-open={(l().state) === 'open'} data-selected={l().id === props.selected}>
                      {/* The lane's inline padding is half a stop and each stop is a zero-width column, so x places a disc's centre across the row the roads run in. */}
                      <View class="relative flex-row items-center w-full pt-xs pb-xxl gap-0 group-data-worded/lane:pb-3xl">
                        <Show when={i() > 0 && (props.levels ?? [])[i() - 1]['chapter'] === l().chapter}>
                          <View class="absolute inset-y-0" style={{ left: `${100 * Math.min((props.levels ?? [])[i() - 1]['x'], l().x)}%`, width: `${100 * Math.abs((props.levels ?? [])[i() - 1]['x'] - l().x)}%` }}>
                            {/* The road along the lane's top edge, with a round joint at each end where it meets the vertical roads. */}
                            <View class={`absolute inset-x-0 top-0 -translate-y-1/2 h-meter-lg bg-fg shadow-plate ring-thick ring-shade-deep rounded-capsule data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent`} data-lit={l().state === 'done' || l().state === 'current'} />
                            <View class={`absolute left-0 top-0 -translate-x-1/2 -translate-y-1/2 size-meter-lg bg-fg shadow-plate ring-thick ring-shade-deep rounded-capsule data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent`} data-lit={l().state === 'done' || l().state === 'current'} />
                            <View class={`absolute right-0 top-0 translate-x-1/2 -translate-y-1/2 size-meter-lg bg-fg shadow-plate ring-thick ring-shade-deep rounded-capsule data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent`} data-lit={l().state === 'done' || l().state === 'current'} />
                          </View>
                        </Show>
                        <View class="@Layout.fill" style={{ flexGrow: String(String(l().x)) }} />
                        <View class="relative @Layout.content w-0 h-xxl @max-reflow/level-path-body:h-xl">
                          <Show when={i() > 0 && (props.levels ?? [])[i() - 1]['chapter'] === l().chapter}>
                            <View class={`absolute left-0 -translate-x-1/2 -top-xs bottom-1/2 w-meter-lg bg-fg shadow-plate ring-thick ring-shade-deep rounded-capsule data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent`} data-lit={l().state === 'done' || l().state === 'current'} />
                          </Show>
                          <Show when={i() + 1 < (props.levels ?? []).length && (props.levels ?? [])[i() + 1]['chapter'] === l().chapter}>
                            <View class={`absolute left-0 -translate-x-1/2 top-1/2 -bottom-xxl group-data-worded/lane:-bottom-3xl w-meter-lg bg-fg shadow-plate ring-thick ring-shade-deep rounded-capsule data-lit:bg-linear-to-r data-lit:from-gold-hi data-lit:to-gold data-lit:bg-transparent`} data-lit={(props.levels ?? [])[i() + 1]['state'] === 'done' || (props.levels ?? [])[i() + 1]['state'] === 'current'} />
                          </Show>
                          <View class="absolute left-0 top-1/2 -translate-x-1/2 -translate-y-1/2">
                            <View class={`flex-row items-center justify-center gap-1 group/node min-h-control min-w-control text-fg bg-linear-to-b from-plate-hi to-plate-lo shadow-float inset-ring-regular inset-ring-border-strong transition duration-control p-0 size-xl rounded-capsule @max-reflow/level-path-body:size-lg data-state-current:text-hud-accent-fg data-state-current:from-hud-accent-hi data-state-current:to-hud-accent data-state-current:shadow-glow-lg data-state-current:ring-beacon data-state-current:ring-entry-grain data-state-current:inset-ring-thick data-state-current:inset-ring-knob data-state-current:size-xxl data-state-locked:text-fg-muted data-state-locked:from-layer-2 data-state-locked:to-layer-1 data-state-locked:shadow-plate data-state-locked:inset-ring-regular data-state-locked:inset-ring-border data-state-open:shadow-float data-state-open:inset-ring-thick data-state-open:inset-ring-hud-accent hover:shadow-float hover:inset-ring-regular hover:inset-ring-border-strong data-selected:inset-shadow-lit data-selected:ring-marker data-selected:ring-knob data-selected:inset-ring-regular data-selected:inset-ring-border-strong focus-visible:ring-marker focus-visible:ring-rim-strong focus-visible:inset-ring-regular focus-visible:inset-ring-border-strong @max-reflow/level-path-body:data-state-current:size-xl`} role="option" selected={l().id === props.selected} disabled={l().state === 'locked'} label={l().state === 'locked' ? t("puzzle.path.levelLocked", { number: l().number }) : l().state === 'done' ? t("puzzle.path.levelDone", { number: l().number, stars: l().stars, max: l().maxStars }) : l().state === 'current' ? t("puzzle.path.levelCurrent", { number: l().number }) : t("puzzle.path.levelOpen", { number: l().number })} onPress={(e) => props.onChoose?.(e, l().id)} onAction={{ details: (e) => props.onDetails?.(e, l().id) }} data-state-current={(l().state) === 'current'} data-state-locked={(l().state) === 'locked'} data-state-open={(l().state) === 'open'} data-selected={l().id === props.selected}
                              current={l().state === "current"}
                              agentActions={props.onDetails && l().state !== "locked" ? "details" : undefined}
                              onAgent={(e) => { if (e.key === "details") props.onDetails?.(e, l().id); }}
                            >
                              <View class="items-center mx-auto gap-2 size-full">
                                <Show when={l().state === 'locked'} fallback={
                                    <Text class={`text-4xl leading-flat font-bold tabular-nums whitespace-nowrap text-shadow-lift text-shadow-bg group-data-state-current/node:text-display-lg group-data-state-current/node:text-shadow-none`} data-length-long={(l().number >= 10000 ? 'longer' : l().number >= 1000 ? 'long' : null) === 'long'} data-length-longer={(l().number >= 10000 ? 'longer' : l().number >= 1000 ? 'long' : null) === 'longer'}>
                                      {formatNumber(l().number)}
                                    </Text>
                                }>
                                  <Icon class="size-19/50" name="lock" />
                                </Show>
                              </View>
                            </View>
                            <Show when={l().state === 'done'}>
                              <View class={`flex-row items-end absolute top-full -mt-3 left-1/2 -translate-x-1/2 bg-linear-to-b from-plate-hi to-plate-lo shadow-plate py-0.5 px-1 gap-0 rounded-capsule`} data-state-current={(l().state) === 'current'} data-state-locked={(l().state) === 'locked'} data-state-open={(l().state) === 'open'}>
                                <Icon class="text-fg-muted size-icon-xs @max-reflow/level-path-body:size-icon-xxs data-lit:text-gold " name="star" data-lit={l().stars >= 1} />
                                <Show when={l().maxStars >= 2}>
                                  <Icon class="text-fg-muted size-icon @max-reflow/level-path-body:size-icon-sm data-lit:text-gold " name="star" data-lit={l().stars >= 2} />
                                </Show>
                                <Show when={l().maxStars >= 3}>
                                  <Icon class="text-fg-muted size-icon-xs @max-reflow/level-path-body:size-icon-xxs data-lit:text-gold " name="star" data-lit={l().stars >= 3} />
                                </Show>
                              </View>
                            </Show>
                            <Show when={l().state === 'current'} fallback={
                                <Show when={l().id === props.selected} fallback={
                                    <Show when={l().state === 'open'}>
                                      <Text class={`font-bold text-xs leading-loose text-fg absolute top-full mt-1 left-1/2 -translate-x-1/2 whitespace-nowrap tracking-label uppercase bg-tile py-0 px-1 group-data-starred/lane:mt-3`}>
                                        {t("puzzle.path.open")}
                                      </Text>
                                    </Show>
                                }>
                                  <Text class={`font-bold text-xs leading-loose text-fg absolute top-full mt-1 left-1/2 -translate-x-1/2 whitespace-nowrap tracking-label uppercase bg-tile py-0 px-1 group-data-starred/lane:mt-3`}>
                                    {t("puzzle.path.selected")}
                                  </Text>
                                </Show>
                            }>
                              <Text class={`absolute top-full mt-1 left-1/2 -translate-x-1/2 whitespace-nowrap font-bold tracking-label uppercase text-caption text-hud-accent-fg bg-hud-accent-hi rounded-control py-0.75 px-3`}>
                                {t("puzzle.path.play")}
                              </Text>
                            </Show>
                          </View>
                        </View>
                        <View class="@Layout.fill" style={{ flexGrow: String(`${(1 + (-(l().x)))}`) }} />
                      </View>
                    </View>
                  </Show>
                  )}
                </For>
              </View>
            </View>
            )}
          </For>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<PuzzleLevelPathProps>> = {
  default: {"selected":"","chapters":[{"id":"c1","label":"Candy Meadow","earned":7,"total":12}],"levels":[{"id":"l1","chapter":"c1","number":1,"state":"done","stars":3,"maxStars":3,"x":0.5},{"id":"l2","chapter":"c1","number":2,"state":"done","stars":2,"maxStars":3,"x":0.75},{"id":"l3","chapter":"c1","number":3,"state":"done","stars":2,"maxStars":3,"x":0.5},{"id":"l4","chapter":"c1","number":4,"state":"current","stars":0,"maxStars":3,"x":0.25},{"id":"l5","chapter":"c1","number":5,"state":"locked","stars":0,"maxStars":3,"x":0.5}]},
  empty: {"selected":"","chapters":[],"levels":[]},
  selected: {"selected":"l2","chapters":[{"id":"c1","label":"Candy Meadow","earned":7,"total":12}],"levels":[{"id":"l1","chapter":"c1","number":1,"state":"done","stars":3,"maxStars":3,"x":0.5},{"id":"l2","chapter":"c1","number":2,"state":"done","stars":2,"maxStars":3,"x":0.75},{"id":"l3","chapter":"c1","number":3,"state":"open","stars":0,"maxStars":3,"x":0.5},{"id":"l4","chapter":"c1","number":4,"state":"current","stars":0,"maxStars":3,"x":0.25}]},
  locked: {"selected":"","chapters":[{"id":"c9","label":"Frosted Peaks","earned":0,"total":9}],"levels":[{"id":"l41","chapter":"c9","number":41,"state":"locked","stars":0,"maxStars":3,"x":0.5},{"id":"l42","chapter":"c9","number":42,"state":"locked","stars":0,"maxStars":3,"x":0.25},{"id":"l43","chapter":"c9","number":43,"state":"locked","stars":0,"maxStars":3,"x":0.5}]},
  overflow: {"selected":"l12","chapters":[{"id":"c1","label":"Candy Meadow","earned":12,"total":12},{"id":"c2","label":"The Very Long Caramel Causeway Beyond the Whispering Lemonade Falls","earned":4,"total":18}],"levels":[{"id":"l9","chapter":"c1","number":9,"state":"done","stars":3,"maxStars":3,"x":0.25},{"id":"l10","chapter":"c1","number":10,"state":"done","stars":3,"maxStars":3,"x":0.5},{"id":"l11","chapter":"c1","number":11,"state":"done","stars":3,"maxStars":3,"x":0.75},{"id":"l12","chapter":"c1","number":12,"state":"done","stars":3,"maxStars":3,"x":0.5},{"id":"l13","chapter":"c2","number":13,"state":"done","stars":1,"maxStars":3,"x":0.25},{"id":"l14","chapter":"c2","number":14,"state":"done","stars":3,"maxStars":3,"x":0.5},{"id":"l15","chapter":"c2","number":15,"state":"open","stars":0,"maxStars":3,"x":0.75},{"id":"l16","chapter":"c2","number":1016,"state":"current","stars":0,"maxStars":3,"x":0.5},{"id":"l17","chapter":"c2","number":1017,"state":"locked","stars":0,"maxStars":3,"x":0.25},{"id":"l18","chapter":"c2","number":1018,"state":"locked","stars":0,"maxStars":3,"x":0.5}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Play"} as const;
