import { file, ref } from "@origingame/engine/author";

// A stone strikes the curtain wall: the blow lights the masonry, dust jets out
// of the joints and rolls down its face, and chips of ashlar rain off it. The
// blocks that fall are og.destruction's own.
const flames = ref("base/vfx/cinematic-realism/textures/flames");
const dust = ref("base/vfx/cinematic-realism/textures/dust");
const spark = ref("base/textures/spark");
const smokeSheet = { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } } as const;

export default file.vfx({
  duration: 7,
  events: [{ name: "impact", time: 0 }],
  elements: [
    { at: 0, life: 0.22, node: { kind: "light", color: [1, 0.6, 0.3], intensity: { kind: "curve", keys: [[0, 140], [1, 0]] }, distance: 18 } },
    { at: 0, life: 0, node: { kind: "shake", trauma: 0.45 } },
    { at: 0, life: 0, offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      duration: 0.25, looping: false, bursts: [{ time: 0, count: 26, cycles: 1, interval: 0 }], maxParticles: 52,
      shape: { kind: "sphere", radius: 1.3, surface: false }, speed: [2, 6.5], spread: 180, drag: 2.4, gravity: [0, -0.35, 0], lifetime: [1.6, 3.4],
      size: [1.4, 2.8], sizeOverLife: [[0, 0.45], [0.2, 1], [1, 1.9]], rotation: [0, 360], angularVelocity: [-14, 14],
      colorOverLife: [[0, [0.3, 0.27, 0.235, 0]], [0.05, [0.3, 0.27, 0.235, 0.62]], [0.4, [0.27, 0.25, 0.225, 0.34]], [1, [0.25, 0.24, 0.23, 0]]],
      softDistance: 0.9, texture: dust, sheet: smokeSheet,
    } } },
    { at: 0, life: 0, offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      duration: 0.25, looping: false, bursts: [{ time: 0, count: 16, cycles: 1, interval: 0 }], maxParticles: 32,
      shape: { kind: "sphere", radius: 2.4, surface: false }, speed: [0.6, 2.2], spread: 180, drag: 2.4, gravity: [0, -0.35, 0], lifetime: [2.6, 4.8],
      size: [2.4, 4], sizeOverLife: [[0, 0.45], [0.2, 1], [1, 1.9]], rotation: [0, 360], angularVelocity: [-14, 14],
      colorOverLife: [[0, [0.3, 0.27, 0.235, 0]], [0.05, [0.3, 0.27, 0.235, 0.4]], [0.4, [0.27, 0.25, 0.225, 0.22]], [1, [0.25, 0.24, 0.23, 0]]],
      softDistance: 0.9, texture: dust, sheet: smokeSheet,
    } } },
    { at: 0, life: 4, rotate: [-90, 0, 0], node: { kind: "debris", count: 34, size: [0.07, 0.3], speed: [4, 11], spread: 70, radius: 0.9, surface: { color: [0.3, 0.28, 0.25], roughness: 0.95 } } },
    { at: 0, life: 0, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 0.1, looping: false, bursts: [{ time: 0, count: 60, cycles: 1, interval: 0 }], maxParticles: 64,
      shape: { kind: "sphere", radius: 0.5, surface: false }, speed: [4, 13], spread: 180, gravity: [0, -9, 0], drag: 1, lifetime: [0.4, 1.1], size: [0.03, 0.07],
      align: { kind: "velocity", stretch: 0.04 }, colorOverLife: [[0, [4, 1.7, 0.5, 1]], [1, [1.4, 0.2, 0.03, 0]]], texture: spark,
    } } },
  ],
});
