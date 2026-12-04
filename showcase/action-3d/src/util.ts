import { og, math, type Quaternion, type Result, type Vector3 } from "@origingame/engine";

export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** A turn about +Y: 0 faces +Z. */
export function yaw(angle: number): Quaternion {
  return og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, angle);
}

/** The heading of a flat direction: 0 is +Z, half pi is +X. */
export function heading(x: number, z: number): number {
  return math.atan2(x, z);
}

/** The shortest turn from heading a to heading b. */
export function turn(a: number, b: number): number {
  let d = (b - a) % (2 * Math.PI);
  if (d > Math.PI) d -= 2 * Math.PI;
  if (d < -Math.PI) d += 2 * Math.PI;
  return d;
}

export function flat(a: Vector3, b: Vector3): number {
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  return Math.sqrt(dx * dx + dz * dz);
}
