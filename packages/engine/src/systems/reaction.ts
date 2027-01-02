// og.systems.reaction (IDL `reaction`): an og.Reaction answers og.Damaged with
// its body. A blow gives trunk, head and arms to the physics for a moment, on
// motors that pull them back to the animation. A hard one lets the whole body
// fall as an og.Ragdoll; once it lies still it blends into a recorded clip, by
// whether it lies on its back or its front, and gets up.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.reaction.

import type { ClipInfo, Entity, Quaternion, Ragdoll, RagdollRigDesc, Reacting, Reaction, Vector3, World } from "@origingame/engine";
import { og } from "../index.ts";
import { atan2, math, quat, vec3 } from "../math.ts";
import { defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const PACK = "base/anim/everyday/fall";

interface Rise {
  name: string;
  /** When it stands, seconds: the walk takes over. */
  stands: number;
  /** How its hips are turned as it begins. */
  lies: Quaternion;
  /** The way its hips go over the ground, 7.5 times a second: to the left and ahead. */
  x: readonly number[];
  z: readonly number[];
}
// Written by the bake that cut the clips of packages/anim-packs/everyday/fall.glb.
const RISES: readonly Rise[] = [
  { name: "riseBack", stands: 4.3,
    lies: { x: 0.766, y: -0.2, z: 0.138, w: -0.595 },
    x: [0, 0, -0.01, -0.01, -0.01, -0.02, -0.02, -0.03, -0.03, -0.03, -0.03, -0.03, -0.03, -0.03, -0.03, -0.02, -0.01, -0.01, -0.01, -0.01, -0.02, -0.03, -0.02, 0, 0.02, 0.04, 0.07, 0.09, 0.1, 0.12, 0.14, 0.14, 0.13, 0.1, 0.06, 0.01, -0.02, -0.02, -0.01],
    z: [0, 0, 0, 0, 0.01, 0.01, 0.02, 0.02, 0.03, 0.04, 0.04, 0.05, 0.06, 0.08, 0.09, 0.11, 0.14, 0.17, 0.21, 0.25, 0.31, 0.37, 0.44, 0.52, 0.59, 0.64, 0.66, 0.66, 0.66, 0.67, 0.67, 0.67, 0.68, 0.68, 0.67, 0.67, 0.67, 0.66, 0.65] },
  { name: "riseFront", stands: 3.9,
    lies: { x: 0.76, y: -0.087, z: 0.147, w: 0.627 },
    x: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, -0.01, 0, 0.01, 0.03, 0.05, 0.09, 0.12, 0.17, 0.21, 0.22, 0.2, 0.18, 0.18, 0.23, 0.3, 0.33, 0.29, 0.23, 0.21, 0.21, 0.21, 0.2, 0.2, 0.2, 0.19, 0.19, 0.18, 0.17, 0.17],
    z: [0, 0, 0, 0, 0, 0, 0, 0.01, 0.01, 0.01, 0.01, 0, -0.01, -0.04, -0.09, -0.16, -0.25, -0.35, -0.45, -0.55, -0.64, -0.72, -0.79, -0.84, -0.86, -0.83, -0.77, -0.69, -0.62, -0.59, -0.57, -0.56, -0.56, -0.55, -0.54, -0.53, -0.52, -0.52, -0.51, -0.49, -0.48, -0.48] },
];

