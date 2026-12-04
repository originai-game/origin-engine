import { file } from "@origingame/engine/author";

// A short-lived puff of lit dust after a blast: a medium, so the scene's
// light shades it and it hides what lies behind instead of glowing.
export default file.particles({
  look: { kind: "medium" },
  angularVelocity: [-40, 40],
  bursts: [{ count: 6, time: 0 }],
  color: [1, 1, 1, 1],
  colorOverLife: [
    [0, [0.42, 0.4, 0.38, 0]],
    [0.12, [0.4, 0.38, 0.36, 0.55]],
    [1, [0.45, 0.44, 0.43, 0]],
  ],
  drag: 3,
  duration: 0.05,
  gravity: [0, 0.6, 0],
  lifetime: [0.6, 1],
  looping: false,
  maxParticles: 8,
  rate: 0,
  rotation: [0, 360],
  shape: { kind: "sphere", radius: 0.25, surface: false },
  size: [0.45, 0.75],
  sizeOverLife: [[0, 0.5], [0.3, 1.3], [1, 1.9]],
  softDistance: 0.3,
  speed: [0.5, 1.4],
  spread: 180,
});
