import { file, ref } from "@origingame/engine/author";

const flames = ref("base/vfx/cinematic-realism/textures/flames");
const spark = ref("base/textures/spark");
const dust = ref("base/vfx/cinematic-realism/textures/dust");

// What a burning stone trails across the night: fire torn back off it, sparks, a thread of smoke, and its light.
export default file.vfx({
  duration: 3,
  elements: [
    { at: 0, life: 3, node: { kind: "light", color: [1, 0.45, 0.13], intensity: 30, distance: 16 } },
    { at: 0, life: 3, node: { kind: "glow", color: [2.2, 0.8, 0.2, 0.5], size: 2.4 } },
    { at: 0, life: 0, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 2.6, looping: false, rate: 60, maxParticles: 120, space: "world",
      shape: { kind: "sphere", radius: 0.45, surface: true }, speed: [0.1, 0.6], spread: 180, lifetime: [0.3, 0.6], size: [0.9, 1.5],
      sizeOverLife: [[0, 0.8], [1, 0.3]], rotation: [0, 360], colorOverLife: [[0, [3, 1.5, 0.6, 0.8]], [0.5, [2, 0.6, 0.12, 0.6]], [1, [0.6, 0.08, 0.02, 0]]],
      texture: flames, sheet: { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } },
    } } },
    { at: 0, life: 0, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, duration: 2.6, looping: false, rate: 45, maxParticles: 90, space: "world",
      shape: { kind: "sphere", radius: 0.5, surface: false }, speed: [0.5, 2], spread: 180, gravity: [0, -3, 0], lifetime: [0.5, 1.2], size: [0.03, 0.07],
      colorOverLife: [[0, [4, 1.6, 0.4, 1]], [1, [1.4, 0.2, 0.03, 0]]], texture: spark,
    } } },
    { at: 0, life: 0, node: { kind: "emitter", asset: {
      duration: 2.6, looping: false, rate: 16, maxParticles: 48, space: "world",
      shape: { kind: "sphere", radius: 0.3, surface: false }, speed: [0.1, 0.5], spread: 180, lifetime: [1.2, 2.2], size: [1, 1.6], sizeOverLife: [[0, 0.6], [1, 2.2]], rotation: [0, 360],
      colorOverLife: [[0, [0.1, 0.09, 0.085, 0]], [0.15, [0.1, 0.09, 0.085, 0.34]], [1, [0.14, 0.13, 0.13, 0]]], softDistance: 0.6,
      texture: dust, sheet: { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } },
    } } },
  ],
});