/** The bones that are simulated; the first are the trunk and arms, which a blow alone moves. */
const TRUNK = ["spine", "upperChest", "neck", "head", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm", "rightLowerArm", "rightHand"];
const REST = ["hips", "leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot"];
/** How far each joint of the back and the neck swings and twists, radians: together some 60 degrees each way. */
const BEND: Readonly<Record<string, readonly [number, number]>> = { spine: [0.45, 0.3], upperChest: [0.45, 0.3], neck: [0.4, 0.5], head: [0.4, 0.5] };
/** What each bone weighs, of 100: by length alone the back would be lighter than a shin, and the legs would wring it. */
const WEIGHS: Readonly<Record<string, number>> = { hips: 14, spine: 14, upperChest: 20, neck: 2, head: 6, UpperArm: 3, LowerArm: 1.7, Hand: 0.8, UpperLeg: 10.5, LowerLeg: 4.5, Foot: 1.5 };
/** How thick it is there, half its width, metres at a man's height; the rest go by their length. */
const THICK: Readonly<Record<string, number>> = { hips: 0.1, spine: 0.1, upperChest: 0.11, neck: 0.05, head: 0.09, Foot: 0.07 };
const MASS = 70;
/** A struck trunk goes to the physics, at once or the push would hardly show; stays there; and comes back, seconds. */
const [GO, GIVE, BACK] = [0.04, 0.12, 0.25];
/** The motors that hold a struck trunk to the animation. */
const [STIFF, DAMP] = [300, 20];
/** What pushes each knee ahead as it is thrown straight back, newton seconds. */
const BUCKLE = 10;
/** Slower than this a fallen body lies, metres a second; and it gets up after this long even if it does not, seconds. */
const [STILL, LONGEST] = [0.2, 5];
/** It draws its limbs in, still simulated, so that the ground holds them; comes to rest, at the longest; goes over into the clip; and from the clip into the walk, seconds. */
const [GATHER, REST_WITHIN, OVER, LEAVE] = [0.5, 0.6, 0.3, 0.35];
/** The motors that draw a fallen body's limbs in. */
const [PULL, EASE] = [60, 6];
/** What stops it as it goes over: a bone that still turned could change to the other way round to the clip. Else the air's. */
const [SET, AIR] = [1000, 0.6];

interface Person {
  clips: readonly ClipInfo[];
  k: number;
  rig: RagdollRigDesc;
  /** Each simulated bone's middle in its own frame. */
  middles: Vector3[];
  /** How the hips are turned at rest. */
  rest: Quaternion;
  trunk: number[];
  all: number[];
  hips: number;
  /** Each thigh and the shin under it. */
  legs: (readonly [number, number])[];
  chest: number;
  head: number;
}
const persons = new WeakMap<World, Map<number, Person>>();
const ZERO: Vector3 = { x: 0, y: 0, z: 0 };
const UP: Vector3 = { x: 0, y: 1, z: 0 };

function must<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V {
  if (!r.ok) throw new Error(`og.reaction: ${r.reason}`);
  return r.value;
}
function maybe<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V | null {
  return r.ok ? r.value : null;
}
const flat = (v: Vector3): Vector3 => ({ x: v.x, y: 0, z: v.z });
const unit = (v: Vector3): Vector3 => { const d = vec3.length(v); return d > 1e-6 ? vec3.scale(v, 1 / d) : ZERO; };

function person(world: World, body: Entity): Person {
  let known = persons.get(world);
  if (!known) persons.set(world, known = new Map());
  const { asset, skin } = must(world.get(body, og.Skeleton));
  const found = known.get(asset as number);
  if (found) return found;
  const clips = RISES.map(({ name }) => {
    const clip = og.anim.libraryClip(world, { id: `${PACK}#${name}`, target: asset });
    if (!clip.ok) throw new Error(`og.reaction: ${clip.reason}. An og.Reaction needs the everyday animation pack: og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`);
    return clip.value;
  });
  const { bones } = must(og.anim.humanoid(world, { skeleton: asset, skin }));
  const joint = new Map<number, string>(bones.filter(b => TRUNK.includes(b.bone) || REST.includes(b.bone)).flatMap(b => b.joint === null ? [] : [[b.joint, b.bone] as const]));
  const rig = must(og.physics.ragdollRigFromSkeleton(world, asset, [...joint.keys()], { skin }));
  const made = rig.bones ?? [], names = made.map(b => joint.get(b.joint ?? -1)!);
  const k = clips[0]!.placement?.scale ?? 1;
  const bent = made.map((b, i) => { const limit = BEND[names[i]!], part = names[i]!.replace(/^(left|right)/, ""); return { ...b, radius: (THICK[part] ?? 0) * k, mass: MASS / 100 * WEIGHS[part]!, ...(limit && { swing: limit[0], twistMin: -limit[1], twistMax: limit[1] }) }; });
  const at = (...any: string[]) => names.indexOf(any.find(n => names.includes(n))!);
  const value: Person = {
    clips, k, rig: { ...rig, bones: bent }, middles: made.map(b => vec3.scale(b.axis ?? UP, (b.length ?? 0) / 2)), rest: made[at("hips")]!.quaternion ?? { x: 0, y: 0, z: 0, w: 1 }, all: names.map((_, i) => i), trunk: names.flatMap((n, i) => TRUNK.includes(n) ? [i] : []),
    hips: at("hips"), legs: [[at("leftUpperLeg"), at("leftLowerLeg")], [at("rightUpperLeg"), at("rightLowerLeg")]], chest: at("upperChest", "chest", "spine"), head: at("head", "neck"),
  };
  known.set(asset as number, value);
  return value;
}

/** A row of a rise's way at `time`. */
function along(row: readonly number[], time: number): number {
  const at = Math.max(0, Math.min(row.length - 1, time * 7.5)), i = Math.min(Math.floor(at), row.length - 2);
  return row[i]! + (row[i + 1]! - row[i]!) * (at - i);
}

/** The ground under a point of a fallen body; null over a drop. */
function under(world: World, e: Entity, r: Reaction, at: Vector3): number | null {
  const cast = (kindFlags: number) => must(og.physics.castRay(world, { origin: vec3.add(at, { x: 0, y: 0.3, z: 0 }), direction: { x: 0, y: -1, z: 0 }, maxDistance: 1.5, solid: true, filter: { mask: r.mask, exclude: e, kindFlags } }));
  // QUERY_FIXED and QUERY_KINEMATIC: not the bodies that lie about; its own bones are kinematic while the clip has them.
  const first = cast(2 | 4), hit = first?.body === (r.body || e) ? cast(2) : first;
  return hit && hit.distance > 0 ? hit.point.y : null;
}

/** Which way a blow goes: its knockback, or away from who struck, or from where it struck. */
function wayOf(world: World, e: Entity, hit: { source: Entity; point: Vector3; knockback: Vector3 }): Vector3 {
  const at = must(world.get(e, og.Transform)).position, source = hit.source && hit.source !== e ? maybe(world.get(hit.source, og.Transform)) : null;
  for (const way of [hit.knockback, source ? vec3.sub(at, source.position) : ZERO, vec3.sub(at, hit.point)])
    if (Math.hypot(way.x, way.z) > 1e-3) return unit(flat(way));
  return vec3.applyQuaternion({ x: 0, y: 0, z: -1 }, must(world.get(e, og.Transform)).quaternion);
}

/** Keeps a push for the next tick, when the bones are simulated: on `bone`, or on the one nearest to where it struck. */
function strike(world: World, e: Entity, push: Vector3, point: Vector3, bone = -1): void {
  must(world.set(e, og.Reacting, { blow: vec3.add(must(world.get(e, og.Reacting)).blow, push), bone, point }));
}

/** Pushes what was struck a tick ago. A bone that is not simulated any more takes no push. */
function pushed(world: World, e: Entity, g: Reacting, p: Person, among: readonly number[]): void {
  const pose = must(og.physics.ragdollPose(world, g.body));
  let bone = g.bone, least = Infinity;
  if (bone < 0) for (const i of among) {
    const b = pose[i];
    if (!b) continue;
    const far = vec3.length(vec3.sub(vec3.add(b.position, vec3.applyQuaternion(p.middles[i]!, b.quaternion)), g.point));
    if (far < least) [bone, least] = [i, far];
  }
  const at = pose[bone];
  // What struck beside the body still pushes the body, from its nearest bone.
  if (at) og.physics.applyRagdollImpulse(world, g.body, bone, g.blow, g.bone < 0 && least >= 0.35 ? at.position : g.point);
  if (g.bone >= 0) {
    // Thrown back, its knees give: on straight legs it would go over like a board.
    const ahead = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, must(world.get(e, og.Transform)).quaternion);
    const way = vec3.scale(ahead, BUCKLE * p.k * Math.max(0, -vec3.dot(unit(flat(g.blow)), ahead)));
    for (const [thigh, shin] of p.legs) if (pose[shin]) og.physics.applyRagdollImpulse(world, g.body, thigh, way, pose[shin].position);
  }
  must(world.set(e, og.Reacting, { blow: ZERO, point: ZERO }));
}

