import { file, ref } from "@origingame/engine/author";

// A burning stone comes down on the field: a flash, a crown of mud and fire, a
// ring of dust along the ground, and the scorch it leaves.
const flames = ref("base/vfx/cinematic-realism/textures/flames");
const dust = ref("base/vfx/cinematic-realism/textures/dust");
const spark = ref("base/textures/spark");
const smokeSheet = { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } } as const;

export default file.vfx({
  duration: 7,
  events: [{ name: "impact", time: 0 }],
  elements: [
    { at: 0, life: 0.5, offset: [0, 1, 0], node: { kind: "light", color: [1, 0.5, 0.18], intensity: { kind: "curve", keys: [[0, 260], [0.2, 120], [1, 0]] }, distance: 24 } },
    { at: 0, life: 0.2, offset: [0, 0.8, 0], node: { kind: "glow", color: [4, 2, 0.7, 1], size: { kind: "curve", keys: [[0, 2], [0.3, 6], [1, 0]] } } },
    { at: 0, life: 0, node: { kind: "shake", trauma: 0.4 } },
    { at: 0, life: 0, offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      duration: 0.25, looping: false, bursts: [{ time: 0, count: 20, cycles: 1, interval: 0 }], maxParticles: 40,
      shape: { kind: "sphere", radius: 1, surface: false }, speed: [2.5, 6], spread: 180, drag: 2.4, gravity: [0, -0.35, 0], lifetime: [1.3, 2.8],
      size: [1.2, 2.4], sizeOverLife: [[0, 0.45], [0.2, 1], [1, 1.9]], rotation: [0, 360], angularVelocity: [-14, 14],
      colorOverLife: [[0, [0.3, 0.27, 0.235, 0]], [0.05, [0.3, 0.27, 0.235, 0.5]], [0.4, [0.27, 0.25, 0.225, 0.28]], [1, [0.25, 0.24, 0.23, 0]]],
      softDistance: 0.9, texture: dust, sheet: smokeSheet,
    } } },
    { at: 0, life: 0, offset: [0, 0.5, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 0.2, looping: false, bursts: [{ time: 0, count: 26, cycles: 1, interval: 0 }], maxParticles: 40,
      shape: { kind: "sphere", radius: 0.7, surface: false }, speed: [2, 7], spread: 80, gravity: [0, 1.5, 0], drag: 3, lifetime: [0.35, 0.85], size: [1.2, 2.6], sizeOverLife: [[0, 0.5], [0.3, 1], [1, 0.5]], rotation: [0, 360],
      colorOverLife: [[0, [4, 2.2, 0.9, 0.9]], [0.5, [2.4, 0.7, 0.12, 0.7]], [1, [0.5, 0.07, 0.02, 0]]],
      texture: flames, sheet: { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } },
    } } },
    { at: 0, life: 0, offset: [0, 0.4, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 0.1, looping: false, bursts: [{ time: 0, count: 90, cycles: 1, interval: 0 }], maxParticles: 96,
      shape: { kind: "sphere", radius: 0.4, surface: false }, speed: [5, 15], spread: 75, gravity: [0, -9, 0], drag: 0.8, lifetime: [0.5, 1.5], size: [0.03, 0.08],
      align: { kind: "velocity", stretch: 0.04 }, colorOverLife: [[0, [4, 1.7, 0.5, 1]], [1, [1.4, 0.2, 0.03, 0]]], texture: spark,
    } } },
    { at: 0, life: 3.5, node: { kind: "debris", count: 26, size: [0.06, 0.26], speed: [4, 10], spread: 55, radius: 0.8, surface: { color: [0.07, 0.055, 0.045], roughness: 0.95 } } },
    { at: 0, life: 7, node: { kind: "decal", texture: ref("base/vfx/cinematic-realism/textures/scorch"), normal: ref("base/vfx/cinematic-realism/textures/scorch-normal"), size: [6.5, 1.6, 6.5], turn: [0, 360], fade: 2 } },
  ],
});
