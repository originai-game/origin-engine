import { file, ref } from "@origingame/engine/author";

export default file.particles({
  align: {
    kind: "velocity",
    stretch: 0.05000000074505806,
  },
  bursts: [{
    count: 96,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.6000000238418579, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  drag: 1.7,
  duration: 0.10000000149011612,
  lifetime: [1, 1.6],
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
  size: [12, 24],
  sizeOverLife: [[0, 1], [1, 0.20000000298023224]],
  speed: [140, 460],
  spread: 180,
  texture: ref("base/styles/fx/tex/shard"),
  rotation: [0, 360],
  angularVelocity: [-80, 80],
});
