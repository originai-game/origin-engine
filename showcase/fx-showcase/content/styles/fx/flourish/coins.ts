import { file, ref } from "@origingame/engine/author";

export default file.particles({
  bursts: [{
    count: 10,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.55, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  duration: 0.10000000149011612,
  gravity: [0, -520, 0],
  heightOverLife: [[0, 1], [0.3, 0.6], [0.6, 1], [1, 0.6]],
  lifetime: [1, 1.1],
  looping: false,
  maxParticles: 40,
  rate: 0,
  rotation: [-20, 20],
  shape: {
    kind: "cone",
    angleDegrees: 32,
    radius: 4,
  },
  size: [24, 32],
  speed: [210, 290],
  sizeOverLife: [[0, 0.65], [0.2, 1], [0.6, 0.95], [1, 0]],
  texture: ref("base/styles/fx/tex/coin"),
  look: {
    kind: "emissive",
  },
});
