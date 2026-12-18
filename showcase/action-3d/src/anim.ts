// What the fighters' bodies do over their clips: the revenant's head and
// shoulders follow the knight (og.LookAt) while it is awake.
import { defineSystem, og, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { Revenant } from "./revenant.ts";

export function startAnim(world: World): void {
  const foe = world.find("revenant-0")!;
  const gaze = must(world.spawn({ name: "revenant-0/gaze", parent: foe, bare: true }));
  must(world.insert(gaze, og.LookAt, { skeleton: foe, bone: "Head", bones: 3, maxYaw: 1.1, maxPitch: 0.5, weight: 0 }));
}

export const BodyLanguage = defineSystem(
  "BodyLanguage",
  { reads: [og.Transform, Revenant], writes: [og.LookAt], after: ["Knight", "RevenantBrain"] },
  (_q, _time, world) => {
    const k = world.find("knight")!;
    const foe = world.find("revenant-0")!;
    const kt = must(world.get(k, og.Transform));
    const r = must(world.get(foe, Revenant));
    const awake = !r.dead && r.phase !== "dormant";
    must(world.set(world.find("revenant-0/gaze")!, og.LookAt, { target: { x: kt.position.x, y: kt.position.y + 1.55, z: kt.position.z }, weight: awake ? 1 : 0 }));
  },
);

export function animFacts(world: World) {
  return {
    foeGazeClamped: must(world.get(world.find("revenant-0/gaze")!, og.LookAt)).clamped ? 1 : 0,
    guardUp: Number((must(world.get(world.find("knight")!, og.AnimationGraph)).params[2] ?? 0).toFixed(2)),
  };
}
