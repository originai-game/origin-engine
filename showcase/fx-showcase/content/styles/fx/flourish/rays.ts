import { file, ref } from "@origingame/engine/author";

export default file.particles({
  angularVelocity: [10, 18],
  bursts: [{
    time: 0,
    count: 8,
    cycles: 1,
    interval: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 0]], [0.20000000298023224, [1, 1, 1, 0.8500000238418579]], [0.699999988079071, [1, 1, 1, 0.550000011920929]], [1, [1, 1, 1, 0]]],
  duration: 0.10000000149011612,
  gravity: [0, 0, 0],
  heightOverLife: [[0, 2], [0.3, 8], [1, 8]],
  lifetime: [2, 2.4000000953674316],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 12,
  rate: 0,
  rotation: [0, 180],
  shape: {
    kind: "point",
  },
  size: [28, 36],
  speed: [0, 0],
  texture: ref("base/styles/fx/tex/ray"),
});
