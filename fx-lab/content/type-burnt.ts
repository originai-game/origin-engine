import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// What a fireball leaves: the scorch, its last heat and the embers over it.
export default file.vfx({ duration: 2.6, elements: [
  { life: 2.6, node: { kind: "decal", texture: ref("base/scorch"), size: [2.6, 1, 2.6], color: [0.012, 0.01, 0.009, 1], roughness: 1, turn: [0, 360], fade: 0.4 } },
  { life: 1.7, offset: [0, 0.02, 0], rotate: [-90, 0, 0], node: { kind: "mesh", shape: { kind: "quad" }, scale: 1.5, effect: { main: { texture: ref("base/scorch") }, look: { kind: "emissive" }, softDepth: 0, color: [3.4, 0.5, 0.04, 1], erosion: curve([0, 0.45], [1, 1]), erosionSoftness: 0.25, noise: { uv: { tile: [5, 5] } } } } },
  { life: 1.6, node: { kind: "emitter", asset: { look: { kind: "emissive" }, rate: 18, maxParticles: 40, shape: { kind: "box", halfExtents: [0.6, 0, 0.6] }, speed: [0.2, 0.6], gravity: [0, 0.6, 0], noise: { strength: 3, frequency: 0.8 }, lifetime: [0.8, 1.6], size: [0.01, 0.024], color: [6, 1.5, 0.22, 1] } } },
  { life: 1.6, offset: [0, 0.3, 0], node: { kind: "light", color: [1, 0.35, 0.08], distance: 3, intensity: curve([0, 6], [1, 0]) } },
] });
