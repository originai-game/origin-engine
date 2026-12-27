import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/props/bin.glb", height: 0.95, pivot: "bottom", streamTextures: true, lods: [1, 0.5, 0.25] });
