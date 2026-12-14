import type { og } from "@origingame/engine";
import { math, quat } from "./math.ts";

export const gaitSpeed: typeof og.anim.gaitSpeed = (previous, velocity, dt, acceleration, scale) => {
  if (!(scale > 0)) throw new RangeError("gaitSpeed requires a positive character scale");
  const target = Math.hypot(velocity.x, velocity.z) / scale;
  const step = Math.max(0, dt) * Math.max(0, acceleration) / scale;
  return Math.max(previous - step, Math.min(previous + step, target));
};

export const turn: typeof og.anim.turn = (current, heading, dt, response) =>
  quat.slerp(current, quat.fromEuler({ x: 0, y: heading, z: 0 }), 1 - math.exp(-Math.max(0, response) * Math.max(0, dt)));