/** Gives a body its bones, where the animation has them: only while they are needed, for they cost more than all else of a person who stands. */
function bones(world: World, e: Entity, body: Entity, p: Person, how: Partial<Ragdoll>): void {
  const own = world.has(body, og.Ragdoll), desc = { damping: AIR, layers: 0, mask: 0, ...how };
  if (own) must(world.set(body, og.Ragdoll, desc));
  else must(world.insert(body, og.Ragdoll, { mass: MASS, ...desc }));
  must(world.set(e, og.Reacting, { limp: true, own }));
  must(og.physics.setRagdollRig(world, body, p.rig));
}

/** The bones go again, but for the game's own. */
function letGo(world: World, e: Entity, g: Reacting): void {
  if (!g.own) must(world.remove(g.body, og.Ragdoll));
  must(world.set(e, og.Reacting, { limp: false }));
}

function fall(world: World, e: Entity, r: Reaction, g: Reacting, p: Person, thrown: Vector3, point: Vector3): void {
  const collider = maybe(world.get(e, og.Collider)), controller = maybe(world.get(e, og.CharacterController));
  if (!g.taken) {
    must(world.set(e, og.Reacting, { taken: true, collides: collider?.mask ?? 0, gravity: controller?.gravityScale ?? 1, footLock: controller?.footLock ?? true }));
    if (collider) must(world.set(e, og.Collider, { mask: 0 }));
  }
  // Half of it throws the whole body; the rest strikes where the blow did, and tips it.
  must(world.set(g.body, og.Ragdoll, {
    boneMask: p.all, weight: 1, blendTime: 0.08, motorStiffness: 0, motorDamping: 3, damping: AIR, layers: collider?.layers ?? 1, mask: r.mask || 0xffffffff, impulse: vec3.scale(thrown, MASS * 0.5),
  }));
  strike(world, e, vec3.scale(thrown, MASS * 0.35), point, p.chest);
  const pose = must(og.physics.ragdollPose(world, g.body));
  must(world.set(e, og.Reacting, { hips: pose[p.hips]?.position ?? must(world.get(e, og.Transform)).position }));
  must(world.set(e, og.Reaction, { state: "down", since: 0, still: 0, knock: false, thrown: ZERO }));
}

