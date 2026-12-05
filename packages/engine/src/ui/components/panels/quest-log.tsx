import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import "./quest-log.en.strings.ts";

/** A quest row: group a group's id; tracked the one the HUD follows; fresh an update the player has not read. */
export interface RpgQuestLogQuest {
  /** Stable key; `selected` and the callbacks name the quest by it. */
  id: string;
  /** The id of its group; a quest whose group is not in `groups` is not listed. */
  group: string;
  /** The quest's name, on one line. */
  name: string;
  /** The HUD follows this quest: its marker lit and a flag at the row's end (not in a done group). */
  tracked: boolean;
  /** An update the player has not read: a "New" badge (not in a done group). */
  fresh: boolean;
  /** The quest's type glyph on its medallion (an icon name: crown, sword, map); none draws the diamond marker. */
  icon?: string;
  /** A short line under the name (region, recommended level); omitted or empty hides it. */
  detail?: string;
  /** Progress through the quest, a 0..1 fraction (clamped), as the game counts it; none draws no bar, nor does a done group. */
  progress?: number;
}

export interface RpgQuestLogProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The log's heading (Quest Journal); also its label. */
  title: string;
  /** Hide the heading strip, where the host draws its own (QuestJournal); the title still labels the list. Default false. */
  hideTitle?: boolean;
  /** The groups in order, keyed rows of { id, label, done }: done marks the group of finished quests, shown struck and quiet. A group with no quests is not shown. */
  groups: ReadonlyArray<{ id: string; label: string; done: boolean }>;
  /** The quests, keyed rows of { id, group, name, tracked, fresh }: group a group's id; tracked the one the HUD follows; fresh an update the player has not read. */
  quests: ReadonlyArray<RpgQuestLogQuest>;
  /** The id of the quest shown in detail, its row selected with a chevron; empty is none. */
  selected: string;
  /** A quest row pressed: the event and the quest's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The `details` action on a focused row, or an agent's track request: the event and the quest's id; the game flips `tracked`. */
  onTrack?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's quests as a list grouped as the game groups it (main, side,
 * finished), with which one is tracked, which are new and how far each has
 * got. Pack-slotted rows, diamond tracking markers or type medallions, gold
 * New badges, progress bars, a scroll-fade mask and a compact empty state.
 *
 * Also known as: quest list, mission list, task list, objectives list, journal, quest tracker list.
 */
