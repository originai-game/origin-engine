// Two session checkpoints: the world
// as it starts, which a new game restores, and the world as the intro hands
// the duel over, where a fallen knight rises again when the player asks.
import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { Arena } from "./duel.ts";
import { Intro } from "./intro.ts";
import { must } from "./must.ts";

/** Whether the duel's checkpoint is taken, and how often the knight rose there. */
export const Checkpoint = defineResource("Checkpoint", { saved: u32(0), retries: u32(0) });

/** Takes the fresh start's save: call it last in GameDesc.start. */
export function startCheckpoint(world: World): void {
  must(og.input.defineAction(world, { name: "retry", label: "Rise Again", actionMap: "gameplay", bindings: [{ control: "KeyY" }, { control: "pad.a" }] }));
  must(world.saveCheckpoint("fresh"));
}

/** A new game: the world as it started. */
export function newGame(world: World): void {
  must(world.restoreCheckpoint("fresh"));
}

/** Rise again at the duel's checkpoint. */
export function retry(world: World): void {
  if (!must(world.resource(Checkpoint)).saved) throw new Error("no checkpoint yet: the duel has not begun");
  must(world.restoreCheckpoint("duel"));
}

export const Checkpoints = defineSystem(
  "Checkpoints",
  { reads: [Intro, Arena, og.WorldRestored, og.Input], writes: [Checkpoint], after: ["IntroShot", "Duel"], state: "session", value: "playing" },
  (_q, _time, world) => {
    const cp = must(world.resource(Checkpoint));
    for (const _ of world.events(og.WorldRestored)) {
      if (cp.saved === 0) continue;
      og.assert.always(!must(world.resource(Arena)).defeat, "a restored duel has not been lost");
      og.assert.reachable("the knight rises at the checkpoint");
      cp.retries += 1;
    }
    if (must(world.resource(Arena)).defeat && cp.saved !== 0 && og.input.isActionJustPressed(world, "retry")) {
      retry(world);
      return;
    }
    // The save is the system's last write.
    if (cp.saved === 0 && must(world.resource(Intro)).done) {
      cp.saved = 1;
      must(world.saveCheckpoint("duel"));
    }
  },
);

export function checkpointFacts(world: World) {
  const cp = must(world.resource(Checkpoint));
  return { checkpointSaved: cp.saved, retries: cp.retries };
}
