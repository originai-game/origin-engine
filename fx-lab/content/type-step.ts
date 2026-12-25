import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// A boot in dry earth: a low ring of dust that hugs the ground, and grit.
export default file.vfx({ duration: 0.8, events: [{ time: 0, name: "impact" }], elements: [
  { life: 0.1, offset: [0, 0.05, 0], node: { kind: "emitter", asset: { look: { kind: "medium" }, looping: false, rate: 0, bursts: [{ time: 0, count: 10 }], maxParticles: 10, shape: { kind: "cone", angleDegrees: 84, radius: 0.08 }, speed: [0.5, 1.5], drag: 4.5, gravity: [0, 0.25, 0],
    lifetime: [0.4, 0.8], size: [0.12, 0.2], sizeOverLife: [[0, 0.6], [1, 2.4]], rotation: [0, 360], color: [0.46, 0.36, 0.26, 0.6], colorOverLife: fade, effect: puff } } },
  { life: 0.7, node: { kind: "debris", count: 7, size: [0.008, 0.022], speed: [0.7, 1.8], spread: 60, radius: 0.08, surface: { color: [0.22, 0.17, 0.12], roughness: 1 } } },
] });
