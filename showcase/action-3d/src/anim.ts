// What the fighters' bodies do over their clips: the revenant's head and
// shoulders follow the knight (og.LookAt) while it is awake, and the knight's
// shield arm comes up across his chest (og.IkChain) while he guards.
import { defineSystem, og, type World } from "@origingame/engine";
import { Hero } from "./hero.ts";
import { must } from "./must.ts";
import { Revenant } from "./revenant.ts";

/** How fast the guard arm blends in and out, per tick. */
const GUARD_BLEND = 0.2;

export function startAnim(world: World): void {
  const foe = world.find("revenant-0")!;
  const gaze = must(world.spawn({ name: "revenant-0/gaze", parent: foe, bare: true }));
  must(world.insert(gaze, og.LookAt, { skeleton: foe, bone: "Head", bones: 3, maxYaw: 1.1, maxPitch: 0.5, weight: 0 }));
  const k = world.find("knight")!;
  const arm = must(world.spawn({ name: "knight/shield-arm", parent: k, bare: true }));
  must(world.insert(arm, og.IkChain, { skeleton: k, bone: "LeftHand", bones: 2, solver: "twoBone", weight: 0 }));
}

export const BodyLanguage = defineSystem(
  "BodyLanguage",
  { reads: [og.Transform, Hero, Revenant], writes: [og.LookAt, og.IkChain], after: ["Knight", "RevenantBrain"] },
  (_q, _time, world) => {
    const k = world.find("knight")!;
    const foe = world.find("revenant-0")!;
    const kt = must(world.get(k, og.Transform));
    const r = must(world.get(foe, Revenant));
    const awake = !r.dead && r.phase !== "dormant";
    must(world.set(world.find("revenant-0/gaze")!, og.LookAt, { target: { x: kt.position.x, y: kt.position.y + 1.55, z: kt.position.z }, weight: awake ? 1 : 0 }));
    // The shield hand to a point before the chest, the elbow out to his left.
    const f = og.transform.forward(kt.quaternion);
    const p = kt.position;
    const arm = world.find("knight/shield-arm")!;
    const was = must(world.get(arm, og.IkChain)).weight;
    const want = must(world.get(k, Hero)).guarding ? 1 : 0;
    if (want === 1 && was === 1) og.assert.reachable("the shield arm comes up");
    must(world.set(arm, og.IkChain, {
      target: { x: p.x + f.x * 0.42 + f.z * 0.08, y: p.y + 1.3, z: p.z + f.z * 0.42 - f.x * 0.08 },
      pole: { x: p.x + f.z * 0.6, y: p.y + 1.1, z: p.z - f.x * 0.6 },
      weight: was + Math.max(-GUARD_BLEND, Math.min(GUARD_BLEND, want - was)),
    }));
  },
);

export function animFacts(world: World) {
  const arm = must(world.get(world.find("knight/shield-arm")!, og.IkChain));
  return {
    foeGazeClamped: must(world.get(world.find("revenant-0/gaze")!, og.LookAt)).clamped ? 1 : 0,
    shieldArm: Number(arm.weight.toFixed(2)),
  };
}
