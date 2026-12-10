import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/models/boulder.glb", streamTextures: true, lods: [1, 0.4] });
