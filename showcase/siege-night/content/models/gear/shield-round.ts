import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/gear/shield-round.glb", streamTextures: true, lods: [1, 0.3, 0.1, 0.03] });
