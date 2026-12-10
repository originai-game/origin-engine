import { file } from "@origingame/engine/author";

export default file.import({ kind: "model", source: "assets/models/pine-tree.glb", pivot: "bottom", height: 5.6, streamTextures: true, lods: [1, 0.5, 0.2], lodError: 0.01, impostor: true });
