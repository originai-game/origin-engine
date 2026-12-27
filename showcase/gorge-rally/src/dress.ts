// What the rally put up along the stage: the arches it starts and ends under,
// tape where people would stand, and boards on the outside of the bends.
import { og, quat, type World } from "@origingame/engine";
import { Call, START, course, headingAt, pointAt } from "./course.ts";
import { STAGE } from "../lib/stage.ts";
import { must } from "./must.ts";

/** Tape, by where it runs along the stage and on which side: -1 left, 1 right. */
const TAPE = [[34, 98, -1], [34, 82, 1], [150, 190, -1], [300, 336, 1], [548, 604, 1], [560, 596, -1], [800, 836, 1], [900, 948, -1], [1196, 1236, 1], [1500, 1572, -1], [1516, 1572, 1]] as const;
/** The tape's length as it is made, and how far off the road's middle it stands. */
const LENGTH = 4, OFF = 5.7;

export function startDress(world: World): void {
  const ground = must(og.terrain.load(world, "base/terrain/valley")).data;
  /** The ground `off` metres to the right of the road's middle. */
  const beside = (along: number, off: number) => {
    const p = pointAt(world, along), h = headingAt(world, along), x = p.x - Math.cos(h) * off, z = p.z + Math.sin(h) * off;
    return { x, y: must(og.terrain.sample(world, { data: ground, x, z })).height, z };
  };
  const put = (asset: string, name: string, at: object) => must(world.instantiate(must(og.load.gltf(world, `base/dress/${asset}`)), { name: `dress/${name}`, ...at }));
  /** Turned to face who drives towards it. */
  const facing = (along: number) => quat.fromEuler({ x: 0, y: headingAt(world, along) + Math.PI, z: 0 });

  for (const [asset, along] of [["arch-start", START + 1], ["arch-finish", course(world).finish]] as const) {
    put(asset, asset, { position: pointAt(world, along), quaternion: facing(along) });
    for (const side of [-1, 1]) {
      const leg = must(world.spawn({ name: `dress/${asset}/leg/${side}`, position: beside(along, side * 5.6), quaternion: facing(along) }));
      must(world.insert(leg, og.Collider, { shape: "box", size: { x: 1.2, y: 5, z: 1.2 }, offset: { x: 0, y: 2.5, z: 0 } }));
    }
  }
  TAPE.forEach(([from, to, side], run) => {
    for (let d = from, n = 0; d < to; d += LENGTH, n++) {
      const a = beside(d, side * OFF), b = beside(d + LENGTH, side * OFF), dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z, flat = Math.hypot(dx, dz);
      const turn = quat.multiply(quat.fromEuler({ x: 0, y: Math.atan2(-dz, dx), z: 0 }), quat.fromEuler({ x: 0, y: 0, z: Math.atan2(dy, flat) }));
      put("tape", `tape/${run}/${n}`, { position: a, quaternion: turn, scale: { x: Math.hypot(flat, dy) / LENGTH, y: 1, z: 1 } });
    }
  });
  const { noteAt, noteCall } = course(world);
  noteAt.forEach((at, i) => {
    const call = noteCall[i]!;
    if (call !== Call.Left && call !== Call.Right) return;
    // None stands in the ford.
    for (const [n, along] of [at + 14, at + 30].filter((d) => d < STAGE.along.ford[0]! || d > STAGE.along.ford[1]!).entries()) put(call === Call.Left ? "bend-left" : "bend-right", `bend/${i}/${n}`, { position: beside(along, call === Call.Left ? 6 : -6), quaternion: facing(along) });
  });
}
