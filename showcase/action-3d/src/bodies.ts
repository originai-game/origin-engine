// The fighters' bodies: a skinned model with its animation graph, feet that
// plant on the flagstones, a ragdoll that takes over when it falls, and a
// weapon held in the right hand.
import { og, type Animation, type Entity, type Quaternion, type Vector3, type World } from "@origingame/engine";
import { LAYER_RAGDOLLS, LAYER_WORLD } from "./courtyard.ts";
import { must } from "./must.ts";

/** The tag on a fighter a cutscene holds still. */
export const HELD = "State.Held";

const RAGDOLL_JOINTS = ["hips", "chest", "upperChest", "head", "leftUpperArm", "leftLowerArm", "rightUpperArm", "rightLowerArm", "leftUpperLeg", "leftLowerLeg", "rightUpperLeg", "rightLowerLeg"];

function jointIndex(anim: Animation, name: string): number {
  const idx = anim.skinJoints[0]?.findIndex((n) => anim.nodes[n] === name) ?? -1;
  if (idx < 0) throw new Error(`Missing skeleton joint: ${name}`);
  return idx;
}

/** A rigged body from base/models/<model> driven by base/anim/<model>, facing `heading`. */
export function spawnBody(world: World, model: string, name: string, position: Vector3, heading: number): Entity {
  const anim = must(og.load.animation(world, `base/models/${model}`));
  const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, position, quaternion: og.transform.fromHeading(heading) }));
  must(world.insert(e, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(e, og.AnimationGraph, { asset: must(og.load.animgraph(world, `base/anim/${model}`)) }));
  for (const foot of ["leftFoot", "rightFoot"]) {
    const f = must(world.spawn({ name: `${name}/${foot}`, parent: e }));
    must(world.insert(f, og.FootLock, { skeleton: e, foot: jointIndex(anim, foot), groundReach: 0.35, pelvisDrop: 0.12, release: 0.12, maxDistance: 0.45 }));
  }
  const rig = must(og.physics.ragdollRigFromSkeleton(world, anim.skeleton, RAGDOLL_JOINTS.map((n) => jointIndex(anim, n))));
  must(world.insert(e, og.Ragdoll, { boneMask: RAGDOLL_JOINTS.map((_, i) => i), weight: 0, blendTime: 0.12, mass: 70, thickness: 0.3, damping: 1.2, layers: 0, mask: 0 }));
  must(og.physics.setRagdollRig(world, e, rig));
  return e;
}

/** A weapon model in the body's right hand (inheritScale off strips the rig's centimetre scale). */
export function wield(world: World, body: Entity, model: string, name: string, position: Vector3, quaternion: Quaternion, scale: number): Entity {
  const w = must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, parent: body }));
  must(world.insert(w, og.BoneAttachment, { bone: "rightHand", inheritScale: false }));
  must(world.set(w, og.Transform, { position, quaternion, scale: { x: scale, y: scale, z: scale } }));
  return w;
}

/** The body goes limp and falls, thrown by `impulse`. */
export function fall(world: World, body: Entity, impulse: Vector3): void {
  must(world.set(body, og.Ragdoll, { weight: 1, layers: LAYER_RAGDOLLS, mask: LAYER_WORLD | LAYER_RAGDOLLS, impulse }));
}
