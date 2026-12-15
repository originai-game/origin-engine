import { file } from "@origingame/engine/author";

// Hand-sized shards from the same scan as the large boulders.
export default file.import({
  kind: "model", source: "assets/models/boulder.glb", streamTextures: true,
  process: { decimate: { target: 650, maxError: 0.08 } }, lods: [1, 0.3],
});
