import { file } from "@origingame/engine/author";

const life = [1, 1.5] as [number, number];
// One seed: the fire is inside the smoke it lights, particle by particle.
const body = {
  rate: 0, looping: false, bursts: [{ time: 0, count: 16 }], maxParticles: 16, shape: { kind: "cone", angleDegrees: 50, radius: 0.4 }, speed: [2, 7], drag: 2.6, gravity: [0, 1.2, 0],
  lifetime: life, size: [1.4, 2.4], rotation: [0, 360], angularVelocity: [-20, 20],
} as const;

export default file.vfx({
  duration: 1.6,
  events: [{ time: 0, name: "burst" }],
  elements: [
    { at: "burst", life: 0.05, offset: [0, 0.5, 0], node: { kind: "emitter", seed: 7, asset: { ...body, look: { kind: "medium" }, color: [0.1, 0.09, 0.085, 0.9], sizeOverLife: [[0, 0.4], [0.2, 1], [1, 1.8]],
      colorOverLife: [[0, [1, 1, 1, 0.8]], [0.5, [1, 1, 1, 0.9]], [1, [1, 1, 1, 0]]] } } },
    { at: "burst", life: 0.05, offset: [0, 0.5, 0], node: { kind: "emitter", seed: 7, asset: { ...body, look: { kind: "emissive" }, color: [5, 1.5, 0.2, 1], sizeOverLife: [[0, 0.35], [0.2, 0.75], [1, 0.9]],
      colorOverLife: [[0, [1, 1.6, 3, 1]], [0.2, [0.8, 0.8, 0.8, 1]], [0.45, [0.25, 0.12, 0.1, 0.6]], [0.6, [0, 0, 0, 0]]], effect: { erosion: { kind: "curve", keys: [[0, 0.1], [1, 0.9]] }, erosionSoftness: 0.4, noise: { uv: { tile: [2, 2] } } } } } },
    { at: "burst", life: 0.05, offset: [0, 0.15, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 0, looping: false, bursts: [{ time: 0, count: 60 }], maxParticles: 60, shape: { kind: "ring", radius: 0.8, inner: 0.4 }, spread: 8, speed: [4, 14], drag: 3, gravity: [0, 0.2, 0],
      lifetime: [0.8, 1.5], size: [0.5, 1.1], sizeOverLife: [[0, 0.5], [1, 2.2]], rotation: [0, 360], color: [0.45, 0.4, 0.34, 0.5], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] } } },
    { at: "burst", life: 0.8, offset: [0, 1.2, 0], node: { kind: "light", color: [1, 0.5, 0.18], distance: 12, intensity: { kind: "curve", keys: [[0, 60], [0.3, 20], [1, 0]] } } },
  ],
});
