import { file, ref } from "@origingame/engine/author";

export default file.particles({
  gravity: [0, 0, 0],
  lifetime: [0.8, 1.2],
  look: {
    kind: "emissive",
  },
  maxParticles: 8,
  rate: 4,
  rotation: [0, 45],
  shape: {
    kind: "box",
    halfExtents: [1, 1, 0],
  },
  size: [10, 16],
  sizeOverLife: [[0, 0], [0.4000000059604645, 1], [1, 0]],
  speed: [0, 6],
  spread: 180,
  texture: ref("base/styles/fx/tex/coin"),
});
