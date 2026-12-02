import { file } from "@origingame/engine/author";

// Shockwave rings: a glow that fades and breaks into arcs as it spreads
// (u runs round the ring, so the noise tiles ten times round it).
export default file.effect({
  look: { kind: "emissive", exposureWeight: 0.7 },
  doubleSided: true,
  alpha: { kind: "curve", keys: [[0, 1], [0.5, 0.75], [1, 0]] },
  erosion: { kind: "curve", keys: [[0, 0], [0.4, 0.15], [1, 0.75]] },
  erosionSoftness: 0.35,
  noise: { uv: { tile: [10, 1] } },
  softDepth: 0.2,
});
