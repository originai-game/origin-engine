import { file, ref } from "@origingame/engine/author";

// Sort fallen blocks down the apron: the largest travel furthest.
export default file.scatter({
  project: ref("base/terrain/island"),
  kinds: [{ target: { kind: "model", asset: ref("base/models/scree") }, colorVariation: 0.22 }],
  layers: [{
    kind: 0, seed: 37, radius: 0.7, align: 0.9, sink: 0.08, tilt: 18,
    minScale: 0.78, maxScale: 0.24, scaleField: "apron", scaleJitter: 0.42,
    density: [{ field: "apron", min: 0.15, fade: 0.14 }, { field: "slope", max: 43, fade: 9 }],
  }],
});
