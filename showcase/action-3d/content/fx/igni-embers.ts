import { file } from "@origingame/engine/author";

// Igni's sparks: streaks thrown wide of the cone that fall, strike the
// flagstones and skip on.
export default file.particles({
  look: { kind: "emissive" },
  duration: 1.1,
  looping: false,
  rate: 170,
  maxParticles: 360,
  shape: { kind: "cone", angleDegrees: 28, radius: 0.06 },
  speed: [7, 19],
  drag: 0.9,
  gravity: [0, -7, 0],
  lifetime: [0.7, 1.5],
  size: [0.012, 0.028],
  align: { kind: "velocity", stretch: 0.035 },
  collision: { against: "depth", bounce: 0.45, friction: 0.3 },
  noise: { frequency: 1.2, scroll: 0.5, strength: 1.2 },
  colorOverLife: [
    [0, [4, 3, 1.4, 1]],
    [0.5, [3, 1.2, 0.2, 1]],
    [1, [0.8, 0.1, 0.01, 0]],
  ],
});
