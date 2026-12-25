import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// Where a fire bolt lands: +Y is out of the surface.
export default file.vfx({ duration: 1.2, elements: [
  { life: 0.07, node: { kind: "glow", color: [4, 2, 0.7, 1], size: 1.1 } },
  { life: 0.08, node: { kind: "emitter", asset: { look: { kind: "emissive", opacity: 0.8 }, looping: false, rate: 0, bursts: [{ time: 0, count: 9 }], maxParticles: 9, shape: { kind: "cone", angleDegrees: 65, radius: 0.1 }, speed: [1, 3], drag: 4, gravity: [0, 1, 0], lifetime: [0.25, 0.5], size: [0.45, 0.75], sizeOverLife: [[0, 0.5], [1, 1.6]], rotation: [0, 360], effect: { main: { texture: ref("base/puff"), channel: "red" }, ramp: [[0, [0.1, 0.012, 0.002, 1]], [0.4, [2, 0.32, 0.02, 1]], [1, [6, 2.6, 0.5, 1]]], erosion: curve([0, 0.05], [1, 0.85]), erosionSoftness: 0.35 } } } },
  { life: 0.05, node: { kind: "emitter", asset: { look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: 26 }], maxParticles: 26, shape: { kind: "cone", angleDegrees: 60, radius: 0.05 }, speed: [2, 7], drag: 1.4, gravity: [0, -9.8, 0], lifetime: [0.25, 0.7], size: [0.014, 0.034], align: { kind: "velocity", stretch: 0.03 }, color: [7, 2.4, 0.4, 1] } } },
  { life: 0.25, offset: [0, 0.3, 0], node: { kind: "light", color: [1, 0.5, 0.18], distance: 5, intensity: curve([0, 18], [1, 0]) } },
] });
