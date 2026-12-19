import { file, ref } from "@origingame/engine/author";

// Igni's core: a tight, fast, white-gold lance down the middle of the cone.
export default file.particles({
  look: { kind: "emissive" },
  duration: 1.05,
  looping: false,
  rate: 150,
  maxParticles: 170,
  shape: { kind: "cone", angleDegrees: 5, radius: 0.03 },
  speed: [15, 21],
  drag: 2.4,
  gravity: [0, 0.6, 0],
  lifetime: [0.26, 0.42],
  rotation: [0, 360],
  size: [0.2, 0.3],
  sizeOverLife: [[0, 0.7], [1, 2.6]],
  colorOverLife: [
    [0, [4.2, 3.9, 3.1, 1]],
    [0.4, [3.4, 2.3, 0.9, 0.85]],
    [1, [1.6, 0.5, 0.08, 0]],
  ],
  sheet: { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } },
  softDistance: 0.2,
  texture: ref("base/vfx/cinematic-realism/textures/flames"),
});
