import { file, ref } from "@origingame/engine/author";

export default file.particles({
  bursts: [{
    count: 1,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 0.8999999761581421]], [1, [1, 1, 1, 0]]],
  duration: 0.10000000149011612,
  gravity: [0, 0, 0],
  lifetime: [0.85, 0.85],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 2,
  rate: 0,
  shape: {
    kind: "point",
  },
  size: [340, 340],
  sizeOverLife: [[0, 0.2], [0.45, 0.9], [0.65, 0.8], [1, 1.1]],
  speed: [0, 0],
  texture: ref("base/styles/fx/tex/ring"),
});
