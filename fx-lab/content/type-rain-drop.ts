import { file } from "@origingame/engine/author";

// Where a drop ends: a crown of specks thrown up.
export default file.particles({ look: { kind: "medium" }, rate: 0, looping: false, maxParticles: 900, shape: { kind: "cone", angleDegrees: 42, radius: 0.01 }, speed: [0.8, 1.9], gravity: [0, -9.8, 0], lifetime: [0.15, 0.34], size: [0.025, 0.05],
  color: [0.75, 0.82, 0.9, 0.8], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]] });
