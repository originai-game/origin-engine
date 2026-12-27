// What a new game begins from.
import { og, type World } from "@origingame/engine";
import { must } from "./must.ts";

export function resetSnapshot(world: World, initial = "") {
  return og.ui.scope(world, "reset", { session: true }).writable("initial", initial);
}

/** Tells one playing of the story from the next: the characters' memory (server/main.ts) starts over with it. */
export function runStore(world: World) {
  return og.ui.scope(world, "reset", { session: true }).writable("run", "0");
}

/** Keeps the world as it is now, which Start Game rewinds to. */
export function keepStart(world: World): void {
  resetSnapshot(world).set(must(world.snapshot()));
}
