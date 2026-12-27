import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/props/motorbike.glb", height: 1.12, pivot: "bottom", streamTextures: true, lods: [1, 0.4, 0.12] });
