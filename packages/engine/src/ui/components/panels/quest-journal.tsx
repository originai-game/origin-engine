import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import { GameTile } from "../base/game-tile";
import "./quest-journal.en.strings.ts";
import "../hud/rpg.en.strings.ts";

/** One group of quests, also a filter tab. */
export interface QuestJournalGroup {
  /** Stable key, matched against each quest's `group`; do not use `"all"`, the built-in first tab. */
  id: string;
  /** Group heading and tab text (Main story, Side quests). */
  label: string;
  /** The group of finished quests: shown struck and quiet, counted as completed, and by default its quests cannot be tracked or located. */
  done: boolean;
}

/** One quest in the journal. */
export interface QuestJournalEntry {
  /** Stable key; `selected` and the callbacks name the quest by it. */
  id: string;
  /** The id of its group; a quest whose group is not in `groups` is left out of the list, the counts and the detail pane. */
  group: string;
  /** The quest's name. */
  name: string;
  /** The HUD follows this quest: its diamond lit gold in the list; the foot band's main action reads Stop tracking. */
  tracked: boolean;
  /** An update the player has not read: a New word on its row (not in a done group). */
  fresh: boolean;
  /** The quest's type glyph before its name in the list (crown, sword, map). */
  icon?: string;
  /** The region or level line under the name, in the list and the detail. */
  detail?: string;
  /** Progress through the quest, a 0..1 fraction (clamped), as the game counts it; omitted (or in a done group) draws no meter. */
  progress?: number;
  /** Quest category label, the kicker over the detail's title (e.g. "Main quest"); omitted uses its group's label. */
  label?: string;
  /** Narrative summary for the detail pane. */
  summary: string;
  /** The checklist: keyed rows of `{ id, text, done, optional, step, progress }`: step 0 is a stage, 1 a task under it; done ticks its box; optional tags it; progress a count as the game words it (`"1 / 3"`), empty or omitted hides it. Omitted shows none. */
  objectives?: ReadonlyArray<{ id: string; text: string; done: boolean; optional: boolean; step: number; progress?: string }>;
  /** The rewards as item slots: keyed rows of `{ id, icon, label, amount, rarity }`: icon an atlas icon, label its name; amount the figure on the slot (`"1,200"`), empty or omitted hides it; rarity common, uncommon, rare, epic or legendary (the slot's rim), empty or omitted common. Omitted shows none. */
  rewards?: ReadonlyArray<{ id: string; icon: string; label: string; amount?: string; rarity?: string }>;
  /** Show the Track / Stop tracking foot action while it is selected; default true, false in a done group. */
  canTrack?: boolean;
  /** Show the Show on map foot action while it is selected; default true, false in a done group. */
  canLocate?: boolean;
  /** Art for a plate at the head of the detail (og.load.texture); 0 or omitted draws none. */
  scenery?: Texture | 0;
}

export interface QuestJournalProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Journal heading (default "Quest journal"). */
  title?: string;
  /** Quest groups in order (Main, Side, Completed); each is also a filter tab after a built-in "All" tab. */
  groups: ReadonlyArray<QuestJournalGroup>;
  /** All quests in the journal. */
  quests: ReadonlyArray<QuestJournalEntry>;
  /** Controlled selected quest id; omitted, the journal tracks it itself. An id not under the current filter falls back to its first quest. */
  selected?: string;
  /** Controlled active group filter id (`"all"` or a group id); omitted, the journal tracks it itself from `"all"`. */
  filter?: string;
  /** A quest row pressed: the event and the quest's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Track / Stop tracking pressed in the foot band, or the `details` action on a row: the event and the quest's id; the game flips `tracked`. */
  onTrack?: (e: UiEvent, key?: string) => void;
  /** Show on map pressed in the foot band: the event and the quest's id. */
  onLocate?: (e: UiEvent, key?: string) => void;
  /** A filter tab picked: the event and the group id (`"all"` for the All tab). */
  onFilter?: (e: UiEvent, groupId: string) => void;
}

