import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// The foot of a waterfall: mist rolling out of where it lands, drops thrown clear. The water itself is an og.River.
export default file.vfx({ duration: 3, looping: true, elements: [
  { life: 3, offset: [0, 0.25, -0.3], node: { kind: "emitter", asset: { look: { kind: "medium" }, rate: 26, prewarm: true, maxParticles: 100, shape: { kind: "box", halfExtents: [1.1, 0.1, 0.2] }, speed: [0.2, 0.6], spread: 180, gravity: [0, 0.12, 0.5], drag: 0.6, noise: { strength: 0.7, frequency: 0.5 }, wind: 0.6, lifetime: [2, 3.4], size: [0.7, 1.1], sizeOverLife: [[0, 0.6], [1, 2.4]], rotation: [0, 360], angularVelocity: [-12, 12],
    color: [0.92, 0.96, 1, 0.75], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]], effect: { main: { texture: ref("base/puff"), channel: "red" }, erosion: curve([0, 0], [1, 0.4]), erosionSoftness: 0.6 } } } },
  { life: 3, offset: [0, 0.05, -0.4], node: { kind: "emitter", asset: { look: { kind: "medium" }, rate: 90, prewarm: true, maxParticles: 90, shape: { kind: "cone", angleDegrees: 50, radius: 0.9 }, speed: [1.6, 4], gravity: [0, -9.8, 0], lifetime: [0.35, 0.8], size: [0.02, 0.05], align: { kind: "velocity", stretch: 0.02 }, color: [0.85, 0.92, 1, 0.9] } } },
] });
