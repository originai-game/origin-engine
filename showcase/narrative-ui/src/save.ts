import { defineResource, defineSystem, og, u32, type SaveMigration, type World } from "@origingame/engine";
import { Investigation, StudyRequest } from "./state.ts";

/** The save slot the case is kept in. */
const SLOT = "case";

/** The save format: 2 since notes are filed in Investigation.noteMask. */
export const SAVE_VERSION = 2;

/** Version 1 saves predate the filed notes: the starting notes (Solen, the mandate) are filed on the way in. */
export const SAVE_MIGRATIONS: readonly SaveMigration[] = [
  {
    from: 1,
    migrate(save) {
      return save.transform("Investigation", (old) => ({ ...(old as Record<string, unknown>), noteMask: 3 }) as never);
    },
  },
];

/** The case's save: the slot's load request (made at start), saves made and answered, a beat waiting to be saved, restores. */
export const CaseSave = defineResource("CaseSave", {
  loadRequest: u32(0),
  pending: u32(0),
  saves: u32(0),
  saved: u32(0),
  restores: u32(0),
});

/** What the slot holds, read through world.openSave without restoring it. */
export interface SavedCase {
  readonly version: number;
  readonly clues: number;
  readonly node: string;
}

/**
 * The saved case the title offers to continue: presentation, kept in the UI's scope rather
 * than the world, since it depends on what earlier sessions left on the platform.
 */
export function savedCaseStore(world: World) {
  return og.ui.scope(world, "case-save").writable<SavedCase | null>("found", null);
}

/** Asks the platform for the case slot, so the title can offer to continue it. */
export function startSave(world: World): void {
  const s = world.resource(CaseSave);
  const request = og.platform.loadSlot(world, { slot: SLOT });
  if (s.ok && request.ok) s.value.loadRequest = request.value;
}

function slotText(world: World, request: number): string | null {
  const result = og.platform.result(world, request);
  if (!result || !result.ok) return null;
  const text = (result.data as { text?: string | null }).text;
  return typeof text === "string" ? text : null;
}

/**
 * Keeps the case: saves it to the slot once each new beat holds on its choices, reads a found slot through
 * world.openSave for the title, restores it on "continue", and notes a restored world.
 */
export const CaseSaves = defineSystem(
  "CaseSaves",
  { reads: [og.PlatformAnswered, og.FlowSegment, og.WorldRestored, StudyRequest], access: { resources: [Investigation], resourcesWrite: [CaseSave] } },
  (_q, _t, world) => {
    const s = world.resource(CaseSave);
    const inv = world.resource(Investigation);
    if (!s.ok || !inv.ok) return;

    for (const _ of world.events(og.WorldRestored)) {
      s.value.restores += 1;
      og.assert.reachable("the case is restored from its slot", { node: inv.value.currentNode });
    }

    for (const ev of world.events(og.PlatformAnswered)) {
      if (ev.ok && og.platform.result(world, ev.request)?.method === "slot.save") {
        s.value.saved += 1;
        og.assert.reachable("the case is saved to its slot", {});
      }
      if (ev.request !== s.value.loadRequest) continue;
      const text = slotText(world, ev.request);
      if (text === null) continue;
      const edit = world.openSave(text);
      og.assert.always(edit.ok, "a saved case opens", { reason: edit.ok ? "" : edit.reason });
      if (!edit.ok) continue;
      const rec = edit.value.records("Investigation");
      const saved = rec.ok ? (rec.value[0]?.value as { clueCount?: number; currentNode?: string } | undefined) : undefined;
      savedCaseStore(world).set({ version: edit.value.version, clues: saved?.clueCount ?? 0, node: saved?.currentNode ?? "" });
      og.assert.reachable("a saved case is found on the title", { version: edit.value.version });
      edit.value.close();
    }

    let restore = false;
    for (const req of world.events(StudyRequest)) if (req.action === "continue") restore = true;
    if (restore && og.ui.scope(world, "case-save").get(savedCaseStore(world)) !== null) {
      const text = slotText(world, s.value.loadRequest);
      if (text !== null) {
        const restored = world.restore(text);
        og.assert.always(restored.ok, "a found case restores", { reason: restored.ok ? "" : restored.reason });
        return;
      }
    }

    if (world.events(og.FlowSegment).length > 0 && inv.value.choicesTaken > 0) s.value.pending = 1;
    const flow = inv.value.flowEntity === 0 ? null : og.flow.view(world, inv.value.flowEntity);
    if (s.value.pending !== 0 && flow?.held) {
      s.value.pending = 0;
      const text = world.snapshot();
      if (text.ok) {
        const saved = og.platform.saveSlot(world, { slot: SLOT, text: text.value, meta: { node: inv.value.currentNode, clues: inv.value.clueCount } });
        if (saved.ok) s.value.saves += 1;
      }
    }
  },
);

/** Save facts for tests. */
export function saveFacts(world: World) {
  const s = world.resource(CaseSave);
  const found = og.ui.scope(world, "case-save").get(savedCaseStore(world));
  return {
    saves: s.ok ? s.value.saves : 0,
    savesAnswered: s.ok ? s.value.saved : 0,
    saveFound: found ? 1 : 0,
    saveVersion: found?.version ?? 0,
    savedClues: found?.clues ?? 0,
    savedNode: found?.node ?? "",
    restores: s.ok ? s.value.restores : 0,
  };
}