/** Gives the body back to the game. */
function giveBack(world: World, e: Entity, g: Reacting): void {
  if (!g.taken) return;
  if (world.has(e, og.Collider)) must(world.set(e, og.Collider, { mask: g.collides }));
  if (world.has(e, og.CharacterController)) must(world.set(e, og.CharacterController, { gravityScale: g.gravity, footLock: g.footLock }));
  must(world.set(e, og.Reacting, { taken: false }));
}

/** While the body is down or gets up nothing else moves it. */
function keep(world: World, e: Entity, position: Vector3, tick: number, feet = true): void {
  must(world.set(e, og.Transform, { position }));
  if (world.has(e, og.CharacterController)) must(world.set(e, og.CharacterController, { move: ZERO, addVelocity: ZERO, jump: false, gravityScale: 0, ...(!feet && { footLock: false }) }));
  if (world.has(e, og.NavAgent)) must(world.set(e, og.NavAgent, { heldUntil: tick + 2 }));
}

/** The clip that turns the hips least from how they lie, and the heading it does so at: the rest of the body follows them. */
function lying(world: World, g: Reacting, p: Person, only?: boolean): { front: boolean; heading: number; hips: Vector3 } {
  const { position, quaternion } = must(og.physics.ragdollPose(world, g.body))[p.hips]!;
  const ways = RISES.map(({ lies }) => {
    // Of what turns the clip's hips to these, the part about +Y is the heading's; the less is left, the nearer.
    const { y, w } = quat.multiply(quat.multiply(quaternion, quat.invert(p.rest)), quat.invert(lies));
    return { heading: 2 * atan2(y, w), near: Math.hypot(y, w) };
  });
  const front = only ?? ways[1]!.near > ways[0]!.near;
  return { front, heading: ways[front ? 1 : 0]!.heading, hips: position };
}

