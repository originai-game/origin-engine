import { og } from "./index.ts";
import { math, quat, vec3 } from "./math.ts";
import { refused } from "./runtime/result.ts";

export const playGroup: typeof og.anim.playGroup = (world, { actors, position, heading, footIk, loop = false }) => {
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
    const clip = og.anim.libraryClip(world, { id, target: asset, footIk });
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

export const stride: typeof og.anim.stride = (idle, first, walk, run) => {
  const speed = (clip: typeof walk) => {
    const v = clip.placement?.velocity;
    return v ? Math.hypot(v.x, v.z) : 0;
  };
  const starting = speed(first), walking = speed(walk), running = speed(run);
  if (!(starting > 0 && walking > 0 && running > walking && Number.isFinite(starting + running)))
    throw new RangeError("stride needs a first step with a placement speed, and increasing walk and run placement speeds");
  const moving = [{ param: "speed", op: "gt", value: 0 }] as const;
  const stopped = [{ param: "speed", op: "le", value: 0 }] as const;
  return {
    clips: [idle, first, walk, run], params: ["speed"],
    motions: {
      idle: { kind: "clip", clip: idle.name },
      first: { kind: "clip", clip: first.name, looping: false },
      walk: { kind: "clip", clip: walk.name },
      run: { kind: "clip", clip: run.name },
      travel: { kind: "blend1d", param: "speed", children: [
        { motion: "idle", threshold: 0 }, { motion: "walk", threshold: walking }, { motion: "run", threshold: running },
      ] },
      // One child, so the step plays as far as the body has really moved.
      launch: { kind: "blend1d", param: "speed", children: [{ motion: "first", threshold: starting }] },
    },
    layers: [{ name: "base", entry: "idle", states: [
      { name: "idle", motion: "idle" }, { name: "first", motion: "launch", gait: true },
      { name: "move", motion: "travel", gait: true, sync: "stride" },
    ], transitions: [
      { from: "idle", to: "first", conditions: moving, fade: 0.1 },
      // Taken while a stride still fades out: it goes on instead of starting over.
      { from: "idle", to: "move", conditions: moving, fade: 0.18 },
      { from: "first", to: "idle", conditions: stopped, fade: 0.18 },
      { from: "first", to: "move", exit: 1, fade: 0.08 },
      { from: "move", to: "idle", conditions: stopped, fade: 0.18 },
    ] }],
  };
};

export const gaitSpeed: typeof og.anim.gaitSpeed = (previous, velocity, dt, acceleration = 8, scale = 1) => {
  if (!(scale > 0)) throw new RangeError("gaitSpeed requires a positive character scale");
  const target = Math.hypot(velocity.x, velocity.z) / scale;
  const step = Math.max(0, dt) * Math.max(0, acceleration) / scale;
  return Math.max(previous - step, Math.min(previous + step, target));
};

export const turn: typeof og.anim.turn = (current, heading, dt, response) =>
  quat.slerp(current, quat.fromEuler({ x: 0, y: heading, z: 0 }), 1 - math.exp(-Math.max(0, response) * Math.max(0, dt)));
