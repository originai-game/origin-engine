import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A machine failing: it arcs twice, spits sparks, and smokes.
const fail = (at: number, to: [number, number, number], strength: number) => [
  { at, life: 0.09, node: { kind: "beam", to, width: 0.02, color: [2.4, 4, 9, 1], jitter: 0.12, jitterRate: 40, forks: 2 } },
  { at, life: 0.06, node: { kind: "glow", color: [2, 3, 5, 1], size: 0.4 * strength } },
  { at, life: 0.05, node: { kind: "emitter", asset: { look: { kind: "emissive" }, looping: false, rate: 0, bursts: [{ time: 0, count: Math.round(34 * strength) }], maxParticles: 34, shape: { kind: "cone", angleDegrees: 48, radius: 0.03 }, speed: [1.5, 5], drag: 0.6, gravity: [0, -9.8, 0], lifetime: [0.3, 0.9], size: [0.008, 0.02], align: { kind: "velocity", stretch: 0.03 }, colorOverLife: [[0, [8, 6, 3.4, 1]], [0.4, [6, 2, 0.3, 1]], [1, [1, 0.12, 0.01, 0]]], collision: { against: "colliders", bounce: 0.45, friction: 0.3 } } } },
  { at, life: 0.12, offset: [0, 0.15, 0.1], node: { kind: "light", color: [0.6, 0.75, 1], distance: 4, intensity: curve([0, 16 * strength], [0.4, 3], [0.5, 12 * strength], [1, 0]) } },
] as const;
export default file.vfx({ duration: 1.8, elements: [
  ...fail(0.05, [0.3, 0.25, 0.1], 0.7), ...fail(0.62, [-0.34, 0.18, 0.12], 1), ...fail(0.78, [0.12, 0.38, 0.05], 0.6),
  { life: 1.8, node: { kind: "emitter", asset: { look: { kind: "medium" }, rate: 9, maxParticles: 24, shape: { kind: "cone", angleDegrees: 8, radius: 0.05 }, speed: [0.4, 0.8], gravity: [0.1, 0.3, 0], noise: { strength: 0.7, frequency: 1 }, lifetime: [0.9, 1.6], size: [0.14, 0.24], sizeOverLife: [[0, 0.5], [1, 3]], rotation: [0, 360], color: [0.2, 0.2, 0.21, 0.7], colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], effect: { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.5]), erosionSoftness: 0.5 } } } },
] });
