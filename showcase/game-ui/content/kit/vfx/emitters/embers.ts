import { file } from "@origingame/engine/author";

// A few heavier sparks flung upwards whose trails draw their fall: the arcs
// that give an impact weight after the flash is gone.
export default file.particles({
  look: { kind: "emissive", exposureWeight: 0.7 },
  bursts: [{ count: 5, time: 0 }],
  collision: { against: "depth", bounce: 0.3, friction: 0.5 },
  color: [1, 1, 1, 1],
  colorOverLife: [
    [0, [8, 7.5, 7, 1]],
    [0.3, [4, 3.4, 2.8, 1]],
    [1, [0.8, 0.5, 0.3, 0]],
  ],
  drag: 0.6,
  duration: 0.05,
  gravity: [0, -12, 0],
  lifetime: [0.35, 0.6],
  looping: false,
  maxParticles: 6,
  rate: 0,
  shape: { kind: "cone", radius: 0.05, angleDegrees: 60 },
  size: [0.035, 0.06],
  sizeOverLife: [[0, 1], [1, 0.3]],
  speed: [2.5, 5],
  spread: 20,
  trail: { lifetime: 0.12, width: 0.9, head: true },
});
