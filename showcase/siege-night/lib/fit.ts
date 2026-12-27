// Where each piece sits on each body, in its bone's frame: measured off the
// models (the breadth and crown of the skull, the palm, the forearm), so a
// piece fits every body it is listed for. The bodies' own arms and heads
// differ, so each has its own.
export interface Fit { bone: string; position: { x: number; y: number; z: number }; quaternion: { x: number; y: number; z: number; w: number }; scale: number }
export const FIT = {
  "raider": {
    "arm-axe": { bone: "RightHand", position: { x: 0, y: 0.102, z: 0 }, quaternion: { x: -0.6065, y: -0.6065, z: 0.3635, w: 0.3635 }, scale: 1.074 },
    "arm-cleaver": { bone: "RightHand", position: { x: 0, y: 0.102, z: 0 }, quaternion: { x: -0.6065, y: -0.6065, z: 0.3635, w: 0.3635 }, scale: 1.074 },
    "arm-mace": { bone: "RightHand", position: { x: 0, y: 0.102, z: 0 }, quaternion: { x: -0.6065, y: -0.6065, z: 0.3635, w: 0.3635 }, scale: 1.074 },
    "shield-round": { bone: "LeftForeArm", position: { x: 0.0692, y: 0.167, z: -0.0722 }, quaternion: { x: 0.9278, y: 0, z: 0.3731, w: 0.0002 }, scale: 1.000 },
  },
  "horde-lean": {
    "arm-axe": { bone: "RightHand", position: { x: 0, y: 0.094, z: 0 }, quaternion: { x: -0.6416, y: -0.6416, z: 0.2972, w: 0.2972 }, scale: 0.990 },
    "arm-cleaver": { bone: "RightHand", position: { x: 0, y: 0.094, z: 0 }, quaternion: { x: -0.6416, y: -0.6416, z: 0.2972, w: 0.2972 }, scale: 0.990 },
    "arm-spear": { bone: "RightHand", position: { x: 0, y: 0.094, z: 0 }, quaternion: { x: -0.6416, y: -0.6416, z: 0.2972, w: 0.2972 }, scale: 1.000 },
    "helm-spiked": { bone: "Head", position: { x: 0.0263, y: 0.2319, z: -0.0157 }, quaternion: { x: -0.0143, y: 0.79, z: -0.0452, w: 0.6113 }, scale: 0.920 },
    "helm-hood": { bone: "Head", position: { x: 0.0066, y: 0.0505, z: 0.0041 }, quaternion: { x: -0.0143, y: 0.79, z: -0.0452, w: 0.6113 }, scale: 0.983 },
    "shield-round": { bone: "LeftForeArm", position: { x: 0.0824, y: 0.1753, z: -0.0554 }, quaternion: { x: -0.8817, y: -0.002, z: -0.4717, w: 0.0013 }, scale: 1.000 },
  },
  "horde-stocky": {
    "arm-axe": { bone: "RightHand", position: { x: 0, y: 0.096, z: 0 }, quaternion: { x: -0.5792, y: -0.5792, z: 0.4057, w: 0.4057 }, scale: 1.011 },
    "arm-mace": { bone: "RightHand", position: { x: 0, y: 0.096, z: 0 }, quaternion: { x: -0.5792, y: -0.5792, z: 0.4057, w: 0.4057 }, scale: 1.011 },
    "helm-spiked": { bone: "Head", position: { x: -0.066, y: 0.2512, z: 0.0685 }, quaternion: { x: 0.0264, y: -0.333, z: 0.0561, w: 0.9409 }, scale: 0.970 },
    "helm-skull": { bone: "Head", position: { x: -0.0498, y: 0.1125, z: 0.068 }, quaternion: { x: 0.0264, y: -0.333, z: 0.0561, w: 0.9409 }, scale: 1.024 },
    "shield-round": { bone: "LeftForeArm", position: { x: 0.0784, y: 0.1729, z: -0.063 }, quaternion: { x: 0.9044, y: -0.004, z: 0.4267, w: 0.0002 }, scale: 1.000 },
  },
  "horde-tall": {
    "arm-spear": { bone: "RightHand", position: { x: 0, y: 0.105, z: 0 }, quaternion: { x: -0.6079, y: -0.6079, z: 0.3612, w: 0.3612 }, scale: 1.000 },
    "arm-cleaver": { bone: "RightHand", position: { x: 0, y: 0.105, z: 0 }, quaternion: { x: -0.6079, y: -0.6079, z: 0.3612, w: 0.3612 }, scale: 1.105 },
    "helm-skull": { bone: "Head", position: { x: -0.0071, y: 0.1391, z: -0.0381 }, quaternion: { x: 0.0012, y: 0.9893, z: -0.1382, w: 0.0464 }, scale: 1.048 },
    "helm-hood": { bone: "Head", position: { x: -0.0095, y: 0.0914, z: -0.0069 }, quaternion: { x: 0.0012, y: 0.9893, z: -0.1382, w: 0.0464 }, scale: 1.059 },
  },
  "brute": {
    "arm-axe": { bone: "RightHand", position: { x: 0, y: 0.1025, z: 0 }, quaternion: { x: -0.6122, y: -0.6122, z: 0.3539, w: 0.3539 }, scale: 1.079 },
    "arm-cleaver": { bone: "RightHand", position: { x: 0, y: 0.1025, z: 0 }, quaternion: { x: -0.6122, y: -0.6122, z: 0.3539, w: 0.3539 }, scale: 1.079 },
    "arm-mace": { bone: "RightHand", position: { x: 0, y: 0.1025, z: 0 }, quaternion: { x: -0.6122, y: -0.6122, z: 0.3539, w: 0.3539 }, scale: 1.079 },
    "shield-round": { bone: "LeftForeArm", position: { x: 0.0716, y: 0.1789, z: -0.0698 }, quaternion: { x: 0.9213, y: 0.0003, z: 0.3888, w: 0 }, scale: 1.000 },
  },
  "city-young": {
    "helm-sallet": { bone: "Head", position: { x: -0.0051, y: 0.1046, z: -0.0085 }, quaternion: { x: 0.0009, y: 0.9913, z: -0.0595, w: 0.1171 }, scale: 1.089 },
    "helm-kettle": { bone: "Head", position: { x: -0.0021, y: 0.1904, z: -0.0257 }, quaternion: { x: 0.0009, y: 0.9913, z: -0.0595, w: 0.1171 }, scale: 1.012 },
  },
  "city-old": {
    "helm-sallet": { bone: "Head", position: { x: 0.0141, y: 0.1141, z: 0.0191 }, quaternion: { x: 0.0568, y: 0.3627, z: -0.0319, w: 0.9296 }, scale: 1.260 },
    "helm-kettle": { bone: "Head", position: { x: 0.0299, y: 0.2132, z: 0.0335 }, quaternion: { x: 0.0568, y: 0.3627, z: -0.0319, w: 0.9296 }, scale: 1.172 },
  },
} as const satisfies Record<string, Record<string, Fit>>;
