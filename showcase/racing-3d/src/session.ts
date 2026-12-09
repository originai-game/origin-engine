// Saves of the whole world (world.snapshot). The world as it starts, which
// `newgame` and the menus' way back to the title restore at once, is kept in
// a UI scope beside the world and in a platform slot: a restore rolls the
// scope back to the save's own moment, when it was empty, and the slot fills
// it again. The world as the player last passed a gate is kept in a slot
// alone; `reset` (R, pad Y) reads it back when the car is stuck or upside down.
import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { GatePassed, Phase, Race } from "./race.ts";

const FRESH = "fresh";
const GATE = "gate";

/** Whether a gate's save is taken, and how often the race was put back to one. */
export const Checkpoint = defineResource("Checkpoint", { saved: u32(), resets: u32() });

const fresh = (world: World) => og.ui.scope(world, "saves").writable(FRESH, "");

/** Takes the fresh start's save: call it last in GameDesc.start. */
export function startSession(world: World): void {
  must(og.input.defineAction(world, { name: "reset", label: "Reset to checkpoint", actionMap: "vehicle", bindings: [{ control: "KeyR" }, { control: "pad.y" }] }));
  const text = must(world.snapshot());
  must(fresh(world).set(text));
  must(og.platform.saveSlot(world, { slot: FRESH, text }));
}

/** A new game: the world as it started, on the title. */
export function newGame(world: World): void {
  const text = og.ui.scope(world, "saves").get(fresh(world));
  if (text === "") throw new Error("the fresh start's save is still being read back");
  must(world.restore(text));
}

/** Back to the last gate the player passed: restored as the platform answers. */
export function resetToGate(world: World): void {
  if (must(world.resource(Checkpoint)).saved === 0) throw new Error("no checkpoint yet: no gate has been passed");
  must(og.platform.loadSlot(world, { slot: GATE }));
}

export const Checkpoints = defineSystem(
  "Checkpoints",
  { reads: [GatePassed, og.WorldRestored, og.PlatformAnswered, Race], writes: [Checkpoint], access: { resources: [og.Input] }, after: ["Laps"] },
  (_q, _t, world) => {
    const cp = must(world.resource(Checkpoint));
    for (const answered of world.events(og.PlatformAnswered)) {
      const result = og.platform.result(world, answered.request);
      if (result === null || !result.ok) continue;
      // A read's answer carries the text; a write's does not.
      const slot = result.data as { slot: string; text?: string | null };
      if ((slot.slot !== FRESH && slot.slot !== GATE) || slot.text === undefined) continue;
      og.assert.always(slot.text !== null, "a save asked for is in its slot");
      if (slot.text === null) continue;
      if (slot.slot === FRESH) {
        must(fresh(world).set(slot.text));
        continue;
      }
      must(world.restore(slot.text));
      return;
    }
    let restored = false;
    for (const _ of world.events(og.WorldRestored)) {
      restored = true;
      // The world as it started: its scope comes back empty, so the slot is read to fill it.
      if (cp.saved === 0) {
        must(og.platform.loadSlot(world, { slot: FRESH }));
        continue;
      }
      og.assert.always(must(world.resource(Race)).phase === Phase.Racing, "a reset race is running");
      og.assert.reachable("the race is put back to a gate");
      cp.resets += 1;
    }
    // The key that asked for a restore is still down as it lands: it asks again only once released.
    if (!restored && cp.saved !== 0 && must(world.resource(Race)).phase === Phase.Racing && og.input.isActionJustPressed(world, "reset")) resetToGate(world);
    // The save is the system's last write.
    if (world.events(GatePassed).length > 0) {
      cp.saved = 1;
      must(og.platform.saveSlot(world, { slot: GATE, text: must(world.snapshot()) }));
    }
  },
);

export const sessionCommands = {
  /** `newgame`: the world as it started, on the title. */
  newgame: (world: World) => newGame(world),
  /** `reset`: back to the last gate the player passed. */
  reset: (world: World) => resetToGate(world),
};

export function sessionFacts(world: World) {
  const cp = must(world.resource(Checkpoint));
  return { checkpointSaved: cp.saved, resets: cp.resets };
}
