import { file } from "@origingame/engine/author";

// A concrete barrier under sandbags, 2.2 x 1.05 x 0.7 m in its own metres, origin at the centre of
// its base.
export default file.import({ kind: "model", source: "assets/models/tactical-barrier.glb", streamTextures: true });
