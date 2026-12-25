import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fade = [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [0.5, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]] as [number, [number, number, number, number]][];
const puff = { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } as const;

// A dome that takes a blow: bright where it meets the ground and at its rim, a ripple from where it was struck.
export default file.vfx({ duration: 1.6, events: [{ time: 0.5, name: "impact" }], elements: [
  { life: 1.6, node: { kind: "mesh", shape: { kind: "sphere" }, scale: curve([0, 0.4], [0.08, 2.9], [0.12, 2.8], [1, 2.8]),
    effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.12, 0.55, 1.6, 1], fresnel: { power: 2.6 }, alpha: curve([0, 0], [0.08, 1], [0.85, 1], [1, 0]), noise: { uv: { tile: [10, 6], scroll: [0.05, 0.12] } }, erosion: curve([0, 0.3], [0.85, 0.3], [1, 0.9]), erosionSoftness: 0.5 } } },
  { life: 1.6, node: { kind: "mesh", shape: { kind: "sphere" }, scale: curve([0, 0.4], [0.08, 2.86], [0.12, 2.78], [1, 2.78]), effect: { look: { kind: "distortion", strength: 0.02 }, fresnel: { power: 1.6 }, alpha: curve([0, 0], [0.1, 1], [0.85, 1], [1, 0]) } } },
  { life: 1.45, rotate: [-90, 0, 0], offset: [0, 0.03, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.94 } }, scale: curve([0, 0.3], [0.08, 1.45], [0.12, 1.4], [1, 1.4]), effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.5, 1.6, 3.6, 1], alpha: curve([0, 0], [0.1, 1], [0.85, 0.8], [1, 0]) } } },
  { at: "impact", life: 0.5, offset: [0.55, 0.95, 0.88], rotate: [-42, 32, 0], node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.6 } }, scale: curve([0, 0.05], [1, 0.75]), effect: { look: { kind: "emissive" }, doubleSided: true, color: [1.2, 2.6, 4.6, 1], alpha: curve([0, 1], [1, 0]) } } },
  { at: "impact", life: 0.14, offset: [0.58, 1, 0.93], node: { kind: "glow", color: [1.2, 1.6, 2, 1], size: curve([0, 0.9], [1, 0]) } },
  { at: "impact", life: 0.1, offset: [0.6, 1, 0.95], node: { kind: "emitter", asset: { look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 26 }], maxParticles: 26, shape: { kind: "sphere", radius: 0.05 }, speed: [2, 6], drag: 2, gravity: [0, -6, 0], lifetime: [0.2, 0.55], size: [0.012, 0.03], align: { kind: "velocity", stretch: 0.03 }, color: [2, 4.6, 8, 1] } } },
  { at: "impact", life: 0.25, offset: [0.7, 1.1, 1.1], node: { kind: "light", color: [0.4, 0.7, 1], distance: 5, intensity: curve([0, 14], [1, 0]) } },
  { life: 1.6, offset: [0, 0.6, 0], node: { kind: "light", color: [0.25, 0.55, 1], distance: 5, intensity: curve([0, 0], [0.1, 5], [0.85, 4], [1, 0]) } },
] });
