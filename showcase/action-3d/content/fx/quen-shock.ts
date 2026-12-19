import { file } from "@origingame/engine/author";

// The air a breaking Quen throws outward.
export default file.particles({
  look: { kind: "distortion", strength: 0.05 },
  duration: 0.05,
  looping: false,
  rate: 0,
  bursts: [{ time: 0, count: 1, cycles: 1, interval: 0 }],
  maxParticles: 1,
  shape: { kind: "point" },
  speed: [0, 0],
  gravity: [0, 0, 0],
  lifetime: [0.45, 0.45],
  size: [2.4, 2.4],
  sizeOverLife: [[0, 0.8], [1, 4]],
  color: [1, 1, 1, 1],
  colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
});
