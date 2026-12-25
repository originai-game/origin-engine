import { file } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A heavy sword blow: the flash, the air it bends, sparks, dust, its light and the mark it leaves.
export default file.vfx({ duration: 0.9, events: [{ time: 0, name: "impact" }], elements: [
  { life: 0.1, node: { kind: "glow", color: [3, 2.2, 1.2, 1], size: curve([0, 0.2], [0.25, 0.5], [1, 0]) } },
  { life: 0.13, node: { kind: "mesh", faceCamera: true, shape: { kind: "rays", count: 16, inner: 0.05, length: [0.25, 1.3], width: 0.05, seed: 3 }, scale: curve([0, 0.4], [0.3, 1], [1, 1.1]),
    effect: { look: { kind: "emissive" }, doubleSided: true, color: [4, 2.6, 1.1, 1], alpha: curve([0, 1], [0.5, 0.9], [1, 0]) } } },
  { life: 0.22, rotate: [0, 0, 35], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.72, band: 1, start: -60, length: 120, width: [0, 1, 0], colors: [[4, 3, 2, 1], [3, 1.4, 0.5, 1], [0.6, 0.1, 0.02, 0]] } }, scale: 1.1,
    effect: { look: { kind: "emissive" }, doubleSided: true, alpha: curve([0, 0.6], [0.2, 1], [1, 0]) } } },
  { life: 0.28, node: { kind: "mesh", faceCamera: true, shape: { kind: "ring", ring: { inner: 0.55 } }, scale: curve([0, 0.2], [0.4, 1], [1, 1.35]),
    effect: { look: { kind: "distortion", strength: 0.05 }, doubleSided: true, alpha: curve([0, 1], [0.5, 0.7], [1, 0]) } } },
  { life: 0, node: { kind: "emitter", asset: {
    look: { kind: "emissive" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 60 }], rate: 0, maxParticles: 60, shape: { kind: "sphere", radius: 0.1 }, speed: [3, 9], gravity: [0, -9.8, 0], drag: 1.4,
    lifetime: [0.25, 0.7], align: { kind: "velocity", stretch: 0.04 }, size: [0.02, 0.045], colorOverLife: [[0, [6, 3, 0.9, 1]], [0.4, [4, 0.9, 0.1, 1]], [1, [1.2, 0.2, 0.02, 0]]], collision: { against: "depth", bounce: 0.35, friction: 0.4 },
  } } },
  { life: 0, node: { kind: "emitter", asset: {
    look: { kind: "medium" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 9 }], rate: 0, maxParticles: 9, shape: { kind: "sphere", radius: 0.2 }, speed: [0.6, 2.2], drag: 3, gravity: [0, 0.4, 0],
    lifetime: [0.4, 0.8], rotation: [0, 360], size: [0.5, 0.8], sizeOverLife: [[0, 0.5], [0.3, 1.2], [1, 1.6]], color: [0.42, 0.37, 0.32, 1], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 0.6]], [1, [1, 1, 1, 0]]],
  } } },
  { life: 0.2, node: { kind: "light", color: [1, 0.7, 0.35], distance: 4, intensity: curve([0, 8], [0.3, 3], [1, 0]) } },
  { life: 0.9, offset: [0, 0, -1.6], rotate: [90, 0, 0], node: { kind: "decal", size: [0.7, 0.8, 0.7], color: [0.02, 0.02, 0.02, 0.7], emissive: [0.6, 0.1, 0.01], fade: 0.3 } },
] });
