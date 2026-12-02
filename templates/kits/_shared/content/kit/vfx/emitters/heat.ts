import { file } from "@origingame/engine/author";

// One expanding billboard of heat shimmer over a blast.
export default file.particles({
  look: { kind: "distortion", strength: 0.012 },
  bursts: [{ count: 1, time: 0 }],
  color: [1, 1, 1, 1],
  colorOverLife: [
    [0, [1, 1, 1, 1]],
    [1, [1, 1, 1, 0]],
  ],
  duration: 0.05,
  gravity: [0, 0, 0],
  lifetime: [0.35, 0.35],
  looping: false,
  maxParticles: 1,
  rate: 0,
  render: { kind: "billboard" },
  shape: { kind: "point" },
  size: [1.2, 1.2],
  sizeOverLife: [[0, 0.4], [1, 1.6]],
  speed: [0, 0],
});
