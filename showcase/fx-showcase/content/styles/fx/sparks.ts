import { file, ref } from "@origingame/engine/author";

export default file.particles({
  align: {
    kind: "camera",
  },
  bursts: [{
    count: 96,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.6000000238418579, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  drag: 1.5,
  duration: 0.10000000149011612,
  lifetime: [1.1, 1.8],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 128,
  rate: 0,
  shape: {
    kind: "sphere",
    radius: 4,
    surface: false,
  },
  size: [18, 34],
  sizeOverLife: [[0, 1], [1, 0.20000000298023224]],
  speed: [130, 420],
  spread: 180,
  texture: ref("base/styles/fx/tex/sparkle"),
  angularVelocity: [-140, 140],
});
