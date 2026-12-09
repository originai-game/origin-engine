import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { StudyRequest } from "./state.ts";
import { Testimony } from "./testimony.ts";

/** How the case's quests changed: updates seen and the verdict's outcome. */
export const CaseLog = defineResource("CaseLog", {
  updates: u32(0),
  completed: u32(0),
  failed: u32(0),
});

/** Loads the audit and the oath, starts both, tracks the audit and points it at the ledger. */
export function startCase(world: World): void {
  for (const path of ["base/quests/audit", "base/quests/oath"]) {
    const loaded = og.story.load(world, path);
    if (!loaded.ok) throw new Error(loaded.reason);
  }
  og.story.startQuest(world, "audit");
  og.story.startQuest(world, "oath");
  og.story.track(world, "audit", true);
  og.story.track(world, "oath", false);
  const desk = world.find("oak-desk");
  if (desk !== null) og.story.mark(world, "audit", { entity: desk });
}

/** The tracked quest and its objectives, as the HUD tracker shows them. */
export function readTracked(world: World) {
  const tracked = og.story.quests(world).find((q) => q.tracked) ?? og.story.quest(world, "audit");
  if (!tracked) return null;
  return {
    id: tracked.id,
    title: tracked.title,
    summary: tracked.summary,
    status: tracked.status,
    isNew: tracked.isNew,
    objectives: tracked.objectives.filter((o) => !o.hidden).map((o) => ({ id: o.id, text: o.text, done: o.done })),
  };
}

/** Every quest of the case, for the journal. */
export function readQuests(world: World) {
  return og.story.quests(world).map((q) => ({ id: q.id, title: q.title, status: q.status, category: q.category, updated: q.updated }));
}

/**
 * Keeps the case's quests: an inspected hotspot counts as evidence, a covert choice breaks
 * the oath, the verdict moves the audit to Solen's testimony, the testimony heard closes the oath kept, and
 * opening the folio marks the log seen.
 */
export const CaseQuests = defineSystem(
  "CaseQuests",
  { reads: [og.QuestUpdated, og.StoryEvent, og.FlowInspected, og.FlowSegment, og.DialogueEnded, StudyRequest], access: { resources: [Testimony], resourcesWrite: [CaseLog] } },
  (_q, _time, world) => {
    const log = world.resource(CaseLog);
    if (!log.ok) return;
    for (const ev of world.events(og.FlowInspected)) {
      if (og.story.progress(world, "audit", "evidence", 1)) og.assert.reachable("an inspection counts toward the audit", { hotspot: ev.hotspot });
    }
    for (const ev of world.events(og.StoryEvent)) {
      if (ev.name === "oath_broken" && og.story.quest(world, "oath")?.status === "active") og.story.failQuest(world, "oath");
    }
    for (const seg of world.events(og.FlowSegment)) {
      if (!seg.node.startsWith("reckoning")) continue;
      if (og.story.quest(world, "audit")?.stage === "gather") og.story.setStage(world, "audit", "testimony");
    }
    const t = world.resource(Testimony);
    for (const ev of world.events(og.DialogueEnded)) {
      if (t.ok && ev.conversation === t.value.testimony && og.story.quest(world, "oath")?.status === "active") og.story.completeQuest(world, "oath");
    }
    for (const req of world.events(StudyRequest)) {
      if (req.action === "journal") for (const q of og.story.quests(world)) og.story.markSeen(world, q.id);
    }
    for (const ev of world.events(og.QuestUpdated)) {
      log.value.updates += 1;
      if (ev.status === "completed") log.value.completed += 1;
      if (ev.status === "failed") log.value.failed += 1;
      og.assert.each(`${ev.quest}:${ev.status}`, true, "quest outcomes are reported");
      if (ev.quest === "audit" && ev.status === "completed") og.assert.reachable("the audit is closed", {});
    }
  },
);

/** Quest facts for tests. */
export function caseFacts(world: World) {
  const audit = og.story.quest(world, "audit");
  const oath = og.story.quest(world, "oath");
  const story = world.resource(og.Story);
  const log = world.resource(CaseLog);
  return {
    auditStatus: audit?.status ?? "",
    auditStage: audit?.stage ?? "",
    auditEvidence: audit?.objectives.find((o) => o.id === "evidence")?.count ?? 0,
    auditNew: audit?.isNew ? 1 : 0,
    oathStatus: oath?.status ?? "",
    activeQuests: story.ok ? story.value.activeQuests : 0,
    questUpdates: log.ok ? log.value.updates : 0,
  };
}
