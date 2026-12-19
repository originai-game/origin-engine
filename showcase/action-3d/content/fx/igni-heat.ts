import { file } from "@origingame/engine/author";

// The air Igni boils: refraction along the cone and above it.
export default file.particles({
  look: { kind: "distortion", strength: 0.02 },
  duration: 1.15,
  looping: false,
  rate: 40,
  maxParticles: 64,
  shape: { kind: "cone", angleDegrees: 16, radius: 0.1 },
  speed: [8, 13],
  drag: 1.8,
  gravity: [0, 1.6, 0],
  lifetime: [0.5, 0.9],
  size: [0.7, 1.1],
  sizeOverLife: [[0, 0.5], [1, 2.4]],
  color: [1, 1, 1, 1],
  colorOverLife: [[0, [1, 1, 1, 0]], [0.25, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
});
