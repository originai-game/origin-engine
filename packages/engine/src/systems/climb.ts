// og.systems.climb (IDL `climb`): an og.Climber vaults low walls, climbs onto
// ledges and uses an og.Ladder. Physics queries find the wall's face, top,
// depth and the ground behind it. The body then follows the recorded clip's
// way, fitted to those, and og.IkChain holds each hand and foot to the edge or
// rung for as long as the recording had it there.
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.climb.

import { NAV_ON_LINK } from "../generated/consts.ts";
import type { Climber, Climbing, ClipInfo, Entity, Ladder, Quaternion, RaycastHit, Transform, Vector3, World } from "@origingame/engine";
import { og } from "../index.ts";
import { atan2, math, quat, vec3 } from "../math.ts";
import { defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const PACK = "base/anim/everyday/climb";

type Limb = "rightHand" | "leftHand" | "rightFoot" | "leftFoot";
const LIMBS: readonly Limb[] = ["rightHand", "leftHand", "rightFoot", "leftFoot"];
/** From one second of the clip to another a limb rests `x` to the left and `z` past the face, on the top; a hand's fingers point `out` from straight ahead, where its wrist bends least. */
type Hold = readonly [from: number, to: number, x: number, z: number, out?: number];
interface Move {
  name: string;
  /** The recorded wall, metres. */
  height: number;
  depth: number;
  seconds: number;
  /** The way the body takes, 15 times a second: over the ground before the wall, and past its face. */
  y: readonly number[];
  z: readonly number[];
  /** The body hangs from the edge. */
  hang?: boolean;
  /** The seconds a move may start at, by how far the wall is. */
  start: number;
  holds: Partial<Record<Limb, Hold>>;
}

// Written by the bake that cut the clips of packages/anim-packs/everyday/climb.glb.
const MOVES: readonly Move[] = [
  {
    name: "vault", height: 1.054, depth: 0.691, seconds: 2.95, start: 1,
    y: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.005, 0.102, 0.291, 0.527, 0.763, 0.952, 1.05, 1.054, 1.054, 1.054, 1.054, 1.054, 1.048, 0.915, 0.669, 0.385, 0.139, 0.006, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    z: [-2.388, -2.356, -2.31, -2.252, -2.181, -2.102, -2.016, -1.928, -1.839, -1.749, -1.657, -1.56, -1.457, -1.344, -1.224, -1.098, -0.972, -0.851, -0.736, -0.628, -0.526, -0.43, -0.338, -0.247, -0.156, -0.063, 0.033, 0.135, 0.244, 0.365, 0.495, 0.631, 0.764, 0.887, 0.994, 1.087, 1.171, 1.254, 1.344, 1.441, 1.541, 1.641, 1.732, 1.809, 1.865, 1.875],
    holds: { rightHand: [1.28, 2.15, -0.35, 0.4, 1.57], leftFoot: [1.5, 1.98, 0.27, 0.13] },
  },
  {
    name: "climb", height: 1.054, depth: 0, seconds: 1.867, start: 0.42,
    y: [0, 0, 0, 0, 0, 0, 0, 0, 0.009, 0.078, 0.199, 0.354, 0.527, 0.7, 0.855, 0.976, 1.045, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054, 1.054],
    z: [-1.238, -1.199, -1.148, -1.089, -1.022, -0.941, -0.846, -0.738, -0.623, -0.513, -0.415, -0.332, -0.262, -0.198, -0.134, -0.068, -0.002, 0.058, 0.108, 0.148, 0.181, 0.213, 0.246, 0.279, 0.309, 0.335, 0.356, 0.37, 0.38],
    holds: { rightHand: [0.53, 0.88, -0.31, 0.16, 0], leftHand: [0.53, 0.88, 0.31, 0.16, 0], rightFoot: [1.05, 9, -0.1, 0.31], leftFoot: [1.03, 9, 0.1, 0.29] },
  },
  {
    name: "climbHigh", height: 1.95, depth: 0, seconds: 2.5, start: 0.42, hang: true,
    y: [0, 0, 0, 0, 0.007, 0.052, 0.117, 0.175, 0.2, 0.211, 0.243, 0.293, 0.359, 0.44, 0.533, 0.636, 0.747, 0.863, 0.984, 1.106, 1.227, 1.346, 1.46, 1.567, 1.665, 1.752, 1.826, 1.885, 1.926, 1.947, 1.95, 1.95, 1.95, 1.95, 1.95, 1.95, 1.95, 1.95, 1.95],
    z: [-1.232, -1.185, -1.123, -1.048, -0.964, -0.871, -0.776, -0.69, -0.626, -0.583, -0.55, -0.517, -0.477, -0.435, -0.396, -0.362, -0.334, -0.312, -0.292, -0.269, -0.239, -0.2, -0.155, -0.111, -0.071, -0.036, -0.007, 0.019, 0.044, 0.07, 0.098, 0.126, 0.153, 0.177, 0.197, 0.212, 0.222, 0.229, 0.232],
    holds: { rightHand: [0.62, 1.5, -0.23, 0.07, 0.5], leftHand: [0.62, 1.5, 0.23, 0.07, 0.5], rightFoot: [1.78, 9, -0.08, 0.17], leftFoot: [1.53, 9, 0.1, 0.17] },
  },
];
const [VAULT, CLIMB, HIGH, LADDER] = [0, 1, 2, 3];
/** From this height the high climb's hang fits better than the low one's push, metres. */
const HANG = 1.5;
/** The ladder's turn: when each limb lets go of its rung and has the next, as shares of it, and how far off the middle. */
const TURN: Readonly<Record<Limb, readonly [number, number, number]>> = {
  rightFoot: [0, 0.25, -0.1], rightHand: [0.25, 0.5, -0.17], leftFoot: [0.5, 0.75, 0.1], leftHand: [0.75, 1, 0.17],
};
const TURN_SECONDS = 184 / 60;
/** How far before the rungs the body climbs, and how high over its feet a hand takes its rung: metres on the recorded person. */
const [STAND, GRIP] = [0.47, 1.6];
/** Where the climb takes over at a ladder's top, seconds: both hands on the floor's edge. */
const [EDGE, STOOD] = [0.6, 1.7];
/** How much of the clip is left when the game moves the body again, seconds. */
const TAIL = 0.15;
/** Easing onto the clip's way, its pose and a hold, and out of its pose, seconds. */
const [JOIN, FADE, TAKE, LEAVE] = [0.3, 0.15, 0.12, 0.25];
/** A foot takes this long from in front of the edge, over it and down onto the top, seconds. */
const OVER = 0.2;

interface Person {
  clips: readonly ClipInfo[];
  /** Its legs against the recorded ones. */
  k: number;
  hands: Readonly<Record<"rightHand" | "leftHand", { knuckle: Vector3; palm: Vector3; thick: number }>>;
  ankle: number;
}
const persons = new WeakMap<World, Map<number, Person>>();
const UP: Vector3 = { x: 0, y: 1, z: 0 };
const ZERO: Vector3 = { x: 0, y: 0, z: 0 };
const NONE = 0 as Entity;

function must<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V {
  if (!r.ok) throw new Error(`og.climb: ${r.reason}`);
  return r.value;
}
function maybe<V>(r: { ok: true; value: V } | { ok: false; reason: string }): V | null {
  return r.ok ? r.value : null;
}
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
const ease = (v: number) => { const u = clamp(v, 0, 1); return u * u * (3 - 2 * u); };
const wrap = (angle: number) => angle - 2 * Math.PI * Math.round(angle / (2 * Math.PI));
/** `x` to the left, `y` up and `z` ahead of `from`, facing `heading`. */
function ahead(from: Vector3, heading: number, x: number, y: number, z: number): Vector3 {
  const [s, c] = [math.sin(heading), math.cos(heading)];
  return { x: from.x + x * c + z * s, y: from.y + y, z: from.z - x * s + z * c };
}
/** A row of the body's way at `time`, smooth between its samples. */
function along(row: readonly number[], time: number): number {
  const at = clamp(time * 15, 0, row.length - 1), i = Math.min(Math.floor(at), row.length - 2), u = at - i;
  const [b, c] = [row[i]!, row[i + 1]!], a = row[i - 1] ?? b, d = row[i + 2] ?? c;
  return b + 0.5 * u * (c - a + u * (2 * a - 5 * b + 4 * c - d + u * (3 * (b - c) + d - a)));
}

function person(world: World, body: Entity): Person {
  let known = persons.get(world);
  if (!known) persons.set(world, known = new Map());
  const { asset, skin } = must(world.get(body, og.Skeleton));
  const found = known.get(asset as number);
  if (found) return found;
  const clips = ["vault", "climb", "climbHigh", "ladder"].map(name => {
    const clip = og.anim.libraryClip(world, { id: `${PACK}#${name}`, target: asset });
    if (!clip.ok) throw new Error(`og.climb: ${clip.reason}. An og.Climber needs the everyday animation pack: og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"}]'`);
    return clip.value;
  });
  const { bones } = must(og.anim.humanoid(world, { skeleton: asset, skin }));
  const bone = (name: string) => bones.find(b => b.bone === name);
  const hand = (side: string) => {
    const wrist = bone(`${side}Hand`), middle = bone(`${side}MiddleProximal`);
    const out = side === "left" ? 1 : -1;
    const knuckle = wrist && middle ? vec3.sub(middle.restPosition, wrist.restPosition) : { x: 0.09 * out, y: 0, z: 0 };
    return { knuckle, palm: wrist?.palmNormal ?? { x: 0, y: -1, z: 0 }, thick: vec3.length(knuckle) * 0.28 };
  };
  const value = { clips, k: clips[0]!.placement?.scale ?? 1, hands: { rightHand: hand("right"), leftHand: hand("left") }, ankle: bone("leftFoot")?.restPosition.y ?? 0.08 };
  known.set(asset as number, value);
  return value;
}

/** Where the body is on the clip's way, from the foot of the face: up and ahead. */
function way(c: Climber, m: Move, k: number, time: number): { y: number; z: number } {
  const [y, z] = [along(m.y, time), along(m.z, time)];
  if (m.depth) {
    // Over the wall and down to the ground behind it. A thin one is passed over as a thicker one is.
    const over = y / m.height, past = time > m.seconds * 0.6;
    const deep = Math.max(c.depth, 0.35), end = m.z[m.z.length - 1]!;
    return {
      y: past ? c.drop + (c.height - c.drop) * over : c.height * over,
      z: z <= 0 ? z * k : z <= m.depth ? z / m.depth * deep : deep + (z - m.depth) / (end - m.depth) * Math.max(0.3, c.landing - deep),
    };
  }
  const end = m.z[m.z.length - 1]!;
  // A wall higher than the recorded one, on these legs, is leapt at: the body goes up by the rest before the hands land.
  const leap = ease((time - 0.2) / 0.35), low = Math.min(c.height, k * m.height);
  return {
    y: m.hang ? Math.max(0, k * y + leap * (c.height - k * m.height)) : y / m.height * low + leap * (c.height - low),
    z: z <= 0 ? z * k : z / end * c.landing,
  };
}

/** Whether the move has the body on the ground before or behind its wall, where the controller's foot lock holds its shoes. */
function onGround(c: Climber, p: Person): boolean {
  if (c.move === "ladder") return false;
  const { y } = way(c, MOVES[c.clip]!, p.k, c.time);
  return Math.abs(y) < 0.002 || (c.move === "vault" && Math.abs(y - c.drop) < 0.002);
}

/** A hand flat on an edge or over a rung: where its wrist is and how it is turned, its fingers `out` from `heading` and `pitch` up from level. */
function wrist(p: Person, side: "rightHand" | "leftHand", at: Vector3, heading: number, out: number, pitch: number): { at: Vector3; turn: Quaternion } {
  const { knuckle, palm, thick } = p.hands[side];
  const [s, c] = [math.sin(pitch), math.cos(pitch)];
  const way = heading + (side === "leftHand" ? out : -out);
  const fingers = ahead(ZERO, way, 0, s, c), back = ahead(ZERO, way, 0, c, -s);
  const turn = quat.multiply(og.transform.face(ZERO, fingers, back), quat.invert(og.transform.face(ZERO, knuckle, vec3.scale(palm, -1))));
  return { at: vec3.sub(vec3.add(at, vec3.scale(back, thick)), vec3.applyQuaternion(knuckle, turn)), turn };
}

/** Takes a limb to where it holds, or lets it go. */
function hold(world: World, chain: Entity, goal: { at: Vector3; turn?: Quaternion } | null, dt: number): void {
  const now = maybe(world.get(chain, og.IkChain));
  if (!now || (!goal && now.weight === 0)) return;
  if (!goal) {
    const weight = Math.max(0, now.weight - dt / TAKE);
    must(world.set(chain, og.IkChain, { weight }));
    return;
  }
  const fresh = now.weight === 0;
  const gap = vec3.sub(goal.at, now.target), far = vec3.length(gap), step = 5 * dt;
  must(world.set(chain, og.IkChain, {
    target: fresh || far <= step ? goal.at : vec3.add(now.target, vec3.scale(gap, step / far)),
    weight: Math.min(1, now.weight + dt / TAKE),
    ...(goal.turn && { targetQuaternion: fresh ? goal.turn : quat.slerp(now.targetQuaternion, goal.turn, Math.min(1, dt * 15)), rotationWeight: 1 }),
  }));
}

/** QUERY_FIXED and QUERY_KINEMATIC: nobody climbs what gives way. */
const WALLS = 2 | 4;

interface Found { clip: number; foot: Vector3; heading: number; height: number; depth: number; drop: number; landing: number; away: number }

/** The wall ahead that it can get over or onto, as its colliders are. */
function wall(world: World, e: Entity, c: Climber, k: number, at: Vector3, facing: number, to: Vector3 | null): Found | null {
  const filter = { mask: c.mask, exclude: e, kindFlags: WALLS };
  const ray = (origin: Vector3, direction: Vector3, maxDistance: number) => ({ origin, direction, maxDistance, solid: true, filter });
  const cast = (origin: Vector3, direction: Vector3, most: number): RaycastHit | null => must(og.physics.castRay(world, ray(origin, direction, most)));
  const free = (middle: Vector3, heading: number, size: Vector3) =>
    must(og.physics.overlap(world, { shape: { shape: "box", size }, position: middle, quaternion: og.transform.fromHeading(heading), filter })).length === 0;

  const [low, high] = [c.minHeight * 0.8, c.maxHeight];
  const reach = to ? c.reach + 0.6 : c.reach;
  const met = must(og.physics.castShape(world, {
    shape: { shape: "box", size: { x: 0.24, y: high - low, z: 0.02 } }, position: ahead(at, facing, 0, (low + high) / 2, 0),
    quaternion: og.transform.fromHeading(facing), direction: ahead(ZERO, facing, 0, 0, 1), maxDistance: reach, filter,
  }));
  // Nobody climbs another character.
  if (!met || world.has(met.body, og.CharacterController)) return null;
  const face = cast(ahead(met.point, facing, 0, 0, -0.3), ahead(ZERO, facing, 0, 0, 1), 0.5)?.normal ?? met.normal;
  if (Math.abs(face.y) > 0.5) return null;
  const heading = atan2(-face.x, -face.z);
  if (Math.abs(wrap(heading - facing)) > 0.9) return null;
  const on = ahead(ZERO, heading, 0, 0, 1);
  let away = vec3.dot(vec3.sub(met.point, at), on);
  const down = (z: number, from: number, most: number) => ray(ahead(at, heading, 0, from, z), { x: 0, y: -1, z: 0 }, most);
  const top = must(og.physics.castRay(world, down(away + 0.03, high + 0.1, high + 0.1 - c.minHeight)));
  if (!top || top.distance === 0 || top.normal.y < 0.85) return null;
  const height = top.point.y - at.y;
  // The edge itself may stand out from the face under it.
  away = cast(ahead(at, heading, 0, height - 0.03, 0), on, away + 0.1)?.distance ?? away;
  const foot = ahead(at, heading, 0, 0, away);
  const found = { foot, heading, height, away };
  const ended = to && vec3.dot(vec3.sub(to, foot), on);

  const depths = Math.ceil((c.vaultDepth + 0.2) / 0.1);
  const tops = must(og.physics.castRays(world, Array.from({ length: depths }, (_, i) => down(away + 0.1 * (i + 1), height + 0.3, 0.45))));
  const end = tops.findIndex(hit => !hit || hit.distance === 0 || Math.abs(hit.point.y - at.y - height) > 0.12);
  if (end >= 0 && !(tops[end]?.distance === 0) && height <= c.vaultHeight + 0.01) {
    const beyond = ahead(at, heading, 0, height - 0.03, away + 0.1 * (end + 1));
    const back = cast(beyond, vec3.scale(on, -1), 0.3);
    const depth = Math.max(0.02, 0.1 * (end + 1) - (back?.distance ?? 0.05));
    const landing = Math.max(depth, 0.35) + clamp(ended === null ? 1.18 * k : ended - Math.max(depth, 0.35), 0.5, 1.6);
    const ground = must(og.physics.castRay(world, down(away + Math.max(depth, 0.35) + 0.5, height + 0.1, height + 1.1)));
    const drop = ground && ground.distance > 0 ? ground.point.y - at.y : Infinity;
    if (depth <= c.vaultDepth + 0.01 && drop < Math.min(0.35, height - 0.3)
      && free(ahead(foot, heading, 0, height + 0.5, depth / 2), heading, { x: 0.5, y: 0.8, z: depth + 0.3 })
      && free(ahead(foot, heading, 0, drop + 0.9, (Math.max(depth, 0.35) + landing) / 2 + 0.15), heading, { x: 0.4, y: 1.4, z: landing - Math.max(depth, 0.35) }))
      return { clip: VAULT, ...found, depth, drop, landing };
  }
  const clip = height < HANG ? CLIMB : HIGH;
  const landing = clamp(ended ?? (clip === CLIMB ? 0.38 : 0.3) * k, 0.25, 0.9);
  const stand = must(og.physics.castRay(world, down(away + landing, height + 0.3, 0.45)));
  if (!stand || stand.distance === 0 || Math.abs(stand.point.y - at.y - height) > 0.12) return null;
  if (!free(ahead(foot, heading, 0, height + 1.05, landing), heading, { x: 0.4, y: 1.5, z: 0.3 })) return null;
  return { clip, ...found, depth: 0, drop: 0, landing };
}

/** A ladder's rungs: the lowest, how far apart and how many, and the most turns climbed before the floor's edge is taken. */
function rungs({ height, rungs: n, first }: Ladder, k: number): { first: number; apart: number; count: number; turns: number } {
  const count = n || Math.max(1, Math.floor(height / 0.29)), apart = height / count, lowest = first || apart * 0.6;
  return { first: lowest, apart, count, turns: Math.max(0, Math.floor((height - 0.95 * k - lowest + apart) / apart)) / 2 };
}
const climbed = (r: { first: number; apart: number }, turns: number) => r.first - r.apart + turns * 2 * r.apart;

/** The ladder in reach, at its foot or under its top. */
function nearLadder(world: World, c: Climber, at: Vector3, facing: number, to: Vector3 | null): { ladder: Entity; top: boolean } | null {
  let best: { ladder: Entity; top: boolean } | null = null, least = Infinity;
  for (const ladder of must(og.play.entitiesWith(world, "og.Ladder"))) {
    const [l, t] = [must(world.get(ladder, og.Ladder)), maybe(world.get(ladder, og.Transform))];
    if (!t) continue;
    const out = og.transform.heading(t.quaternion), d = vec3.sub(at, t.position);
    const [s, n] = [math.sin(out), math.cos(out)], x = d.x * n - d.z * s, z = d.x * s + d.z * n;
    if (Math.abs(x) > 0.6) continue;
    // Who still holds up at the top is not taken down again.
    const top = (to !== null || c.along < 0) && Math.abs(d.y - l.height) < 0.4 && z < 0.3 && z > -1.3;
    const foot = (to !== null || c.along >= 0) && Math.abs(d.y) < 0.5 && z > 0 && z < Math.min(c.reach, 1.1) && (to !== null || Math.abs(wrap(out + Math.PI - facing)) < 1);
    const far = Math.abs(x) + Math.abs(z);
    if ((top || foot) && far < least) [best, least] = [{ ladder, top }, far];
  }
  return best;
}

function begin(world: World, e: Entity, c: Climber, g: Climbing, p: Person): boolean {
  const agent = maybe(world.get(e, og.NavAgent));
  const link = agent !== null && agent.status === NAV_ON_LINK && agent.activeLinkKind <= 1;
  if (!c.climb && !link) return false;
  const pose = must(world.get(e, og.Transform)), at = pose.position, to = link ? agent.waypoint : null;
  const facing = to ? atan2(to.x - at.x, to.z - at.z) : og.transform.heading(pose.quaternion);

  let next: Partial<Climber>;
  const near = nearLadder(world, c, at, facing, to);
  if (near) {
    const l = must(world.get(near.ladder, og.Ladder)), t = must(world.get(near.ladder, og.Transform));
    const heading = wrap(og.transform.heading(t.quaternion) + Math.PI), { turns, ...r } = rungs(l, p.k);
    next = near.top
      ? { move: "climb", clip: CLIMB, time: STOOD, rate: -c.speed, rungs: turns, ladder: near.ladder, heading, landing: 0.38 * p.k,
        foot: ahead(t.position, heading, 0, climbed(r, turns), 0), height: l.height - climbed(r, turns), depth: 0 }
      : { move: "ladder", clip: LADDER, time: 0, rate: 1, rungs: 0, ladder: near.ladder, heading, foot: t.position, height: l.height, depth: 0 };
  } else {
    const found = wall(world, e, c, p.k, at, facing, to);
    if (!found) return false;
    const { clip, away } = found, m = MOVES[clip]!;
    const controller = maybe(world.get(e, og.CharacterController));
    const pace = controller ? Math.hypot(controller.velocity.x, controller.velocity.z) : 0;
    // On the move it waits for the spot the recording starts from: made up in a moment, the rest would drag its shoes.
    if (-m.z[0]! * p.k + (link ? 1 : pace > 0.3 ? 0.08 : 0.25) < away) return false;
    let time = 0;
    while (time < m.start && -along(m.z, time + 1 / 60) * p.k > away) time += 1 / 60;
    const rate = clip === VAULT ? clamp(pace / (1.5 * p.k), c.speed, c.speed * 1.5) : c.speed;
    next = { move: clip === VAULT ? "vault" : "climb", time, rate, ladder: NONE, ...found };
  }
  const { away: _, ...fields } = next as Partial<Climber> & { away?: number };
  const started = { ...c, ...fields, since: 0 } as Climber;
  const first = onWay(world, started, p);
  const collider = maybe(world.get(e, og.Collider)), controller = maybe(world.get(e, og.CharacterController));
  // A move begun while the last one still fades out finds the body its own again already.
  must(world.set(e, og.Climber, {
    ...fields, since: 0, release: false, off: vec3.sub(at, first), turned: wrap(og.transform.heading(pose.quaternion) - started.heading),
  }));
  // An agent that does not drive leaves its link at once.
  const held = g.held || (link && !agent.drive);
  must(world.set(e, og.Climbing, {
    taken: true, collides: collider?.mask ?? 0, gravity: controller?.gravityScale ?? 1, footLock: controller?.footLock ?? true, held,
  }));
  if (collider) must(world.set(e, og.Collider, { mask: 0 }));
  if (link && !agent.drive) must(world.set(e, og.NavAgent, { drive: true }));
  return true;
}

/** Where the move has the body now, before what it still is off. */
function onWay(world: World, c: Climber, p: Person): Vector3 {
  if (c.move !== "ladder") {
    const { y, z } = way(c, MOVES[c.clip]!, p.k, c.time);
    return ahead(c.foot, c.heading, 0, y, z);
  }
  const r = rungs(must(world.get(c.ladder, og.Ladder)), p.k);
  return ahead(c.foot, c.heading, 0, Math.max(0, climbed(r, c.rungs)), -STAND * p.k);
}

/** Gives the body back to the game, carried on at `velocity`. An agent's crossing is over, or given up if the move was cut short. */
function giveBack(world: World, e: Entity, g: Climbing, velocity: Vector3, cut: boolean): void {
  if (world.has(e, og.Collider)) must(world.set(e, og.Collider, { mask: g.collides }));
  if (world.has(e, og.CharacterController))
    must(world.set(e, og.CharacterController, { move: velocity, gravityScale: g.gravity, footLock: g.footLock }));
  must(world.set(e, og.Climbing, { taken: false }));
  const agent = maybe(world.get(e, og.NavAgent));
  if (agent && agent.status === NAV_ON_LINK) (cut ? og.nav.cancelLink : og.nav.finishLink)(world, e);
}

function finish(world: World, e: Entity, g: Climbing, velocity: Vector3): void {
  giveBack(world, e, g, velocity, false);
  must(world.set(e, og.Climber, { move: "none", ladder: NONE, release: false }));
}

/** Ends a move half way: the body falls from where it is, clear of the wall it was passing. */
function letGo(world: World, e: Entity, c: Climber, g: Climbing): void {
  const t = must(world.get(e, og.Transform)), d = vec3.sub(t.position, c.foot), on = ahead(ZERO, c.heading, 0, 0, 1);
  const r = (maybe(world.get(e, og.Collider))?.radius ?? 0.3) + 0.02, z = vec3.dot(d, on);
  if (c.move !== "ladder" && d.y < c.height - 0.02 && z > -r) {
    const beyond = c.move === "vault" && z > c.depth / 2, to = beyond ? Math.max(z, c.depth + r) : -r;
    must(world.set(e, og.Transform, { position: vec3.add(t.position, vec3.scale(on, to - z)) }));
  }
  giveBack(world, e, g, ZERO, true);
  must(world.set(e, og.Climber, { move: "none", ladder: NONE, release: false }));
}

/** The og.Climber is gone: the body is the game's again, and what the move still shows fades out. */
function leave(world: World, e: Entity, dt: number): void {
  const g = must(world.get(e, og.Climbing));
  if (g.taken) giveBack(world, e, g, ZERO, true);
  if (g.held && world.has(e, og.NavAgent)) must(world.set(e, og.NavAgent, { drive: false }));
  for (const limb of LIMBS) hold(world, g[limb], null, dt);
  const player = maybe(world.get(g.body, og.AnimationPlayer)), graph = world.has(g.body, og.AnimationGraph);
  const ours = player !== null && player.speed === 0, weight = ours && graph ? Math.max(0, player.weight - dt / LEAVE) : 0;
  if (weight > 0) must(world.set(g.body, og.AnimationPlayer, { weight }));
  else if (ours) must(world.set(g.body, og.AnimationPlayer, { speed: 1, loop: true, weight: graph ? 0 : 1 }));
  if (weight > 0 || LIMBS.some(l => (maybe(world.get(g[l], og.IkChain))?.weight ?? 0) > 0)) {
    must(world.set(e, og.Climbing, { held: false }));
    return;
  }
  for (const limb of LIMBS) if (world.has(g[limb], og.IkChain)) must(world.despawn(g[limb]));
  must(world.remove(e, og.Climbing));
}

function step(world: World, e: Entity, dt: number, tick: number): void {
  let c = must(world.get(e, og.Climber));
  const body = c.body || e;
  if (!world.has(body, og.Skeleton)) return;
  const p = person(world, body);
  let g = maybe(world.get(e, og.Climbing));
  if (!g) {
    const chains = Object.fromEntries(LIMBS.map(limb => {
      const chain = must(world.spawn({ parent: e }));
      must(world.insert(chain, og.IkChain, { skeleton: body, bone: limb, solver: "twoBone", space: "world", weight: 0 }));
      return [limb, chain];
    }));
    must(world.insert(e, og.Climbing, { body, ...chains }));
    if (!world.has(body, og.AnimationPlayer)) must(world.insert(body, og.AnimationPlayer, { weight: world.has(body, og.AnimationGraph) ? 0 : 1, fade: FADE }));
    // What is made now is there from the next tick on.
    return;
  }
  if (c.move === "none" && g.held) {
    // og.nav has ended the crossing: the game steers again.
    if (world.has(e, og.NavAgent)) must(world.set(e, og.NavAgent, { drive: false }));
    must(world.set(e, og.Climbing, { held: false }));
    g = { ...g, held: false };
  }
  const fallen = maybe(world.get(e, og.Reaction))?.state;
  const struck = maybe(world.get(e, og.Health))?.dead === true || tick < (maybe(world.get(e, og.Hurt))?.staggeredUntil ?? 0) || fallen === "down" || fallen === "rise";
  if (c.move === "none" && (struck || !begin(world, e, c, g, p))) {
    if (c.since > 0) fadeOut(world, e, body, c, g, dt);
    return;
  }
  c = must(world.get(e, og.Climber));
  if (struck || c.release || (c.ladder && !world.has(c.ladder, og.Ladder))) return letGo(world, e, c, g);

  // Time, or the height climbed, moves on.
  const since = c.since + dt;
  let { time, rungs: turns, clip, off, turned } = c;
  const before = onWay(world, c, p);
  let changed: Partial<Climber> = {}, over = false;
  const joined = 1 - ease(c.since / JOIN);
  const swap = (to: Partial<Climber>) => {
    // Onto another clip from wherever this one has the body.
    changed = { since: 0, ...to };
    const next = { ...c, ...changed } as Climber;
    off = vec3.sub(vec3.add(before, vec3.scale(off, joined)), onWay(world, next, p));
    turned *= joined;
    c = next;
    ({ time, rungs: turns, clip } = next);
  };
  if (c.move === "ladder") {
    const l = must(world.get(c.ladder, og.Ladder)), t = must(world.get(c.ladder, og.Transform)), r = rungs(l, p.k);
    const agent = maybe(world.get(e, og.NavAgent)), link = agent !== null && agent.status === NAV_ON_LINK;
    const going = link ? Math.sign(agent.waypoint.y - t.position.y - l.height / 2) : c.along;
    const most = c.ladderSpeed * dt / (2 * r.apart);
    if (c.since >= JOIN * 0.5) {
      if (going) turns += going * most;
      else turns += clamp(Math.round(turns * 2) / 2 - turns, -most, most);
    }
    if (turns >= r.turns && going > 0) {
      turns = r.turns;
      const y = climbed(r, turns);
      const to = link ? clamp(vec3.dot(vec3.sub(agent.waypoint, t.position), ahead(ZERO, c.heading, 0, 0, 1)), 0.25, 0.9) : 0.38 * p.k;
      swap({ move: "climb", clip: CLIMB, time: EDGE, rate: c.speed, rungs: turns, foot: ahead(t.position, c.heading, 0, y, 0), height: l.height - y, landing: to });
    } else if (turns <= 0) {
      turns = 0;
      over = going < 0;
    }
    if (c.move === "ladder") time = (turns - Math.floor(turns)) * TURN_SECONDS;
  } else {
    time += dt * c.rate;
    if (c.rate < 0 && time <= EDGE) {
      const t = must(world.get(c.ladder, og.Transform));
      swap({ move: "ladder", clip: LADDER, rate: 1, foot: t.position, height: must(world.get(c.ladder, og.Ladder)).height, time: (c.rungs - Math.floor(c.rungs)) * TURN_SECONDS });
    } else over = c.rate > 0 && time >= MOVES[clip]!.seconds - TAIL;
  }
  const now = { ...c, time, rungs: turns } as Climber;
  const left = 1 - ease((changed.since === 0 ? 0 : since) / JOIN);
  const at = vec3.add(onWay(world, now, p), vec3.scale(off, left));
  must(world.set(e, og.Climber, { ...changed, time, rungs: turns, since: changed.since === 0 ? 0 : since, off, turned }));
  must(world.set(e, og.Transform, { position: at, quaternion: og.transform.fromHeading(now.heading + turned * left) }));
  if (world.has(e, og.CharacterController))
    must(world.set(e, og.CharacterController, { move: ZERO, addVelocity: ZERO, jump: false, gravityScale: 0, footLock: must(world.get(e, og.Climbing)).footLock && onGround(now, p) }));
  const player = must(world.get(body, og.AnimationPlayer));
  must(world.set(body, og.AnimationPlayer, {
    clip: p.clips[clip]!.clip, time, speed: 0, loop: clip === LADDER, fade: player.weight > 0 ? FADE : 0, weight: Math.min(1, player.weight + dt / FADE),
  }));
  reachOut(world, e, now, p, dt);
  if (over) {
    const d = vec3.scale(vec3.sub(onWay(world, now, p), before), dt > 0 ? 1 / dt : 0);
    finish(world, e, must(world.get(e, og.Climbing)), c.move === "vault" ? { x: d.x, y: 0, z: d.z } : ZERO);
  }
}

/** Sends each hand and foot to what the move has it hold. */
function reachOut(world: World, e: Entity, c: Climber, p: Person, dt: number): void {
  const { k, ankle } = p;
  const chains = must(world.get(e, og.Climbing));
  if (c.move === "ladder") {
    const r = rungs(must(world.get(c.ladder, og.Ladder)), k);
    for (const limb of LIMBS) {
      // Not before the body is near it.
      if (c.since < JOIN * 0.4 && must(world.get(chains[limb], og.IkChain)).weight === 0) continue;
      const [lifts, lands, x] = TURN[limb], foot = limb.endsWith("Foot");
      // The turn whose rung it has or is on its way to.
      const turn = Math.floor(c.rungs - lifts), u = ease((c.rungs - lifts - turn) / (lands - lifts));
      const rung = (turn: number): Vector3 => {
        if (foot) {
          const i = 2 * turn + (limb === "leftFoot" ? 2 : 1);
          const on = i < 0 ? 0 : climbed(r, 0) + (i + 1) * r.apart + 0.016;
          return ahead(c.foot, c.heading, x * k, on + ankle, -0.1 * k);
        }
        const i = Math.round((climbed(r, turn + lands) + GRIP * k - r.first) / r.apart);
        return ahead(c.foot, c.heading, x * k, r.first + clamp(i, 0, r.count - 1) * r.apart, 0);
      };
      const at = vec3.lerp(rung(turn - 1), rung(turn), u), out = (foot ? 0.1 : 0.07) * 4 * u * (1 - u);
      const clear = ahead(at, c.heading, 0, foot ? 0.03 * 4 * u * (1 - u) : 0, -out);
      hold(world, chains[limb], limb === "rightHand" || limb === "leftHand" ? wrist(p, limb, clear, c.heading, -0.15, 0.35) : { at: clear }, dt);
    }
    return;
  }
  const m = MOVES[c.clip]!;
  for (const limb of LIMBS) {
    const h = m.holds[limb], chain = h && must(world.get(chains[limb], og.IkChain)), hand = limb.endsWith("Hand");
    // Up to an edge over the recorded one the arms go sooner, before they meet the wall; a foot is over the edge before it comes down.
    const lead = (hand ? TAKE : OVER) * Math.abs(c.rate) + (hand && !m.depth ? clamp(m.hang ? 0.28 : (c.height - 1) * 0.5, 0, 0.28) : 0);
    // A hand the body has gone too far from lets go.
    const torn = h && chain && hand && c.time > (h[0] + h[1]) / 2 && (chain.weight === 0 || chain.error > 0.015);
    if (!h || c.time < h[0] - lead || c.time > h[1] || torn) {
      hold(world, chains[limb], null, dt);
      continue;
    }
    const [, , x, z] = h;
    if (limb === "rightHand" || limb === "leftHand") {
      // On a wall thicker than the recorded one it bears as much farther in as the body goes.
      const in_ = m.depth ? Math.min(z * Math.max(k, c.depth / m.depth), Math.max(c.depth - 0.05, c.depth / 2)) : z * k;
      hold(world, chains[limb], wrist(p, limb, ahead(c.foot, c.heading, x * k, c.height, in_), c.heading, h[4] ?? 0, 0), dt);
    } else {
      const end = m.z[m.z.length - 1]!;
      const in_ = m.depth ? Math.min(z / m.depth * Math.max(c.depth, 0.35), c.depth / 2) : z / end * c.landing;
      const u = ease(((c.time - h[0]) / (OVER * Math.abs(c.rate)) + 1) / 0.9 - 0.1);
      hold(world, chains[limb], { at: ahead(c.foot, c.heading, x * k, c.height + ankle + 0.12 * (1 - u), in_ * u - 0.12 * (1 - u)) }, dt);
    }
  }
}

/** After a move the clip plays out under the walk coming back. */
function fadeOut(world: World, e: Entity, body: Entity, c: Climber, g: Climbing, dt: number): void {
  for (const limb of LIMBS) hold(world, g[limb], null, dt);
  const player = maybe(world.get(body, og.AnimationPlayer));
  const clip = person(world, body).clips[c.clip]!;
  const ours = player !== null && player.clip === clip.clip && player.speed === 0;
  const graph = world.has(body, og.AnimationGraph);
  const weight = ours ? Math.max(0, player.weight - dt / LEAVE) : 0;
  const done = !ours || !graph || weight === 0;
  const time = Math.min(clip.duration, c.time + dt * Math.max(0, c.move === "none" && c.clip !== LADDER ? c.rate : 0));
  if (ours) must(world.set(body, og.AnimationPlayer, done ? { time, speed: 1, loop: true, weight: graph ? 0 : 1 } : { time, weight }));
  must(world.set(e, og.Climber, { time, since: done && LIMBS.every(l => maybe(world.get(g[l], og.IkChain))?.weight === 0) ? 0 : c.since }));
}

/** og.climb: each og.Climber in entity order (unbounded). */
export const climbStep = defineSystem(
  "og.climb",
  {
    reads: [T.Skeleton!, T.Ladder!, T.AnimationGraph!, T.Health!, T.Hurt!, T.Reaction!],
    writes: [T.Climber!, T.Climbing!, T.Transform!, T.Collider!, T.CharacterController!, T.AnimationPlayer!, T.IkChain!, T.NavAgent!, T.Parent!],
  },
  (_q: unknown, time: { tick: number; scaledDt: number }, world: World) => {
    if (!(time.scaledDt > 0)) return;
    for (const e of must(og.play.entitiesWith(world, "og.Climber"))) step(world, e, time.scaledDt, time.tick);
    for (const e of must(og.play.entitiesWith(world, "og.Climbing"))) if (!world.has(e, og.Climber)) leave(world, e, time.scaledDt);
  },
);

export const climb: readonly SystemToken[] = Object.freeze([climbStep]);
