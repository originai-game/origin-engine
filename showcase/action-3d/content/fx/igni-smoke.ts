import { file, ref } from "@origingame/engine/author";

// What Igni leaves in the air: soot that rolls off the far end of the cone
// and lifts away.
export default file.particles({
  look: { kind: "medium" },
  duration: 1.15,
  looping: false,
  rate: 40,
  maxParticles: 96,
  shape: { kind: "cone", angleDegrees: 14, radius: 0.2 },
  speed: [7, 11],
  drag: 2.2,
  gravity: [0, 1.1, 0],
  lifetime: [1.4, 2.3],
  rotation: [0, 360],
  angularVelocity: [-20, 20],
  size: [0.6, 1],
  sizeOverLife: [[0, 0.5], [1, 3.2]],
  color: [0.16, 0.13, 0.12, 1],
  colorOverLife: [[0, [1, 1, 1, 0]], [0.3, [1, 1, 1, 0.34]], [1, [1, 1, 1, 0]]],
  noise: { frequency: 0.7, scroll: 0.3, strength: 0.5 },
  sheet: { columns: 16, rows: 4, frames: 64, blend: true, mode: { kind: "life", cycles: 1 } },
  softDistance: 0.3,
  texture: ref("base/vfx/cinematic-realism/textures/dust"),
});
