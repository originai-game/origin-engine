// What the knight and the revenants share: the 24-joint skin both models
// carry, a body built on it (model, skeleton, graph, feet, head), and the
// ragdoll rig a body falls with.
import { og, type Animation, type Entity, type World } from "@origingame/engine";
import { must } from "./util.ts";
import { PROPS, RAGDOLLS, WORLD } from "./courtyard.ts";

/** Both models are drawn at this scale: the rigs stand about 1.85 m. */
export const SCALE = 1;

/** A joint's index in the skin (what FootLock, LookAt and the ragdoll take). */
export function joint(anim: Animation, name: string): number {
  const i = anim.skinJoints[0]!.findIndex((n) => anim.nodes[n] === name);
  if (i < 0) throw new Error(`no joint ${name}`);
  return i;
}

/** A node's index (what BoneAttachment takes). */
export function node(anim: Animation, name: string): number {
  const i = anim.nodes.indexOf(name);
  if (i < 0) throw new Error(`no node ${name}`);
  return i;
}

export interface Body {
  entity: Entity;
  anim: Animation;
}

/** A character: its model, posed by its graph, its feet held to the ground and its head turned by a LookAt. */
export function body(world: World, model: string, name: string, at: { x: number; y: number; z: number }, facing: number): Body {
  const anim = must(og.load.animation(world, `base/models/${model}`));
  const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, position: at }));
  must(world.set(e, og.Transform, { scale: { x: SCALE, y: SCALE, z: SCALE }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, facing) }));
  must(world.insert(e, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
  must(world.insert(e, og.AnimationGraph, { asset: must(og.load.animgraph(world, `base/anim/${model}`)) }));
  // The clips stand the feet a little off the ground: the locks plant them and drop the pelvis to meet it.
  for (const foot of ["LeftFoot", "RightFoot"]) {
    const f = must(world.spawn({ name: `${name}/${foot}`, parent: e }));
    must(world.insert(f, og.FootLock, { skeleton: e, foot: joint(anim, foot), groundReach: 0.4, pelvisDrop: 0.12, release: 0.12, maxDistance: 0.45 }));
  }
  const head = must(world.spawn({ name: `${name}/look`, parent: e }));
  must(world.insert(head, og.LookAt, { skeleton: e, joint: joint(anim, "Head"), bones: 3, maxYaw: 1.1, maxPitch: 0.6, weight: 0 }));
  return { entity: e, anim };
}

/**
 * Put a weapon model in the right hand. The hand's frame (both rigs) has the
 * fingers along +Y and the thumb, where a blade leaves the fist, along +Z;
 * `at` is the model's origin there in metres, `quaternion` its turn.
 */
export function wield(world: World, b: Body, model: string, name: string, scale: number, quaternion: { x: number; y: number; z: number; w: number }, at: { x: number; y: number; z: number }): Entity {
  // The bone's frame carries the rig's 0.01 and the body's scale: an offset in it is in those units.
  const unit = 0.01 * SCALE;
  const w = must(world.instantiate(must(og.load.gltf(world, `base/models/${model}`)), { name, parent: b.entity }));
  must(world.insert(w, og.BoneAttachment, { node: node(b.anim, "RightHand") }));
  const s = scale / unit;
  must(world.set(w, og.Transform, { position: { x: at.x / unit, y: at.y / unit, z: at.z / unit }, quaternion, scale: { x: s, y: s, z: s } }));
  return w;
}

/**
 * The ragdoll a body falls with: twelve capsules from the hips to the shins
 * and forearms, the head riding on the spine. While weight is 0 it is inert
 * (no layers); og.Died turns it on.
 */
export function ragdoll(world: World, b: Body): void {
  const names = ["Hips", "Spine01", "Spine", "Head", "LeftArm", "LeftForeArm", "RightArm", "RightForeArm", "LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"];
  const rig = must(og.physics.ragdollRigFromSkeleton(world, b.anim.skeleton, names.map((n) => joint(b.anim, n))));
  must(world.insert(b.entity, og.Ragdoll, { boneMask: names.map((_, i) => i), weight: 0, blendTime: 0.12, mass: 70, thickness: 0.3, jointLimit: 0.8, damping: 1.2, layers: 0, mask: 0 }));
  must(og.physics.setRagdollRig(world, b.entity, rig));
}

/** Let a body fall: the ragdoll takes over, thrown by `impulse` (N·s). */
export function fall(world: World, e: Entity, impulse: { x: number; y: number; z: number }): void {
  must(world.set(e, og.Ragdoll, { weight: 1, layers: RAGDOLLS, mask: WORLD | PROPS | RAGDOLLS, impulse }));
}
