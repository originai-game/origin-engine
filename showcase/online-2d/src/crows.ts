// The scarecrow's crows: three birds wheeling round it on one closed path
// (og.path.create, a catmull-rom loop), each an og.PathFollower set apart
// along it. While a farmer works near the scarecrow they wheel wider and
// faster, scared up; they settle back as the field goes quiet.
import { og, defineSystem, math, type Path, type World } from "@origingame/engine";
import { farmerOf } from "./farmers.ts";
import { LAYER, SEATS, must } from "./state.ts";

/** The crows' loop: its centre above the scarecrow's head, its radius, and their speeds calm and scared. */
const ROOST = { x: 33, y: 23.5 };
const RADIUS = 2.2;
const CALM = 1.4;
const SCARED = 3.2;
/** How near a farmer scares them. */
const SCARE = 4;
const CROWS = 3;

export function startCrows(world: World): void {
  const points = Array.from({ length: 8 }, (_, i) => {
    const a = (i / 8) * 2 * math.atan2(0, -1);
    return { x: ROOST.x + math.cos(a) * RADIUS, y: ROOST.y + math.sin(a) * RADIUS * 0.6, z: 0 };
  });
  const loop = must(og.path.create(world, { points, closed: true, kind: "catmullRom" }));
  const length = 2 * math.atan2(0, -1) * RADIUS * 0.8;
  for (let i = 0; i < CROWS; i++) {
    const crow = must(world.spawn({ name: `crow-${i}`, position: { x: ROOST.x, y: ROOST.y, z: 0 } }));
    must(world.insert(crow, og.Sprite, { width: 0.42, height: 0.16, color: { r: 0.06, g: 0.05, b: 0.08 }, layer: LAYER.birds, shadow: 0.15 }));
    must(world.insert(crow, og.PathFollower, { path: loop, speed: CALM, distance: (i * length) / CROWS, loop: true }));
  }
}

/** Back to the title: the crows go and their loop is freed (startCrows makes both again). */
export function freeCrows(world: World): void {
  let loop: Path | null = null;
  for (let i = 0; i < CROWS; i++) {
    const crow = world.find(`crow-${i}`);
    if (crow === null) continue;
    loop = must(world.get(crow, og.PathFollower)).path;
    must(world.despawn(crow));
  }
  if (loop !== null) must(og.path.destroy(world, loop));
}

/** Near a working farmer the crows are scared up; otherwise they wheel calmly. */
export const Crows = defineSystem(
  "Crows",
  { reads: [og.PathFollower], writes: [og.PathFollower], access: { read: [og.Transform] } },
  (_q, _t, world) => {
    let scared = false;
    for (let seat = 0; seat < SEATS; seat++) {
      const f = farmerOf(world, seat);
      if (f === null) continue;
      const p = must(world.get(f, og.Transform)).position;
      if ((p.x - ROOST.x) ** 2 + (p.y - ROOST.y) ** 2 < SCARE * SCARE) scared = true;
    }
    for (let i = 0; i < CROWS; i++) {
      const crow = world.find(`crow-${i}`);
      if (crow === null) continue;
      const speed = scared ? SCARED : CALM;
      if (must(world.get(crow, og.PathFollower)).speed !== speed) {
        must(world.set(crow, og.PathFollower, { speed }));
        if (scared) og.assert.reachable("a farmer scares the crows up");
      }
    }
  },
);
