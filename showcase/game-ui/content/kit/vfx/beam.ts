import { file } from "@origingame/engine/author";

// A beam's life runs from its start (0) to its end (1): brightest where it
// leaves and where it lands.
export default file.effect({
  look: { kind: "emissive", exposureWeight: 0.7 },
  intensity: { kind: "curve", keys: [[0, 2.5], [0.06, 1], [0.94, 1], [1, 2.5]] },
});
