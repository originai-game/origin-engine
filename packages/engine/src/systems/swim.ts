// og.systems.swim (IDL `swim`): an og.Swimmer floats to its shoulders in water
// deeper than that, treads water where it stays and crawls where it goes. The
// og.CharacterController moves it and its og.Buoyancy carries it, as they do
// any character; the system adds the two recorded loops, their pace and, under
// the surface, which way the body points.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.swim.

import type { ClipInfo, Entity, Swimmer, Swimming, Vector3, World } from "@origingame/engine";
import { og } from "../index.ts";
import { atan2, math, quat, vec3 } from "../math.ts";
import { defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const PACK = "base/anim/everyday/swim";

// Written by the bake that cut the clips of packages/anim-packs/everyday/swim.glb:
// how high over the body's origin the water stands in both, where the crawling
// hips are, metres, and how fast the crawl goes, metres a second.
const [SURFACE, HIPS, CRAWL] = [1.5, 1.35, 1.7];
/** Crawling along the surface it lies this much higher, metres, and points up by this, radians: the mouth is out as it breathes. */
const [HIGH, UP] = [0.09, 0.18];
/** It swims from this share of the depth it floats at, stands again under that one, and is out of the water under the last, ground or not. */
const [LIFTS, STANDS, OUT] = [0.93, 0.85, 0.4];
/** Faster than this it crawls, slower than that it treads water again, metres a second. */
const [GOES, STAYS] = [0.35, 0.2];
/** Into the water's clips, between them, and out of them, seconds. */
const [ENTER, CHANGE, LEAVE] = [0.3, 0.45, 0.35];
/** How steeply it points up or down under water at the most, radians, and how fast it turns there, a second. */
const [STEEP, TILT] = [1.2, 5];
/** How fast it takes to the depth it floats at, and follows the waves things raise, a second. */
const [HOLD, FOLLOW] = [10, 3];
/** No sea lifts it faster than this, metres a second: a surface that jumps is other water, which it comes up to by itself. */
const LIFT = 3;

interface Person { clips: readonly ClipInfo[]; k: number }
const persons = new WeakMap<World, Map<number, Person>>();

function must<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V {
  if (!r.ok) throw new Error(`og.swim: ${r.reason}`);
  return r.value;
}
function maybe<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V | null {
  return r.ok ? r.value : null;
}
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

function person(world: World, body: Entity): Person {
  let known = persons.get(world);
  if (!known) persons.set(world, known = new Map());
  const { asset } = must(world.get(body, og.Skeleton));
  const found = known.get(asset as number);
  if (found) return found;
  const clips = ["tread", "swim"].map(name => {
    const clip = og.anim.libraryClip(world, { id: `${PACK}#${name}`, target: asset });
    if (!clip.ok) throw new Error(`og.swim: ${clip.reason}. An og.Swimmer needs the everyday animation pack: og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`);
    return clip.value;
  });
  const value = { clips, k: clips[0]!.placement?.scale ?? 1 };
  known.set(asset as number, value);
  return value;
}

/** The og.Buoyancy.waterDensity at which its upright collider floats `deep` over its origin; null for a shape it does not know. */
function floatsAt(world: World, e: Entity, deep: number): number | null {
  const c = maybe(world.get(e, og.Collider));
  if (!c) return null;
  const tall = c.shape === "capsule" ? c.height + 2 * c.radius : c.shape === "box" ? c.size.y : c.shape === "cylinder" ? c.height : 0;
  return tall > 0 ? 1 / clamp((deep - c.offset.y + tall / 2) / tall, 0.3, 0.97) : null;
}

/** Turns the body about its hips: `tilt` up from level. At 0 it is as the game had it. */
function point(world: World, e: Entity, g: Swimming, k: number, tilt: number): void {
  if (g.body === e) return;
  const turn = quat.fromEuler({ x: -tilt, y: 0, z: 0 }), hips = { x: 0, y: HIPS * k, z: 0 };
  must(world.set(g.body, og.Transform, {
    position: vec3.add(vec3.sub(hips, vec3.applyQuaternion(hips, turn)), vec3.applyQuaternion(g.position, turn)),
    quaternion: quat.multiply(turn, g.quaternion),
  }));
}

/** Out of the water: the game has its feet and its body's place again. */
function giveBack(world: World, e: Entity, g: Swimming): void {
  if (world.has(e, og.CharacterController)) must(world.set(e, og.CharacterController, { footLock: g.footLock }));
  if (g.body !== e && world.has(g.body, og.Transform)) must(world.set(g.body, og.Transform, { position: g.position, quaternion: g.quaternion }));
  must(world.set(e, og.Swimming, { taken: false, tilt: 0 }));
}

/** The water's clip fades out under the walk; true once it has. */
function faded(world: World, body: Entity, clips: readonly ClipInfo[], dt: number): boolean {
  const player = world.has(body, og.AnimationPlayer) ? must(world.get(body, og.AnimationPlayer)) : null;
  if (!player || player.speed !== 0 || !clips.some(c => c.clip === player.clip)) return true;
  const graph = world.has(body, og.AnimationGraph), weight = graph ? Math.max(0, player.weight - dt / LEAVE) : 0;
  must(world.set(body, og.AnimationPlayer, weight > 0 ? { weight } : { speed: 1, loop: true, weight: graph ? 0 : 1 }));
  return weight === 0;
}

function step(world: World, e: Entity, dt: number): void {
  const s: Swimmer = must(world.get(e, og.Swimmer)), { position } = must(world.get(e, og.Transform));
  const water = must(og.physics.water(world, { x: position.x, y: position.y + 0.1, z: position.z }));
  // On land nothing happens to it. Its clip fades out first: until then `time` is over 0.
  if (!water && s.state === "none" && s.time === 0 && world.has(e, og.Swimming)) return;
  const body = s.body || e;
  if (!world.has(body, og.Skeleton)) return;
  const p = person(world, body), g = world.has(e, og.Swimming) ? must(world.get(e, og.Swimming)) : null, deep = SURFACE * p.k;
  if (!g) {
    if (!world.has(e, og.Buoyancy)) must(world.insert(e, og.Buoyancy, {}));
    if (!world.has(body, og.AnimationPlayer)) must(world.insert(body, og.AnimationPlayer, { weight: world.has(body, og.AnimationGraph) ? 0 : 1 }));
    must(world.insert(e, og.Swimming, { body }));
    return;
  }
  // A climb out of the water and a fall have the body while they last.
  const fallen = world.has(e, og.Reaction) ? must(world.get(e, og.Reaction)).state : "none";
  if (fallen === "down" || fallen === "rise" || (world.has(e, og.Climber) && must(world.get(e, og.Climber)).move !== "none")) {
    if (s.state !== "none") must(world.set(e, og.Swimmer, { state: "none", under: false }));
    return;
  }
  const controller = world.has(e, og.CharacterController) ? must(world.get(e, og.CharacterController)) : null, vy = controller?.velocity.y ?? 0;
  // The sea's waves carry it at once. Those it raises itself, and the hole it digs as it goes under, it follows a little behind.
  const floats = s.state !== "none", surface = water ? water.height - water.raised : g.surface, rise = floats ? clamp((surface - g.surface) / dt, -LIFT, LIFT) : 0;
  const raised = !water ? 0 : floats ? g.raised + (water.raised - g.raised) * (1 - math.exp(-FOLLOW * dt)) : water.raised, depth = water ? surface + raised - position.y : 0;
  if (surface !== g.surface || raised !== g.raised) must(world.set(e, og.Swimming, { surface, raised }));
  // Up at the surface there is nothing to rise through.
  const under = depth > deep + 0.25 * p.k, stroke = controller && (controller.move.y < 0 || under) ? controller.move.y * controller.waterSpeed : 0;
  const rests = s.state === "swim" && !under ? deep - HIGH * p.k : deep;
  // Who strokes up or down is as heavy as the water: else a dive would go against its own lift.
  const density = water && (stroke !== 0 ? 1 : floatsAt(world, e, rests));
  if (density) must(world.set(e, og.Buoyancy, { waterDensity: density }));
  // In the trough of a wave it is not out of the water: it stands where there is ground.
  if (depth < deep * (!floats ? LIFTS : controller && !controller.grounded ? OUT : STANDS)) {
    if (g.taken) giveBack(world, e, g);
    if (s.state !== "none") must(world.set(e, og.Swimmer, { state: "none", under: false }));
    else if (s.time > 0 && faded(world, body, p.clips, dt)) must(world.set(e, og.Swimmer, { time: 0 }));
    return;
  }
  if (!g.taken) {
    const place = body === e ? null : maybe(world.get(body, og.Transform));
    must(world.set(e, og.Swimming, { taken: true, footLock: controller?.footLock ?? true, ...(place && { position: place.position, quaternion: place.quaternion }) }));
  }
  if (controller) {
    must(world.set(e, og.CharacterController, { footLock: false }));
    // Left to itself it holds its depth, or comes up to it. The swell is felt less the deeper it is.
    const { x, y, z } = controller.addVelocity, want = (stroke || clamp((depth - rests) * 6, -1, 1)) + rise * clamp(1 + deep - depth, 0, 1);
    if (!controller.grounded || want > 0) must(world.set(e, og.CharacterController, { addVelocity: { x, y: y + (want - vy) * (1 - math.exp(-HOLD * dt)), z } }));
  }

  // Its own way through the water, which carries it along by as much of it as is in it.
  const through: Vector3 = controller && water ? vec3.sub(controller.velocity, vec3.scale(water.velocity, must(world.get(e, og.Buoyancy)).submerged)) : { x: 0, y: 0, z: 0 };
  const level = Math.hypot(through.x, through.z);
  const pace = under ? vec3.length(through) : level;
  // One change ends before the next begins: a fade cut short would jump.
  const state = floats && g.since < CHANGE ? s.state : pace > (s.state === "swim" ? STAYS : GOES) ? "swim" : "tread", clip = p.clips[state === "swim" ? 1 : 0]!;
  const rate = s.speed * (state === "swim" ? clamp(pace / (CRAWL * p.k), 0.5, 1.6) : 1);
  const changed = state !== s.state;
  const time = ((changed ? 0 : s.time) + dt * rate) % clip.duration;
  const goal = state !== "swim" ? 0 : under ? clamp(atan2(through.y, level), -STEEP, STEEP) : UP, tilt = g.tilt + (goal - g.tilt) * (1 - math.exp(-TILT * dt));
  point(world, e, must(world.get(e, og.Swimming)), p.k, tilt);
  must(world.set(e, og.Swimming, { tilt, since: changed ? 0 : g.since + dt }));
  const player = must(world.get(body, og.AnimationPlayer));
  must(world.set(body, og.AnimationPlayer, { clip: clip.clip, time, speed: 0, loop: true, fade: !floats && player.weight === 0 ? 0 : CHANGE, weight: Math.min(1, player.weight + dt / ENTER) }));
  must(world.set(e, og.Swimmer, { state, time, under }));
}

/** The og.Swimmer is gone: the body is the game's again. */
function leave(world: World, e: Entity): void {
  const g = must(world.get(e, og.Swimming));
  if (g.taken) giveBack(world, e, g);
  const player = maybe(world.get(g.body, og.AnimationPlayer));
  if (player?.speed === 0) must(world.set(g.body, og.AnimationPlayer, { speed: 1, loop: true, weight: world.has(g.body, og.AnimationGraph) ? 0 : 1 }));
  must(world.remove(e, og.Swimming));
}

/** og.swim: each og.Swimmer in entity order (unbounded). */
export const swimStep = defineSystem(
  "og.swim",
  {
    reads: [T.Skeleton!, T.AnimationGraph!, T.Collider!, T.Climber!, T.Reaction!, T.Water!, T.Sea!, T.Lake!, T.River!, T.TerrainWater!, T.Wind!, T.Weather!],
    writes: [T.Swimmer!, T.Swimming!, T.Transform!, T.Buoyancy!, T.CharacterController!, T.AnimationPlayer!],
  },
  (_q: unknown, time: { tick: number; scaledDt: number }, world: World) => {
    if (!(time.scaledDt > 0)) return;
    for (const e of must(og.play.entitiesWith(world, "og.Swimmer"))) step(world, e, time.scaledDt);
    for (const e of must(og.play.entitiesWith(world, "og.Swimming"))) if (!world.has(e, og.Swimmer)) leave(world, e);
  },
);

export const swim: readonly SystemToken[] = Object.freeze([swimStep]);
