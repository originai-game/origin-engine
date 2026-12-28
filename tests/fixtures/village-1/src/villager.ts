import { defineSystem, og, type World } from "@origingame/engine";
import { must, laneX } from "../lib/land.ts";
import { STRIDE } from "../lib/gait.ts";
import { groundY } from "./world.ts";

// The farmer coming home: he walks up the lane from the fields below with a full
// pack basket, turns at the far end of the village and comes down again. Where he
// is follows from the clock alone.
/** How far the hat sits back off the brow, as a slope. */
const TIPPED = 0.2;
const PACE = 1.02, FROM = 58, TO = -62;
const LINE: { x: number; z: number; s: number }[] = [];
for (let z = FROM, s = 0; z >= TO; z--) { const x = laneX(z) + 0.25 * Math.sin(z / 9); const last = LINE[LINE.length - 1]; if (last) s += Math.hypot(x - last.x, z - last.z); LINE.push({ x, z, s }); }
const LONG = LINE[LINE.length - 1]!.s, TURN = 1.6;

const at = (s: number) => { let i = 1; while (i < LINE.length - 1 && LINE[i]!.s < s) i++; const a = LINE[i - 1]!, b = LINE[i]!, t = Math.min(1, Math.max(0, (s - a.s) / (b.s - a.s))); return { x: a.x + (b.x - a.x) * t, z: a.z + (b.z - a.z) * t }; };
function where(seconds: number) {
  const leg = LONG / PACE + TURN, t = seconds % (2 * leg), back = t >= leg, u = back ? t - leg : t, s = Math.min(LONG, u * PACE);
  const p = at(back ? LONG - s : s), a = at(Math.max(0, (back ? LONG - s : s) - 0.6)), b = at((back ? LONG - s : s) + 0.6);
  const heading = Math.atan2(b.x - a.x, b.z - a.z) + (back ? Math.PI : 0), turning = Math.max(0, u - LONG / PACE) / TURN;
  return { ...p, heading: heading + Math.PI * turning, walking: turning === 0 };
}

export function addVillager(world: World) {
  const p = where(0), model = "base/models/villager";
  const man = must(world.instantiate(must(og.load.gltf(world, model)), { name: "villager", position: { x: p.x, y: groundY(world, p.x, p.z), z: p.z }, quaternion: og.transform.fromHeading(p.heading) }));
  const anim = must(og.load.animation(world, model));
  must(world.insert(man, og.Skeleton, { asset: anim.skeleton }));
  must(world.insert(man, og.AnimationPlayer, { clip: anim.clips[0]!.clip, speed: PACE / STRIDE }));
  for (const [asset, bone, x, y, z, scale] of [["base/models/basket", "Spine2", 0, 0.0, -0.11, 1], ["base/models/hat", "Head", 0, 0.122, 0.0, 0.86]] as const) {
    const thing = must(world.instantiate(must(og.load.gltf(world, asset)), { name: `villager-${bone}`, parent: man, position: { x, y, z }, quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0, y: bone === "Head" ? -TIPPED : 0, z: -1 }), scale: { x: scale, y: scale, z: scale } }));
    must(world.insert(thing, og.BoneAttachment, { bone }));
  }
  must(world.insert(man, og.CoverPusher, { radius: 0.35 }));
}

export const Villager = defineSystem("Villager", { reads: [og.Time], writes: [og.Transform] }, (_q, time, world) => {
  const man = world.find("villager");
  if (!man) return;
  const p = where(time.elapsed);
  must(world.set(man, og.Transform, { position: { x: p.x, y: groundY(world, p.x, p.z), z: p.z }, quaternion: og.transform.fromHeading(p.heading) }));
});
