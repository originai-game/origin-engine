import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, pressed, sound, cyan, red, gold } from "./kit-support.ts";
import { strategyHud } from "./hud-state.ts";

// Each lane has a tug-of-war front: recruits add strength, turns spend it to advance.
const Run = defineResource("StrategyRun", { gold: u32(6), lane: u32(1), a: u32(3), b: u32(3), c: u32(3), armyA: u32(), armyB: u32(), armyC: u32(), turn: u32(), ended: u32() });
const FRONTS = ["a", "b", "c"] as const, ARMIES = ["armyA", "armyB", "armyC"] as const;
const Play = defineSystem("KitStrategy", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform] }, (_q, _time, world) => {
  const r = must(world.resource(Run)); if (r.ended) return;
  if (pressed(world, "up")) r.lane = (r.lane + 2) % 3;
  if (pressed(world, "down")) r.lane = (r.lane + 1) % 3;
  if (pressed(world, "interact") && r.gold >= 2) { r.gold -= 2; r[ARMIES[r.lane]!]++; sound(world); og.assert.reachable("troop recruited"); }
  if (pressed(world, "act")) {
    r.turn++; r.gold += 3;
    for (let i = 0; i < 3; i++) {
      const front = FRONTS[i]!, army = ARMIES[i]!;
      // Raiders rotate lanes; a reserve absorbs them before a front is lost.
      const raid = i === r.turn % 3 ? 2 : 0;
      if (r[army] >= raid + 1) { r[army] -= raid + 1; r[front]++; }
      else if (raid > r[army]) { r[army] = 0; r[front] = Math.max(0, r[front] - 1); }
      if (r[front] >= 6) r.ended = 1;
      if (r[front] === 0 && !r.ended) r.ended = 2;
    }
  }
  FRONTS.forEach((f, i) => must(world.set(world.find(`front-${i}`)!, og.Transform, { position: { x: (r[f] - 3) * 2, y: 2 - i * 2, z: 0 } })));
  must(strategyHud(world).set({ gold: r.gold, turn: r.turn, lane: r.lane, ended: r.ended,
    lanes: FRONTS.map((front, i) => ({ id: ["North", "Center", "South"][i]!, front: r[front], reserves: r[ARMIES[i]!] })),
  }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) {
    setup(world); strategyHud(world); rect(world, "home", -7, 0, 0.5, 7, cyan); rect(world, "enemy", 7, 0, 0.5, 7, red);
    for (let i = 0; i < 3; i++) rect(world, `front-${i}`, 0, 2 - i * 2, 0.6, 0.8, gold);
  },
  facts(world: World) { const r = must(world.resource(Run)); return { turn: r.turn, gold: r.gold, army: r.armyB, ended: r.ended }; },
};
