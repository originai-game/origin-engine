// Where each piece sits on each body, in its bone's frame: measured off the
// models (the breadth and crown of the skull, the palm, the forearm), so a
// piece fits every body it is listed for. The bodies' own arms and heads
// differ, so each has its own.
export interface Fit { bone: string; position: { x: number; y: number; z: number }; quaternion: { x: number; y: number; z: number; w: number }; scale: number }
export const FIT = {
  "raider": {
    "arm-axe": { bone: "rightHand", position: { x: -0.055, y: -0.077, z: 0.0382 }, quaternion: { x: 0.1979, y: -0.6788, z: -0.5555, w: 0.4375 }, scale: 1.074 },
    "arm-cleaver": { bone: "rightHand", position: { x: -0.055, y: -0.077, z: 0.0382 }, quaternion: { x: 0.1979, y: -0.6788, z: -0.5555, w: 0.4375 }, scale: 1.074 },
    "arm-mace": { bone: "rightHand", position: { x: -0.055, y: -0.077, z: 0.0382 }, quaternion: { x: 0.1979, y: -0.6788, z: -0.5555, w: 0.4375 }, scale: 1.074 },
    "shield-round": { bone: "leftLowerArm", position: { x: 0.1614, y: -0.0841, z: 0.069 }, quaternion: { x: -0.3087, y: 0.6185, z: 0.0475, w: 0.721 }, scale: 1.000 },
  },
  "horde-lean": {
    "arm-axe": { bone: "rightHand", position: { x: -0.0464, y: -0.0696, z: 0.0428 }, quaternion: { x: 0.1782, y: -0.6843, z: -0.5278, w: 0.4705 }, scale: 0.990 },
    "arm-cleaver": { bone: "rightHand", position: { x: -0.0464, y: -0.0696, z: 0.0428 }, quaternion: { x: 0.1782, y: -0.6843, z: -0.5278, w: 0.4705 }, scale: 0.990 },
    "arm-spear": { bone: "rightHand", position: { x: -0.0464, y: -0.0696, z: 0.0428 }, quaternion: { x: 0.1782, y: -0.6843, z: -0.5278, w: 0.4705 }, scale: 1.000 },
    "helm-spiked": { bone: "head", position: { x: -0.0096, y: 0.2331, z: 0.0168 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 0.920 },
    "helm-hood": { bone: "head", position: { x: -0.0096, y: 0.0501, z: 0.0026 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 0.983 },
    "shield-round": { bone: "leftLowerArm", position: { x: 0.185, y: -0.0567, z: 0.0563 }, quaternion: { x: -0.3408, y: 0.5942, z: 0.1655, w: 0.7095 }, scale: 1.000 },
  },
  "horde-stocky": {
    "arm-axe": { bone: "rightHand", position: { x: -0.0586, y: -0.0697, z: 0.0304 }, quaternion: { x: 0.1918, y: -0.6806, z: -0.5848, w: 0.3974 }, scale: 1.011 },
    "arm-mace": { bone: "rightHand", position: { x: -0.0586, y: -0.0697, z: 0.0304 }, quaternion: { x: 0.1918, y: -0.6806, z: -0.5848, w: 0.3974 }, scale: 1.011 },
    "helm-spiked": { bone: "head", position: { x: 0.0143, y: 0.2582, z: 0.0725 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 0.970 },
    "helm-skull": { bone: "head", position: { x: 0.0143, y: 0.1186, z: 0.0741 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.024 },
    "shield-round": { bone: "leftLowerArm", position: { x: 0.1645, y: -0.0906, z: 0.069 }, quaternion: { x: -0.2994, y: 0.6168, z: 0.0574, w: 0.7256 }, scale: 1.000 },
  },
  "horde-tall": {
    "arm-spear": { bone: "rightHand", position: { x: -0.0675, y: -0.066, z: 0.0459 }, quaternion: { x: 0.113, y: -0.698, z: -0.5782, w: 0.407 }, scale: 1.000 },
    "arm-cleaver": { bone: "rightHand", position: { x: -0.0675, y: -0.066, z: 0.0459 }, quaternion: { x: 0.113, y: -0.698, z: -0.5782, w: 0.407 }, scale: 1.105 },
    "helm-skull": { bone: "head", position: { x: 0.0091, y: 0.1441, z: -0.0022 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.048 },
    "helm-hood": { bone: "head", position: { x: 0.0091, y: 0.0896, z: -0.0193 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.059 },
  },
  "brute": {
    "arm-axe": { bone: "rightHand", position: { x: -0.0605, y: -0.0712, z: 0.042 }, quaternion: { x: 0.1556, y: -0.6897, z: -0.5653, w: 0.4248 }, scale: 1.079 },
    "arm-cleaver": { bone: "rightHand", position: { x: -0.0605, y: -0.0712, z: 0.042 }, quaternion: { x: 0.1556, y: -0.6897, z: -0.5653, w: 0.4248 }, scale: 1.079 },
    "arm-mace": { bone: "rightHand", position: { x: -0.0605, y: -0.0712, z: 0.042 }, quaternion: { x: 0.1556, y: -0.6897, z: -0.5653, w: 0.4248 }, scale: 1.079 },
    "shield-round": { bone: "leftLowerArm", position: { x: 0.1731, y: -0.0796, z: 0.0756 }, quaternion: { x: -0.3491, y: 0.6203, z: 0.0478, w: 0.7008 }, scale: 1.000 },
  },
  "city-young": {
    "helm-sallet": { bone: "head", position: { x: 0.0057, y: 0.1048, z: -0.0053 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.089 },
    "helm-kettle": { bone: "head", position: { x: 0.0057, y: 0.192, z: 0.0018 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.012 },
  },
  "city-old": {
    "helm-sallet": { bone: "head", position: { x: -0.0047, y: 0.1161, z: 0.0087 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.260 },
    "helm-kettle": { bone: "head", position: { x: -0.0046, y: 0.2172, z: 0.017 }, quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: 1.172 },
  },
} as const satisfies Record<string, Record<string, Fit>>;