export function RpgQuestLog(props: RpgQuestLogProps) {
  return (
    <View
      class={`@container/quest-log-body relative @Layout.pane w-full max-h-full gap-2 ${packClass("RpgQuestLog", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title}
    >
      <Show when={!props.hideTitle}>
        <View class={`flex-row items-center min-h-control ${packClass("RpgQuestLog", "header")} w-full py-1 px-4 gap-2`}>
          <Text class={`@Layout.fill ${packClass("RpgQuestLog", "title")}`}>
            {props.title}
          </Text>
        </View>
      </Show>
      <Show
        when={props.quests.length}
        fallback={
          <View class="justify-center items-center w-full py-6" role="status">
            <EmptyState icon="flag" title={t("rpg.quests.empty")} />
          </View>
        }
      >
        <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="py-1 gap-3">
          <For each={props.groups}>
            {(g) => {
              const groupQuests = () => props.quests.filter((q) => q.group === g().id);
              return (
                <Show when={groupQuests().length > 0}>
                  <View class="w-full gap-1" label={g().label} data-done={g().done}>
                    <View class={`group/heading flex-row items-center ${packClass("RpgQuestLog", "group")} pt-1 pb-0.5 px-2 gap-1.5`} role="heading" data-done={g().done}>
                      <View class={`w-dot-lg h-indicator ${packClass("RpgQuestLog", "group-mark")}`} data-done={g().done} />
                      <Text class={`${packClass("RpgQuestLog", "group-label")} whitespace-nowrap text-ellipsis overflow-hidden`}>
                        {g().label}
                      </Text>
                    </View>
                    <View class="w-full gap-1" role="listbox" label={g().label}>
                      <For each={groupQuests()} key={(q) => q.id}>
                        {(q) => (
                          <View
                            class={`flex-row items-center justify-start group/row ${packClass("RpgQuestLog", "quest")} w-full min-h-control-lg pe-md ps-md py-sm gap-sm ${packClass("RpgQuestLog", "quest-state")}`}
                            role="option"
                            tabIndex={0}
                            data-fresh={q().fresh}
                            selected={q().id === props.selected}
                            label={q().name}
                            onPress={(e) => props.onChoose?.(e, q().id)}
                            onAction={{ details: (e) => props.onTrack?.(e, q().id) }}
                            data-tracked={q().tracked}
                            data-done={g().done}
                            data-selected={q().id === props.selected}
                            current={q().tracked}
                            agentActions={props.onTrack ? "track" : undefined}
                            onAgent={(e) => { if (e.key === "track") props.onTrack?.(e, q().id); }}
                          >
                            <View class="flex-row items-center w-full gap-md">
                              <Show
                                when={q().icon}
                                fallback={
                                  <View
                                    class={`${packClass("RpgQuestLog", "marker")} mx-sm size-dot-lg`}
                                    data-tracked={q().tracked}
                                    data-done={g().done}
                                  />
                                }
                              >
                                <View
                                  class={`size-xl @Layout.content items-center justify-center clip-octagon ${packClass("RpgQuestLog", "medallion")}`}
                                  data-tracked={q().tracked}
                                  data-done={g().done}
                                >
                                  <Icon class="size-icon-xl" name={q().icon!} />
                                </View>
                              </Show>
                              <View class="@Layout.fill flex-col gap-xs min-w-0">
                                <Text class={`text-start ${packClass("RpgQuestLog", "name")} whitespace-nowrap text-ellipsis overflow-hidden`}>
                                  {q().name}
                                </Text>
                                <Show when={q().detail}>
                                  <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RpgQuestLog", "detail")}`}>
                                    {q().detail}
                                  </Text>
                                </Show>
                                <Show when={q().progress !== undefined && !g().done}>
                                  <View class={`w-full h-meter overflow-hidden ${packClass("RpgQuestLog", "progress")}`}>
                                    <View class={`h-full ${packClass("RpgQuestLog", "progress-fill")}`} style={{ width: `${Math.round(Math.min(1, Math.max(0, q().progress!)) * 100)}%` }} />
                                  </View>
                                </Show>
                              </View>
                              <Show when={q().fresh && !g().done}>
                                <Badge tone="gold" variant="solid" class={packClass("RpgQuestLog", "fresh")}>
                                  {t("rpg.quests.fresh")}
                                </Badge>
                              </Show>
                              <Show when={q().tracked && !g().done}>
                                <Icon class={`size-icon-sm ${packClass("RpgQuestLog", "chevron")}`} name="flag" />
                              </Show>
                              <Show when={q().id === props.selected}>
                                <Icon class={`${packClass("RpgQuestLog", "chevron")} size-icon-sm rtl:-scale-x-100 rtl:scale-y-100`} name="chevronRight" />
                              </Show>
                            </View>
                          </View>
                        )}
                      </For>
                    </View>
                  </View>
                </Show>
              );
            }}
          </For>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgQuestLogProps>> = {
  default: {"title":"Quest Journal","groups":[{"id":"main","label":"Main Quests","done":false},{"id":"side","label":"Side Quests","done":false},{"id":"done","label":"Completed","done":true}],"quests":[{"id":"crown","group":"main","name":"The Hollow Crown","tracked":true,"fresh":false,"icon":"crown","detail":"Greywater Keep · Level 14","progress":0.6},{"id":"bell","group":"side","name":"The Sunken Bell","tracked":false,"fresh":true,"icon":"map","detail":"Drowned Abbey · Level 12","progress":0.25},{"id":"wolves","group":"side","name":"Wolves at the Mill","tracked":false,"fresh":false,"icon":"sword","detail":"Millbrook · Level 10","progress":0.8},{"id":"heir","group":"done","name":"The Lost Heir","tracked":false,"fresh":false,"icon":"crown","detail":"Greywater Keep"}],"selected":"crown"},
  empty: {"title":"Quest Journal","groups":[],"quests":[],"selected":""},
  overflow: {"title":"Quest Journal of the Long Campaign","groups":[{"id":"main","label":"Main Quests of the Second Act","done":false},{"id":"side","label":"Side Quests","done":false},{"id":"done","label":"Completed","done":true}],"quests":[{"id":"crown","group":"main","name":"The Hollow Crown","tracked":true,"fresh":false},{"id":"gate","group":"main","name":"Ashes of the Ninefold Gate beneath the Drowned Abbey","tracked":false,"fresh":true},{"id":"bell","group":"side","name":"The Sunken Bell","tracked":false,"fresh":false},{"id":"lantern","group":"side","name":"A Lantern for the Ferryman’s Daughter","tracked":false,"fresh":true},{"id":"heir","group":"done","name":"The Lost Heir","tracked":false,"fresh":false},{"id":"mill","group":"done","name":"Wolves at the Mill","tracked":false,"fresh":false}],"selected":"crown"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Track"} as const;
