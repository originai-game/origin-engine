export const circuit = [[0, 0, -40], [0, 0, -12], [-14, 0, 12], [-44, 0, 24], [-62, 0, 2], [-56, 0, -34], [-32, 0, -58], [-9, 0, -60]] as const;

export const START = { x: circuit[0][0], z: circuit[0][2] };
export const ASPHALT = 2;
export const ROAD = { z0: -46, z1: -6 };
export const TURNTABLE = { x: 50, z: 52 };
export const FORD = { metres: 176, depth: 1.05, freeboard: 0.32 };
