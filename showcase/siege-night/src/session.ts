// A new night: the world as it started, restored for the title or for play.
import { defineEvent, defineSystem, og, str, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { screens } from "./screens.ts";

/** Asks for a new night, and the screen it is wanted for. */
export const NewNight = defineEvent("NewNight", { to: str(16) });

/** Takes the fresh start's save: call it last in GameDesc.start. */
export function startSession(world: World): void {
  must(og.input.defineAction(world, { name: "retry", label: "Stand Again", actionMap: "gameplay", bindings: [{ control: "KeyY" }, { control: "pad.a" }] }));
  must(world.saveCheckpoint("fresh"));
}

export const NightStarter = defineSystem(
  "NightStarter",
  { reads: [NewNight, og.WorldRestored], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    const session = og.ui.scope(world, "saves", { session: true });
    const pending = session.writable("newNight", false);
    for (const _ of world.events(og.WorldRestored)) {
      if (!session.get(pending)) continue;
      must(pending.set(false));
      screens.go(world, "playing");
    }
    // The restore lands at the tick's end with the saved title, so play begins only after it.
    for (const asked of world.events(NewNight)) {
      must(pending.set(asked.to === "playing"));
      must(world.restoreCheckpoint("fresh"));
    }
  },
);
