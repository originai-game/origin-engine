import { file, ref } from "@origingame/engine/author";

export default file.particles({
  angularVelocity: [-120, 120],
  bursts: [{
    count: 56,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.800000011920929, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  drag: 0.800000011920929,
  duration: 1.399999976158142,
  gravity: [0, -360, 0],
  heightOverLife: [[0, 1], [1, 1]],
  lifetime: [2, 3],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 192,
  rate: 32,
  rotation: [0, 360],
  shape: {
    kind: "box",
    halfExtents: [1, 1, 0],
  },
  size: [14, 24],
  speed: [40, 260],
  spread: 180,
  texture: ref("base/styles/fx/tex/coin"),
});