/** It draws its limbs in to where the clip begins. */
function rise(world: World, e: Entity, g: Reacting, p: Person): void {
  const { front } = lying(world, g, p);
  const clip = { clip: p.clips[front ? 1 : 0]!.clip, time: 0, speed: 0, loop: false, fade: 0, weight: 1 };
  if (world.has(g.body, og.AnimationPlayer)) must(world.set(g.body, og.AnimationPlayer, clip));
  else must(world.insert(g.body, og.AnimationPlayer, clip));
  must(world.set(g.body, og.Ragdoll, { motorStiffness: PULL, motorDamping: EASE }));
  must(world.set(e, og.Reaction, { state: "rise", since: 0, time: 0, front }));
}

/** From where it lies over into the clip. */
function goOver(world: World, e: Entity, g: Reacting, p: Person, r: Reaction): void {
  const { heading, hips } = lying(world, g, p, r.front), { y } = must(world.get(e, og.Transform)).position;
  must(world.set(e, og.Transform, { position: { x: hips.x, y, z: hips.z }, quaternion: og.transform.fromHeading(heading) }));
  must(world.set(g.body, og.Ragdoll, { weight: 0, blendTime: OVER, motorStiffness: 0, damping: SET, layers: 0, mask: 0 }));
  must(world.set(e, og.Reaction, { from: { x: hips.x, y, z: hips.z } }));
  if (world.has(e, og.CharacterController)) must(world.set(e, og.CharacterController, { footLock: false }));
}

/** The clip it got up by fades out under the walk; true once it has. */
function faded(world: World, body: Entity, clips: readonly ClipInfo[], dt: number): boolean {
  const player = world.has(body, og.AnimationPlayer) ? must(world.get(body, og.AnimationPlayer)) : null;
  if (!player || player.speed !== 0 || !clips.some(c => c.clip === player.clip)) return true;
  const graph = world.has(body, og.AnimationGraph), weight = graph ? Math.max(0, player.weight - dt / LEAVE) : 0;
  must(world.set(body, og.AnimationPlayer, weight > 0 ? { weight } : { speed: 1, loop: true, weight: graph ? 0 : 1 }));
  return weight === 0;
}

/** Whether nothing happens to it: most people, most of the time. */
function idle(world: World, e: Entity): boolean {
  const { state, since, knock, thrown, dies } = must(world.get(e, og.Reaction));
  return state === "none" && since === 0 && !knock && thrown.x === 0 && thrown.y === 0 && thrown.z === 0
    && world.has(e, og.Reacting) && !(world.has(e, og.Climbing) && (must(world.get(e, og.Climbing)).taken || must(world.get(e, og.Reacting)).climbs))
    && !(dies && world.has(e, og.Health) && must(world.get(e, og.Health)).dead);
}

