import { file } from "@origingame/engine/author";

// Quen's skin: light that gathers at the rim and crawls over the shell.
export default file.effect({
  look: { kind: "emissive" },
  alpha: 0.2,
  doubleSided: true,
  erosion: 0.42,
  erosionSoftness: 0.45,
  erosionEdge: { width: 0.05, color: [2, 1.4, 0.5, 1] },
  noise: { channel: "red", uv: { offset: [0, 0], polar: false, scroll: [0.05, 0.16], tile: [4, 3], rotate: 0 } },
  fresnel: { invert: false, power: 3.6, strength: 2.6 },
  softDepth: 0.1,
});
