import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const burst = (count: number) => ({ looping: false, rate: 0, bursts: [{ time: 0, count }], maxParticles: count }) as const;

// A charge going off on the ground: one white frame, a fireball that rolls up and cools to soot, stones, a front that bends the air and runs dust along the ground.
export default file.vfx({ duration: 3.2, events: [{ time: 0, name: "impact" }], elements: [
  { life: 0.05, offset: [0, 0.6, 0], node: { kind: "glow", color: [3.4, 2.2, 1.1, 1], size: 2.6 } },
  { life: 0.04, node: { kind: "hit-stop" } },
  { life: 0.35, offset: [0, 0.5, 0], node: { kind: "mesh", shape: { kind: "sphere" }, scale: curve([0, 0.6], [0.3, 4.6], [1, 7]), effect: { look: { kind: "distortion", strength: 0.09 }, fresnel: { power: 2.2 }, alpha: curve([0, 1], [1, 0]) } } },
  { life: 0.1, offset: [0, 0.4, 0], node: { kind: "emitter", asset: { ...burst(26), look: { kind: "emissive", opacity: 0.85 }, shape: { kind: "sphere", radius: 0.5 }, speed: [3, 9], drag: 4.2, gravity: [0, 2.4, 0], lifetime: [0.6, 1.35], size: [1.3, 2.3], sizeOverLife: [[0, 0.45], [0.25, 1.1], [1, 1.5]], rotation: [0, 360], angularVelocity: [-50, 50],
    colorOverLife: [[0, [1, 1, 1, 1]], [0.25, [0.9, 0.7, 0.6, 1]], [0.6, [0.35, 0.16, 0.1, 0.9]], [1, [0.05, 0.02, 0.01, 0]]],
    effect: { main: { texture: ref("base/puff"), channel: "red" }, ramp: [[0, [0.1, 0.012, 0.002, 1]], [0.3, [1.4, 0.2, 0.015, 1]], [0.65, [4.5, 1.3, 0.13, 1]], [1, [8, 4.6, 1.5, 1]]], erosion: curve([0, 0], [0.5, 0.2], [1, 0.75]), erosionSoftness: 0.35 } } } },
  { at: 0.07, life: 0.25, offset: [0, 0.6, 0], node: { kind: "emitter", asset: { ...burst(28), look: { kind: "medium" }, shape: { kind: "sphere", radius: 0.9 }, speed: [1, 3.6], drag: 1.6, gravity: [0, 0.9, 0], noise: { strength: 1, frequency: 0.5 }, lifetime: [1.8, 3], size: [1.5, 2.5], sizeOverLife: [[0, 0.5], [0.3, 1.3], [1, 2.2]], rotation: [0, 360], angularVelocity: [-20, 20],
    color: [0.07, 0.065, 0.06, 0.95], colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [0.5, [1.5, 1.5, 1.5, 0.8]], [1, [2, 2, 2, 0]]], effect: { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.55]), erosionSoftness: 0.5 } } } },
  { life: 0.1, offset: [0, 0.12, 0], node: { kind: "emitter", asset: { ...burst(26), look: { kind: "medium" }, shape: { kind: "cone", angleDegrees: 88, radius: 0.5 }, speed: [5, 10], drag: 4, gravity: [0, 0.4, 0], lifetime: [0.7, 1.6], size: [0.6, 1], sizeOverLife: [[0, 0.5], [1, 2.6]], rotation: [0, 360], color: [0.36, 0.31, 0.26, 0.7], colorOverLife: [[0, [1, 1, 1, 0]], [0.08, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], effect: { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.6]), erosionSoftness: 0.5 } } } },
  { life: 0.1, offset: [0, 0.3, 0], node: { kind: "emitter", asset: { ...burst(70), look: { kind: "emissive" }, shape: { kind: "cone", angleDegrees: 75, radius: 0.2 }, speed: [5, 16], drag: 1.2, gravity: [0, -9.8, 0], lifetime: [0.4, 1.3], size: [0.02, 0.05], align: { kind: "velocity", stretch: 0.03 }, colorOverLife: [[0, [8, 4, 1.2, 1]], [0.5, [5, 1.1, 0.12, 1]], [1, [1, 0.12, 0.01, 0]]], collision: { against: "colliders", bounce: 0.35, friction: 0.4 } } } },
  { life: 2.6, offset: [0, 0.1, 0], node: { kind: "debris", count: 26, size: [0.05, 0.26], speed: [4, 9], spread: 62, radius: 0.4, surface: { color: [0.16, 0.14, 0.12], roughness: 0.95 } } },
  { life: 0.4, node: { kind: "shake", trauma: 0.6 } },
  { life: 0.5, offset: [0, 0.5, 0], node: { kind: "wind", push: "outward", strength: 14, radius: 7 } },
  { life: 0.55, offset: [0, 1, 0], node: { kind: "light", color: [1, 0.55, 0.2], distance: 12, intensity: curve([0, 60], [0.2, 34], [1, 0]) } },
  { life: 3.2, node: { kind: "decal", texture: ref("base/scorch"), size: [4.2, 1.5, 4.2], color: [0.012, 0.01, 0.009, 1], roughness: 1, turn: [0, 360], fade: 0.4 } },
] });
