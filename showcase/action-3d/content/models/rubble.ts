import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/props/rubble.glb", pivot: "bottom", height: 1.1, streamTextures: true, lods: [1, 0.4] });
