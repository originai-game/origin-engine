import { file, ref } from "@origingame/engine/author";

export default file.particles({
  bursts: [{
    count: 1,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 0]], [1, [1, 1, 1, 0.8999999761581421]]],
  duration: 0.10000000149011612,
  gravity: [0, 0, 0],
  lifetime: [0.25999999046325684, 0.25999999046325684],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 2,
  rate: 0,
  shape: {
    kind: "point",
  },
  size: [260, 260],
  sizeOverLife: [[0, 0.2], [0.7, 0.7], [1, 1]],
  speed: [0, 0],
  texture: ref("base/styles/fx/tex/glint"),
});