function step(world: World, e: Entity, hits: readonly Hit[], dt: number, tick: number): void {
  const r = must(world.get(e, og.Reaction)), body = r.body || e;
  if (!world.has(body, og.Skeleton)) return;
  const p = person(world, body), g = maybe(world.get(e, og.Reacting));
  if (!g) {
    must(world.insert(e, og.Reacting, { body }));
    return;
  }
  const climbs = world.has(e, og.Climbing) && must(world.get(e, og.Climbing)).taken;
  if (climbs !== g.climbs) must(world.set(e, og.Reacting, { climbs }));
  const health = maybe(world.get(e, og.Health)), dead = health?.dead === true && r.dies, down = r.state === "down";
  // There is no ground to fall on.
  const swims = world.has(e, og.Swimmer) && must(world.get(e, og.Swimmer)).state !== "none";
  const limp = g.limp && world.has(body, og.Ragdoll);
  if (limp && vec3.length(g.blow) > 0) pushed(world, e, g, p, down ? p.all : p.trunk);

  let worst = 0, thrown = r.thrown, push = ZERO, touched = ZERO;
  // A fall that waited for its bones starts from where the blow was.
  let point = r.knock && vec3.length(g.point) > 0 ? g.point : vec3.add(must(world.get(e, og.Transform)).position, { x: 0, y: 1.2 * p.k, z: 0 });
  for (const hit of hits) {
    const share = health && health.max > 0 ? hit.amount / health.max : 0, way = wayOf(world, e, hit), at = vec3.length(hit.point) > 0 ? hit.point : point;
    const falls = (r.fall > 0 && share >= r.fall && !swims) || dead;
    if (falls && !down) {
      if (share >= worst) [worst, point] = [share, at];
      thrown = vec3.add(thrown, vec3.scale(vec3.add(way, { x: 0, y: 0.25, z: 0 }), r.throwSpeed));
    } else if (r.push > 0 && r.state !== "rise") {
      push = vec3.add(push, vec3.scale(way, r.push * (share >= r.heavy ? 3 : 1)));
      touched = at;
    }
  }
  if (!down && (r.knock || dead || vec3.length(thrown) > 0)) {
    if (climbs || g.climbs) {
      // It lets go first, and og.climb puts it clear of the wall: a bone that is moved as it starts to fall flies.
      if (climbs) must(world.set(e, og.Climber, { release: true }));
    } else if (limp) return fall(world, e, r, must(world.get(e, og.Reacting)), p, thrown, point);
    // Its bones follow the animation for a tick, and go on as fast as that had them.
    if (!limp) bones(world, e, body, p, { weight: 0 });
    must(world.set(e, og.Reaction, { knock: true, thrown }));
    must(world.set(e, og.Reacting, { point }));
    return;
  }
  if (vec3.length(push) > 0) {
    strike(world, e, push, touched);
    if (!down) {
      const gives: Partial<Ragdoll> = { boneMask: p.trunk, weight: 1, blendTime: GO, motorStiffness: STIFF, motorDamping: DAMP, damping: AIR, layers: 0, mask: 0, impulse: ZERO };
      if (limp) must(world.set(body, og.Ragdoll, gives));
      else bones(world, e, body, p, gives);
      must(world.set(e, og.Reaction, { state: "flinch", since: 0 }));
      return;
    }
  }

  const now = must(world.get(e, og.Reaction)), since = now.since + dt;
  if (now.state === "flinch") {
    const ragdoll = must(world.get(body, og.Ragdoll));
    if (since >= GIVE && ragdoll.weight > 0) must(world.set(body, og.Ragdoll, { weight: 0, blendTime: BACK }));
    must(world.set(e, og.Reaction, since >= GIVE + dt && ragdoll.weight === 0 && ragdoll.blend === 0 ? { state: "none" } : { since }));
  } else if (now.state === "down") {
    const pose = must(og.physics.ragdollPose(world, body)), hips = pose[p.hips]!.position, was = must(world.get(e, og.Transform)).position;
    // The animation's share of the body moves with its origin: that stays as high as it was until the physics has all of it.
    const y = must(world.get(body, og.Ragdoll)).blend < 1 ? was.y : under(world, e, r, hips) ?? hips.y - 0.1;
    keep(world, e, { x: hips.x, y, z: hips.z }, tick);
    const still = vec3.length(vec3.sub(hips, g.hips)) < STILL * dt && since > 0.3 ? now.still + dt : 0;
    must(world.set(e, og.Reacting, { hips }));
    must(world.set(e, og.Reaction, { since, still }));
    if (!dead && (still >= r.lie || since > LONGEST + r.lie) && Math.abs(was.y - hips.y) < 1) rise(world, e, g, p);
  } else if (now.state === "rise" && must(world.get(body, og.Ragdoll)).weight > 0) {
    const { position } = must(world.get(e, og.Transform)), hips = must(og.physics.ragdollPose(world, body))[p.hips]!.position;
    const still = since > GATHER && vec3.length(vec3.sub(hips, g.hips)) < STILL * dt ? now.still + dt : 0;
    keep(world, e, position, tick);
    must(world.set(e, og.Reacting, { hips }));
    must(world.set(e, og.Reaction, { since, still }));
    if (since >= GATHER) must(world.set(body, og.Ragdoll, { motorStiffness: 0 }));
    if (still > 0.1 || since > GATHER + REST_WITHIN) goOver(world, e, g, p, now);
  } else if (now.state === "rise") {
    const clip = RISES[now.front ? 1 : 0]!, over = must(world.get(body, og.Ragdoll)).blend === 0;
    const time = now.time + (over ? dt * r.riseSpeed : 0), heading = og.transform.heading(must(world.get(e, og.Transform)).quaternion);
    const [x, z, s, c] = [along(clip.x, time) * p.k, along(clip.z, time) * p.k, math.sin(heading), math.cos(heading)];
    const at = { x: now.from.x + x * c + z * s, y: must(world.get(e, og.Transform)).position.y, z: now.from.z - x * s + z * c };
    keep(world, e, { ...at, y: under(world, e, r, at) ?? at.y }, tick, false);
    must(world.set(body, og.AnimationPlayer, { time }));
    must(world.set(e, og.Reaction, { time, since }));
    if (time >= clip.stands) {
      giveBack(world, e, must(world.get(e, og.Reacting)));
      must(world.set(e, og.Reaction, { state: "none" }));
    }
  } else if (now.since > 0) {
    // What it had of the system goes before it is idle.
    if (limp) letGo(world, e, g);
    if (faded(world, body, p.clips, dt)) must(world.set(e, og.Reaction, { since: 0 }));
  }
}

