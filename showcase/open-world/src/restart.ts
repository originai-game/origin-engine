import { defineResource, og, str, type InstanceSet, type World } from "@origingame/engine";
import { Earthworks, remakeCairn } from "./earthworks.ts";
import { forgetJournal } from "./journal.ts";
import { Grove, remakeGrove } from "./scenery.ts";

/** The parts the island's first snapshot is kept in, and each part's bytes (a string field's most). */
const PARTS = 16;
const PART = 4096;

/**
 * The island as start built it, before its first tick (world.snapshot's text, in parts): what a new journey goes
 * back to. Kept after the snapshot is taken, so the snapshot holds none of it. (world.snapshot's doc says to keep it
 * in a module variable; og check's OG9101 refuses one written in a function.)
 */
export const Beginning = defineResource(
  "Beginning",
  Object.fromEntries(Array.from({ length: PARTS }, (_, i) => [`part${i}`, str(PART, "")])) as Record<`part${number}`, ReturnType<typeof str>>,
);

function keep(world: World, text: string): void {
  const beginning = world.resource(Beginning);
  og.assert.always(text.length <= PARTS * PART, "the island's first snapshot fits its parts", { length: text.length });
  if (!beginning.ok) return;
  const parts = beginning.value as unknown as Record<string, string>;
  for (let i = 0; i < PARTS; i++) parts[`part${i}`] = text.slice(i * PART, (i + 1) * PART);
}

/** Takes the island's first snapshot: start's last step. */
export function startBeginning(world: World): void {
  const taken = world.snapshot();
  if (!taken.ok) throw new Error(taken.reason);
  keep(world, taken.value);
}

/**
 * A new journey: the world goes back to the island as start built it (its terrain edits and stamps undone with it),
 * the instance sets the ending journey drew are freed and made again (a snapshot holds none), and the old journey's
 * journal is forgotten.
 */
export function newJourney(world: World): void {
  const beginning = world.resource(Beginning);
  if (!beginning.ok) return;
  const parts = beginning.value as unknown as Record<string, string>;
  const first = Array.from({ length: PARTS }, (_, i) => parts[`part${i}`] ?? "").join("");
  const grove = world.resource(Grove);
  const earthworks = world.resource(Earthworks);
  const made = { grove: grove.ok ? grove.value.set : (0 as InstanceSet), cairn: earthworks.ok ? earthworks.value.cairnSet : (0 as InstanceSet) };
  const restored = world.restore(first);
  og.assert.always(restored.ok, "a new journey restores the island as it first stood", { reason: restored.ok ? "" : restored.reason });
  if (!restored.ok) return;
  keep(world, first);
  remakeGrove(world, made.grove);
  remakeCairn(world, made.cairn);
  forgetJournal(world);
  og.assert.reachable("a new journey starts the island afresh");
}
