import { file, ref } from "@origingame/engine/author";

export default file.particles({
  bursts: [{
    count: 180,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.6000000238418579, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  drag: 0.8,
  duration: 0.10000000149011612,
  gravity: [0, -100, 0],
  lifetime: [1.4, 2.1],
  looping: false,
  maxParticles: 192,
  rate: 0,
  round: true,
  shape: {
    kind: "sphere",
    radius: 2,
    surface: false,
  },
  size: [9, 18],
  sizeOverLife: [[0, 1], [1, 0.4000000059604645]],
  speed: [180, 350],
  trail: {
    lifetime: 0.32,
    width: 0.45,
    head: true,
  },
  spread: 180,
  texture: ref("base/styles/fx/tex/shard"),
  look: {
    kind: "emissive",
  },
  align: {
    kind: "velocity",
    stretch: 0.05,
  },
});
