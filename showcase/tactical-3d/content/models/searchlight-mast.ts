import { file } from "@origingame/engine/author";

// A 4.8 m searchlight mast in its own metres, origin at the centre of its base. Its lens (material
// `lamp-glow`, already at a night's magnitude) is centred at (0, 4.258, 0.218) and looks along
// (0, -0.4226, 0.9063): +Z, 25 degrees down.
export default file.import({ kind: "model", source: "assets/models/searchlight-mast.glb", streamTextures: true });
