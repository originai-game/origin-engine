import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// A rifle shot at the muzzle, along +Z: a star of flame for two frames, the gas it pushes, a case thrown out.
export default file.vfx({ duration: 0.9, events: [{ time: 0, name: "impact" }], elements: [
  { life: 0.05, offset: [0, 0, 0.18], node: { kind: "emitter", asset: { look: { kind: "emissive", opacity: 0.4 }, looping: false, rate: 0, bursts: [{ time: 0, count: 5 }], maxParticles: 5, shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0], softDistance: 0,
    lifetime: [0.04, 0.06], size: [0.35, 0.6], rotation: [0, 360], color: [5, 2.1, 0.5, 1], effect: { main: { texture: ref("base/flame"), channel: "red" } } } } },
  { life: 0.05, node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.1, height: [1, 0], colors: [[1, 0.6, 0.4, 0], [1, 0.8, 0.6, 0.6], [1, 1, 1, 1]] } }, size: [0.12, 0.12, 0.75], scale: curve([0, 0.8], [1, 1.1]),
    effect: { look: { kind: "emissive" }, doubleSided: true, color: [6, 2.6, 0.7, 1], erosion: 0.35, erosionSoftness: 0.4, noise: { uv: { tile: [6, 1.5] } } } } },
  { life: 0.07, offset: [0, 0, 0.3], node: { kind: "light", color: [1, 0.66, 0.32], distance: 6, intensity: curve([0, 22], [1, 0]) } },
  { life: 0.1, rotate: [90, 0, 0], node: { kind: "emitter", asset: { look: { kind: "medium" }, looping: false, rate: 0, bursts: [{ time: 0, count: 7 }], maxParticles: 7, shape: { kind: "cone", angleDegrees: 9, radius: 0.02 }, speed: [1, 5], drag: 5, gravity: [0, 0.3, 0],
    lifetime: [0.35, 0.8], size: [0.12, 0.2], sizeOverLife: [[0, 0.6], [1, 3.4]], rotation: [0, 360], color: [0.5, 0.5, 0.52, 0.5], colorOverLife: fade, effect: puff } } },
  { life: 0.1, rotate: [90, 0, 0], node: { kind: "emitter", asset: { look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 14 }], maxParticles: 14, shape: { kind: "cone", angleDegrees: 16, radius: 0.02 }, speed: [6, 20], drag: 4, gravity: [0, -6, 0],
    lifetime: [0.06, 0.2], size: [0.008, 0.016], align: { kind: "velocity", stretch: 0.03 }, color: [9, 3.6, 0.8, 1] } } },
  { life: 0.9, offset: [0.03, 0, -0.35], rotate: [0, 0, -50], node: { kind: "debris", count: 1, shape: { kind: "cylinder" }, proportions: [0.32, 1, 0.32], size: [0.045, 0.045], speed: [2.4, 2.8], spread: 8, radius: 0, surface: { color: [0.75, 0.5, 0.16], metalness: 1, roughness: 0.3 } } },
] });
