import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { Investigation, STUDY_CONSTANTS } from "./state.ts";

/** The platform's achievements for the case: the verdict heard, and a full folio of clues. */
const VERDICT = "archivists-verdict";
const FOLIO = "full-folio";

/**
 * What the platform answered about the case's achievements, matched by each answer's method:
 * request numbers depend on what the platform's store already holds.
 */
export const Achievements = defineResource("Achievements", {
  unlocked: u32(0),
  fresh: u32(0),
  progressReports: u32(0),
  folioPercent: u32(0),
});

/** How many achievements the platform lists for the player: presentation, kept in the UI's scope. */
function listedStore(world: World) {
  return og.ui.scope(world, "achievements").writable("listed", 0);
}

/** Asks which achievements the player already holds. */
export function startAchievements(world: World): void {
  og.platform.achievements(world);
}

/**
 * Unlocks the verdict achievement when the audit closes, reports the folio's progress as
 * clues are found, and keeps what the platform answers (a new unlock is the toast's cue).
 */
export const StudyAchievements = defineSystem(
  "StudyAchievements",
  { reads: [og.QuestUpdated, og.PlatformAnswered], access: { resources: [Investigation], resourcesWrite: [Achievements] } },
  (_q, _t, world) => {
    const a = world.resource(Achievements);
    const inv = world.resource(Investigation);
    if (!a.ok || !inv.ok) return;
    for (const ev of world.events(og.QuestUpdated)) {
      if (ev.quest !== "audit" || ev.status !== "completed") continue;
      og.platform.achievementUnlock(world, VERDICT);
    }
    const percent = Math.floor((inv.value.clueCount * 100) / STUDY_CONSTANTS.totalClues);
    if (percent > a.value.folioPercent) {
      a.value.folioPercent = percent;
      if (og.platform.achievementProgress(world, { id: FOLIO, percent }).ok) a.value.progressReports += 1;
    }
    for (const ev of world.events(og.PlatformAnswered)) {
      const result = og.platform.result(world, ev.request);
      if (!result || !result.ok) continue;
      if (result.method === "achievement.list") {
        listedStore(world).set(((result.data as { achievements?: unknown[] }).achievements ?? []).length);
      } else if (result.method === "achievement.unlock") {
        const data = result.data as { unlocked?: boolean; new?: boolean };
        if (data.unlocked) a.value.unlocked += 1;
        if (data.new) a.value.fresh += 1;
        og.assert.reachable("the verdict achievement is unlocked", { new: data.new ?? false });
      }
    }
  },
);

/** Achievement facts for tests. */
export function achievementFacts(world: World) {
  const a = world.resource(Achievements);
  return {
    achievementsListed: og.ui.scope(world, "achievements").get(listedStore(world)),
    achievementUnlocked: a.ok ? a.value.unlocked : 0,
    achievementNew: a.ok ? a.value.fresh : 0,
    folioPercent: a.ok ? a.value.folioPercent : 0,
  };
}
