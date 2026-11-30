import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, position, move, clamp, held, sound, cyan, red, gold } from "./kit-support.ts";
import { racingHud } from "./hud-state.ts";

const BARRIERS = [[50, -3], [95, 3], [145, 0], [195, -3], [245, 3], [295, 0], [345, -3], [395, 3], [450, 0]] as const;
const Run = defineResource("RaceRun", { distance: f32(), speed: f32(), damage: u32(), passed: u32(), ended: u32() });
const Play = defineSystem("KitRace", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform] }, (_q, time, world) => {
  const r = must(world.resource(Run)); if (r.ended) return;
  r.speed = clamp(r.speed + (held(world, "up") * 18 - held(world, "down") * 30 - 4) * time.dt, 0, 45);
  r.distance += r.speed * time.dt;
  const hero = world.find("kit-player")!, p = position(world, hero);
  move(world, hero, clamp(p.x + (held(world, "right") - held(world, "left")) * (2 + r.speed * 0.1) * time.dt, -4.5, 4.5), -3);
  BARRIERS.forEach(([distance, x], i) => {
    const e = world.find(`barrier-${i}`); if (e === null) return;
    const y = -3 + (distance - r.distance) * 0.15; move(world, e, x, y);
    if (r.distance >= distance && !(r.passed & (1 << i))) {
      r.passed |= 1 << i;
      if (Math.abs(position(world, hero).x - x) < 1.35) { r.damage++; r.speed *= 0.45; sound(world); }
      og.assert.reachable("barrier passed");
    }
  });
  if (r.damage >= 3) r.ended = 2;
  else if (r.distance >= 500) { r.ended = 1; og.assert.reachable("race finished"); }
  must(racingHud(world).set({ distance: r.distance, finish: 500, speed: r.speed, damage: r.damage, damageMax: 3, ended: r.ended }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) {
    setup(world); racingHud(world); rect(world, "road", 0, 0, 10, 13, { r: 0.13, g: 0.16, b: 0.2 });
    rect(world, "kit-player", 0, -3, 0.7, 1.1, cyan);
    for (const x of [-5, 5]) rect(world, `edge-${x}`, x, 0, 0.15, 13, gold);
    BARRIERS.forEach(([_d, x], i) => rect(world, `barrier-${i}`, x, 12, 2, 0.6, red));
  },
  facts(world: World) { const r = must(world.resource(Run)); return { distance: Math.floor(r.distance), damage: r.damage, ended: r.ended }; },
};
