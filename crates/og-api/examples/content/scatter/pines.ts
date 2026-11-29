import { file, procgen, ref } from "@origingame/engine/author";

// Trees placed over the island: Poisson-disk points at least 12 m apart,
// dropped onto the terrain's surface and turned up to its normal.
const points = procgen.poissonDisk({ width: 240, height: 240, radius: 12, seed: 5 });
if (!points.ok) throw new Error(points.reason);
const positions = points.value.flatMap(p => [p.x - 120, 0, p.y - 120]);

export default file.scatter({
  target: { kind: "model", asset: ref("base/models/pine") },
  positions,
  project: ref("base/terrain/island"),
  align: true,
});
