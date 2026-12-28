import type { Vector3 } from "@origingame/engine";

/** The places the `shot:<name>` command stands the camera at: `eye` metres above the ground at x and z, looking at `at`. */
export const VIEWS: Record<string, { x: number; z: number; eye: number; at: Vector3; fov?: number }> = {
  lane: { x: 16.6, z: 86, eye: 1.75, at: { x: 7, y: 18.6, z: 10 }, fov: 48 },
  fields: { x: -74, z: 58, eye: 3.2, at: { x: 14, y: 20, z: -2 }, fov: 44 },
  terraces: { x: -40, z: -20, eye: 1.7, at: { x: 30, y: 21.5, z: 10 }, fov: 55 },
  bridge: { x: 5.5, z: 26, eye: 2.1, at: { x: 0, y: 18.6, z: -6 }, fov: 54 },
  high: { x: 0, z: 230, eye: 70, at: { x: 0, y: 25, z: 0 }, fov: 46 },
  man: { x: 14.2, z: 44.5, eye: 1.5, at: { x: 13.7, y: 18.3, z: 54 }, fov: 40 },
  face: { x: 14.2, z: 44.5, eye: 1.5, at: { x: 14.25, y: 17.35, z: 54 }, fov: 15 },
  yard: { x: 12.4, z: 38.5, eye: 1.7, at: { x: 21, y: 19.3, z: 42 }, fov: 62 },
  top: { x: 1, z: 40, eye: 210, at: { x: 0, y: 20, z: -10 }, fov: 50 },
};
