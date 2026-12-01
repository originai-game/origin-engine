// Shared board geometry for 3D/2.5D (XZ ground plane) and 2D (XY plane, y2d = -z3d).

export interface PadDef {
  readonly id: string;
  readonly index: number;
  readonly x: number;
  readonly z: number;
}

/** Six tactical build pads flanking the S-curve cobblestone lane. */
export const BUILD_PADS: readonly PadDef[] = [
  { id: "pad-0", index: 0, x: -6.8, z: -0.6 },
  { id: "pad-1", index: 1, x: 0.0, z: -1.8 },
  { id: "pad-2", index: 2, x: 0.0, z: 0.9 },
  { id: "pad-3", index: 3, x: -6.8, z: 2.3 },
  { id: "pad-4", index: 4, x: 6.8, z: 1.9 },
  { id: "pad-5", index: 5, x: 6.8, z: -0.6 },
];

export const WEST_GATE = { x: -10.2, z: -3.5 } as const;
export const CITADEL_KEEP = { x: 10.3, z: -3.5 } as const;

/** Chamfered S-curve lane waypoints in 3D XZ coordinates (y = 0 ground). */
export const LANE_POINTS_XZ: readonly (readonly [number, number])[] = [
  [-10.0, -3.5],
  [-4.3, -3.5],
  [-3.5, -2.7],
  [-3.5, 2.7],
  [-2.7, 3.5],
  [2.7, 3.5],
  [3.5, 2.7],
  [3.5, -2.7],
  [4.3, -3.5],
  [9.8, -3.5],
];

export function lanePoints3D(y = 0): [number, number, number][] {
  return LANE_POINTS_XZ.map(([x, z]) => [x, y, z]);
}

export function lanePoints2D(z = 0.08): [number, number, number][] {
  return LANE_POINTS_XZ.map(([x, lz]) => [x, -lz, z]);
}

export function padPos(pad: PadDef, is2d: boolean, y3d = 0): { x: number; y: number; z: number } {
  return is2d
    ? { x: pad.x, y: -pad.z, z: 0 }
    : { x: pad.x, y: y3d, z: pad.z };
}
