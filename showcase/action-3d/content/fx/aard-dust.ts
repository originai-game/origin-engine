import { file, ref } from "@origingame/engine/author";

// What Aard tears off the ground: a fan of dust driven ahead of the blast.
export default file.particles({
  look: { kind: "medium" },
  duration: 0.2,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 60, cycles: 3, interval: 0.05 }],
  maxParticles: 180,
  shape: { kind: "cone", angleDegrees: 30, radius: 0.3 },
  speed: [9, 24],
  drag: 2.8,
  gravity: [0, 0.5, 0],
  lifetime: [1.1, 2.1],
  rotation: [0, 360],
  angularVelocity: [-30, 30],
  size: [0.6, 1.1],
  sizeOverLife: [[0, 0.5], [0.3, 2], [1, 3.8]],
  color: [0.62, 0.58, 0.54, 1],
  colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 0.78]], [0.5, [1, 1, 1, 0.42]], [1, [1, 1, 1, 0]]],
  noise: { frequency: 0.8, scroll: 0.3, strength: 0.6 },
  sheet: { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } },
  softDistance: 0.3,
  texture: ref("base/vfx/cinematic-realism/textures/dust"),
});
