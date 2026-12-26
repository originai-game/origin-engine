import { file } from "@origingame/engine/author";

export default file.particles({
  rate: 0, maxParticles: 128, lifetime: [0.12, 0.22],
  shape: { kind: "cone", angleDegrees: 55, radius: 0.01 }, speed: [0.5, 1.2], gravity: [0, -9.8, 0],
  size: [0.005, 0.01], align: { kind: "velocity", stretch: 0.02 }, color: [0.75, 0.82, 0.9, 0.6],
});
