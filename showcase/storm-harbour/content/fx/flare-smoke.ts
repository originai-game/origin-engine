import { file } from "@origingame/engine/author";

// The smoke it leaves up the sky, lit red by it.
export default file.particles({
  look: { kind: "medium" }, rate: 9, maxParticles: 80, shape: { kind: "sphere", radius: 0.3 },
  speed: [0.1, 0.6], drag: 0.6, gravity: [0, 0.4, 0], wind: 0.5, lifetime: [5, 8], size: [1, 1.8], sizeOverLife: [[0, 0.7], [1, 5]], rotation: [0, 360],
  color: [0.8, 0.75, 0.75, 0.2], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
});
