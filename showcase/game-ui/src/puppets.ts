// The village's characters come alive: each KayKit body takes the Tripo
// idle and walk clips, retargeted once at start onto its own rig, and walks
// while its owner moves.
import { og, math, ClipAsset, defineComponent, defineSystem, f32, type World } from "@origingame/engine";

/** Each body: its entity path and the model its rig comes from. */
const BODIES = [
  ["kit-player/body", "knight"],
  ["healer/body", "mage"],
  ["merchant/body", "rogue-hooded"],
  ["guardian/body", "skeleton-warrior"],
] as const;

/** A body's two clips and where its owner stood last tick. */
const Puppet = defineComponent("Puppet", { idle: ClipAsset(), walk: ClipAsset(), x: f32(), z: f32() });

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export function startPuppets(world: World) {
  const idle = must(og.load.animation(world, "base/anim/idle"));
  const walk = must(og.load.animation(world, "base/anim/walk"));
  const sourceRig = must(og.load.rig(world, "base/anim/tripo-rig"));
  const targetRig = must(og.load.rig(world, "base/anim/kaykit-rig"));
  for (const [path, model] of BODIES) {
    const body = world.find(path);
    const owner = world.find(path.split("/")[0]!);
    if (body === null || owner === null) continue;
    const rig = must(og.load.animation(world, `base/models/characters/${model}`));
    const retarget = (from: typeof idle) =>
      must(og.anim.retarget(world, { clip: from.clips[0]!.clip, source: from.skeleton, target: rig.skeleton, sourceRig, targetRig, footIk: false })).clip;
    const clips = { idle: retarget(idle), walk: retarget(walk) };
    must(world.insert(body, og.Skeleton, { asset: rig.skeleton, rootMotion: "off" }));
    must(world.insert(body, og.AnimationPlayer, { clip: clips.idle, speed: 1, fade: 0.25 }));
    const at = must(world.get(owner, og.Transform)).position;
    must(world.insert(body, Puppet, { ...clips, x: at.x, z: at.z }));
  }
}

/** Walks a body whose owner moved this tick, else idles it. */
export const Puppets = defineSystem("Puppets", { writes: [og.AnimationPlayer, Puppet] }, (_q, time, world) => {
  if (time.scaledDt <= 0) return;
  for (const [path] of BODIES) {
    const body = world.find(path), owner = world.find(path.split("/")[0]!);
    if (body === null || owner === null) continue;
    const p = world.get(body, Puppet), t = world.get(owner, og.Transform), player = world.get(body, og.AnimationPlayer);
    if (!p.ok || !t.ok || !player.ok) continue;
    const dx = t.value.position.x - p.value.x, dz = t.value.position.z - p.value.z;
    must(world.set(body, Puppet, { x: t.value.position.x, z: t.value.position.z }));
    const speed = math.sqrt(dx * dx + dz * dz) / time.scaledDt;
    const clip = speed > 0.4 ? p.value.walk : p.value.idle;
    if (player.value.clip !== clip) must(world.set(body, og.AnimationPlayer, { clip, speed: speed > 0.4 ? Math.min(1.6, speed / 2.4) : 1 }));
  }
});
