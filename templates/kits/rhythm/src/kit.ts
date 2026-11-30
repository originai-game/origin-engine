import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, move, held, pressed, sound, gold, cyan } from "./kit-support.ts";
import { rhythmHud } from "./hud-state.ts";

// [seconds of gameplay, lane]. No wall clock: pausing and restoring keep the beat.
const NOTES = Array.from({ length: 16 }, (_, i) => [2 + i * 0.6, [0, 1, 2, 3, 2, 1, 0, 3][i % 8]!] as const);
const KEYS = ["left", "down", "up", "right"];
const WINDOW = 0.16;
const Run = defineResource("RhythmRun", { elapsed: f32(), next: u32(), hits: u32(), misses: u32(), ended: u32() });
const Play = defineSystem("KitRhythm", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform] }, (_q, time, world) => {
  const r = must(world.resource(Run)); if (r.ended) return;
  r.elapsed += time.dt;
  NOTES.forEach(([at, lane], i) => { const e = world.find(`note-${i}`); if (e !== null) move(world, e, lane * 2 - 3, -3 + (at - r.elapsed) * 4); });
  const note = NOTES[r.next];
  if (note) {
    const [at, lane] = note;
    if (pressed(world, KEYS[lane]!) && Math.abs(r.elapsed - at) <= WINDOW) {
      r.hits++; must(world.despawn(world.find(`note-${r.next}`)!)); r.next++; sound(world); og.assert.reachable("note hit");
    } else if (r.elapsed > at + WINDOW) {
      r.misses++; must(world.despawn(world.find(`note-${r.next}`)!)); r.next++;
    } else if (KEYS.some((key, index) => index !== lane && pressed(world, key))) r.misses++;
  }
  if (r.next === NOTES.length) { r.ended = r.hits >= 12 ? 1 : 2; og.assert.reachable("song completed"); }
  const next = NOTES[r.next], labels = ["A", "S", "W", "D"];
  must(rhythmHud(world).set({ elapsed: r.elapsed, duration: NOTES[NOTES.length - 1]![0] + WINDOW,
    hits: r.hits, misses: r.misses, total: NOTES.length, nextKey: next ? labels[next[1]]! : "", untilNext: next ? next[0] - r.elapsed : 0,
    lanes: KEYS.map((key, i) => ({ id: key, key: labels[i]!, held: held(world, key) > 0 })), ended: r.ended,
  }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) {
    setup(world); rhythmHud(world); rect(world, "hit-line", 0, -3, 9, 0.1, gold);
    NOTES.forEach(([_at, lane], i) => rect(world, `note-${i}`, lane * 2 - 3, 10, 1, 0.3, cyan));
  },
  facts(world: World) { const r = must(world.resource(Run)); return { hits: r.hits, misses: r.misses, ended: r.ended, next: r.next }; },
};