/** The og.Reaction is gone: the body is the game's again. */
function leave(world: World, e: Entity): void {
  const g = must(world.get(e, og.Reacting));
  giveBack(world, e, g);
  const ragdoll = g.limp ? maybe(world.get(g.body, og.Ragdoll)) : null;
  // Its bones let go of the ground first: they would push the body that stands up among them.
  if (ragdoll && ragdoll.weight > 0) must(world.set(g.body, og.Ragdoll, { weight: 0, blendTime: BACK, motorStiffness: 0, damping: SET, layers: 0, mask: 0 }));
  const player = maybe(world.get(g.body, og.AnimationPlayer));
  if (player?.speed === 0) must(world.set(g.body, og.AnimationPlayer, { speed: 1, loop: true, weight: world.has(g.body, og.AnimationGraph) ? 0 : 1 }));
  if (ragdoll && (ragdoll.weight > 0 || ragdoll.blend > 0)) return;
  if (ragdoll) letGo(world, e, g);
  must(world.remove(e, og.Reacting));
}

interface Hit { target: Entity; source: Entity; amount: number; point: Vector3; knockback: Vector3; overTime: boolean }

/** og.reaction: each og.Reaction in entity order (unbounded), with the og.Damaged of the tick before. */
export const reactionStep = defineSystem(
  "og.reaction",
  {
    reads: [T.Skeleton!, T.AnimationGraph!, T.Health!, T.Damaged!, T.Climbing!, T.Swimmer!],
    writes: [T.Reaction!, T.Reacting!, T.Ragdoll!, T.Transform!, T.Collider!, T.CharacterController!, T.AnimationPlayer!, T.NavAgent!, T.Climber!],
  },
  (_q: unknown, time: { tick: number; scaledDt: number }, world: World) => {
    if (!(time.scaledDt > 0)) return;
    const hits = (world.events(og.Damaged) as unknown as readonly Hit[]).filter(h => !h.overTime);
    for (const e of must(og.play.entitiesWith(world, "og.Reaction"))) {
      const own = hits.filter(h => h.target === e);
      if (own.length > 0 || !idle(world, e)) step(world, e, own, time.scaledDt, time.tick);
    }
    for (const e of must(og.play.entitiesWith(world, "og.Reacting"))) if (!world.has(e, og.Reaction)) leave(world, e);
  },
);

export const reaction: readonly SystemToken[] = Object.freeze([reactionStep]);
