import { file } from "@origingame/engine/author";

// The sea the bow throws as it goes in: white drops flung up and out to either
// side, and a thin mist among them. It is played on the boat, at the bow, for
// as long as the bow is going down; its +Z is ahead.
const side = (tilt: number, seed: number) => [
  { at: "slam", offset: [Math.sign(-tilt) * 1.1, 0.9, -0.6] as [number, number, number], rotate: [18, 0, tilt] as [number, number, number], node: { kind: "emitter", seed, asset: {
    look: { kind: "medium", phase: 0.2 }, duration: 0.5, looping: false, rate: 3600, rateOverTime: [[0, 1], [1, 0.2]], maxParticles: 2000,
    shape: { kind: "cone", angleDegrees: 26, radius: 0.6 }, speed: [4, 11], inheritVelocity: 0.9, drag: 0.35, gravity: [0, -9.8, 0], wind: 0.3,
    lifetime: [0.7, 1.5], size: [0.04, 0.13], align: { kind: "velocity", stretch: 0.012 },
    color: [1, 1, 1, 0.95], colorOverLife: [[0, [1, 1, 1, 1]], [0.75, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]],
  } } },
  { at: "slam", offset: [Math.sign(-tilt) * 1.1, 0.7, -0.6] as [number, number, number], rotate: [12, 0, tilt] as [number, number, number], node: { kind: "emitter", seed: seed + 1, asset: {
    look: { kind: "medium", phase: 0.2 }, duration: 0.5, looping: false, rate: 200, rateOverTime: [[0, 1], [1, 0.2]], maxParticles: 120,
    shape: { kind: "cone", angleDegrees: 28, radius: 0.7 }, speed: [3, 8], inheritVelocity: 0.9, drag: 0.8, gravity: [0, -7, 0], wind: 0.3,
    lifetime: [0.5, 1.1], size: [0.4, 0.9], sizeOverLife: [[0, 0.5], [1, 2.2]], rotation: [0, 360], angularVelocity: [-20, 20],
    color: [1, 1, 1, 0.42], colorOverLife: [[0, [1, 1, 1, 0]], [0.12, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  } } },
] as const;

export default file.vfx({
  duration: 2.6,
  events: [{ time: 0, name: "slam" }],
  elements: [...side(-42, 1), ...side(42, 5)],
});
