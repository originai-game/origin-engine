import { og } from "./index.ts";
import { math, quat, vec3 } from "./math.ts";
import { refused, type Result } from "./runtime/result.ts";

export const playGroup: typeof og.anim.playGroup = (world, { actors, position, heading, loop = false }) => {
  if (!actors.length || new Set(actors.map(a => a.actor)).size !== actors.length)
    return refused("og.anim.playGroup needs distinct actors, lead first");
  if (![heading, position.x, position.y, position.z].every(Number.isFinite))
    return refused("og.anim.playGroup needs a finite heading and position");

  // Resolve every part before moving anyone. The lead sets one distance
  // scale for the recording, even when the partners have different legs.
  const parts = [];
  let yaw = heading, scale = 1;
  for (const { actor, id } of actors) {
    const rig = world.get(actor, og.Skeleton);
    if (!rig.ok) return rig;
    const transform = world.get(actor, og.Transform);
    if (!transform.ok) return transform;
    const { asset, skin } = rig.value;
    const body = og.anim.humanoid(world, { skeleton: asset, skin });
    if (!body.ok) return body;
    const hips = body.value.bones.find(b => b.bone === "hips");
    if (hips?.joint == null) return refused(`og.anim.playGroup: no hip joint for '${id}'`);
    const clip = og.anim.libraryClip(world, { id, target: asset });
    if (!clip.ok) return clip;
    const p = clip.value.placement;
    if (!p) return refused(`og.anim.playGroup: '${id}' has no recorded placement`);
    const size = transform.value.scale;
    if (!parts.length) {
      yaw += p.startYaw;
      scale = p.scale * size.x;
    }
    const quaternion = og.transform.fromHeading(yaw + (parts.length ? p.relativeYaw : 0));
    const offset = vec3.applyQuaternion(p.offset, og.transform.fromHeading(yaw));
    const { x, z } = hips.restPosition;
    const rest = vec3.applyQuaternion({ x: x * size.x, y: 0, z: z * size.z }, quaternion);
    const at = {
      x: position.x + offset.x * scale / p.scale - rest.x,
      y: position.y,
      z: position.z + offset.z * scale / p.scale - rest.z,
    };
    parts.push({ actor, at, quaternion, rootJoint: hips.joint, clip: clip.value });
  }
  for (const { actor, at, quaternion, rootJoint, clip } of parts) {
    const moved = world.set(actor, og.Transform, { position: at, quaternion });
    if (!moved.ok) return moved;
    const root = world.set(actor, og.Skeleton, { rootJoint, rootMotion: "planar" });
    if (!root.ok) return root;
    const played = world.insert(actor, og.AnimationPlayer, { clip: clip.clip, loop, fade: 0 });
    if (!played.ok) return played;
  }
  return { ok: true, value: parts.map(p => p.clip) };
};

/** The base layer's states, in the order the graph numbers them. */
const STATES = ["still", "start", "move", "stopLeft", "stopRight", "turnLeft", "turnRight"] as const;
const [STILL, START, MOVE, STOP_LEFT, STOP_RIGHT] = [0, 1, 2, 3, 4];
/** How long the recorded turn still moves the body while it fades into the walk, seconds. */
const TURN_OUT = 0.14;
/** The fastest walk a turn leads into and a stop takes over from, m/s. */
const WALK = 1.5;
/** How far ahead of the hips a landed shoe still stops the body, metres. */
const REACH = 0.12;

