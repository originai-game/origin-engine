// What the hero finds on the way: embers to take, wisps drifting about
// their places, and the shrine, which wakes as the checkpoint.
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { Assets, Home, LAYER, PLACE, Run, burst, must, place, position } from "./world.ts";

function homeOf(world: World, name: string): { x: number; y: number } | null {
  const e = world.find(name);
  return e === null ? null : must(world.get(e, Home));
}

export function stepPickups(world: World, t: number, hero: { x: number; y: number }): void {
  const run = must(world.resource(Run));
  const a = must(world.resource(Assets));

  for (let i = 0; i < run.emberCount; i++) {
    const name = `ember-${i}`;
    const h = homeOf(world, name);
    const e = world.find(name);
    if (h === null || e === null) continue;
    const y = h.y + 0.18 * Math.sin(t * 3 + i * 1.3);
    place(world, e, h.x, y);
    if (Math.abs(hero.x - h.x) < 1 && y - hero.y > -0.6 && y - hero.y < 2.6) {
      run.embers++;
      burst(world, a.pickup, h.x, y);
      must(world.despawn(e));
      og.assert.reachable("ember taken");
    }
  }

  for (let i = 0; i < run.wisps; i++) {
    const name = `wisp-${i}`;
    const h = homeOf(world, name);
    const e = world.find(name);
    if (h === null || e === null) continue;
    const s = t * 0.7 + i * 2.1;
    const x = h.x + 2.2 * Math.sin(s);
    const y = h.y + 0.9 * Math.sin(s * 1.7 + i);
    place(world, e, x, y);
    must(world.set(e, og.Sprite, { flipX: Math.cos(s) < 0 }));
  }

  // The shrine wakes when the hero reaches it: the checkpoint moves here.
  if (!run.shrine && hero.x > PLACE.shrine - 1) {
    run.shrine = 1;
    run.checkpointX = PLACE.shrine;
    burst(world, a.shrine, PLACE.shrine, 5);
    const glow = must(world.spawn({ name: "shrine/glow", position: { x: PLACE.shrine, y: 5, z: 0 } }));
    must(world.insert(glow, og.Vfx, { asset: a.shrineGlow, startTick: world.tick, layered: true, layer: LAYER.fx }));
    must(world.insert(glow, og.Light2D, { color: { r: 1, g: 0.7, b: 0.35 }, intensity: 1.6, distance: 8, falloff: 1.4, castShadows: false }));
    og.assert.reachable("shrine woke");
  }
}
