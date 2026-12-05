import type { Texture } from "@origingame/engine";
import { For, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import { QuestDetail, type QuestDetailProps } from "./quest-detail";
import { QuestLog } from "./quest-log";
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
  /** The checklist, passed to the detail pane as is: keyed rows of { id, text, done, optional, step, progress }: step 0 is a stage, 1 a task under it; done ticks its box; optional tags it; progress a count as the game words it (1 / 3), empty or omitted hides it. Omitted shows none. */
  objectives?: NonNullable<QuestDetailProps["objectives"]>;
  /** The rewards as item slots, passed to the detail pane as is: keyed rows of { id, icon, label, amount, rarity }: icon an atlas icon, label its name; amount the figure on the slot (1,200), empty or omitted hides it; rarity common, uncommon, rare, epic or legendary (the slot's rim), empty or omitted common. Omitted shows none. */
  rewards?: NonNullable<QuestDetailProps["rewards"]>;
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

/**
 * The player's quests by group, how many are active and completed, and the
 * selected quest's story, objectives and rewards, with track and show on map.
 * A window: its band the title over the active count, its strip the
 * group tabs with their counts, its body a `QuestLog` of rows (the tracked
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
            <QuestLog
              class="@Layout.fill"
              title={props.title || t("rpg.journal.title")}
              hideTitle
              groups={visibleGroups()}
              quests={visibleQuests()}
              selected={selectedId()}
              onChoose={(e, key) => {
                if (key) localSelected.set(key);
                props.onChoose?.(e, key);
              }}
              {...(props.onTrack ? { onTrack: props.onTrack } : {})}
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
                  <QuestDetail
                    bare
                    name={quest().name}
                    label={quest().label ?? groupLabel()}
                    giver={quest().detail ?? ""}
                    summary={quest().summary}
                    {...(quest().objectives ? { objectives: quest().objectives } : {})}
                    {...(quest().rewards ? { rewards: quest().rewards } : {})}
                    tracked={quest().tracked}
                    canTrack={false}
                    canLocate={false}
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
