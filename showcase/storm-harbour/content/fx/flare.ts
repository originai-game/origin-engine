import { file } from "@origingame/engine/author";

// A distress flare's burning star: a hot core that gutters as it falls.
export default file.particles({
  look: { kind: "emissive" }, rate: 60, maxParticles: 60, shape: { kind: "sphere", radius: 0.25 },
  speed: [0.2, 1.2], drag: 1, gravity: [0, 0, 0], lifetime: [0.25, 0.6], size: [0.7, 1.5], sizeOverLife: [[0, 0.8], [1, 0.2]],
  color: [6, 0.7, 0.3, 0.7], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 0.5, 0.4, 0]]],
});
