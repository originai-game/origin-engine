import { file, ref } from "@origingame/engine/author";

export default file.particles({
  angularVelocity: [-90, 90],
  bursts: [{
    count: 26,
    cycles: 1,
    interval: 0,
    time: 0,
  }],
  drag: 1.6,
  duration: 0.10000000149011612,
  gravity: [0, -360, 0],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 40,
  rate: 0,
  rotation: [0, 360],
  shape: {
    kind: "sphere",
    radius: 8,
    surface: false,
  },
  size: [14, 22],
  speed: [160, 340],
  spread: 180,
  texture: ref("base/styles/fx/tex/coin"),
});
