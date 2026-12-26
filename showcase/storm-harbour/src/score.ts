// The score: one piece for the whole night, low on the title and up at sea.
import { og, type World } from "@origingame/engine";
import { must } from "./must.ts";

export function startScore(world: World): void {
  const music = must(world.spawn({ name: "music" }));
  must(world.insert(music, og.AudioSource, { sound: must(og.load.sound(world, "base/sounds/storm")), bus: "music", loop: true, volume: 0.55 }));
}
