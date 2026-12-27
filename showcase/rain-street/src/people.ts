// The street's people: Mei and the detective on bodies of their own (src/body.ts), the others on one animation graph (lib/person-graph.ts).
import { og, type Entity, type World } from "@origingame/engine";
import { giveBody, giveFace } from "./body.ts";
import type { Who } from "./case.ts";
import { must } from "./must.ts";
import { KERB, LAYER_BODIES } from "./street.ts";

/** Where each stands, facing which way. */
export const POSTS: Record<Who, { x: number; z: number; heading: number; /** How high the eyes are, and which side of the talk the view stands on. */ eye: number; view: -1 | 1 }> = {
  mei: { x: -0.3, z: 10.35, heading: Math.PI, eye: 1.47, view: 1 },
  song: { x: -3.6, z: -10.5, heading: 0, eye: 1.59, view: 1 },
  gao: { x: 1.9, z: 4.35, heading: Math.PI + 0.5, eye: 1.61, view: 1 },
  officer: { x: -7.9, z: -4.5, heading: 0.35, eye: 1.65, view: 1 },
};

/** Who speaks with a face that moves. */
export const FACED = ["mei", "gao", "officer"] as const satisfies readonly Who[];

export function spawnPerson(world: World, who: Who | "detective", position: { x: number; y: number; z: number }, heading: number): Entity {
  const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${who}`)), { name: who, position, quaternion: og.transform.fromHeading(heading) }));
  must(world.insert(e, og.Skeleton, { asset: must(og.load.animation(world, `base/models/${who}`)).skeleton, rootMotion: "off" }));
  if (who === "mei" || who === "detective") giveBody(world, e, who, `base/models/${who}`, who === "mei" ? "SpeakCounter" : "Speak");
  else must(world.insert(e, og.AnimationGraph, { asset: must(og.load.animgraph(world, `base/anim/${who}`)) }));
  must(world.insert(e, og.Collider, { shape: "capsule", radius: 0.27, height: 1.16, offset: { x: 0, y: 0.86, z: 0 }, layers: LAYER_BODIES }));
  return e;
}

export function startPeople(world: World): void {
  for (const [who, p] of Object.entries(POSTS) as [Who, (typeof POSTS)[Who]][]) {
    const e = spawnPerson(world, who, { x: p.x, y: KERB + 0.02, z: p.z }, p.heading);
    must(world.insert(e, og.Interactable, { priority: 1 }));
  }
}

/** What moves their faces, once they stand. */
export function startFaces(world: World): void {
  // Their faces blink; Mei's lids rest low, so she holds them up a little.
  giveFace(world, world.find("mei")!, "base/models/mei", { eyes_look_up_l: 0.45, eyes_look_up_r: 0.45 });
  for (const who of ["gao", "officer"]) must(world.insert(world.find(who)!, og.Blendshapes, { autoBlink: true }));
  // Head and eyes find whoever they speak to (src/talk.ts, Faces).
  for (const who of FACED) {
    const skeleton = world.find(who)!;
    must(world.insert(must(world.spawn({ name: `${who}/head` })), og.LookAt, { bone: "Head", bones: 2, skeleton, maxYaw: 0.7, maxPitch: 0.5, weight: 0 }));
    must(world.insert(must(world.spawn({ name: `${who}/eyes` })), og.LookAt, { eyes: true, skeleton, maxYaw: 0.6, maxPitch: 0.4, weight: 0 }));
  }
}
