import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/models/keep-spire.glb", pivot: "bottom", height: 28, streamTextures: true, lods: [1, 0.4, 0.15] });
