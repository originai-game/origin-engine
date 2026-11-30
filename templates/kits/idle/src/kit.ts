import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, pressed, sound, gold, cyan } from "./kit-support.ts";
import { idleHud } from "./hud-state.ts";

const Run = defineResource("WorkshopRun", { coins: f32(), generators: u32(), clicks: u32(), won: u32() });
const Play = defineSystem("KitWorkshop", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform, og.Sprite] }, (_q, time, world) => {
  const r = must(world.resource(Run)); if (r.won) return;
  r.coins += r.generators * time.dt;
  if (pressed(world, "interact")) { r.coins++; r.clicks++; sound(world); }
  const cost = 5 + r.generators * 5;
  if (pressed(world, "act") && r.coins >= cost) {
    r.coins -= cost; r.generators++;
    rect(world, `generator-${r.generators}`, -8 + (r.generators % 9) * 2, 0, 1, 1.5, cyan);
    og.assert.reachable("automation bought");
  }
  if (r.coins >= 100) { r.won = 1; og.assert.reachable("workshop complete"); }
  must(idleHud(world).set({ coins: r.coins, goal: 100, generators: r.generators, clicks: r.clicks, nextCost: 5 + r.generators * 5, won: !!r.won }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) { setup(world); idleHud(world); rect(world, "workbench", 0, -2, 18, 0.4, gold); },
  facts(world: World) { const r = must(world.resource(Run)); return { coins: Math.floor(r.coins), generators: r.generators, clicks: r.clicks, won: r.won }; },
};