export const stride: typeof og.anim.stride = (clips, { walk = 1.4, run = 3.6 } = {}) => {
  const speed = (name: keyof typeof clips) => {
    const v = clips[name].placement?.velocity;
    return v ? Math.hypot(v.x, v.z) : 0;
  };
  const [starting, walking, running] = [speed("start"), speed("walk"), speed("run")];
  if (!(starting > 0 && walking > 0 && running > 0))
    throw new RangeError("og.anim.stride needs a start, a walk and a run with a placement speed");
  if (!(walk > 0 && run > walk && Number.isFinite(run)))
    throw new RangeError("og.anim.stride needs a positive walk pace and a faster run pace");
  const is = (param: string, op: "gt" | "le" | "lt", value = 0) => ({ param, op, value });
  const play = (name: keyof typeof clips, rest: { looping?: boolean; speed?: number; mirror?: boolean } = {}) =>
    ({ kind: "clip", clip: clips[name].name, ...rest }) as const;
  return {
    clips: [clips.still, clips.start, clips.walk, clips.run, clips.stop, clips.turnLeft, clips.turnRight],
    params: ["speed", "stop", "turn", "ahead", "go"],
    motions: {
      still: play("still"),
      start: play("start", { looping: false }),
      walk: play("walk", { speed: walk / walking }),
      run: play("run", { speed: run / running }),
      stopLeft: play("stop", { looping: false, speed: 1.5, mirror: true }),
      stopRight: play("stop", { looping: false, speed: 1.5 }),
      turnLeft: play("turnLeft", { looping: false, speed: 1.3 }),
      turnRight: play("turnRight", { looping: false, speed: 1.3 }),
      travel: { kind: "blend1d", param: "speed", children: [
        { motion: "still", threshold: 0 }, { motion: "walk", threshold: walk }, { motion: "run", threshold: run },
      ] },
      // One child, so the step plays as far as the body has really moved.
      launch: { kind: "blend1d", param: "speed", children: [{ motion: "start", threshold: starting }] },
    },
    layers: [{ name: "base", entry: "still", states: STATES.map(name =>
      name === "start" ? { name, motion: "launch", gait: true }
        : name === "move" ? { name, motion: "travel", gait: true, sync: "stride" }
          : { name, motion: name }), transitions: [
      { from: "still", to: "turnLeft", conditions: [is("turn", "gt")], fade: 0.15 },
      { from: "still", to: "turnRight", conditions: [is("turn", "lt")], fade: 0.15 },
      { from: "still", to: "start", conditions: [is("speed", "gt")], fade: 0.12 },
      { from: "start", to: "move", exit: 1, fade: 0.1 },
      ...["turnLeft", "turnRight"].map(from => ({ from, to: "move", exit: 1, fade: 0.12 })),
      ...["start", "move"].flatMap(from => [
        { from, to: "stopLeft", conditions: [is("stop", "gt")], fade: 0.16, matchFeet: true },
        { from, to: "stopRight", conditions: [is("stop", "lt")], fade: 0.16, matchFeet: true },
        // Driven by speed alone, it still comes to stand.
        { from, to: "still", conditions: [is("speed", "le")], fade: 0.18 },
      ]),
      ...["stopLeft", "stopRight"].flatMap(from => [
        // Still under way, it walks on from the step it is in; from standing it sets off again.
        { from, to: "move", conditions: [is("go", "gt"), is("speed", "gt", walk * 0.35)], fade: 0.15, matchFeet: true },
        { from, to: "start", conditions: [is("go", "gt")], fade: 0.15 },
        { from, to: "still", exit: 1, conditions: [is("speed", "le")], fade: 0.3 },
      ]),
    ] }],
  };
};

type Joints = { joint: number; hips: number; left: number; right: number };
const joints = new WeakMap<object, Map<number, Joints>>();

/** The hips' place in the skin and the feet's nodes, looked up once for a skeleton. */
function person(world: Parameters<typeof og.anim.travel>[0], { asset, skin }: { asset: number; skin: number }): Result<Joints> {
  let known = joints.get(world);
  if (!known) joints.set(world, known = new Map());
  const found = known.get(asset);
  if (found) return { ok: true, value: found };
  const body = og.anim.humanoid(world, { skeleton: asset as never, skin });
  if (!body.ok) return body;
  const bone = (name: string) => body.value.bones.find(b => b.bone === name);
  const [joint, hips, left, right] = [bone("hips")?.joint, bone("hips")?.nodeIndex, bone("leftFoot")?.nodeIndex, bone("rightFoot")?.nodeIndex];
  if (joint == null || hips == null || left == null || right == null)
    return refused("og.anim.travel needs a person: a skeleton with hips and two feet");
  const value = { joint, hips, left, right };
  known.set(asset, value);
  return { ok: true, value };
}