function detailSection(title: string) {
  return (
    <View class="flex-row items-center gap-3" role="heading" level={3}>
      <Text class="whitespace-nowrap @Type.kicker">{title}</Text>
      <View class="@Layout.fill @Surface.hairline" />
    </View>
  );
}

function QuestListPane(props: {
  title: string;
  groups: ReadonlyArray<QuestJournalGroup>;
  quests: ReadonlyArray<QuestJournalEntry>;
  selected: string;
  onChoose?: ((e: UiEvent, key?: string) => void) | undefined;
  onTrack?: ((e: UiEvent, key?: string) => void) | undefined;
}) {
  return (
    <View class="@Layout.pane @Layout.fill w-full max-h-full" label={props.title}>
      <Show
        when={props.quests.length}
        fallback={
          <View class="justify-center items-center w-full py-6" role="status">
            <Text class={packClass("QuestJournal", "list-empty")}>{t("rpg.quests.empty")}</Text>
          </View>
        }
      >
        <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="py-1 gap-4">
          <For each={props.groups}>
            {(g) => {
              const groupQuests = () => props.quests.filter((q) => q.group === g().id);
              return (
                <Show when={groupQuests().length > 0}>
                  <View class="w-full gap-1" label={g().label} data-done={g().done}>
                    <View class="flex-row items-center gap-3 px-2 pb-1" role="heading" level={3}>
                      <Text class={`whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestJournal", "group")}`} data-done={g().done}>
                        {g().label}
                      </Text>
                      <View class="@Layout.fill @Surface.hairline" />
                    </View>
                    <View class="w-full gap-0.5" role="listbox" focusGroup="stop" label={g().label}>
                      <For each={groupQuests()} key={(q) => q.id}>
                        {(q) => (
                          <View
                            class={`group/row flex-row items-center w-full min-h-control-lg ps-3 pe-3 py-2 gap-3 ${packClass("QuestJournal", "quest")}`}
                            role="option"
                            tabIndex={0}
                            data-fresh={q().fresh}
                            selected={q().id === props.selected}
                            label={q().name}
                            onPress={(e) => props.onChoose?.(e, q().id)}
                            onAction={{ details: (e) => props.onTrack?.(e, q().id) }}
                            data-tracked={q().tracked && !g().done}
                            data-done={g().done}
                            current={q().tracked}
                            agentActions={props.onTrack ? "track" : undefined}
                            onAgent={(e) => { if (e.key === "track") props.onTrack?.(e, q().id); }}
                          >
                            <View class={`@Layout.content size-dot-lg ${packClass("QuestJournal", "marker")}`} data-tracked={q().tracked && !g().done} data-done={g().done} />
                            <Show when={q().icon}>
                              <Icon class={`@Layout.content size-icon-lg ${packClass("QuestJournal", "glyph")}`} name={q().icon!} />
                            </Show>
                            <View class="@Layout.fill flex-col gap-1 min-w-0">
                              <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestJournal", "row-name")}`}>
                                {q().name}
                              </Text>
                              <Show when={q().detail}>
                                <Text class={`text-start whitespace-nowrap text-ellipsis overflow-hidden ${packClass("QuestJournal", "detail")}`}>
                                  {q().detail}
                                </Text>
                              </Show>
                              <Show when={q().progress !== undefined && !g().done}>
                                <Progress size="sm" class="mt-0.5 max-w-pane-xs" value={Math.round(Math.min(1, Math.max(0, q().progress!)) * 100)} label={q().name} />
                              </Show>
                            </View>
                            <Show when={q().fresh && !g().done}>
                              <Text class={`@Layout.content ${packClass("QuestJournal", "fresh")}`}>{t("rpg.quests.fresh")}</Text>
                            </Show>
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

function QuestDetailPane(props: {
  name: string;
  label: string;
  giver: string;
  summary: string;
  objectives?: QuestJournalEntry["objectives"];
  rewards?: QuestJournalEntry["rewards"];
  scenery: Texture | 0;
}) {
  const firstStage = () => (props.objectives ?? []).findIndex((o) => o.step === 0 && !o.done);
  return (
    <View class="@Layout.fill min-h-0 @Surface.well" label={props.name}>
      <Scroll class="@Layout.fill mask-scroll-y" contentClass="flex-col gap-5 p-5">
        <Show when={props.scenery !== 0}>
          <View class="relative w-full h-4xl @Layout.content overflow-hidden @Surface.slot">
            <Image class="absolute inset-0 size-full object-cover" src={props.scenery} />
          </View>
        </Show>
        <View class="flex-col gap-2">
          <Show when={props.label}>
            <Text class="@Type.kicker">{props.label}</Text>
          </Show>
          <Text class={packClass("QuestJournal", "heading")} role="heading" level={2}>{props.name}</Text>
          <Show when={props.giver}>
            <Text class={packClass("QuestJournal", "giver")}>{props.giver}</Text>
          </Show>
        </View>
        <Show when={props.summary}>
          <Text class={`max-w-pane-md ${packClass("QuestJournal", "summary")}`}>{props.summary}</Text>
        </Show>
        <Show when={(props.objectives ?? []).length}>
          <View class="flex-col gap-2" role="group" label={t("rpg.quest.objectives")}>
            {detailSection(t("rpg.quest.objectives"))}
            <View class={`flex-col gap-1 ${packClass("List", "cascade")}`} role="list">
              <For each={props.objectives ?? []} key={(o) => o.id}>
                {(o, i) => (
                  <View class={`group/obj flex-row items-baseline gap-3 py-1 data-step1:ms-6 ${packClass("List", "item")}`} role="listitem" label={o().text} checked={o().done} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done}>
                    <View class={`@Layout.content size-dot-lg data-step1:size-dot ${packClass("QuestJournal", "check")}`} data-step1={o().step === 1} data-current={i() === firstStage()} data-done={o().done} cue="stamp" cueKey={o().done ? 1 : 0} />
                    <Text class={`@Layout.fill ${packClass("QuestJournal", "objective-text")}`}>{o().text}</Text>
                    <Show when={o().optional}>
                      <Text class={`@Layout.content whitespace-nowrap ${packClass("QuestJournal", "optional")}`}>{t("rpg.quest.optional")}</Text>
                    </Show>
                    <Show when={o().progress}>
                      <Text class={`@Layout.content whitespace-nowrap ${packClass("QuestJournal", "progress")}`}>{o().progress}</Text>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </View>
        </Show>
        <Show when={(props.rewards ?? []).length}>
          <View class="flex-col gap-3" role="group" label={t("rpg.quest.rewards")}>
            {detailSection(t("rpg.quest.rewards"))}
            <View class={`flex-row flex-wrap gap-3 ${packClass("List", "cascade")}`} role="list">
              <For each={props.rewards ?? []} key={(r) => r.id}>
                {(r) => (
                  <View class={`w-art items-center gap-xs ${packClass("List", "item")}`} role="listitem" label={r().amount ? `${r().amount} ${r().label}` : r().label}>
                    <GameTile icon={r().icon} name={r().label} rarity={r().rarity || "common"} size="md">
                      <Show when={r().amount}>
                        <Text class={`absolute bottom-xxs end-xs ${packClass("QuestJournal", "reward-amount")}`}>{r().amount}</Text>
                      </Show>
                    </GameTile>
                    <Text class={`max-w-full line-clamp-2 text-center ${packClass("QuestJournal", "reward-name")}`}>{r().label}</Text>
                  </View>
                )}
              </For>
            </View>
          </View>
        </Show>
      </Scroll>
    </View>
  );
}

/**
 * The player's quests by group, how many are active and completed, and the
 * selected quest's story, objectives and rewards, with track and show on map.
 * A window: its band the title over the active count, its strip the
 * group tabs with their counts, its body a grouped list of quest rows (the tracked
 * quest's diamond gold, the selected row lit) beside the selected quest's
 * page in a well, its foot band the completed meter at the start and the
 * keyed Show on map and Track actions at the end. Narrow, the page falls
 * under the list.
 *
 * Also known as: quest log, journal, mission log, task list, objectives screen, quest book, missions menu.
 */
export function QuestJournal(props: QuestJournalProps) {
  const world = useWorld();
  const localFilter = createSignal(props.filter ?? "all");
  const localSelected = createSignal(props.selected ?? props.quests[0]?.id ?? "");

  const activeFilter = () => props.filter ?? localFilter();

  const doneGroupIds = createMemo(() => new Set(props.groups.filter((g) => g.done).map((g) => g.id)));
  // Only quests in a known group are listed, so only they are counted.
  const listedQuests = createMemo(() => {
    const known = new Set(props.groups.map((g) => g.id));
    return props.quests.filter((q) => known.has(q.group));
  });
  const activeCount = createMemo(() => listedQuests().filter((q) => !doneGroupIds().has(q.group)).length);
  const completedCount = createMemo(() => listedQuests().filter((q) => doneGroupIds().has(q.group)).length);

  const visibleGroups = createMemo(() => {
    const f = activeFilter();
    return f === "all" ? props.groups : props.groups.filter((g) => g.id === f);
  });

  const visibleQuests = createMemo(() => {
    const f = activeFilter();
    return f === "all" ? listedQuests() : props.quests.filter((q) => q.group === f);
  });

  const selectedId = createMemo(() => {
    const picked = props.selected ?? localSelected();
    if (picked && visibleQuests().some((q) => q.id === picked)) return picked;
    return visibleQuests()[0]?.id ?? "";
  });

  const selectedQuest = createMemo(() => props.quests.find((q) => q.id === selectedId()));

  const tracking = () => {
    const q = selectedQuest();
    return q ? (q.canTrack ?? !doneGroupIds().has(q.group)) : false;
  };
  const locating = () => {
    const q = selectedQuest();
    return q ? (q.canLocate ?? !doneGroupIds().has(q.group)) : false;
  };
  const total = () => listedQuests().length;

  return (
    <Panel
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      variant="flush"
      icon="compass"
      title={props.title || t("rpg.journal.title")}
      subtitle={t("rpg.journal.active", { count: formatNumber(activeCount()) })}
      strip={() => (
        <Tabs
          scrollable
          label={t("rpg.journal.filters")}
          value={activeFilter()}
          onValueChange={(v, d) => {
            localFilter.set(v);
            props.onFilter?.(d.event ?? apiEvent(world, "select"), v);
          }}
        >
          <Tab value="all" badge={formatNumber(total())}>
            <Text>{t("rpg.journal.all")}</Text>
          </Tab>
          <For each={props.groups} key={(g) => g.id}>
            {(g) => (
              <Tab value={g().id} badge={formatNumber(listedQuests().filter((q) => q.group === g().id).length)}>
                <Text>{g().label}</Text>
              </Tab>
            )}
          </For>
        </Tabs>
      )}
      footer={() => (
        <>
          <Text class={`whitespace-nowrap ${packClass("QuestJournal", "foot-label")}`}>
            {t("rpg.journal.completed", { count: formatNumber(completedCount()) })}
          </Text>
          <Progress class="w-pane-xs max-w-1/3" value={total() > 0 ? Math.round((completedCount() / total()) * 100) : 0} label={t("rpg.journal.completed", { count: formatNumber(completedCount()) })} />
          <View class="@Layout.fill" />
          <Show when={locating()}>
            <Button size="sm" leadingIcon="map" label={t("rpg.quest.locate")} onPress={(e) => { const q = selectedQuest(); if (q) props.onLocate?.(e, q.id); }}>
              <Text>{t("rpg.quest.locate")}</Text>
            </Button>
          </Show>
          <Show when={tracking()}>
            <Button
              size="sm"
              action="details"
              variant={selectedQuest()?.tracked ? "neutral" : "primary"}
              label={selectedQuest()?.tracked ? t("rpg.quest.untrack") : t("rpg.quest.track")}
              onPress={(e) => { const q = selectedQuest(); if (q) props.onTrack?.(e, q.id); }}
            >
              <Text>{selectedQuest()?.tracked ? t("rpg.quest.untrack") : t("rpg.quest.track")}</Text>
            </Button>
          </Show>
        </>
      )}
    >
      <View class="@container/quest-journal-body @Layout.fill min-h-0 w-full">
        <View class="@Layout.fill min-h-0 w-full flex-row gap-5 p-5 @max-xxl/quest-journal-body:flex-col @max-xxl/quest-journal-body:gap-4 @max-xxl/quest-journal-body:p-4">
          <View class="w-2/5 shrink-0 min-h-0 min-w-0 @max-xxl/quest-journal-body:w-full @max-xxl/quest-journal-body:h-2/5">
            <QuestListPane
              title={props.title || t("rpg.journal.title")}
              groups={visibleGroups()}
              quests={visibleQuests()}
              selected={selectedId()}
              onChoose={(e, key) => {
                if (key) localSelected.set(key);
                props.onChoose?.(e, key);
              }}
              onTrack={props.onTrack}
            />
          </View>
          <View class="@Layout.fill min-h-0 min-w-0">
            <Show
              when={selectedQuest()}
              fallback={
                <View class={`@Layout.fill items-center justify-center p-lg ${packClass("QuestJournal", "empty")}`}>
                  <Text class="text-center">{t("rpg.journal.empty")}</Text>
                </View>
              }
            >
              {(quest) => {
                const groupLabel = () => props.groups.find((g) => g.id === quest().group)?.label ?? "";
                return (
                  <QuestDetailPane
                    name={quest().name}
                    label={quest().label ?? groupLabel()}
                    giver={quest().detail ?? ""}
                    summary={quest().summary}
                    objectives={quest().objectives}
                    rewards={quest().rewards}
                    scenery={quest().scenery ?? 0}
                  />
                );
              }}
            </Show>
          </View>
        </View>
      </View>
    </Panel>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<QuestJournalProps>> = {
  default: {
    title: "Quest journal",
    groups: [
      { id: "main", label: "Main story", done: false },
      { id: "side", label: "Side quests", done: false },
      { id: "done", label: "Completed", done: true },
    ],
    quests: [
      {
        id: "beacon",
        group: "main",
        name: "Light the Coastal Beacons",
        tracked: true,
        fresh: false,
        icon: "fire",
        detail: "Lantern Coast · Level 18",
        progress: 0.55,
        label: "Main quest · Chapter 3",
        summary: "The sea fog grows thicker every dusk. Relight the ancient braziers along the cliff road to guide the harbor fleet safely past the shoals.",
        objectives: [
          { id: "o1", text: "Cross the flooded causeway", done: true, optional: false, step: 0 },
          { id: "o2", text: "Ignite the cliffside braziers (2 / 3)", done: false, optional: false, step: 0 },
          { id: "o2a", text: "Recover fire oil from the watchtower", done: true, optional: false, step: 1 },
          { id: "o2b", text: "Reach the northern headland", done: false, optional: false, step: 1 },
          { id: "o3", text: "Speak with Keeper Halden without alerting the patrol", done: false, optional: true, step: 0 },
        ],
        rewards: [
          { id: "r1", icon: "coin", label: "Gold", amount: "1,200" },
          { id: "r2", icon: "sword", label: "Beacon Guard’s Saber", rarity: "legendary" },
          { id: "r3", icon: "star", label: "Experience", amount: "2,400" },
        ],
        canTrack: true,
        canLocate: true,
        scenery: 0,
      },
      {
        id: "archive",
        group: "side",
        name: "Whispers in the Sunken Archive",
        tracked: false,
        fresh: true,
        icon: "map",
        detail: "Sunken Archive · Level 16",
        progress: 0.2,
        label: "Side quest · Exploration",
        summary: "Archivist Velen believes three brass astrolabes survived the flood in the lower stacks.",
        objectives: [
          { id: "a1", text: "Retrieve brass astrolabes (1 / 3)", done: false, optional: false, step: 0 },
          { id: "a2", text: "Return to Archivist Velen", done: false, optional: false, step: 0 },
        ],
        rewards: [
          { id: "ar1", icon: "gem", label: "Moonstones", amount: "×5", rarity: "uncommon" },
          { id: "ar2", icon: "map", label: "Archive Key", rarity: "rare" },
        ],
        canTrack: true,
        canLocate: true,
        scenery: 0,
      },
      {
        id: "ferry",
        group: "done",
        name: "Passage Across Ashbridge",
        tracked: false,
        fresh: false,
        icon: "crown",
        detail: "Ashbridge",
        label: "Main quest · Completed",
        summary: "You secured safe passage across the ruined bridge and reached Lantern Coast.",
        objectives: [{ id: "f1", text: "Negotiate with the bridge watch", done: true, optional: false, step: 0 }],
        rewards: [{ id: "fr1", icon: "coin", label: "Gold", amount: "500" }],
        canTrack: false,
        canLocate: false,
        scenery: 0,
      },
      {
        id: "warden",
        group: "main",
        name: "The Harbor Warden",
        tracked: false,
        fresh: false,
        icon: "skull",
        detail: "Lantern Coast · Level 20",
        progress: 0,
        label: "Main quest · Chapter 3",
        summary: "The Warden holds the harbor chain. Break his hold once the beacons burn.",
        objectives: [{ id: "w1", text: "Light every coastal beacon", done: false, optional: false, step: 0 }],
        rewards: [{ id: "wr1", icon: "shield", label: "Warden’s Aegis", rarity: "epic" }],
        canTrack: true,
        canLocate: false,
        scenery: 0,
      },
      {
        id: "orchard",
        group: "side",
        name: "Blight in the Salt Orchard",
        tracked: false,
        fresh: false,
        icon: "leaf",
        detail: "Saltmarsh · Level 15",
        progress: 0.66,
        label: "Side quest · Hunt",
        summary: "Something gnaws the roots of the salt apples. Farmer Odile pays in cider and coin.",
        objectives: [{ id: "b1", text: "Burn the blighted roots (4 / 6)", done: false, optional: false, step: 0 }],
        rewards: [{ id: "br1", icon: "coin", label: "Gold", amount: "300" }],
        canTrack: true,
        canLocate: true,
        scenery: 0,
      },
      {
        id: "smith",
        group: "side",
        name: "Ore for the Smith of Pell",
        tracked: false,
        fresh: true,
        icon: "sword",
        detail: "Pell · Level 12",
        progress: 0.1,
        label: "Side quest · Gathering",
        summary: "Bryn the smith needs moonsilver ore from the old quarry to finish the harbor gate.",
        objectives: [{ id: "s1", text: "Mine moonsilver ore (1 / 8)", done: false, optional: false, step: 0 }],
        rewards: [{ id: "sr1", icon: "sword", label: "Moonsilver Edge", rarity: "rare" }],
        canTrack: true,
        canLocate: true,
        scenery: 0,
      },
      {
        id: "wreck",
        group: "done",
        name: "Salvage of the Gull’s Wreck",
        tracked: false,
        fresh: false,
        icon: "gem",
        detail: "Gull Point",
        label: "Side quest · Completed",
        summary: "You hauled the drowned cargo ashore before the tide turned.",
        objectives: [{ id: "g1", text: "Raise the cargo chests", done: true, optional: false, step: 0 }],
        rewards: [{ id: "gr1", icon: "gem", label: "Sea Pearls", amount: "×3" }],
        canTrack: false,
        canLocate: false,
        scenery: 0,
      },
    ],
    selected: "beacon",
    onChoose: press,
    onTrack: press,
    onLocate: press,
  },
};

export const actions = { details: "Track quest" } as const;
