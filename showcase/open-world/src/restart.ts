import { og, type InstanceSet, type World } from "@origingame/engine";
import { Earthworks, remakeCairn } from "./earthworks.ts";
import { forgetJournal } from "./journal.ts";
import { Grove, remakeGrove } from "./scenery.ts";

const saves = (world: World) => og.ui.scope(world, "saves", { session: true });
const beginning = (world: World) => saves(world).writable("beginning", "");

/** Takes the island's first snapshot: start's last step. */
export function startBeginning(world: World): void {
  const taken = world.snapshot();
  if (!taken.ok) throw new Error(taken.reason);
  const kept = beginning(world).set(taken.value);
  if (!kept.ok) throw new Error(kept.reason);
}

/**
 * A new journey: the world goes back to the island as start built it (its terrain edits and stamps undone with it),
 * the instance sets the ending journey drew are freed and made again (a snapshot holds none), and the old journey's
 * journal is forgotten.
 */
export function newJourney(world: World): void {
  const first = saves(world).get(beginning(world));
  if (first === "") return;
  const grove = world.resource(Grove);
  const earthworks = world.resource(Earthworks);
  const made = { grove: grove.ok ? grove.value.set : (0 as InstanceSet), cairn: earthworks.ok ? earthworks.value.cairnSet : (0 as InstanceSet) };
  const restored = world.restore(first);
  og.assert.always(restored.ok, "a new journey restores the island as it first stood", { reason: restored.ok ? "" : restored.reason });
  if (!restored.ok) return;
  remakeGrove(world, made.grove);
  remakeCairn(world, made.cairn);
  forgetJournal(world);
  og.assert.reachable("a new journey starts the island afresh");
}