export const travel: typeof og.anim.travel = (world, actor, { heading, velocity, dt, acceleration = 8, scale = 1 }) => {
  if (![heading, velocity.x, velocity.z, dt, acceleration, scale].every(Number.isFinite) || !(scale > 0))
    return refused("og.anim.travel needs finite numbers and a positive scale");
  const graph = world.get(actor, og.AnimationGraph);
  if (!graph.ok) return graph;
  const skeleton = world.get(actor, og.Skeleton);
  if (!skeleton.ok) return skeleton;
  const body = person(world, skeleton.value);
  if (!body.ok) return body;
  const { state, stateTime, params } = graph.value;
  let [speed = 0, , turn = 0] = params;
  const before = params[3] ?? 0;
  const wanted = Math.hypot(velocity.x, velocity.z) / scale;
  const aside = wanted > 0 ? wrap(math.atan2(velocity.x, velocity.z) - heading) : 0;
  const move = (heading: number, speed: number) =>
    ({ ok: true, value: { heading, velocity: { x: speed * math.sin(heading), y: 0, z: speed * math.cos(heading) } } }) as const;
  const set = (values: Record<string, number>) => og.anim.setParams(world, actor, { stop: 0, turn: 0, ahead: 0, go: Number(wanted > 0), ...values });

  const step = (brake: number) => Math.max(0, dt) * Math.max(0, brake);
  const toward = (goal: number, step: number) => Math.max(speed - step, Math.min(speed + step, goal));

  if (turn !== 0) {
    const { rootDelta, rootYawDelta } = skeleton.value;
    const gone = dt > 0 ? Math.hypot(rootDelta.x, rootDelta.z) / dt : 0;
    if (state !== MOVE || stateTime < TURN_OUT) {
      const done = set({ turn, speed: toward(Math.min(wanted || speed, WALK), step(acceleration / scale)) });
      if (!done.ok) return done;
      return { ok: true, value: {
        heading: heading + rootYawDelta,
        velocity: dt > 0 ? { x: rootDelta.x / dt, y: 0, z: rootDelta.z / dt } : { x: 0, y: 0, z: 0 },
      } };
    }
    const held = world.set(actor, og.Skeleton, { rootMotion: "off" });
    if (!held.ok) return held;
    speed = gone / scale;
  } else if (state === STILL && wanted > 0 && speed === 0 && Math.abs(aside) > Math.PI / 4) {
    turn = Math.sign(aside);
    const led = world.set(actor, og.Skeleton, { rootMotion: "planar", rootMotionMode: "report", rootJoint: body.value.joint });
    if (!led.ok) return led;
    const done = set({ turn, speed: 0 });
    return done.ok ? move(heading, 0) : done;
  }

  // Within a walk's speed of standing, the recorded stop takes over.
  const stopping = wanted === 0 && speed > 0 && speed <= WALK;
  let brake = acceleration / scale, ahead = 0, stop = 0;
  if (stopping) {
    const feet = [];
    for (const node of [body.value.hips, body.value.left, body.value.right]) {
      const at = og.anim.getNodeMatrix(world, actor, node);
      if (!at.ok) return at;
      feet.push(at.value.elements[14]!);
    }
    const [hips, left, right] = feet as [number, number, number];
    let rest: number;
    if (state === START || state === MOVE) {
      ahead = left - right || 1e-6;
      // The step under way is finished first; then the shoe it landed ahead stops the body.
      // Once the body is over that shoe the other is already swinging past it: the next one stops it.
      const reach = Math.max(left, right) - hips;
      const landed = before !== 0 && reach > REACH && Math.abs(ahead) > 0.1 && Math.abs(ahead) <= Math.abs(before) + 0.3 * dt;
      if (landed) stop = Math.sign(ahead);
      rest = landed ? reach : 0.45;
    } else rest = (state === STOP_LEFT ? left : state === STOP_RIGHT ? right : Math.max(left, right)) - hips;
    // The body comes to rest over that foot.
    brake = Math.min(brake, Math.max(2, speed * speed / 2 / Math.max(rest, 0.02)));
  }
  speed = toward(wanted, step(brake));
  const yaw = heading + Math.max(-2.4 * dt, Math.min(2.4 * dt, aside));
  const done = set({ speed, stop, ahead });
  return done.ok ? move(yaw, speed * scale) : done;
};

const wrap = (angle: number) => angle - 2 * Math.PI * Math.round(angle / (2 * Math.PI));

export const gaitSpeed: typeof og.anim.gaitSpeed = (previous, velocity, dt, acceleration = 8, scale = 1) => {
  if (!(scale > 0)) throw new RangeError("gaitSpeed requires a positive character scale");
  const target = Math.hypot(velocity.x, velocity.z) / scale;
  const step = Math.max(0, dt) * Math.max(0, acceleration) / scale;
  return Math.max(previous - step, Math.min(previous + step, target));
};

export const turn: typeof og.anim.turn = (current, heading, dt, response) =>
  quat.slerp(current, quat.fromEuler({ x: 0, y: heading, z: 0 }), 1 - math.exp(-Math.max(0, response) * Math.max(0, dt)));
