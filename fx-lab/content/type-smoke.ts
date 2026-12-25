import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// Smoke off something that smoulders: thick and dark at its foot, torn and pale higher up.
export default file.vfx({ duration: 3, looping: true, elements: [
  { life: 3, node: { kind: "emitter", asset: { look: { kind: "medium" }, rate: 9, prewarm: true, maxParticles: 50, shape: { kind: "cone", angleDegrees: 7, radius: 0.2 }, speed: [0.7, 1.1], drag: 0.25, gravity: [0.25, 0.25, 0], noise: { strength: 0.8, frequency: 0.6 },
    lifetime: [3, 4.4], size: [0.55, 0.8], sizeOverLife: [[0, 0.5], [0.3, 1.4], [1, 3.6]], rotation: [0, 360], angularVelocity: [-18, 18], color: [0.17, 0.165, 0.16, 0.95], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [0.5, [1.7, 1.7, 1.7, 0.7]], [1, [2.2, 2.2, 2.2, 0]]], effect: puff } } },
  { life: 3, node: { kind: "emitter", asset: { look: { kind: "emissive" }, rate: 6, prewarm: true, maxParticles: 16, shape: { kind: "cone", angleDegrees: 16, radius: 0.18 }, speed: [0.6, 1.3], gravity: [0, 0.5, 0], noise: { strength: 3, frequency: 1 }, lifetime: [0.8, 1.6], size: [0.01, 0.022], color: [6, 1.4, 0.2, 1] } } },
] });
