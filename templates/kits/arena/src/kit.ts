import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, move, position, clamp, held, pressed, sound, cyan, red } from "./kit-support.ts";
import { arenaHud } from "./hud-state.ts";

const Run = defineResource("ArenaRun", { health: u32(5), kills: u32(), cooldown: f32(), hurtIn: f32(), ended: u32() });
const Play = defineSystem("KitArena", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform] }, (_q, time, world) => {
  const r = must(world.resource(Run)); if (r.ended) return;
  const hero = world.find("kit-player")!, p = position(world, hero);
  move(world, hero, clamp(p.x + (held(world, "right") - held(world, "left")) * 4 * time.dt, -9, 9), clamp(p.y + (held(world, "up") - held(world, "down")) * 4 * time.dt, -5, 5));
  r.cooldown = Math.max(0, r.cooldown - time.dt); r.hurtIn = Math.max(0, r.hurtIn - time.dt);
  const attack = pressed(world, "act") && r.cooldown === 0;
  if (attack) { r.cooldown = 0.65; sound(world); }
  const at = position(world, hero);
  for (let i = 0; i < 6; i++) {
    const e = world.find(`foe-${i}`); if (e === null) continue;
    const q = position(world, e), dx = at.x - q.x, dy = at.y - q.y, d = Math.sqrt(dx * dx + dy * dy);
    if (attack && d < 1.8) { must(world.despawn(e)); r.kills++; og.assert.reachable("arena foe defeated"); continue; }
    if (d > 0.01) move(world, e, q.x + dx / d * (1.3 + i * 0.12) * time.dt, q.y + dy / d * (1.3 + i * 0.12) * time.dt);
    if (d < 0.7 && r.hurtIn === 0) { r.health--; r.hurtIn = 1; }
  }
  if (!r.health) r.ended = 2;
  else if (r.kills === 6) { r.ended = 1; og.assert.reachable("arena cleared"); }
  must(arenaHud(world).set({ health: r.health, healthMax: 5, kills: r.kills, foes: 6, cooldown: r.cooldown, cooldownTotal: 0.65, ended: r.ended }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) { setup(world); arenaHud(world); rect(world, "kit-player", 0, 0, 0.6, 0.8, cyan); for (let i = 0; i < 6; i++) rect(world, `foe-${i}`, i % 2 ? -7 : 7, (i % 3 - 1) * 4, 0.8, 0.8, red); },
  facts(world: World) { const r = must(world.resource(Run)); return { health: r.health, kills: r.kills, ended: r.ended }; },
};
