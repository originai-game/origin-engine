import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;
const fly = { life: 0.75, offset: [0, 1.7, -2.6], velocity: [0, -0.6, 7], acceleration: [0, -4.4, 0] } as const;

// A fire bolt that flies along +Z and bursts on the ground it meets.
export default file.vfx({ duration: 1.9, elements: [
  { ...fly, node: { kind: "mesh", shape: { kind: "sphere" }, size: [0.16, 0.16, 0.3], effect: { look: { kind: "emissive" }, color: [5, 2.2, 0.5, 1], fresnel: { power: 0.8, invert: true } } } },
  { ...fly, node: { kind: "trail", width: [0.2, 0], lifetime: 0.22, color: [3, 0.8, 0.1, 0.9], tailColor: [0.8, 0.06, 0.005, 0], look: { kind: "emissive" } } },
  { ...fly, node: { kind: "emitter", asset: { look: { kind: "emissive", opacity: 0.7 }, rate: 70, maxParticles: 50, shape: { kind: "sphere", radius: 0.05 }, space: "world", speed: [0, 0.4], gravity: [0, 0.8, 0], lifetime: [0.2, 0.42], size: [0.2, 0.34], sizeOverLife: [[0, 1], [1, 0.4]], rotation: [0, 360], effect: { main: { texture: ref("base/puff"), channel: "red" }, ramp: [[0, [0.1, 0.012, 0.002, 1]], [0.4, [2, 0.32, 0.02, 1]], [1, [6, 2.6, 0.5, 1]]], erosion: curve([0, 0.1], [1, 0.9]), erosionSoftness: 0.35 } } } },
  { ...fly, life: 0.8, node: { kind: "contact", radius: 0.08, vfx: ref("base/type-bolt-hit") } },
  { ...fly, node: { kind: "light", color: [1, 0.5, 0.18], distance: 4, intensity: 8 } },
] });
