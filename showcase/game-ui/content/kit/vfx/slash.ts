import { file } from "@origingame/engine/author";

// A blade's arc: bright at the strike, then dissolving into streaks along
// the swing (noise long along u, the arc, sliding along it) with hot edges.
export default file.effect({
  look: { kind: "emissive", exposureWeight: 0.7 },
  doubleSided: true,
  intensity: { kind: "curve", keys: [[0, 1.6], [0.2, 1], [1, 0.6]] },
  erosion: { kind: "curve", keys: [[0, 0], [0.3, 0.05], [1, 0.95]] },
  erosionSoftness: 0.15,
  erosionEdge: { width: 0.12, color: [3, 3, 3, 1] },
  noise: { uv: { tile: [1.5, 6], scroll: [-2.5, 0] } },
  softDepth: 0.1,
});
