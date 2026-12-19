import { file, ref } from "@origingame/engine/author";

// Igni's body: a wide cone of rolling flame, white-hot at the hand and
// tearing to dark red as it spreads.
export default file.particles({
  look: { kind: "emissive" },
  duration: 1.1,
  looping: false,
  rate: 340,
  maxParticles: 460,
  shape: { kind: "cone", angleDegrees: 19, radius: 0.08 },
  speed: [10, 16],
  drag: 1.7,
  gravity: [0, 1.4, 0],
  lifetime: [0.5, 0.9],
  rotation: [0, 360],
  angularVelocity: [-90, 90],
  size: [0.38, 0.6],
  sizeOverLife: [[0, 0.4], [0.25, 1.9], [1, 4.8]],
  colorOverLife: [
    [0, [3.4, 2.8, 1.9, 0.95]],
    [0.18, [2.8, 1.7, 0.6, 0.9]],
    [0.55, [1.9, 0.62, 0.14, 0.62]],
    [1, [0.4, 0.05, 0.01, 0]],
  ],
  noise: { frequency: 1.4, scroll: 0.8, strength: 1.6 },
  sheet: { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } },
  softDistance: 0.25,
  texture: ref("base/vfx/cinematic-realism/textures/flames"),
});
