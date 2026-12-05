import { file, ref } from "@origingame/engine/author";

export default file.particles({
  duration: 1.399999976158142,
  gravity: [0, 28, 0],
  lifetime: [1.5, 2.4],
  look: {
    kind: "emissive",
  },
  looping: false,
  maxParticles: 48,
  rate: 24,
  shape: {
    kind: "sphere",
    radius: 110,
    surface: false,
  },
  size: [4, 9],
  sizeOverLife: [[0, 0], [0.20000000298023224, 1], [1, 0]],
  speed: [6, 20],
  spread: 180,
  texture: ref("base/styles/fx/tex/glint"),
});
