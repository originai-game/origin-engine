import { file } from "@origingame/engine/author";

// The sea the bow throws when it comes down hard: a sheet to either side, drops
// that fall back on the deck, and the mist the wind takes. Its +Z is ahead.
const side = (tilt: number, seed: number) => [
  { at: "slam", rotate: [0, 0, tilt] as [number, number, number], node: { kind: "emitter", seed, asset: {
    look: { kind: "medium" }, bursts: [{ time: 0, count: 70 }], duration: 0.3, rate: 200, maxParticles: 130,
    shape: { kind: "cone", angleDegrees: 26, radius: 0.9 }, speed: [5, 12], drag: 0.7, gravity: [0, -9, 0],
    lifetime: [0.4, 1.2], size: [0.14, 0.5], sizeOverLife: [[0, 0.5], [1, 3]], align: { kind: "velocity", stretch: 0.09 },
    color: [0.85, 0.9, 0.94, 0.2], colorOverLife: [[0, [1, 1, 1, 0]], [0.08, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    effect: { erosion: { kind: "curve", keys: [[0, 0.35], [1, 0.9]] }, erosionSoftness: 0.4, noise: { uv: { tile: [2.6, 1.3], scroll: [0.1, 0.3] } } },
  } } },
  { at: "slam", rotate: [0, 0, tilt * 0.8] as [number, number, number], node: { kind: "emitter", seed: seed + 1, asset: {
    look: { kind: "medium" }, bursts: [{ time: 0, count: 260 }], duration: 0.3, rate: 500, maxParticles: 420,
    shape: { kind: "cone", angleDegrees: 32, radius: 0.8 }, speed: [5, 15], drag: 0.35, gravity: [0, -9.8, 0],
    lifetime: [0.7, 1.7], size: [0.01, 0.04], align: { kind: "velocity", stretch: 0.008 },
    color: [0.92, 0.96, 1, 0.6], colorOverLife: [[0, [1, 1, 1, 1]], [0.8, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]],
  } } },
] as const;

export default file.vfx({
  duration: 3.2,
  events: [{ time: 0, name: "slam" }],
  elements: [
    ...side(-52, 1),
    ...side(52, 5),
    { at: "slam", offset: [0, 0.6, 0], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, bursts: [{ time: 0.05, count: 16 }], duration: 0.3, rate: 40, maxParticles: 30,
      shape: { kind: "cone", angleDegrees: 60, radius: 1.6 }, speed: [2, 6], drag: 1.1, gravity: [0, -5, 0],
      lifetime: [0.7, 1.5], size: [0.6, 1.2], sizeOverLife: [[0, 0.6], [1, 2.2]], rotation: [0, 360], angularVelocity: [-20, 20],
      color: [0.85, 0.9, 0.94, 0.12], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
